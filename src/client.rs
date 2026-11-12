//! 客户端与 HTTP 调用核心。

use std::sync::Arc;

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, USER_AGENT};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::config::{Config, ConfigError, Token};
use crate::error::{truncate_body, SdkError, ServiceError};

/// 每个请求都带的 User-Agent。网关 WAF 会对没有 UA 的请求返回 403。
pub(crate) const SDK_USER_AGENT: &str = concat!("teamgaga-bot/", env!("CARGO_PKG_VERSION"));

/// TeamGaGa Bot 客户端。
///
/// 内部持有一个 HTTP 连接池，所有接口共用。`Client` 可以低成本 `clone`，
/// 复制出的实例共享同一个连接池。**请在整个程序里复用同一个 `Client`**，
/// 不要每次请求都新建，否则连接无法复用。
///
/// ```no_run
/// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
/// use teamgaga_bot::Client;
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
    config: Config,
}

impl Client {
    /// 只用 Bot Token 创建客户端，其余配置取缺省值。
    pub fn new(token: impl Into<Token>) -> Result<Self, ConfigError> {
        Self::from_config(Config::builder().token(token).build()?)
    }

    /// 从环境变量创建客户端，见 [`Config::from_env`]。
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_config(Config::from_env()?)
    }

    /// 用完整配置创建客户端。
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

        Ok(Self {
            inner: Arc::new(Inner { http, config }),
        })
    }

    /// 当前配置。
    pub fn config(&self) -> &Config {
        &self.inner.config
    }

    /// 发送一个 Bot 接口请求，返回信封里的 `data`。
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

        tracing::debug!(method = %request.method, path = %request.path, "teamgaga request");
        let response = builder.send().await.map_err(map_transport_error)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(map_transport_error)?;
        parse_response(status, &bytes)
    }
}

/// 一次 Bot 接口请求。`path` 是 `/bot` 之后的部分。
#[derive(Debug)]
pub(crate) struct ApiRequest {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<serde_json::Value>,
}

impl ApiRequest {
    pub(crate) fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            query: Vec::new(),
            body: None,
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
}

/// 平台统一响应信封。
#[derive(Deserialize)]
struct Envelope<T> {
    status: bool,
    #[serde(default)]
    code: i32,
    #[serde(default)]
    message: String,
    data: Option<T>,
}

/// 业务码：Token 无效。
const CODE_TOKEN_ERROR: i32 = 1103;
/// 业务码：应用已停用。
const CODE_APP_DISABLED: i32 = 4003;

fn parse_response<T, E>(status: StatusCode, bytes: &[u8]) -> Result<Option<T>, SdkError<E>>
where
    T: DeserializeOwned,
    E: ServiceError,
{
    // 以下三种状态码按状态码判断，不看响应体：
    // - 429：限流中间件返回纯文本，没有信封。
    // - 401：鉴权失败。
    // - 403：应用被停用时服务端返回 403 + 1002 NotFound，而不是 AppDisabled。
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

/// 要求 `data` 存在，否则视为解析失败。
pub(crate) fn require_data<T, E>(data: Option<T>) -> Result<T, SdkError<E>> {
    data.ok_or_else(|| SdkError::Decode {
        body: String::new(),
        source: "response is missing the `data` field".into(),
    })
}

/// 用于不关心返回内容的接口。
pub(crate) type Ignored = serde::de::IgnoredAny;
