//! 各接口的请求构造器、返回类型和错误类型。
//!
//! 每个接口对应 [`Client`](crate::Client) 上的一个方法，先链式设置参数，再调用 `send()`：
//!
//! ```no_run
//! # async fn run(client: teamgaga_bot::Client) -> Result<(), Box<dyn std::error::Error>> {
//! use teamgaga_bot::ChannelId;
//!
//! let sent = client
//!     .send_message()
//!     .channel_id(ChannelId::new(123))
//!     .content("hello")
//!     .send()
//!     .await?;
//! # Ok(()) }
//! ```
//!
//! 必填参数缺失时，`send()` 返回 [`SdkError::Build`](crate::SdkError::Build)，不会发出请求。

pub mod channel;
pub mod command;
pub mod community;
pub mod message;
pub mod user;

use crate::error::BuildError;

pub(crate) fn required<T>(value: Option<T>, field: &'static str) -> Result<T, BuildError> {
    value.ok_or(BuildError::MissingField(field))
}

pub(crate) fn invalid(field: &'static str, reason: impl Into<String>) -> BuildError {
    BuildError::InvalidField {
        field,
        reason: reason.into(),
    }
}

pub(crate) fn ids_json<T: ToString>(ids: &[T]) -> serde_json::Value {
    ids.iter().map(|id| id.to_string()).collect()
}
