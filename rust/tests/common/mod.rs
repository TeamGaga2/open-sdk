#![allow(dead_code)]

use serde_json::{json, Value};
use tgg_open_sdk::{Client, Config};
use wiremock::{MockServer, ResponseTemplate};

pub const TOKEN: &str = "test-token";

/// Start a mock server and return a client pointed at it. The base URL includes the gateway `/api` prefix.
pub async fn setup() -> (MockServer, Client) {
    let server = MockServer::start().await;
    let config = Config::builder()
        .token(TOKEN)
        .base_url(format!("{}/api", server.uri()))
        .build()
        .unwrap();
    (server, Client::from_config(config).unwrap())
}

/// A success envelope.
pub fn ok(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "status": true, "code": 1000, "message": "Ok", "data": data, "request_id": "r"
    }))
}

/// A failure envelope.
pub fn fail(code: i32) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "status": false, "code": code, "message": format!("error {code}"), "data": null, "request_id": "r"
    }))
}
