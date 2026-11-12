//! 客户端配置。

use std::fmt;
use std::time::Duration;

/// 缺省服务地址：生产环境。
///
/// 必须带 `/api` 前缀，网关只转发这个路径下的请求。
pub const DEFAULT_BASE_URL: &str = "https://open.teamgaga.com/api";

/// 缺省请求超时。
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// 缺省连接超时。
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// 读取 Bot Token 的环境变量。
pub const ENV_TOKEN: &str = "TGG_BOT_TOKEN";

/// 读取服务地址的环境变量。
pub const ENV_BASE_URL: &str = "TGG_BASE_URL";

/// Bot Token。`Debug` 输出会隐藏内容，Token 不会出现在日志里。
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// 包装一个 Token。传入的值可以带或不带 `Bot ` 前缀。
    pub fn new(token: impl Into<String>) -> Self {
        let token = token.into();
        let token = token.trim();
        let token = token.strip_prefix("Bot ").unwrap_or(token).trim();
        Self(token.to_string())
    }

    pub(crate) fn authorization(&self) -> String {
        format!("Bot {}", self.0)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(***)")
    }
}

impl<T: Into<String>> From<T> for Token {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

/// 客户端配置。用 [`Config::builder`] 构造，或用 [`Config::from_env`] 从环境变量读取。
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) token: Token,
    pub(crate) base_url: String,
    pub(crate) timeout: Duration,
    pub(crate) connect_timeout: Duration,
}

impl Config {
    /// 创建配置构造器。
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::default()
    }

    /// 从环境变量读取配置：`TGG_BOT_TOKEN` 必填，`TGG_BASE_URL` 未设置时使用缺省生产地址。
    pub fn from_env() -> Result<Self, ConfigError> {
        let token = std::env::var(ENV_TOKEN).map_err(|_| ConfigError::MissingToken)?;
        let mut builder = Self::builder().token(token);
        if let Ok(base_url) = std::env::var(ENV_BASE_URL) {
            if !base_url.trim().is_empty() {
                builder = builder.base_url(base_url);
            }
        }
        builder.build()
    }

    /// 服务地址。
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 请求超时。
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

/// [`Config`] 的构造器。
#[derive(Debug, Default, Clone)]
pub struct ConfigBuilder {
    token: Option<Token>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
}

impl ConfigBuilder {
    /// Bot Token，必填。
    pub fn token(mut self, token: impl Into<Token>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// 服务地址，缺省为 [`DEFAULT_BASE_URL`]。
    ///
    /// 连测试环境或私有部署时设置。**地址必须带 `/api` 前缀**，例如
    /// `https://example.com/api`，否则网关不会转发请求。
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// 单个请求的整体超时，缺省为 [`DEFAULT_TIMEOUT`]。
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// 建立连接的超时，缺省为 [`DEFAULT_CONNECT_TIMEOUT`]。
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// 构造配置。
    pub fn build(self) -> Result<Config, ConfigError> {
        let token = self.token.ok_or(ConfigError::MissingToken)?;
        if token.is_empty() {
            return Err(ConfigError::MissingToken);
        }
        let base_url = self
            .base_url
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(ConfigError::InvalidBaseUrl(base_url));
        }
        if !base_url.ends_with("/api") {
            tracing::warn!(
                base_url = %base_url,
                "base_url does not end with `/api`; the gateway only forwards requests under `/api`"
            );
        }
        Ok(Config {
            token,
            base_url,
            timeout: self.timeout.unwrap_or(DEFAULT_TIMEOUT),
            connect_timeout: self.connect_timeout.unwrap_or(DEFAULT_CONNECT_TIMEOUT),
        })
    }
}

/// 配置错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// 没有提供 Bot Token。
    #[error("bot token is missing (set it explicitly or via `TGG_BOT_TOKEN`)")]
    MissingToken,
    /// 服务地址不是 http(s) 地址。
    #[error("base_url must start with http:// or https://, got `{0}`")]
    InvalidBaseUrl(String),
    /// 创建 HTTP 客户端失败。
    #[error("failed to build http client: {0}")]
    HttpClient(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_normalization() {
        let config = Config::builder().token("Bot abc").build().unwrap();
        assert_eq!(config.base_url(), DEFAULT_BASE_URL);
        assert_eq!(config.timeout(), DEFAULT_TIMEOUT);
        assert_eq!(config.token.authorization(), "Bot abc");

        let config = Config::builder()
            .token("abc")
            .base_url("http://localhost:9090/api/")
            .build()
            .unwrap();
        assert_eq!(config.base_url(), "http://localhost:9090/api");
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(
            Config::builder().build().unwrap_err(),
            ConfigError::MissingToken
        );
        assert_eq!(
            Config::builder().token("  ").build().unwrap_err(),
            ConfigError::MissingToken
        );
        assert!(matches!(
            Config::builder()
                .token("t")
                .base_url("open.teamgaga.com/api")
                .build(),
            Err(ConfigError::InvalidBaseUrl(_))
        ));
    }

    #[test]
    fn token_is_redacted() {
        let config = Config::builder().token("secret-token").build().unwrap();
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-token"), "{debug}");
    }
}
