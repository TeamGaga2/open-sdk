//! Client configuration.

use std::fmt;
use std::time::Duration;

/// Default service URL: production.
///
/// It must include the `/api` prefix. The gateway only forwards requests under that path.
pub const DEFAULT_BASE_URL: &str = "https://open.teamgaga.com/api";

/// Default request timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default connect timeout.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Environment variable that holds the Bot Token.
pub const ENV_TOKEN: &str = "TGG_BOT_TOKEN";

/// Environment variable that holds the service URL.
pub const ENV_BASE_URL: &str = "TGG_BASE_URL";

/// A Bot Token. `Debug` output hides the value, so the token never appears in logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Wrap a token. The value may or may not include the `Bot ` prefix.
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

/// Client configuration. Build it with [`Config::builder`], or read it from the
/// environment with [`Config::from_env`].
#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) token: Token,
    pub(crate) base_url: String,
    pub(crate) timeout: Duration,
    pub(crate) connect_timeout: Duration,
}

impl Config {
    /// Create a configuration builder.
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::default()
    }

    /// Read configuration from the environment. `TGG_BOT_TOKEN` is required.
    /// If `TGG_BASE_URL` is unset, the default production URL is used.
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

    /// The service URL.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The request timeout.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

/// Builder for [`Config`].
#[derive(Debug, Default, Clone)]
pub struct ConfigBuilder {
    token: Option<Token>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
}

impl ConfigBuilder {
    /// Bot Token. Required.
    pub fn token(mut self, token: impl Into<Token>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Service URL. Defaults to [`DEFAULT_BASE_URL`].
    ///
    /// Set this when talking to a test environment or a private deployment.
    /// **The URL must include the `/api` prefix**, for example `https://example.com/api`.
    /// Otherwise the gateway will not forward the request.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Overall timeout for a single request. Defaults to [`DEFAULT_TIMEOUT`].
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Timeout for establishing a connection. Defaults to [`DEFAULT_CONNECT_TIMEOUT`].
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Build the configuration.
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

/// A configuration error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// No Bot Token was provided.
    #[error("bot token is missing (set it explicitly or via `TGG_BOT_TOKEN`)")]
    MissingToken,
    /// The service URL is not an http(s) URL.
    #[error("base_url must start with http:// or https://, got `{0}`")]
    InvalidBaseUrl(String),
    /// Creating the HTTP client failed.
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
