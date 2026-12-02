//! Bot SDK for the TeamGaGa open platform.
//!
//! Maps each Bot API to a method you can call directly, and provides a push connection
//! that receives messages and events. All you need is a Bot Token:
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
//! - Configuration: [`Config`]
//! - API overview: methods on [`Client`]. Request builders and error types live under [`operation`]
//! - Error handling: [`SdkError`]
//! - Receiving messages: [`push`]
//!
//! The SDK covers only Bot APIs authenticated with a Bot Token. It does not include the
//! developer console, OAuth, or internal APIs.
//! The SDK does not retry any request by default. See [`SdkError::is_retryable`].
//!
//! No open-source license has been approved yet. Until the company approves one, use this
//! crate only inside the company, as a git dependency. See the readme.

#![warn(missing_docs)]

mod client;
mod config;
mod error;
mod id;
mod imaging;
pub mod model;
pub mod operation;
pub mod push;

pub use client::Client;
pub use config::{
    Config, ConfigBuilder, ConfigError, Token, DEFAULT_BASE_URL, DEFAULT_CONNECT_TIMEOUT,
    DEFAULT_TIMEOUT, ENV_BASE_URL, ENV_TOKEN,
};
pub use error::{BoxError, BuildError, ImageError, SdkError};
pub use id::{
    BotId, ChannelId, CommandId, CommunityId, MessageId, PostId, RoleId, TopicId, UserId,
};
