//! Messages: send, Markdown, batch send, get, edit, retract, reactions, and message slots.

use serde::Deserialize;

use super::{ids_json, invalid, required};
use crate::client::{require_data, ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{ChannelId, MessageId, UserId};
use crate::model::{Attachment, ChannelMessage, MessageType};
use crate::Client;

/// Maximum body length of a normal message or an edit, in characters.
pub const MAX_CONTENT_CHARS: usize = 5_000;
/// Maximum length of Markdown source, in characters.
pub const MAX_MARKDOWN_CHARS: usize = 6_000;
/// The most channels one batch send handles. Anything beyond that is counted as a failure immediately.
pub const MAX_BATCH_CHANNELS: usize = 10;
/// The most message slots that can be set in one call.
pub const MAX_MESSAGE_SLOTS: usize = 3;

impl Client {
    /// Send a message. `POST /bot/v1/messages`
    pub fn send_message(&self) -> SendMessage {
        SendMessage {
            client: self.clone(),
            body: MessageBody::default(),
            channel_id: None,
            quote_id: None,
            nonce: None,
        }
    }

    /// Send a Markdown message. `POST /bot/v1/md_messages`
    ///
    /// The dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single
    /// newline is a line break. A channel reference is written `<#channel_id>`. Mentions of users
    /// and roles are not supported yet.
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

    /// Send the same message to several channels. `POST /bot/v1/messages/batch`
    ///
    /// This API does not return a service error. Channels that fail to send are listed in
    /// [`failed_channel_ids`](BatchSendMessageOutput::failed_channel_ids).
    /// One call handles at most [`MAX_BATCH_CHANNELS`] channels; the rest are counted as failures immediately.
    pub fn batch_send_message(&self) -> BatchSendMessage {
        BatchSendMessage {
            client: self.clone(),
            body: MessageBody::default(),
            channel_ids: Vec::new(),
        }
    }

    /// Look up a channel message by ID. A retracted or deleted message is treated as missing.
    /// `GET /bot/v1/channels/{channel_id}/messages/{message_id}`
    pub fn get_message(&self) -> GetMessage {
        GetMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
        }
    }

    /// Edit a message. `PATCH /bot/v1/messages/{message_id}`
    pub fn edit_message(&self) -> EditMessage {
        EditMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
            content: None,
            attachments: None,
        }
    }

    /// Retract a message. `DELETE /bot/v1/channels/{channel_id}/messages/{message_id}`
    pub fn retract_message(&self) -> RetractMessage {
        RetractMessage {
            client: self.clone(),
            channel_id: None,
            message_id: None,
        }
    }

    /// Add or remove a reaction on a message. `PATCH /bot/v1/channels/{channel_id}/messages/{message_id}/reaction`
    pub fn set_reaction(&self) -> SetReaction {
        SetReaction {
            client: self.clone(),
            channel_id: None,
            message_id: None,
            name: None,
            enabled: true,
        }
    }

    /// Set message slots: click the cells on a card message on behalf of a member. `POST /bot/v1/messages/keys`
    ///
    /// There are two kinds of slot: counters `count_N` (a vote or a signup count) and placeholders
    /// `user_N` (a seat that records one member). After they are set, every client refreshes the display.
    ///
    /// - **It fails when the message already has reactions** ([`SetMessageSlotsError::MessageNotFound`]).
    ///   Once a user reacts, later slot updates fail too, so a card message should not ship with
    ///   preset reactions and should not allow user reactions.
    /// - A slot the member has already clicked is ignored. Setting it again returns success.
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

/// Body fields shared by a normal message and a batch message.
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
        /// Body. Required. A normal message is at most [`MAX_CONTENT_CHARS`] characters. Rich text and card messages are a JSON string.
        pub fn content(mut self, content: impl Into<String>) -> Self {
            self.body.content = Some(content.into());
            self
        }

        /// Append an attachment.
        pub fn attachment(mut self, attachment: Attachment) -> Self {
            self.body.attachments.push(attachment);
            self
        }

        /// Send it as an ephemeral message that only the given users can see.
        pub fn ephemeral_to<I, U>(mut self, user_ids: I) -> Self
        where
            I: IntoIterator<Item = U>,
            U: Into<UserId>,
        {
            self.body.ephemeral_to = Some(user_ids.into_iter().map(Into::into).collect());
            self
        }

        /// Whether users may add new reactions to this message.
        ///
        /// **If unset, the server forbids users from adding reactions.** Pass `true` explicitly when they should be able to.
        pub fn allow_user_reactions(mut self, allow: bool) -> Self {
            self.body.allow_user_reactions = Some(allow);
            self
        }

        /// Have the bot add a reaction after sending. A failed reaction does not fail the send.
        pub fn reaction(mut self, name: impl Into<String>) -> Self {
            self.body.reactions.push(name.into());
            self
        }

        /// Message type. Defaults to text. Rich text, check-in, and activity-task cards are also available. See [`MessageType`].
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

/// A message that was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SentMessage {
    /// ID of the new message.
    pub message_id: MessageId,
}

fn sent_message<E>(data: Option<MessageIdData>, empty: E) -> Result<SentMessage, SdkError<E>> {
    let data = require_data(data)?;
    // When the main service returns an empty result, tgg-open still reports success with message_id 0, and the message was not sent.
    if data.message_id.get() == 0 {
        return Err(SdkError::Service(empty));
    }
    Ok(SentMessage {
        message_id: data.message_id,
    })
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::send_message`].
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
    /// Errors for [`Client::send_message`].
    SendMessageError {
        /// The server reported success but returned no message ID, so the message was not sent.
        NotDelivered => "the server reported success but returned no message id",
    }
}

impl SendMessage {
    /// Destination channel. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    message_body_setters!();

    /// Quote a message.
    pub fn quote(mut self, message_id: impl Into<MessageId>) -> Self {
        self.quote_id = Some(message_id.into());
        self
    }

    /// A client-defined nonce.
    pub fn nonce(mut self, nonce: i64) -> Self {
        self.nonce = Some(nonce);
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::send_markdown_message`].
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
    /// Errors for [`Client::send_markdown_message`].
    SendMarkdownMessageError {
        /// The server reported success but returned no message ID, so the message was not sent.
        NotDelivered => "the server reported success but returned no message id",
    }
}

impl SendMarkdownMessage {
    /// Destination channel. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Markdown source. Required, at most [`MAX_MARKDOWN_CHARS`] characters.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Send it as an ephemeral message that only the given users can see.
    pub fn ephemeral_to<I, U>(mut self, user_ids: I) -> Self
    where
        I: IntoIterator<Item = U>,
        U: Into<UserId>,
    {
        self.ephemeral_to = Some(user_ids.into_iter().map(Into::into).collect());
        self
    }

    /// Quote a message.
    pub fn quote(mut self, message_id: impl Into<MessageId>) -> Self {
        self.quote_id = Some(message_id.into());
        self
    }

    /// A client-defined nonce.
    pub fn nonce(mut self, nonce: i64) -> Self {
        self.nonce = Some(nonce);
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::batch_send_message`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct BatchSendMessage {
    client: Client,
    body: MessageBody,
    channel_ids: Vec<ChannelId>,
}

service_error! {
    /// Errors for [`Client::batch_send_message`]. Per-channel failures are not here; see the return value.
    BatchSendMessageError {}
}

/// Result of a batch send.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BatchSendMessageOutput {
    /// Channels that failed to send. Empty means every channel succeeded. The server does not return a per-channel reason.
    pub failed_channel_ids: Vec<ChannelId>,
}

impl BatchSendMessage {
    /// Append one destination channel.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_ids.push(channel_id.into());
        self
    }

    /// Append several destination channels.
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

    /// Send the request.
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

/// Request builder for [`Client::get_message`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct GetMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
}

service_error! {
    /// Errors for [`Client::get_message`].
    GetMessageError {
        /// The channel or message does not exist, or the message was retracted or deleted.
        NotFound = 1002 => "channel or message not found",
        /// The bot is not allowed to view this channel.
        PermissionDenied = 1200 => "the bot is not allowed to view this channel",
        /// The bot has been banned.
        BotBanned = 1212 => "the bot has been banned",
        /// Unknown channel type.
        UnknownChannelType = 2402 => "unknown channel type",
        /// The other user in this direct message has deleted their account.
        UserLogoff = 1119 => "the other user in this direct message has deleted their account",
    }
}

impl GetMessage {
    /// The channel it is in. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Message ID. Required.
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::edit_message`].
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
    /// Errors for [`Client::edit_message`].
    EditMessageError {}
}

impl EditMessage {
    /// The channel it is in. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Message ID. Required.
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// The new body. Required, at most [`MAX_CONTENT_CHARS`] characters.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Append an attachment. Once set, this replaces the original message's attachments.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments
            .get_or_insert_with(Vec::new)
            .push(attachment);
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::retract_message`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct RetractMessage {
    client: Client,
    channel_id: Option<ChannelId>,
    message_id: Option<MessageId>,
}

service_error! {
    /// Errors for [`Client::retract_message`].
    RetractMessageError {}
}

impl RetractMessage {
    /// The channel it is in. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Message ID. Required.
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::set_reaction`].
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
    /// Errors for [`Client::set_reaction`].
    SetReactionError {}
}

impl SetReaction {
    /// The channel it is in. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Message ID. Required.
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Reaction name. Required.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// `true` adds the reaction (the default). `false` removes it.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Send the request.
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

/// Request builder for [`Client::set_message_slots`].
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
    /// Errors for [`Client::set_message_slots`].
    SetMessageSlotsError {
        /// The channel does not exist.
        ChannelNotFound = 1002 => "channel not found",
        /// The bot does not have permission.
        PermissionDenied = 1200 => "permission denied",
        /// The message does not exist, was deleted, or already has reactions (the server refuses to set slots on a message that has reactions).
        MessageNotFound = 2403 => "message not found, deleted, or already has reactions",
        /// Clicked too often.
        TooFrequent = 1012 => "too many requests for this message",
        /// Direct-message channel: the community has disabled direct messages.
        DirectMessageDisabled = 2404 => "direct messages are disabled in this community",
        /// Direct-message channel: one side has blocked the other.
        Blocked = 2405 => "one side has blocked the other",
        /// Direct-message channel: there is no shared community.
        NoSharedCommunity = 2406 => "no shared community",
    }
}

impl SetMessageSlots {
    /// The channel it is in. Required.
    pub fn channel_id(mut self, channel_id: impl Into<ChannelId>) -> Self {
        self.channel_id = Some(channel_id.into());
        self
    }

    /// Card message ID. Required.
    pub fn message_id(mut self, message_id: impl Into<MessageId>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Which member to click for. Required.
    pub fn member_id(mut self, member_id: impl Into<UserId>) -> Self {
        self.member_id = Some(member_id.into());
        self
    }

    /// Append a slot, such as `count_1` or `user_2`. At most [`MAX_MESSAGE_SLOTS`] per call.
    ///
    /// A slot is an alphanumeric prefix, an underscore, and a number. The SDK checks this locally.
    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.slots.push(slot.into());
        self
    }

    /// Send the request.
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

/// Slot format: an alphanumeric prefix, `_`, and a number. The prefix is limited to letters and digits so special characters are not sent to the server.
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
