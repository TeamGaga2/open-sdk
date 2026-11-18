//! Push connection: receiving frames, reconnecting, handshake failures, and idle detection.
//! A local WebSocket server stands in for the platform.

// The handshake callback signature is fixed by tungstenite.
#![allow(clippy::result_large_err)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use teamgaga_bot::push::{Event, PushError, PushFilter};
use teamgaga_bot::{ChannelId, Client, Config};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::Message as WsMessage;

const TOKEN: &str = "push-token";

fn client_for(addr: std::net::SocketAddr) -> Client {
    Client::from_config(
        Config::builder()
            .token(TOKEN)
            .base_url(format!("http://{addr}/api"))
            .build()
            .unwrap(),
    )
    .unwrap()
}

const FRAME: &str = r#"{"im":[{"message_id":"2","channel_id":"1","user_id":"7","channel_type":0,"content":"hi"}],"event":[{"action":"Reaction","channel_id":"1","message_id":"2","user_id":"7","data":{"name":"👍"}}]}"#;

/// Accept one WebSocket connection and record the handshake URI and authorization header.
async fn accept(
    listener: &TcpListener,
    seen: Arc<Mutex<Vec<(String, String)>>>,
) -> tokio_tungstenite::WebSocketStream<TcpStream> {
    let (tcp, _) = listener.accept().await.unwrap();
    tokio_tungstenite::accept_hdr_async(tcp, move |req: &Request, resp: Response| {
        let auth = req
            .headers()
            .get("authorization")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        seen.lock().unwrap().push((req.uri().to_string(), auth));
        Ok(resp)
    })
    .await
    .unwrap()
}

/// Answer the next TCP connection with a raw HTTP response, simulating a rejected handshake.
async fn reject(listener: &TcpListener, status_line: &str, body: &str) {
    let (mut tcp, _) = listener.accept().await.unwrap();
    let mut buf = [0u8; 4096];
    let _ = tcp.read(&mut buf).await.unwrap();
    let response = format!(
        "HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    tcp.write_all(response.as_bytes()).await.unwrap();
    tcp.shutdown().await.unwrap();
}

async fn next_event(stream: &mut teamgaga_bot::push::PushStream) -> Event {
    tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .expect("timed out waiting for an event")
        .expect("stream ended")
        .expect("stream yielded an error")
}

#[tokio::test]
async fn receives_messages_and_events() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let server_seen = seen.clone();
    let server = tokio::spawn(async move {
        let mut ws = accept(&listener, server_seen).await;
        ws.send(WsMessage::Ping(Vec::new().into())).await.unwrap();
        ws.send(WsMessage::Text(FRAME.into())).await.unwrap();
        // The client should answer the heartbeat.
        loop {
            match ws.next().await {
                Some(Ok(WsMessage::Pong(_))) => return true,
                Some(Ok(_)) => continue,
                _ => return false,
            }
        }
    });

    let client = client_for(addr);
    let mut stream = client
        .push()
        .filter(PushFilter::Messages)
        .batch_limit(100)
        .connect()
        .await
        .unwrap();

    let Event::Message(message) = next_event(&mut stream).await else {
        panic!("expected a message")
    };
    assert_eq!(message.channel_id, ChannelId::new(1));
    assert_eq!(message.content.as_deref(), Some("hi"));
    assert!(matches!(next_event(&mut stream).await, Event::Reaction(_)));
    assert!(server.await.unwrap(), "client did not answer the heartbeat");

    let (uri, auth) = seen.lock().unwrap()[0].clone();
    assert_eq!(uri, "/api/bot/ws?filter=im&limit=100");
    assert_eq!(auth, format!("Bot {TOKEN}"));
}

#[tokio::test]
async fn reconnects_after_server_closes() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let server_seen = seen.clone();
    tokio::spawn(async move {
        // First connection: push one frame, then close (stand-in for a takeover or a gateway drop).
        let mut ws = accept(&listener, server_seen.clone()).await;
        ws.send(WsMessage::Text(FRAME.into())).await.unwrap();
        ws.close(None).await.unwrap();
        // Second connection: keep pushing after the client reconnects.
        let mut ws = accept(&listener, server_seen).await;
        ws.send(WsMessage::Text(FRAME.into())).await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
    });

    let mut stream = client_for(addr).push().connect().await.unwrap();
    assert!(matches!(next_event(&mut stream).await, Event::Message(_)));
    assert!(matches!(next_event(&mut stream).await, Event::Reaction(_)));
    let Event::Reconnecting { attempt, delay, .. } = next_event(&mut stream).await else {
        panic!("expected a reconnect notice")
    };
    assert_eq!(attempt, 1);
    assert!(delay >= Duration::from_secs(1));
    assert!(matches!(next_event(&mut stream).await, Event::Reconnected));
    assert!(matches!(next_event(&mut stream).await, Event::Message(_)));
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn idle_connection_is_detected() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let seen = Arc::new(Mutex::new(Vec::new()));
        // Say nothing and read nothing after the connection is up: a half-open connection.
        let _ws = accept(&listener, seen.clone()).await;
        let _ws2 = accept(&listener, seen).await;
        tokio::time::sleep(Duration::from_secs(10)).await;
    });

    let mut stream = client_for(addr)
        .push()
        .idle_timeout(Duration::from_millis(300))
        .connect()
        .await
        .unwrap();
    let Event::Reconnecting { reason, .. } = next_event(&mut stream).await else {
        panic!("expected a reconnect notice")
    };
    assert_eq!(reason, PushError::IdleTimeout.to_string());
}

#[tokio::test]
async fn handshake_business_codes() {
    for (status_line, body, check) in [
        (
            "200 OK",
            r#"{"status":false,"code":1002,"message":"","data":null}"#,
            (|e: &PushError| matches!(e, PushError::PushDisabled)) as fn(&PushError) -> bool,
        ),
        (
            "200 OK",
            r#"{"status":false,"code":4301,"message":"","data":null}"#,
            |e| matches!(e, PushError::ConnectionLimit),
        ),
        (
            "401 Unauthorized",
            r#"{"status":false,"code":1103,"message":"","data":null}"#,
            |e| matches!(e, PushError::Unauthorized),
        ),
        (
            "403 Forbidden",
            r#"{"status":false,"code":1002,"message":"","data":null}"#,
            |e| matches!(e, PushError::AppDisabled),
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { reject(&listener, status_line, body).await });
        let err = client_for(addr).push().connect().await.unwrap_err();
        assert!(check(&err), "{status_line} {body} -> {err:?}");
        server.await.unwrap();
    }
}

#[tokio::test]
async fn fatal_error_during_reconnect_ends_the_stream() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut ws = accept(&listener, Arc::new(Mutex::new(Vec::new()))).await;
        ws.close(None).await.unwrap();
        drop(ws);
        // The token is reset in the meantime.
        reject(&listener, "401 Unauthorized", "{}").await;
    });

    let mut stream = client_for(addr).push().connect().await.unwrap();
    assert!(matches!(
        next_event(&mut stream).await,
        Event::Reconnecting { .. }
    ));
    let item = tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(item, Err(PushError::Unauthorized)), "{item:?}");
    assert!(stream.next().await.is_none());
}

#[tokio::test]
async fn dropping_the_stream_closes_the_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut ws = accept(&listener, Arc::new(Mutex::new(Vec::new()))).await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match ws.next().await {
                    Some(Ok(WsMessage::Close(_))) | None => return true,
                    Some(Ok(_)) => continue,
                    Some(Err(_)) => return true,
                }
            }
        })
        .await
        .unwrap_or(false)
    });

    let stream = client_for(addr).push().connect().await.unwrap();
    drop(stream);
    assert!(
        server.await.unwrap(),
        "server did not see the connection close"
    );
}
