//! Push connection: the platform pushes messages and events to the bot over a long-lived connection.
//!
//! The SDK handles the handshake, heartbeat replies, and automatic reconnects. You only read [`Event`]s in order:
//!
//! ```no_run
//! # async fn run(client: teamgaga_bot::Client) -> Result<(), Box<dyn std::error::Error>> {
//! use teamgaga_bot::push::Event;
//!
//! let mut stream = client.push().connect().await?;
//! while let Some(item) = stream.next().await {
//!     match item? {
//!         Event::Message(message) => println!("{:?}", message.content),
//!         Event::Reconnecting { attempt, delay, reason } => {
//!             eprintln!("disconnected ({reason}), reconnect #{attempt} in {delay:?}")
//!         }
//!         _ => {}
//!     }
//! }
//! # Ok(()) }
//! ```
//!
//! Limits to know about:
//!
//! - **Content produced while you are offline is queued.** The platform keeps a queue of at most 10000
//!   items per bot. Content created while you are disconnected is delivered all at once after
//!   reconnect, so right after connecting you may receive a batch of old events.
//! - **At most once.** An item is deleted from the queue when it is taken out. There is no sequence
//!   number and no acknowledgement, so it is lost if the program crashes before it is handled.
//! - **One bot should keep only one push connection at a time.** A new connection takes over the old
//!   one, and the server then closes the old connection. Multiple instances of the same bot kick
//!   each other off.
//! - **Consume promptly.** The SDK's internal buffer is limited. If you read too slowly, the server
//!   treats you as a slow client and disconnects.

mod event;

use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::{SinkExt, Stream, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{HeaderValue, AUTHORIZATION, USER_AGENT};
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub use event::{Author, Event, EventPayload, Message};

use crate::client::SDK_USER_AGENT;
use crate::error::{truncate_body, BoxError};
use crate::Client;

/// How long with no data before the connection is treated as dead (the server sends a heartbeat every 30 seconds).
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
/// Upper bound on the reconnect delay.
pub const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);
/// Upper bound on the number of items fetched in one pull.
pub const MAX_BATCH_LIMIT: u32 = 500;

/// Size of the internal buffer, in items.
const BUFFER: usize = 256;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

impl Client {
    /// Create a builder for a push connection.
    pub fn push(&self) -> PushBuilder {
        PushBuilder {
            client: self.clone(),
            filter: PushFilter::All,
            batch_limit: None,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        }
    }
}

/// Which content to receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PushFilter {
    /// Messages and events (the default).
    #[default]
    All,
    /// Messages only.
    Messages,
    /// Events only.
    Events,
}

/// Builder for a push connection. See [`Client::push`].
#[derive(Debug, Clone)]
#[must_use = "call `.connect().await` to open the connection"]
pub struct PushBuilder {
    client: Client,
    filter: PushFilter,
    batch_limit: Option<u32>,
    idle_timeout: Duration,
}

impl PushBuilder {
    /// Which content to receive. Defaults to everything.
    pub fn filter(mut self, filter: PushFilter) -> Self {
        self.filter = filter;
        self
    }

    /// How many items the server pulls at once, from 1 to [`MAX_BATCH_LIMIT`]. The server decides if unset.
    pub fn batch_limit(mut self, limit: u32) -> Self {
        self.batch_limit = Some(limit.clamp(1, MAX_BATCH_LIMIT));
        self
    }

    /// How long with no data before the connection is treated as dead and reconnected. Defaults to [`DEFAULT_IDLE_TIMEOUT`].
    pub fn idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    /// Open the connection.
    ///
    /// A failure on the first connect is returned directly. Later disconnects are reconnected
    /// automatically. Only an unrecoverable case (invalid token, disabled app, or push not enabled
    /// on the platform) yields an error on the stream and then ends it.
    pub async fn connect(self) -> Result<PushStream, PushError> {
        let target = Target::new(&self)?;
        let socket = target.connect().await?;
        let (tx, rx) = mpsc::channel(BUFFER);
        tokio::spawn(run(target, socket, tx));
        Ok(PushStream { rx })
    }
}

/// A stream of pushed content. Dropping it closes the connection.
///
/// It implements [`Stream`]. You can also call [`PushStream::next`] directly.
/// An `Err` on the stream means an unrecoverable error; the stream ends after that.
#[derive(Debug)]
pub struct PushStream {
    rx: mpsc::Receiver<Result<Event, PushError>>,
}

impl PushStream {
    /// Read the next item. Returns `None` once the connection has fully ended.
    pub async fn next(&mut self) -> Option<Result<Event, PushError>> {
        self.rx.recv().await
    }
}

impl Stream for PushStream {
    type Item = Result<Event, PushError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

/// An error from the push connection.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PushError {
    /// The Bot Token is invalid. The SDK does not reconnect.
    #[error("bot token was rejected")]
    Unauthorized,
    /// The app has been disabled. The SDK does not reconnect.
    #[error("the app behind this bot is disabled")]
    AppDisabled,
    /// Push is not enabled in this environment. The SDK does not reconnect.
    #[error("push is not enabled on this server")]
    PushDisabled,
    /// The server connection limit is full. The SDK waits and then reconnects.
    #[error("the server has reached its connection limit")]
    ConnectionLimit,
    /// Rate limited. The SDK waits and then reconnects.
    #[error("rate limited")]
    RateLimited,
    /// The handshake was rejected. 4xx (except 408 and 429) does not reconnect; everything else does.
    #[error("handshake rejected with http status {status}")]
    Handshake {
        /// The HTTP status code.
        status: u16,
        /// The response body, truncated to 1 KiB.
        body: String,
    },
    /// The service URL could not be turned into a push URL.
    #[error("invalid push url: {0}")]
    InvalidUrl(String),
    /// No data arrived within the idle timeout. The SDK reconnects.
    #[error("no data received within the idle timeout")]
    IdleTimeout,
    /// The server closed the connection, for example because a new connection for the same bot took over. The SDK reconnects.
    #[error("connection closed by server")]
    Closed,
    /// A network error. The SDK reconnects.
    #[error("network error")]
    Network(#[source] BoxError),
}

impl PushError {
    /// Whether this error is unrecoverable. Unrecoverable errors do not trigger a reconnect.
    pub fn is_fatal(&self) -> bool {
        match self {
            Self::Unauthorized | Self::AppDisabled | Self::PushDisabled | Self::InvalidUrl(_) => {
                true
            }
            Self::Handshake { status, .. } => {
                (400..500).contains(status) && *status != 408 && *status != 429
            }
            _ => false,
        }
    }
}

/// Service codes seen during the handshake.
const CODE_NOT_FOUND: i32 = 1002;
const CODE_TOKEN_ERROR: i32 = 1103;
const CODE_APP_DISABLED: i32 = 4003;
const CODE_WS_LIMIT: i32 = 4301;

/// Connection target: URL, authorization, and timeouts.
struct Target {
    url: String,
    authorization: String,
    connect_timeout: Duration,
    idle_timeout: Duration,
}

impl Target {
    fn new(builder: &PushBuilder) -> Result<Self, PushError> {
        let config = builder.client.config();
        let base = &config.base_url;
        let ws_base = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            return Err(PushError::InvalidUrl(base.clone()));
        };
        let mut url = format!("{ws_base}/bot/ws");
        let mut query = Vec::new();
        match builder.filter {
            PushFilter::All => {}
            PushFilter::Messages => query.push("filter=im".to_string()),
            PushFilter::Events => query.push("filter=event".to_string()),
        }
        if let Some(limit) = builder.batch_limit {
            query.push(format!("limit={limit}"));
        }
        if !query.is_empty() {
            url = format!("{url}?{}", query.join("&"));
        }
        Ok(Self {
            url,
            authorization: config.token.authorization(),
            // The handshake adds one more TLS and upgrade round trip than a normal request, so leave extra room.
            connect_timeout: config.connect_timeout + config.timeout,
            idle_timeout: builder.idle_timeout,
        })
    }

    async fn connect(&self) -> Result<Socket, PushError> {
        let mut request = self
            .url
            .as_str()
            .into_client_request()
            .map_err(|err| PushError::InvalidUrl(err.to_string()))?;
        let mut auth =
            HeaderValue::from_str(&self.authorization).map_err(|_| PushError::Unauthorized)?;
        auth.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, auth);
        request
            .headers_mut()
            .insert(USER_AGENT, HeaderValue::from_static(SDK_USER_AGENT));

        match tokio::time::timeout(
            self.connect_timeout,
            tokio_tungstenite::connect_async(request),
        )
        .await
        {
            Err(_) => Err(PushError::Network("handshake timed out".into())),
            Ok(Ok((socket, _))) => Ok(socket),
            Ok(Err(WsError::Http(response))) => {
                let status = response.status().as_u16();
                let body = response.body().as_deref().unwrap_or_default();
                Err(handshake_error(status, body))
            }
            Ok(Err(err)) => Err(PushError::Network(Box::new(err))),
        }
    }
}

/// On a failed handshake, the platform reports the reason as an HTTP status or as HTTP 200 plus a service envelope.
fn handshake_error(status: u16, body: &[u8]) -> PushError {
    match status {
        401 => return PushError::Unauthorized,
        403 => return PushError::AppDisabled,
        429 => return PushError::RateLimited,
        _ => {}
    }
    #[derive(serde::Deserialize)]
    struct Envelope {
        code: i32,
    }
    match serde_json::from_slice::<Envelope>(body).map(|e| e.code) {
        Ok(CODE_TOKEN_ERROR) => PushError::Unauthorized,
        Ok(CODE_APP_DISABLED) => PushError::AppDisabled,
        Ok(CODE_NOT_FOUND) => PushError::PushDisabled,
        Ok(CODE_WS_LIMIT) => PushError::ConnectionLimit,
        _ => PushError::Handshake {
            status,
            body: truncate_body(body),
        },
    }
}

/// Delay before reconnect attempt `attempt`: 1s, 2s, 4s, and so on, capped at 60s, plus up to 25% jitter.
fn reconnect_delay(attempt: u32) -> Duration {
    let base =
        Duration::from_secs(1u64 << attempt.saturating_sub(1).min(6)).min(MAX_RECONNECT_DELAY);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let jitter = base.mul_f64(f64::from(nanos % 1000) / 4000.0);
    (base + jitter).min(MAX_RECONNECT_DELAY)
}

/// Background task: forward pushed content and reconnect after a disconnect. Exits when the consumer drops the stream.
async fn run(target: Target, mut socket: Socket, tx: mpsc::Sender<Result<Event, PushError>>) {
    loop {
        let Some(mut cause) = pump(&target, &mut socket, &tx).await else {
            return;
        };
        tracing::warn!(error = %cause, "teamgaga push connection lost");

        let mut attempt = 0;
        socket = loop {
            attempt += 1;
            let delay = reconnect_delay(attempt);
            let notice = Event::Reconnecting {
                attempt,
                delay,
                reason: cause.to_string(),
            };
            if tx.send(Ok(notice)).await.is_err() {
                return;
            }
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = tx.closed() => return,
            }
            let result = tokio::select! {
                result = target.connect() => result,
                _ = tx.closed() => return,
            };
            match result {
                Ok(socket) => break socket,
                Err(err) if err.is_fatal() => {
                    let _ = tx.send(Err(err)).await;
                    return;
                }
                Err(err) => cause = err,
            }
        };
        if tx.send(Ok(Event::Reconnected)).await.is_err() {
            return;
        }
    }
}

/// Read one connection until it drops. Returns the cause. Returns `None` if the consumer has already left.
async fn pump(
    target: &Target,
    socket: &mut Socket,
    tx: &mpsc::Sender<Result<Event, PushError>>,
) -> Option<PushError> {
    loop {
        let next = tokio::select! {
            next = tokio::time::timeout(target.idle_timeout, socket.next()) => next,
            _ = tx.closed() => {
                let _ = socket.close(None).await;
                return None;
            }
        };
        let message = match next {
            Err(_) => return Some(PushError::IdleTimeout),
            Ok(None) => return Some(PushError::Closed),
            Ok(Some(Err(err))) => return Some(PushError::Network(Box::new(err))),
            Ok(Some(Ok(message))) => message,
        };
        let text = match message {
            WsMessage::Text(text) => text.as_str().to_owned(),
            WsMessage::Binary(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            WsMessage::Close(_) => return Some(PushError::Closed),
            // Heartbeat: tungstenite replies with Pong on the next read.
            WsMessage::Ping(_) | WsMessage::Pong(_) | WsMessage::Frame(_) => continue,
        };
        for event in event::parse_frame(&text) {
            if tx.send(Ok(event)).await.is_err() {
                let _ = socket.close(None).await;
                return None;
            }
        }
        // Flush a queued Pong so a heartbeat reply is not delayed while only outbound data is pending.
        let _ = socket.flush().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_errors() {
        assert!(matches!(handshake_error(401, b""), PushError::Unauthorized));
        assert!(matches!(
            handshake_error(403, br#"{"status":false,"code":1002}"#),
            PushError::AppDisabled
        ));
        assert!(matches!(
            handshake_error(200, br#"{"status":false,"code":1002,"message":""}"#),
            PushError::PushDisabled
        ));
        assert!(matches!(
            handshake_error(200, br#"{"status":false,"code":4301}"#),
            PushError::ConnectionLimit
        ));
        assert!(!handshake_error(200, br#"{"code":4301}"#).is_fatal());
        assert!(handshake_error(405, b"Request method must be `CONNECT`").is_fatal());
        assert!(!handshake_error(502, b"bad gateway").is_fatal());
    }

    #[test]
    fn reconnect_delay_grows_and_caps() {
        assert!(reconnect_delay(1) >= Duration::from_secs(1));
        assert!(reconnect_delay(1) < Duration::from_secs(2));
        assert!(reconnect_delay(3) >= Duration::from_secs(4));
        assert_eq!(reconnect_delay(20), MAX_RECONNECT_DELAY);
    }
}
