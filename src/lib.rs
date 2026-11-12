//! TeamGaGa 开放平台 Bot SDK。
//!
//! 把平台的 Bot 接口逐个映射为可以直接调用的方法，并提供接收消息和事件的推送连接。
//! 只需一个 Bot Token：
//!
//! ```no_run
//! use teamgaga_bot::{ChannelId, Client};
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let client = Client::new("your-bot-token")?;
//!
//! client
//!     .send_message()
//!     .channel_id(ChannelId::new(123))
//!     .content("hello from teamgaga-bot")
//!     .send()
//!     .await?;
//! # Ok(()) }
//! ```
//!
//! - 配置：[`Config`]
//! - 接口一览：[`Client`] 上的方法，请求构造器与错误类型在 [`operation`] 下
//! - 错误处理：[`SdkError`]
//! - 接收消息：[`push`]
//!
//! SDK 只覆盖以 Bot Token 鉴权的 Bot 接口，不包含开发者后台、OAuth 和内部接口。
//! SDK 默认不重试任何请求，见 [`SdkError::is_retryable`]。

#![warn(missing_docs)]

mod client;
mod config;
mod error;
mod id;
pub mod model;
pub mod operation;
pub mod push;

pub use client::Client;
pub use config::{
    Config, ConfigBuilder, ConfigError, Token, DEFAULT_BASE_URL, DEFAULT_CONNECT_TIMEOUT,
    DEFAULT_TIMEOUT, ENV_BASE_URL, ENV_TOKEN,
};
pub use error::{BoxError, BuildError, SdkError};
pub use id::{BotId, ChannelId, CommandId, CommunityId, MessageId, RoleId, UserId};
