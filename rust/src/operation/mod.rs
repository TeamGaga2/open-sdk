//! Request builders, response types, and error types for each API.
//!
//! Each API is a method on [`Client`](crate::Client). Set parameters with the builder, then call `send()`:
//!
//! ```no_run
//! # async fn run(client: tgg_open_sdk::Client) -> Result<(), Box<dyn std::error::Error>> {
//! use tgg_open_sdk::ChannelId;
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
//! If a required parameter is missing, `send()` returns [`SdkError::Build`](crate::SdkError::Build)
//! and does not send a request.

pub mod channel;
pub mod circle;
pub mod command;
pub mod community;
pub mod message;
pub mod upload;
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
