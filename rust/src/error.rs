//! Error types.
//!
//! Each API returns `Result<T, SdkError<E>>`:
//!
//! - The common variants of [`SdkError`] cover failures shared by every API: a missing
//!   parameter, authentication failure, a disabled app, rate limiting, timeout, a network
//!   error, or a response that cannot be parsed.
//! - `E` is that API's own error enum, stored in [`SdkError::Service`]. It names only the
//!   failure reasons that are known to occur. Service codes the SDK does not recognize fall
//!   into `Unhandled { code, message }`, which keeps the original code and message.
//!
//! Every error enum is `#[non_exhaustive]`. Adding a named variant later is not a breaking
//! change. Keep a wildcard arm when you match.

use std::error::Error as StdError;
use std::fmt;

/// A boxed underlying error.
pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

/// An error from an API call. `E` is that API's own error enum.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SdkError<E> {
    /// The request was rejected before it was sent: a required parameter is missing or a
    /// value is invalid. No network request was made.
    #[error("invalid request: {0}")]
    Build(#[from] BuildError),

    /// The Bot Token is invalid. Retrying will not help; check the token.
    #[error("bot token was rejected")]
    Unauthorized,

    /// The app has been disabled.
    #[error("the app behind this bot is disabled")]
    AppDisabled,

    /// The request was rate limited. Retry later.
    #[error("rate limited")]
    RateLimited,

    /// The request timed out. After a write times out, the request may already have run on the server.
    #[error("request timed out")]
    Timeout,

    /// A network error, such as a failed or dropped connection.
    #[error("network error")]
    Network(#[source] BoxError),

    /// The response could not be parsed.
    #[error("failed to decode response")]
    Decode {
        /// The raw response body, truncated to 1 KiB.
        body: String,
        /// The underlying parse error.
        #[source]
        source: BoxError,
    },

    /// The server returned an unexpected HTTP status, and the body is not in the standard format.
    #[error("unexpected http status {status}")]
    Http {
        /// The HTTP status code.
        status: u16,
        /// The raw response body, truncated to 1 KiB.
        body: String,
    },

    /// A service error specific to this API.
    #[error(transparent)]
    Service(E),
}

impl<E> SdkError<E> {
    /// Whether a retry might succeed: rate limiting, timeout, network errors, and 5xx return `true`.
    ///
    /// The SDK itself never retries. Write APIs have no idempotency protection, so retrying
    /// after a timeout can run the operation twice. The caller decides whether to retry.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::RateLimited | Self::Timeout | Self::Network(_) => true,
            Self::Http { status, .. } => *status >= 500,
            _ => false,
        }
    }

    /// Borrow the API's own service error.
    pub fn as_service_error(&self) -> Option<&E> {
        match self {
            Self::Service(e) => Some(e),
            _ => None,
        }
    }

    /// Take the API's own service error, consuming `self`.
    pub fn into_service_error(self) -> Option<E> {
        match self {
            Self::Service(e) => Some(e),
            _ => None,
        }
    }
}

/// Why a request was rejected before it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// A required parameter was not set.
    MissingField(&'static str),
    /// A parameter value is invalid.
    InvalidField {
        /// The parameter name.
        field: &'static str,
        /// The reason.
        reason: String,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField(field) => write!(f, "missing required field `{field}`"),
            Self::InvalidField { field, reason } => write!(f, "invalid field `{field}`: {reason}"),
        }
    }
}

impl StdError for BuildError {}

/// Why an image could not be turned into an attachment.
///
/// Returned by [`Attachment::from_image_bytes`](crate::model::Attachment::from_image_bytes)
/// and [`Client::attachment_from_url`](crate::Client::attachment_from_url).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ImageError {
    /// The URL cannot be parsed, or its scheme is not `http` or `https`.
    #[error("invalid image url: {0}")]
    InvalidUrl(String),

    /// The image is larger than 5 MB.
    #[error("image is larger than 5 MB")]
    TooLarge,

    /// The bytes are not a JPEG, PNG, or WebP image.
    #[error("only JPEG, PNG, and WebP images are supported")]
    UnsupportedFormat,

    /// The image is damaged and cannot be decoded.
    #[error("failed to decode image")]
    Decode(#[source] BoxError),

    /// The download timed out.
    #[error("image download timed out")]
    Timeout,

    /// A network error while downloading.
    #[error("network error while downloading image")]
    Network(#[source] BoxError),

    /// The server hosting the image returned a non-success HTTP status.
    #[error("image download returned http status {status}")]
    Http {
        /// The HTTP status code.
        status: u16,
    },
}

/// Build an API error from a service code.
pub(crate) trait ServiceError: Sized {
    fn from_code(code: i32, message: String) -> Self;
}

/// Define an API's error enum.
///
/// Variants with `= service code` are mapped from the service code the server returns.
/// Variants without one are errors produced by local validation in the SDK.
/// `Unhandled { code, message }` is appended automatically.
macro_rules! service_error {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident $(= $code:literal)? => $msg:literal, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
        #[non_exhaustive]
        pub enum $name {
            $( $(#[$vmeta])* #[error($msg)] $variant, )*
            /// A service code the SDK has not named yet. Keeps the original code and message from the server.
            #[error("unhandled service error (code {code}): {message}")]
            Unhandled {
                /// The service code.
                code: i32,
                /// The message returned by the server.
                message: String,
            },
        }

        impl $crate::error::ServiceError for $name {
            #[allow(unreachable_patterns)]
            fn from_code(code: i32, message: String) -> Self {
                match code {
                    $( $( $code => Self::$variant, )? )*
                    _ => Self::Unhandled { code, message },
                }
            }
        }

        impl $name {
            /// The service code returned by the server. Errors from local validation return `None`.
            pub fn code(&self) -> Option<i32> {
                match self {
                    $( $( Self::$variant => Some($code), )? )*
                    Self::Unhandled { code, .. } => Some(*code),
                    #[allow(unreachable_patterns)]
                    _ => None,
                }
            }
        }
    };
}

pub(crate) use service_error;

/// Truncate a response body to 1 KiB for use in error messages.
pub(crate) fn truncate_body(bytes: &[u8]) -> String {
    const LIMIT: usize = 1024;
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= LIMIT {
        return text.into_owned();
    }
    let mut end = LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}
