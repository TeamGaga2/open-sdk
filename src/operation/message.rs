//! 消息：发送、Markdown、批量发送、查询、编辑、撤回、表态、消息卡槽。

use serde::Deserialize;

use super::{ids_json, invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, MessageId, UserId};
use crate::model::{Attachment, ChannelMessage, MessageType};
use crate::Client;

/// 普通消息、编辑消息的正文长度上限（字符数）。
pub const MAX_CONTENT_CHARS: usize = 5_000;
/// Markdown 消息源文的长度上限（字符数）。
pub const MAX_MARKDOWN_CHARS: usize = 6_000;
/// 批量发送一次最多处理的频道数，超出部分直接计入失败。
pub const MAX_BATCH_CHANNELS: usize = 10;
/// 一次最多设置的消息卡槽数。
pub const MAX_MESSAGE_SLOTS: usize = 3;

impl Client {
    /// 发送消息。`POST /bot/v1/messages`
    pub fn send_message(&self) -> SendMessage {
        SendMessage {
            client: self.clone(),
            body: MessageBody::default(),
            channel_id: None,
            quote_id: None,
            nonce: None,
        }
    }

    /// 发送 Markdown 消息。`POST /bot/v1/md_messages`
    ///
    /// 方言对齐 Discord：加粗只认 `**文字**`，`__文字__` 是下划线；单个换行即换行；
    /// 频道引用写作 `<#频道id>`；暂不支持提及用户与身份组。
    pub fn send_markdown_message(&self) -> SendMarkdownMessage {
        SendMarkdownMessage {
            client: self.clone(),
            channel_id: None,
            content: None,
            title: None,
            ephemeral_to: None,
            quote_id: None,
            nonce: None,
        }
    }

    /// 向多个频道发送同一条消息。`POST /bot/v1/messages/batch`
    ///
    /// 这个接口不返回业务错误：发送失败的频道放在返回值的
    /// [`failed_channel_ids`](BatchSendMessageOutput::failed_channel_ids) 里。
    /// 一次最多处理 [`MAX_BATCH_CHANNELS`] 个频道，超出部分直接计入失败。
    pub fn batch_send_message(&self) -> BatchSendMessage {
        BatchSendMessage {
            client: self.clone(),
            body: MessageBody::default(),
            channel_ids: Vec::new(),
        }
    }

    /// 按 ID 查询频道消息。撤回、删除的消息视为不存在。
    /// `GET /bot/v1/channels/{channel_id}/messages/{message_id}`
    pub fn get_message(&self) -> GetMessage {
        GetMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
        }
    }

    /// 编辑消息。`PATCH /bot/v1/messages/{message_id}`
    pub fn edit_message(&self) -> EditMessage {
        EditMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
            content: None,
            attachments: None,
        }
    }

    /// 撤回消息。`DELETE /bot/v1/channels/{channel_id}/messages/{message_id}`
    pub fn retract_message(&self) -> RetractMessage {
        RetractMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
        }
    }

    /// 给消息添加或取消表态。`PATCH /bot/v1/channels/{channel_id}/messages/{message_id}/reaction`
    pub fn set_reaction(&self) -> SetReaction {
        SetReaction {
            client: self.clone(),
            channel_id: None,
            message_id: None,
            name: None,
            enabled: true,
        }
    }

    /// 设置消息卡槽：替某个成员点击卡片消息上的格子。`POST /bot/v1/messages/keys`
    ///
    /// 卡槽有两种：计数项 `count_N`（如投票、报名人数）和占位项 `user_N`
    /// （如席位，只记录一个成员）。设置后所有客户端实时刷新显示。
    ///
    /// - 消息上**已有表态时会失败**（[`SetMessageSlotsError::MessageNotFound`]），
    ///   用户一旦给消息表态，之后再设卡槽也会失败，所以卡片消息不要带预置表态，
    ///   也不要开放用户表态。
    /// - 成员已经点过的卡槽会被忽略，重复设置直接返回成功。
    pub fn set_message_slots(&self) -> SetMessageSlots {
        SetMessageSlots {
            client: self.clone(),
            channel_id: None,
            message_id: None,
            member_id: None,
            slots: Vec::new(),
        }
    }
}

/// 普通消息与批量消息共用的正文部分。
#[derive(Debug, Clone, Default)]
struct MessageBody {
    content: Option<String>,
    attachments: Vec<Attachment>,
    ephemeral_to: Option<Vec<UserId>>,
    allow_user_reactions: Option<bool>,
    reactions: Vec<String>,
    message_type: Option<MessageType>,
}

impl MessageBody {
    fn to_json(&self) -> Result<serde_json::Value, crate::BuildError> {
        let content = required(self.content.clone(), "content")?;
        check_length("content", &content, MAX_CONTENT_CHARS)?;
        let mut body = serde_json::json!({ "content": content });
        if !self.attachments.is_empty() {
            body["attachments"] = serde_json::to_value(&self.attachments)
                .map_err(|err| invalid("attachments", err.to_string()))?;
        }
        if let Some(users) = &self.ephemeral_to {
            if users.is_empty() {
                return Err(invalid("ephemeral_to", "needs at least one user"));
            }
            body["ephemeral"] = true.into();
            body["user_ids"] = ids_json(users);
        }
        if let Some(allow) = self.allow_user_reactions {
            body["disable_reactions"] = (!allow).into();
        }
        if !self.reactions.is_empty() {
            body["reactions"] = self
                .reactions
                .iter()
                .map(|name| serde_json::json!({ "name": name }))
                .collect();
        }
        if let Some(t) = self.message_type {
            body["type"] = t.0.into();
        }
        Ok(body)
    }
}

fn check_length(field: &'static str, text: &str, limit: usize) -> Result<(), crate::BuildError> {
    let count = text.chars().count();
    if count > limit {
        return Err(invalid(
            field,
            format!("{count} characters exceeds the limit of {limit}"),
        ));
    }
    Ok(())
}

macro_rules! message_body_setters {
    () => {
        /// 正文，必填。普通消息最多 [`MAX_CONTENT_CHARS`] 个字符，富文本、卡片消息为 JSON 字符串。
        pub fn content(mut self, content: impl Into<String>) -> Self {
            self.body.content = Some(content.into());
            self
        }

        /// 追加一个附件。
        pub fn attachment(mut self, attachment: Attachment) -> Self {
            self.body.attachments.push(attachment);
            self
        }

        /// 发成临时消息，只有指定用户能看到。
        pub fn ephemeral_to<I, U>(mut self, user_ids: I) -> Self
        where
            I: IntoIterator<Item = U>,
            U: Into<UserId>,
        {
            self.body.ephemeral_to = Some(user_ids.into_iter().map(Into::into).collect());
            self
        }

        /// 是否允许用户给这条消息新增表态。
        ///
        /// **不设置时服务端会禁止用户新增表态**，需要用户表态时请显式传 `true`。
        pub fn allow_user_reactions(mut self, allow: bool) -> Self {
            self.body.allow_user_reactions = Some(allow);
            self
        }

        /// 发送后由 Bot 追加一个表态。表态失败不影响发送结果。
        pub fn reaction(mut self, name: impl Into<String>) -> Self {
            self.body.reactions.push(name.into());
            self
        }

        /// 消息类型，缺省为文本。可指定富文本、签到、活动任务卡片等，见 [`MessageType`]。
        pub fn message_type(mut self, message_type: MessageType) -> Self {
            self.body.message_type = Some(message_type);
            self
        }
    };
}

#[derive(Deserialize)]
struct MessageIdData {
    message_id: MessageId,
}

/// 发送成功的消息。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SentMessage {
    /// 新消息的 ID。
    pub message_id: MessageId,
}

fn sent_message<E>(data: Option<MessageIdData>, empty: E) -> Result<SentMessage, SdkError<E>> {
    let data = require_data(data)?;
    // 主服务返回空结果时 tgg-open 仍然报成功、message_id 为 0，此时消息并没有发出
    if data.message_id.get() == 0 {
        return Err(SdkError::Service(empty));
    }
    Ok(SentMessage {
        message_id: data.message_id,
    })
}

// ---------------------------------------------------------------------------

/// [`Client::send_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct SendMessage {
    client: Client,
    body: MessageBody,
    channel_id: Option<ChannelId>,
    quote_id: Option<MessageId>,
    nonce: Option<i64>,
}

service_error! {
    /// [`Client::send_message`] 的错误。
    SendMessageError {
        /// 服务端报告成功，但没有返回消息 ID，消息并未发出。
        NotDelivered => "the server reported success but returned no message id",
    }
}

impl SendMessage {
    /// 目标频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    message_body_setters!();

    /// 引用一条消息。
    pub fn quote(mut self, message_id: impl Into<MessageId>) -> Self {
        self.quote_id = Some(message_id.into());
        self
    }

    /// 客户端自定义的 nonce。
    pub fn nonce(mut self, nonce: i64) -> Self {
        self.nonce = Some(nonce);
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<SentMessage, SdkError<SendMessageError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let mut body = self.body.to_json()?;
        body["channel_id"] = channel_id.to_string().into();
        if let Some(quote) = self.quote_id {
            body["quote_id"] = quote.to_string().into();
        }
        if let Some(nonce) = self.nonce {
            body["nonce"] = nonce.to_string().into();
        }
        let data = self
            .client
            .call(ApiRequest::post("/v1/messages").json(body))
            .await?;
        sent_message(data, SendMessageError::NotDelivered)
    }
}

// ---------------------------------------------------------------------------

/// [`Client::send_markdown_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct SendMarkdownMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    content: Option<String>,
    title: Option<String>,
    ephemeral_to: Option<Vec<UserId>>,
    quote_id: Option<MessageId>,
    nonce: Option<i64>,
}

service_error! {
    /// [`Client::send_markdown_message`] 的错误。
    SendMarkdownMessageError {
        /// 服务端报告成功，但没有返回消息 ID，消息并未发出。
        NotDelivered => "the server reported success but returned no message id",
    }
}

impl SendMarkdownMessage {
    /// 目标频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Markdown 源文，必填，最多 [`MAX_MARKDOWN_CHARS`] 个字符。
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// 标题。
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 发成临时消息，只有指定用户能看到。
    pub fn ephemeral_to<I, U>(mut self, user_ids: I) -> Self
    where
        I: IntoIterator<Item = U>,
        U: Into<UserId>,
    {
        self.ephemeral_to = Some(user_ids.into_iter().map(Into::into).collect());
        self
    }

    /// 引用一条消息。
    pub fn quote(mut self, message_id: impl Into<MessageId>) -> Self {
        self.quote_id = Some(message_id.into());
        self
    }

    /// 客户端自定义的 nonce。
    pub fn nonce(mut self, nonce: i64) -> Self {
        self.nonce = Some(nonce);
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<SentMessage, SdkError<SendMarkdownMessageError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let content = required(self.content, "content")?;
        check_length("content", &content, MAX_MARKDOWN_CHARS)?;
        let mut body = serde_json::json!({
            "channel_id": channel_id.to_string(),
            "content": content,
        });
        if let Some(title) = self.title {
            body["title"] = title.into();
        }
        if let Some(users) = self.ephemeral_to {
            if users.is_empty() {
                return Err(invalid("ephemeral_to", "needs at least one user").into());
            }
            body["ephemeral"] = true.into();
            body["user_ids"] = ids_json(&users);
        }
        if let Some(quote) = self.quote_id {
            body["quote_id"] = quote.to_string().into();
        }
        if let Some(nonce) = self.nonce {
            body["nonce"] = nonce.to_string().into();
        }
        let data = self
            .client
            .call(ApiRequest::post("/v1/md_messages").json(body))
            .await?;
        sent_message(data, SendMarkdownMessageError::NotDelivered)
    }
}

// ---------------------------------------------------------------------------

/// [`Client::batch_send_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct BatchSendMessage {
    client: Client,
    body: MessageBody,
    channel_ids: Vec<ChannelId>,
}

service_error! {
    /// [`Client::batch_send_message`] 的错误。逐个频道的失败不在这里，见返回值。
    BatchSendMessageError {}
}

/// 批量发送的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BatchSendMessageOutput {
    /// 发送失败的频道。为空表示全部成功。服务端不返回逐个频道的失败原因。
    pub failed_channel_ids: Vec<ChannelId>,
}

impl BatchSendMessage {
    /// 追加一个目标频道。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_ids.push(channel_id.into());
        self
    }

    /// 追加多个目标频道。
    pub fn channel_ids<I, C>(mut self, channel_ids: I) -> Self
    where
        I: IntoIterator<Item = C>,
        C: Into<ChannelId>,
    {
        self.channel_ids
            .extend(channel_ids.into_iter().map(Into::into));
        self
    }

    message_body_setters!();

    /// 发送请求。
    pub async fn send(self) -> Result<BatchSendMessageOutput, SdkError<BatchSendMessageError>> {
        if self.channel_ids.is_empty() {
            return Err(crate::BuildError::MissingField("channel_ids").into());
        }
        let mut item = self.body.to_json()?;
        item["channel_ids"] = ids_json(&self.channel_ids);
        let body = serde_json::json!({ "items": [item] });
        let data: Option<Vec<ChannelId>> = self
            .client
            .call(ApiRequest::post("/v1/messages/batch").json(body))
            .await?;
        Ok(BatchSendMessageOutput {
            failed_channel_ids: data.unwrap_or_default(),
        })
    }
}

// ---------------------------------------------------------------------------

/// [`Client::get_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
}

service_error! {
    /// [`Client::get_message`] 的错误。
    GetMessageError {
        /// 频道或消息不存在，或消息已撤回、已删除。
        NotFound = 1002 => "channel or message not found",
        /// Bot 没有查看该频道的权限。
        PermissionDenied = 1200 => "the bot is not allowed to view this channel",
        /// Bot 已被封禁。
        BotBanned = 1212 => "the bot has been banned",
        /// 频道类型未知。
        UnknownChannelType = 2402 => "unknown channel type",
        /// 私聊对象已注销。
        UserLogoff = 1119 => "the other user in this direct message has deleted their account",
    }
}

impl GetMessage {
    /// 所在频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 消息 ID，必填。
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<ChannelMessage, SdkError<GetMessageError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let message_id = required(self.message_id, "message_id")?;
        let data = self
            .client
            .call(ApiRequest::get(format!(
                "/v1/channels/{channel_id}/messages/{message_id}"
            )))
            .await?;
        require_data(data)
    }
}

// ---------------------------------------------------------------------------

/// [`Client::edit_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct EditMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
    content: Option<String>,
    attachments: Option<Vec<Attachment>>,
}

service_error! {
    /// [`Client::edit_message`] 的错误。
    EditMessageError {}
}

impl EditMessage {
    /// 所在频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 消息 ID，必填。
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// 新正文，必填，最多 [`MAX_CONTENT_CHARS`] 个字符。
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// 追加一个附件。设置后会替换原消息的附件。
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments
            .get_or_insert_with(Vec::new)
            .push(attachment);
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<EditMessageError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let message_id = required(self.message_id, "message_id")?;
        let content = required(self.content, "content")?;
        check_length("content", &content, MAX_CONTENT_CHARS)?;
        let mut body = serde_json::json!({
            "channel_id": channel_id.to_string(),
            "content": content,
        });
        if let Some(attachments) = self.attachments {
            body["attachments"] = serde_json::to_value(attachments)
                .map_err(|err| invalid("attachments", err.to_string()))?;
        }
        self.client
            .call::<Ignored, _>(ApiRequest::patch(format!("/v1/messages/{message_id}")).json(body))
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// [`Client::retract_message`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct RetractMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
}

service_error! {
    /// [`Client::retract_message`] 的错误。
    RetractMessageError {}
}

impl RetractMessage {
    /// 所在频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 消息 ID，必填。
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<RetractMessageError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let message_id = required(self.message_id, "message_id")?;
        self.client
            .call::<Ignored, _>(ApiRequest::delete(format!(
                "/v1/channels/{channel_id}/messages/{message_id}"
            )))
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// [`Client::set_reaction`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct SetReaction {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
    name: Option<String>,
    enabled: bool,
}

service_error! {
    /// [`Client::set_reaction`] 的错误。
    SetReactionError {}
}

impl SetReaction {
    /// 所在频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 消息 ID，必填。
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// 表态名称，必填。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// `true` 添加表态（缺省），`false` 取消表态。
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<SetReactionError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let message_id = required(self.message_id, "message_id")?;
        let name = required(self.name, "name")?;
        let body = serde_json::json!({ "name": name, "enable": self.enabled });
        self.client
            .call::<Ignored, _>(
                ApiRequest::patch(format!(
                    "/v1/channels/{channel_id}/messages/{message_id}/reaction"
                ))
                .json(body),
            )
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// [`Client::set_message_slots`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct SetMessageSlots {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
    member_id: Option<UserId>,
    slots: Vec<String>,
}

service_error! {
    /// [`Client::set_message_slots`] 的错误。
    SetMessageSlotsError {
        /// 频道不存在。
        ChannelNotFound = 1002 => "channel not found",
        /// Bot 没有权限。
        PermissionDenied = 1200 => "permission denied",
        /// 消息不存在、已删除，或消息上已有表态（服务端拒绝给有表态的消息设卡槽）。
        MessageNotFound = 2403 => "message not found, deleted, or already has reactions",
        /// 点击过于频繁。
        TooFrequent = 1012 => "too many requests for this message",
        /// 私聊频道：社区禁止私聊。
        DirectMessageDisabled = 2404 => "direct messages are disabled in this community",
        /// 私聊频道：双方存在拉黑关系。
        Blocked = 2405 => "one side has blocked the other",
        /// 私聊频道：没有共同社区。
        NoSharedCommunity = 2406 => "no shared community",
    }
}

impl SetMessageSlots {
    /// 所在频道，必填。
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// 卡片消息 ID，必填。
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// 替哪个成员点击，必填。
    pub fn member_id(mut self, member_id: impl Into<UserId>) -> Self {
        self.member_id = Some(member_id.into());
        self
    }

    /// 追加一个卡槽，如 `count_1`、`user_2`。一次最多 [`MAX_MESSAGE_SLOTS`] 个。
    ///
    /// 卡槽格式为「字母数字前缀 + 下划线 + 数字」，SDK 在本地校验。
    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.slots.push(slot.into());
        self
    }

    /// 发送请求。
    pub async fn send(self) -> Result<(), SdkError<SetMessageSlotsError>> {
        let channel_id = required(self.channel_id, "channel_id")?;
        let message_id = required(self.message_id, "message_id")?;
        let member_id = required(self.member_id, "member_id")?;
        if self.slots.is_empty() {
            return Err(crate::BuildError::MissingField("slot").into());
        }
        if self.slots.len() > MAX_MESSAGE_SLOTS {
            return Err(invalid("slot", format!("at most {MAX_MESSAGE_SLOTS} slots")).into());
        }
        if let Some(bad) = self.slots.iter().find(|s| !valid_slot(s)) {
            return Err(
                invalid("slot", format!("`{bad}` is not like `count_1` or `user_1`")).into(),
            );
        }
        let body = serde_json::json!({
            "keys": self.slots,
            "member_id": member_id.to_string(),
            "message_id": message_id.to_string(),
            "channel_id": channel_id.to_string(),
        });
        self.client
            .call::<Ignored, _>(ApiRequest::post("/v1/messages/keys").json(body))
            .await?;
        Ok(())
    }
}

/// 卡槽格式：字母数字前缀 + `_` + 数字。前缀限制为字母数字，避免把特殊字符带进服务端。
fn valid_slot(slot: &str) -> bool {
    let Some((prefix, index)) = slot.split_once('_') else {
        return false;
    };
    !prefix.is_empty()
        && prefix.chars().all(|c| c.is_ascii_alphanumeric())
        && index.parse::<i32>().is_ok()
        && index.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::valid_slot;

    #[test]
    fn slot_format() {
        assert!(valid_slot("count_1"));
        assert!(valid_slot("user_12"));
        assert!(!valid_slot("count"));
        assert!(!valid_slot("count_x"));
        assert!(!valid_slot("_1"));
        assert!(!valid_slot("a'b_1"));
        assert!(!valid_slot("a_1_2"));
        assert!(!valid_slot("a_-1"));
    }
}
