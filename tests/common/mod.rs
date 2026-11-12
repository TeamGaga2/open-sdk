#![allow(dead_code)]

use serde_json::{json, Value};
use teamgaga_bot::{Client, Config};
use wiremock::{MockServer, ResponseTemplate};

pub const TOKEN: &str = "test-token";

/// 启动 mock server，返回指向它的客户端。服务地址模拟网关的 `/api` 前缀。
pub async fn setup() -> (MockServer, Client) {
    let server = MockServer::start().await;
    let config = Config::builder()
        .token(TOKEN)
        .base_url(format!("{}/api", server.uri()))
        .build()
        .unwrap();
    (server, Client::from_config(config).unwrap())
}

/// 成功信封。
pub fn ok(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "status": true, "code": 1000, "message": "Ok", "data": data, "request_id": "r"
    }))
}

/// 失败信封。
pub fn fail(code: i32) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "status": false, "code": code, "message": format!("error {code}"), "data": null, "request_id": "r"
    }))
}
