//! The client and the HTTP call core.

use std::sync::Arc;

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, USER_AGENT};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::config::{Config, ConfigError, Token};
use crate::error::{truncate_body, ImageError, SdkError, ServiceError};
use crate::imaging::MAX_IMAGE_BYTES;

/// User-Agent sent on every request. The gateway WAF returns 403 for requests with no UA.
pub(crate) const SDK_USER_AGENT: &str = concat!("tgg-open-sdk/", env!("CARGO_PKG_VERSION"));

/// TeamGaGa Bot client.
///
/// Holds one HTTP connection pool, shared by every API. `Client` is cheap to `clone`,
/// and clones share that pool. **Reuse one `Client` for the whole program.**
/// Do not build a new client for every request, or connections cannot be reused.
///
/// ```no_run
/// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
/// use tgg_open_sdk::Client;
///
/// let client = Client::new("your-bot-token")?;
/// let me = client.get_me().send().await?;
/// println!("logged in as {}", me.name);
/// # Ok(()) }
/// ```
#[derive(Clone, Debug)]
pub struct Client {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    http: reqwest::Client,
    /// Sends no Bot Token. Used to download images from arbitrary hosts.
    plain_http: reqwest::Client,
    config: Config,
}

impl Client {
    /// Create a client from a Bot Token alone. Every other setting uses its default.
    pub fn new(token: impl Into<Token>) -> Result<Self, ConfigError> {
        Self::from_config(Config::builder().token(token).build()?)
    }

    /// Create a client from environment variables. See [`Config::from_env`].
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_config(Config::from_env()?)
    }

    /// Create a client from a full configuration.
    pub fn from_config(config: Config) -> Result<Self, ConfigError> {
        let mut headers = HeaderMap::new();
        let mut auth = HeaderValue::from_str(&config.token.authorization())
            .map_err(|_| ConfigError::HttpClient("bot token contains invalid characters".into()))?;
        auth.set_sensitive(true);
        headers.insert(AUTHORIZATION, auth);
        headers.insert(USER_AGENT, HeaderValue::from_static(SDK_USER_AGENT));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .build()
            .map_err(|err| ConfigError::HttpClient(err.to_string()))?;

        // A second client without the Authorization header, so the Bot Token is never
        // sent to the third-party hosts that images are downloaded from.
        let plain_http = reqwest::Client::builder()
            .user_agent(SDK_USER_AGENT)
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .build()
            .map_err(|err| ConfigError::HttpClient(err.to_string()))?;

        Ok(Self {
            inner: Arc::new(Inner {
                http,
                plain_http,
                config,
            }),
        })
    }

    /// The current configuration.
    pub fn config(&self) -> &Config {
        &self.inner.config
    }

    /// Send a Bot API request and return the `data` field of the envelope.
    pub(crate) async fn call<T, E>(&self, request: ApiRequest) -> Result<Option<T>, SdkError<E>>
    where
        T: DeserializeOwned,
        E: ServiceError,
    {
        let url = format!("{}/bot{}", self.inner.config.base_url, request.path);
        let mut builder = self.inner.http.request(request.method.clone(), &url);
        if !request.query.is_empty() {
            builder = builder.query(&request.query);
        }
        if let Some(body) = &request.body {
            builder = builder.json(body);
        }
        if let Some(file) = request.file {
            let part = reqwest::multipart::Part::bytes(file.bytes)
                .file_name(file.filename)
                .mime_str(file.content_type)
                .map_err(|err| SdkError::Network(Box::new(err)))?;
            builder = builder.multipart(reqwest::multipart::Form::new().part("file", part));
        }

        tracing::debug!(method = %request.method, path = %request.path, "teamgaga request");
        let response = builder.send().await.map_err(map_transport_error)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(map_transport_error)?;
        parse_response(status, &bytes)
    }

    /// Download an image from any `http` or `https` URL, without the Bot Token.
    /// Stops as soon as the body exceeds the 5 MB limit.
    pub(crate) async fn download_image(&self, url: &str) -> Result<Vec<u8>, ImageError> {
        let parsed =
            reqwest::Url::parse(url).map_err(|err| ImageError::InvalidUrl(err.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(ImageError::InvalidUrl(
                "only http and https are supported".into(),
            ));
        }
        let map_err = |err: reqwest::Error| {
            if err.is_timeout() {
                ImageError::Timeout
            } else {
                ImageError::Network(Box::new(err))
            }
        };

        let mut response = self
            .inner
            .plain_http
            .get(parsed)
            .send()
            .await
            .map_err(map_err)?;
        if !response.status().is_success() {
            return Err(ImageError::Http {
                status: response.status().as_u16(),
            });
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_IMAGE_BYTES as u64)
        {
            return Err(ImageError::TooLarge);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(map_err)? {
            if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
                return Err(ImageError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

/// One Bot API request. `path` is the part after `/bot`.
#[derive(Debug)]
pub(crate) struct ApiRequest {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<serde_json::Value>,
    file: Option<FilePart>,
}

/// The `file` field of a multipart upload.
#[derive(Debug)]
struct FilePart {
    filename: String,
    content_type: &'static str,
    bytes: Vec<u8>,
}

impl ApiRequest {
    pub(crate) fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            query: Vec::new(),
            body: None,
            file: None,
        }
    }

    pub(crate) fn get(path: impl Into<String>) -> Self {
        Self::new(Method::GET, path)
    }

    pub(crate) fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path)
    }

    pub(crate) fn put(path: impl Into<String>) -> Self {
        Self::new(Method::PUT, path)
    }

    pub(crate) fn patch(path: impl Into<String>) -> Self {
        Self::new(Method::PATCH, path)
    }

    pub(crate) fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path)
    }

    pub(crate) fn query(mut self, key: &'static str, value: impl ToString) -> Self {
        self.query.push((key, value.to_string()));
        self
    }

    pub(crate) fn query_opt(self, key: &'static str, value: Option<impl ToString>) -> Self {
        match value {
            Some(value) => self.query(key, value),
            None => self,
        }
    }

    pub(crate) fn json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body);
        self
    }

    /// Send a multipart form with a single `file` field instead of a JSON body.
    pub(crate) fn file(
        mut self,
        filename: String,
        content_type: &'static str,
        bytes: Vec<u8>,
    ) -> Self {
        self.file = Some(FilePart {
            filename,
            content_type,
            bytes,
        });
        self
    }
}

/// The platform's standard response envelope.
#[derive(Deserialize)]
struct Envelope<T> {
    status: bool,
    #[serde(default)]
    code: i32,
    #[serde(default)]
    message: String,
    data: Option<T>,
}

/// Service code: the token is invalid.
const CODE_TOKEN_ERROR: i32 = 1103;
/// Service code: the app is disabled.
const CODE_APP_DISABLED: i32 = 4003;

fn parse_response<T, E>(status: StatusCode, bytes: &[u8]) -> Result<Option<T>, SdkError<E>>
where
    T: DeserializeOwned,
    E: ServiceError,
{
    // These three statuses are decided from the status code, ignoring the body:
    // - 429: the rate-limit middleware returns plain text, with no envelope.
    // - 401: authentication failed.
    // - 403: a disabled app returns 403 + 1002 NotFound, not AppDisabled.
    match status {
        StatusCode::TOO_MANY_REQUESTS => return Err(SdkError::RateLimited),
        StatusCode::UNAUTHORIZED => return Err(SdkError::Unauthorized),
        StatusCode::FORBIDDEN => return Err(SdkError::AppDisabled),
        _ => {}
    }

    let envelope: Envelope<T> = match serde_json::from_slice(bytes) {
        Ok(envelope) => envelope,
        Err(err) => {
            return Err(if status.is_success() {
                SdkError::Decode {
                    body: truncate_body(bytes),
                    source: Box::new(err),
                }
            } else {
                SdkError::Http {
                    status: status.as_u16(),
                    body: truncate_body(bytes),
                }
            });
        }
    };

    if envelope.status {
        return Ok(envelope.data);
    }
    Err(match envelope.code {
        CODE_TOKEN_ERROR => SdkError::Unauthorized,
        CODE_APP_DISABLED => SdkError::AppDisabled,
        code => SdkError::Service(E::from_code(code, envelope.message)),
    })
}

fn map_transport_error<E>(err: reqwest::Error) -> SdkError<E> {
    if err.is_timeout() {
        SdkError::Timeout
    } else if err.is_decode() {
        SdkError::Decode {
            body: String::new(),
            source: Box::new(err),
        }
    } else {
        SdkError::Network(Box::new(err))
    }
}

/// Require `data` to be present. Otherwise treat the response as a decode failure.
pub(crate) fn require_data<T, E>(data: Option<T>) -> Result<T, SdkError<E>> {
    data.ok_or_else(|| SdkError::Decode {
        body: String::new(),
        source: "response is missing the `data` field".into(),
    })
}

/// Used by APIs that do not care about the response body.
pub(crate) type Ignored = serde::de::IgnoredAny;
