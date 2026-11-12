//! 推送连接：平台通过长连接主动把消息和事件推给 Bot。
//!
//! SDK 负责握手、回应心跳、断线自动重连，开发者只需依次读取 [`Event`]：
//!
//! ```no_run
//! # async fn run(client: teamgaga_bot::Client) -> Result<(), Box<dyn std::error::Error>> {
//! use teamgaga_bot::push::Event;
//!
//! let mut stream = client.push().connect().await?;
//! while let Some(item) = stream.next().await {
//!     match item? {
//!         Event::Message(message) => println!("{:?}", message.content),
//!         Event::Reconnecting { attempt, delay, reason } => {
//!             eprintln!("disconnected ({reason}), reconnect #{attempt} in {delay:?}")
//!         }
//!         _ => {}
//!     }
//! }
//! # Ok(()) }
//! ```
//!
//! 需要知道的限制：
//!
//! - **离线期间的内容会排队**：平台给每个 Bot 留一个最多 10000 条的队列，断线期间产生的内容
//!   重连后一次性送达，刚连上时可能先收到一批旧事件。
//! - **最多投递一次**：内容取出后即从队列删除，没有序号和确认机制，程序处理前崩溃即丢失。
//! - **同一个 Bot 同一时间只应保持一条推送连接**：新连接会接管旧连接，旧连接随后被服务端关闭。
//!   同一个 Bot 跑多个实例时，它们会互相顶掉。
//! - **及时消费**：SDK 内部缓冲有限，读得太慢时服务端会判定为慢客户端并断开。

mod event;

use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::{SinkExt, Stream, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{HeaderValue, AUTHORIZATION, USER_AGENT};
use tokio_tungstenite::tungstenite::protocol::Message as WsMessage;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub use event::{Author, Event, EventPayload, Message};

use crate::client::SDK_USER_AGENT;
use crate::error::{truncate_body, BoxError};
use crate::Client;

/// 多久收不到任何数据就判定连接已断（服务端每 30 秒发一次心跳）。
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
/// 重连间隔的上限。
pub const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);
/// 单次拉取条数的上限。
pub const MAX_BATCH_LIMIT: u32 = 500;

/// 内部缓冲的条数。
const BUFFER: usize = 256;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

impl Client {
    /// 创建推送连接的构造器。
    pub fn push(&self) -> PushBuilder {
        PushBuilder {
            client: self.clone(),
            filter: PushFilter::All,
            batch_limit: None,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        }
    }
}

/// 接收哪些内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PushFilter {
    /// 消息和事件（缺省）。
    #[default]
    All,
    /// 只接收消息。
    Messages,
    /// 只接收事件。
    Events,
}

/// 推送连接的构造器，见 [`Client::push`]。
#[derive(Debug, Clone)]
#[must_use = "call `.connect().await` to open the connection"]
pub struct PushBuilder {
    client: Client,
    filter: PushFilter,
    batch_limit: Option<u32>,
    idle_timeout: Duration,
}

impl PushBuilder {
    /// 接收哪些内容，缺省为全部。
    pub fn filter(mut self, filter: PushFilter) -> Self {
        self.filter = filter;
        self
    }

    /// 服务端单次拉取的条数，取值 1–[`MAX_BATCH_LIMIT`]，缺省由服务端决定。
    pub fn batch_limit(mut self, limit: u32) -> Self {
        self.batch_limit = Some(limit.clamp(1, MAX_BATCH_LIMIT));
        self
    }

    /// 多久收不到任何数据就判定连接已断并重连，缺省为 [`DEFAULT_IDLE_TIMEOUT`]。
    pub fn idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    /// 建立连接。
    ///
    /// 首次连接失败直接返回错误；连上之后的断线由 SDK 自动重连，
    /// 只有遇到无法恢复的情况（Token 无效、应用停用、平台未开启推送）才会在流里给出错误并结束。
    pub async fn connect(self) -> Result<PushStream, PushError> {
        let target = Target::new(&self)?;
        let socket = target.connect().await?;
        let (tx, rx) = mpsc::channel(BUFFER);
        tokio::spawn(run(target, socket, tx));
        Ok(PushStream { rx })
    }
}

/// 推送内容的流。丢弃它即关闭连接。
///
/// 实现了 [`Stream`]，也可以直接调用 [`PushStream::next`]。
/// 流里出现 `Err` 表示遇到了无法恢复的错误，之后流结束。
#[derive(Debug)]
pub struct PushStream {
    rx: mpsc::Receiver<Result<Event, PushError>>,
}

impl PushStream {
    /// 读取下一项。连接彻底结束后返回 `None`。
    pub async fn next(&mut self) -> Option<Result<Event, PushError>> {
        self.rx.recv().await
    }
}

impl Stream for PushStream {
    type Item = Result<Event, PushError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

/// 推送连接的错误。
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PushError {
    /// Bot Token 无效。不会重连。
    #[error("bot token was rejected")]
    Unauthorized,
    /// 应用已被停用。不会重连。
    #[error("the app behind this bot is disabled")]
    AppDisabled,
    /// 当前环境没有开启推送。不会重连。
    #[error("push is not enabled on this server")]
    PushDisabled,
    /// 服务端连接数已满。会等待后重连。
    #[error("the server has reached its connection limit")]
    ConnectionLimit,
    /// 被限流。会等待后重连。
    #[error("rate limited")]
    RateLimited,
    /// 握手被拒绝。4xx（408、429 除外）不会重连，其余会重连。
    #[error("handshake rejected with http status {status}")]
    Handshake {
        /// HTTP 状态码。
        status: u16,
        /// 响应体（截断到 1 KiB）。
        body: String,
    },
    /// 服务地址无法转换成推送地址。
    #[error("invalid push url: {0}")]
    InvalidUrl(String),
    /// 超过空闲时长没有收到任何数据。会重连。
    #[error("no data received within the idle timeout")]
    IdleTimeout,
    /// 服务端关闭了连接，例如被同一个 Bot 的新连接接管。会重连。
    #[error("connection closed by server")]
    Closed,
    /// 网络错误。会重连。
    #[error("network error")]
    Network(#[source] BoxError),
}

impl PushError {
    /// 是否无法恢复。无法恢复的错误不会触发重连。
    pub fn is_fatal(&self) -> bool {
        match self {
            Self::Unauthorized | Self::AppDisabled | Self::PushDisabled | Self::InvalidUrl(_) => {
                true
            }
            Self::Handshake { status, .. } => {
                (400..500).contains(status) && *status != 408 && *status != 429
            }
            _ => false,
        }
    }
}

/// 握手阶段的业务码。
const CODE_NOT_FOUND: i32 = 1002;
const CODE_TOKEN_ERROR: i32 = 1103;
const CODE_APP_DISABLED: i32 = 4003;
const CODE_WS_LIMIT: i32 = 4301;

/// 连接目标：地址、鉴权与超时。
struct Target {
    url: String,
    authorization: String,
    connect_timeout: Duration,
    idle_timeout: Duration,
}

impl Target {
    fn new(builder: &PushBuilder) -> Result<Self, PushError> {
        let config = builder.client.config();
        let base = &config.base_url;
        let ws_base = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            return Err(PushError::InvalidUrl(base.clone()));
        };
        let mut url = format!("{ws_base}/bot/ws");
        let mut query = Vec::new();
        match builder.filter {
            PushFilter::All => {}
            PushFilter::Messages => query.push("filter=im".to_string()),
            PushFilter::Events => query.push("filter=event".to_string()),
        }
        if let Some(limit) = builder.batch_limit {
            query.push(format!("limit={limit}"));
        }
        if !query.is_empty() {
            url = format!("{url}?{}", query.join("&"));
        }
        Ok(Self {
            url,
            authorization: config.token.authorization(),
            // 握手比普通请求多一次 TLS 与升级往返，留足余量
            connect_timeout: config.connect_timeout + config.timeout,
            idle_timeout: builder.idle_timeout,
        })
    }

    async fn connect(&self) -> Result<Socket, PushError> {
        let mut request = self
            .url
            .as_str()
            .into_client_request()
            .map_err(|err| PushError::InvalidUrl(err.to_string()))?;
        let mut auth =
            HeaderValue::from_str(&self.authorization).map_err(|_| PushError::Unauthorized)?;
        auth.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, auth);
        request
            .headers_mut()
            .insert(USER_AGENT, HeaderValue::from_static(SDK_USER_AGENT));

        match tokio::time::timeout(
            self.connect_timeout,
            tokio_tungstenite::connect_async(request),
        )
        .await
        {
            Err(_) => Err(PushError::Network("handshake timed out".into())),
            Ok(Ok((socket, _))) => Ok(socket),
            Ok(Err(WsError::Http(response))) => {
                let status = response.status().as_u16();
                let body = response.body().as_deref().unwrap_or_default();
                Err(handshake_error(status, body))
            }
            Ok(Err(err)) => Err(PushError::Network(Box::new(err))),
        }
    }
}

/// 握手失败时，平台以 HTTP 状态码或「HTTP 200 + 业务信封」告知原因。
fn handshake_error(status: u16, body: &[u8]) -> PushError {
    match status {
        401 => return PushError::Unauthorized,
        403 => return PushError::AppDisabled,
        429 => return PushError::RateLimited,
        _ => {}
    }
    #[derive(serde::Deserialize)]
    struct Envelope {
        code: i32,
    }
    match serde_json::from_slice::<Envelope>(body).map(|e| e.code) {
        Ok(CODE_TOKEN_ERROR) => PushError::Unauthorized,
        Ok(CODE_APP_DISABLED) => PushError::AppDisabled,
        Ok(CODE_NOT_FOUND) => PushError::PushDisabled,
        Ok(CODE_WS_LIMIT) => PushError::ConnectionLimit,
        _ => PushError::Handshake {
            status,
            body: truncate_body(body),
        },
    }
}

/// 第 `attempt` 次重连前的等待时长：1s、2s、4s… 封顶 60s，叠加最多 25% 的抖动。
fn reconnect_delay(attempt: u32) -> Duration {
    let base =
        Duration::from_secs(1u64 << attempt.saturating_sub(1).min(6)).min(MAX_RECONNECT_DELAY);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let jitter = base.mul_f64(f64::from(nanos % 1000) / 4000.0);
    (base + jitter).min(MAX_RECONNECT_DELAY)
}

/// 后台任务：转发推送内容，断线后重连。消费者丢弃流时退出。
async fn run(target: Target, mut socket: Socket, tx: mpsc::Sender<Result<Event, PushError>>) {
    loop {
        let Some(mut cause) = pump(&target, &mut socket, &tx).await else {
            return;
        };
        tracing::warn!(error = %cause, "teamgaga push connection lost");

        let mut attempt = 0;
        socket = loop {
            attempt += 1;
            let delay = reconnect_delay(attempt);
            let notice = Event::Reconnecting {
                attempt,
                delay,
                reason: cause.to_string(),
            };
            if tx.send(Ok(notice)).await.is_err() {
                return;
            }
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = tx.closed() => return,
            }
            let result = tokio::select! {
                result = target.connect() => result,
                _ = tx.closed() => return,
            };
            match result {
                Ok(socket) => break socket,
                Err(err) if err.is_fatal() => {
                    let _ = tx.send(Err(err)).await;
                    return;
                }
                Err(err) => cause = err,
            }
        };
        if tx.send(Ok(Event::Reconnected)).await.is_err() {
            return;
        }
    }
}

/// 读取一条连接直到断开。返回断开原因；消费者已经离开时返回 `None`。
async fn pump(
    target: &Target,
    socket: &mut Socket,
    tx: &mpsc::Sender<Result<Event, PushError>>,
) -> Option<PushError> {
    loop {
        let next = tokio::select! {
            next = tokio::time::timeout(target.idle_timeout, socket.next()) => next,
            _ = tx.closed() => {
                let _ = socket.close(None).await;
                return None;
            }
        };
        let message = match next {
            Err(_) => return Some(PushError::IdleTimeout),
            Ok(None) => return Some(PushError::Closed),
            Ok(Some(Err(err))) => return Some(PushError::Network(Box::new(err))),
            Ok(Some(Ok(message))) => message,
        };
        let text = match message {
            WsMessage::Text(text) => text.as_str().to_owned(),
            WsMessage::Binary(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            WsMessage::Close(_) => return Some(PushError::Closed),
            // 心跳：tungstenite 在下一次读取时自动回 Pong
            WsMessage::Ping(_) | WsMessage::Pong(_) | WsMessage::Frame(_) => continue,
        };
        for event in event::parse_frame(&text) {
            if tx.send(Ok(event)).await.is_err() {
                let _ = socket.close(None).await;
                return None;
            }
        }
        // 主动刷出排队中的 Pong，避免长时间只有出站数据时心跳回应被延后
        let _ = socket.flush().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_errors() {
        assert!(matches!(handshake_error(401, b""), PushError::Unauthorized));
        assert!(matches!(
            handshake_error(403, br#"{"status":false,"code":1002}"#),
            PushError::AppDisabled
        ));
        assert!(matches!(
            handshake_error(200, br#"{"status":false,"code":1002,"message":""}"#),
            PushError::PushDisabled
        ));
        assert!(matches!(
            handshake_error(200, br#"{"status":false,"code":4301}"#),
            PushError::ConnectionLimit
        ));
        assert!(!handshake_error(200, br#"{"code":4301}"#).is_fatal());
        assert!(handshake_error(405, b"Request method must be `CONNECT`").is_fatal());
        assert!(!handshake_error(502, b"bad gateway").is_fatal());
    }

    #[test]
    fn reconnect_delay_grows_and_caps() {
        assert!(reconnect_delay(1) >= Duration::from_secs(1));
        assert!(reconnect_delay(1) < Duration::from_secs(2));
        assert!(reconnect_delay(3) >= Duration::from_secs(4));
        assert_eq!(reconnect_delay(20), MAX_RECONNECT_DELAY);
    }
}
