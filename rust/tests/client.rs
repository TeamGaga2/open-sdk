//! Behavior shared by every API: request headers, common errors, timeouts, and network errors.

mod common;

use std::time::Duration;

use common::{fail, ok, setup, TOKEN};
use serde_json::json;
use tgg_open_sdk::{Client, Config, SdkError};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn sends_bot_token_and_user_agent() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/me"))
        .and(header("authorization", format!("Bot {TOKEN}").as_str()))
        .and(header(
            "user-agent",
            concat!("tgg-open-sdk/", env!("CARGO_PKG_VERSION")),
        ))
        .respond_with(ok(json!({"bot_id": "1", "name": "b", "permissions": "0"})))
        .expect(1)
        .mount(&server)
        .await;
    client.get_me().send().await.unwrap();
}

#[tokio::test]
async fn token_and_app_disabled_codes_map_to_common_errors() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/me"))
        .respond_with(fail(1103))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert!(matches!(
        client.get_me().send().await,
        Err(SdkError::Unauthorized)
    ));
    Mock::given(path("/api/bot/v1/me"))
        .respond_with(fail(4003))
        .mount(&server)
        .await;
    assert!(matches!(
        client.get_me().send().await,
        Err(SdkError::AppDisabled)
    ));
}

#[tokio::test]
async fn timeout_is_reported_and_retryable() {
    let server = MockServer::start().await;
    Mock::given(path("/api/bot/v1/me"))
        .respond_with(ok(json!({})).set_delay(Duration::from_secs(2)))
        .mount(&server)
        .await;
    let client = Client::from_config(
        Config::builder()
            .token(TOKEN)
            .base_url(format!("{}/api", server.uri()))
            .timeout(Duration::from_millis(200))
            .build()
            .unwrap(),
    )
    .unwrap();
    let err = client.get_me().send().await.unwrap_err();
    assert!(matches!(err, SdkError::Timeout), "{err:?}");
    assert!(err.is_retryable());
}

#[tokio::test]
async fn connection_refused_is_network_error() {
    let client = Client::from_config(
        Config::builder()
            .token(TOKEN)
            .base_url("http://127.0.0.1:1/api")
            .build()
            .unwrap(),
    )
    .unwrap();
    let err = client.get_me().send().await.unwrap_err();
    assert!(matches!(err, SdkError::Network(_)), "{err:?}");
}

#[tokio::test]
async fn clones_share_one_client() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/communities/9/members/count"))
        .respond_with(ok(json!(1)))
        .expect(10)
        .mount(&server)
        .await;
    let tasks: Vec<_> = (0..10)
        .map(|_| {
            let client = client.clone();
            tokio::spawn(async move {
                client
                    .get_member_count()
                    .community_id(9u64)
                    .send()
                    .await
                    .unwrap()
            })
        })
        .collect();
    for task in tasks {
        assert_eq!(task.await.unwrap(), 1);
    }
}

#[tokio::test]
async fn error_messages_do_not_leak_the_token() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/me"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let err = client.get_me().send().await.unwrap_err();
    assert!(!format!("{err:?} {err}").contains(TOKEN));
    assert!(!format!("{client:?}").contains(TOKEN));
}
