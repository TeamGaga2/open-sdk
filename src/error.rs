//! 错误类型。
//!
//! 每个接口返回 `Result<T, SdkError<E>>`：
//!
//! - [`SdkError`] 的公共变体表达所有接口共有的失败：参数缺失、鉴权失败、应用被禁用、
//!   被限流、超时、网络异常、响应解析失败。
//! - `E` 是该接口自己的错误枚举，放在 [`SdkError::Service`] 里。它只为确定会出现的失败原因
//!   命名变体，SDK 不认识的业务码统一落入 `Unhandled { code, message }`，保留原始业务码和信息。
//!
//! 所有错误枚举都是 `#[non_exhaustive]`，以后补充具名变体不算破坏性升级。
//! 匹配时请保留通配分支。

use std::error::Error as StdError;
use std::fmt;

/// 装箱的底层错误。
pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

/// 接口调用的错误。`E` 是该接口自己的错误枚举。
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SdkError<E> {
    /// 请求在发出前就被拒绝：必填参数缺失或取值非法。没有发出任何网络请求。
    #[error("invalid request: {0}")]
    Build(#[from] BuildError),

    /// Bot Token 无效。重试没有意义，需要检查 Token。
    #[error("bot token was rejected")]
    Unauthorized,

    /// 应用已被停用。
    #[error("the app behind this bot is disabled")]
    AppDisabled,

    /// 被限流。稍后重试。
    #[error("rate limited")]
    RateLimited,

    /// 请求超时。写接口超时后，请求可能已经在服务端执行过。
    #[error("request timed out")]
    Timeout,

    /// 连接失败、连接中断等网络错误。
    #[error("network error")]
    Network(#[source] BoxError),

    /// 响应无法解析。
    #[error("failed to decode response")]
    Decode {
        /// 原始响应体（截断到 1 KiB）。
        body: String,
        /// 底层解析错误。
        #[source]
        source: BoxError,
    },

    /// 服务端返回了非预期的 HTTP 状态码，且响应体不是标准格式。
    #[error("unexpected http status {status}")]
    Http {
        /// HTTP 状态码。
        status: u16,
        /// 原始响应体（截断到 1 KiB）。
        body: String,
    },

    /// 接口自己的业务错误。
    #[error(transparent)]
    Service(E),
}

impl<E> SdkError<E> {
    /// 这类错误重试后是否可能成功：限流、超时、网络错误和 5xx 返回 `true`。
    ///
    /// SDK 本身从不自动重试。写接口没有幂等保护，超时后重试可能导致重复执行，
    /// 是否重试由调用方决定。
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::RateLimited | Self::Timeout | Self::Network(_) => true,
            Self::Http { status, .. } => *status >= 500,
            _ => false,
        }
    }

    /// 取出接口自己的业务错误。
    pub fn as_service_error(&self) -> Option<&E> {
        match self {
            Self::Service(e) => Some(e),
            _ => None,
        }
    }

    /// 取出接口自己的业务错误，消耗 `self`。
    pub fn into_service_error(self) -> Option<E> {
        match self {
            Self::Service(e) => Some(e),
            _ => None,
        }
    }
}

/// 请求在发出前被拒绝的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// 必填参数没有设置。
    MissingField(&'static str),
    /// 参数取值非法。
    InvalidField {
        /// 参数名。
        field: &'static str,
        /// 原因。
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

/// 由业务码构造接口错误。
pub(crate) trait ServiceError: Sized {
    fn from_code(code: i32, message: String) -> Self;
}

/// 定义一个接口的错误枚举。
///
/// 带 `= 业务码` 的变体由服务端返回的业务码映射而来；不带的是 SDK 本地校验产生的错误。
/// 自动追加 `Unhandled { code, message }`。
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
            /// SDK 尚未命名的业务码，保留服务端返回的原始业务码和信息。
            #[error("unhandled service error (code {code}): {message}")]
            Unhandled {
                /// 业务码。
                code: i32,
                /// 服务端返回的提示信息。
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
            /// 服务端返回的业务码。本地校验产生的错误返回 `None`。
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

/// 把响应体截断到 1 KiB，用于错误信息。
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
