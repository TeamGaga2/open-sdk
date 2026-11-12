//! 推送连接上收到的内容。

use serde::{Deserialize, Deserializer};

use crate::id::{ChannelId, CommunityId, MessageId, UserId};
use crate::model::{Attachment, ChannelType};

/// 推送连接产生的一项内容：消息、事件，或连接状态变化。
///
/// 枚举是 `#[non_exhaustive]` 的，匹配时请保留通配分支。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// 用户在频道里发出的一条消息。
    ///
    /// 社区频道里默认只推送 @ 了 Bot 的消息；要收全部消息，需在开发者后台把
    /// `privacy_mode` 设为 1（服务端语义与字段名相反）。Bot 自己发的消息不推送。
    Message(Message),
    /// 表态。只有用户给 **Bot 自己发的消息**表态时才会推送。
    /// `data` 含 `name`（表情名，如 `thumbs_up`）、`enable`（`true` 为新增，`false` 为取消）。
    Reaction(EventPayload),
    /// 成员加入社区。`data` 含 `event_id`、`joined_at`、`join_method`
    /// （`invite_code` / `exclusive_invite_code` / `direct` / `create` / `bot`），
    /// 经邀请码加入时另带 `inviter`、`code`。
    MemberJoin(EventPayload),
    /// 成员离开社区（主动退出或被移出）。`data` 含 `event_id`、`left_at`，被移出时另带 `executor`。
    MemberLeave(EventPayload),
    /// 消息被删除。
    MessageDelete(EventPayload),
    /// 用户触发了斜杠命令。`data` 含 `app_id`、`channel_id` 和命令数据 `data`（`command_id`、选项等）。
    ///
    /// 目前服务端不填 `community_id`，它总是 `None`。
    InteractionCreate(EventPayload),
    /// 用户回调。
    Callback(EventPayload),
    /// SDK 不认识的内容，原样交给开发者。
    ///
    /// 目前服务端会把它不认识的事件名统一改写成 `"Unknown"`，所以这里的 `action`
    /// 往往拿不到原始事件名，只有 `raw_json` 里的事件数据。
    Unknown {
        /// 事件名。无法解析的消息为 `"im"`。
        action: String,
        /// 原始 JSON。
        raw_json: String,
    },
    /// 连接断开，即将在 `delay` 后第 `attempt` 次重连。
    ///
    /// 断开期间平台产生的消息和事件在平台队列里暂存（最多 10000 条），重连后送达。
    Reconnecting {
        /// 第几次尝试，从 1 开始。
        attempt: u32,
        /// 本次重连前等待的时长。
        delay: std::time::Duration,
        /// 断开或上一次重连失败的原因。
        reason: String,
    },
    /// 重连成功。
    Reconnected,
}

/// 推送的消息。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Message {
    /// 消息 ID。
    pub message_id: MessageId,
    /// 所在频道。
    pub channel_id: ChannelId,
    /// 频道类型。
    pub channel_type: ChannelType,
    /// 所在社区。私聊消息为 `None`。
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// 发送者。
    pub user_id: UserId,
    /// 发送者的资料。
    #[serde(default)]
    pub author: Option<Author>,
    /// 正文。
    #[serde(default)]
    pub content: Option<String>,
    /// 发送端传入的 nonce。
    #[serde(default, deserialize_with = "opt_i64_from_string_or_number")]
    pub nonce: Option<i64>,
    /// 附件的原始 JSON 字符串，用 [`Message::attachments`] 解析。
    #[serde(default, rename = "attachments")]
    pub attachments_json: Option<String>,
    /// 发送时间。
    #[serde(default)]
    pub created_at: Option<String>,
}

impl Message {
    /// 解析附件。没有附件时返回空列表。
    pub fn attachments(&self) -> Result<Vec<Attachment>, serde_json::Error> {
        match self.attachments_json.as_deref().map(str::trim) {
            None | Some("") | Some("null") => Ok(Vec::new()),
            Some(raw) => serde_json::from_str(raw),
        }
    }
}

/// 消息发送者的资料。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Author {
    /// 社区昵称。
    #[serde(default)]
    pub nickname: Option<String>,
    /// 用户名。
    #[serde(default)]
    pub username: Option<String>,
    /// 头像。
    #[serde(default)]
    pub avatar: Option<String>,
    /// 是否是 Bot。
    #[serde(default)]
    pub bot: Option<bool>,
}

/// 事件的公共字段与携带数据。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct EventPayload {
    /// 社区。
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// 频道。
    #[serde(default)]
    pub channel_id: Option<ChannelId>,
    /// 触发事件的用户。
    #[serde(default)]
    pub user_id: Option<UserId>,
    /// 相关消息。
    #[serde(default)]
    pub message_id: Option<MessageId>,
    /// 事件时间（Unix 秒）。
    #[serde(default, deserialize_with = "opt_i64_from_string_or_number")]
    pub created_at: Option<i64>,
    /// 事件携带的数据，结构随事件种类而异。
    #[serde(default)]
    pub data: serde_json::Value,
}

/// 一帧推送：`im` 为消息，`event` 为事件，两者可能同时出现。
#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    im: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    event: Option<Vec<serde_json::Value>>,
}

/// 把一帧拆成多项内容。单条内容解析失败不影响同一帧里的其它内容。
pub(crate) fn parse_frame(text: &str) -> Vec<Event> {
    let frame: Frame = match serde_json::from_str(text) {
        Ok(frame) => frame,
        Err(_) => {
            return vec![Event::Unknown {
                action: "frame".into(),
                raw_json: text.to_string(),
            }]
        }
    };
    let mut events = Vec::new();
    for raw in frame.im.unwrap_or_default() {
        events.push(match Message::deserialize(&raw) {
            Ok(message) => Event::Message(message),
            Err(_) => Event::Unknown {
                action: "im".into(),
                raw_json: raw.to_string(),
            },
        });
    }
    for raw in frame.event.unwrap_or_default() {
        events.push(parse_event(raw));
    }
    events
}

fn parse_event(raw: serde_json::Value) -> Event {
    let action = raw
        .get("action")
        .and_then(|a| a.as_str())
        .unwrap_or_default()
        .to_string();
    let wrap: fn(EventPayload) -> Event = match action.as_str() {
        "Reaction" => Event::Reaction,
        "Join" => Event::MemberJoin,
        "Leave" => Event::MemberLeave,
        "DeleteMessage" => Event::MessageDelete,
        "InteractionCreate" => Event::InteractionCreate,
        "Callback" => Event::Callback,
        _ => {
            return Event::Unknown {
                action,
                raw_json: raw.to_string(),
            }
        }
    };
    match EventPayload::deserialize(&raw) {
        Ok(payload) => wrap(payload),
        Err(_) => Event::Unknown {
            action,
            raw_json: raw.to_string(),
        },
    }
}

fn opt_i64_from_string_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(i64),
        String(String),
    }
    match Option::<Raw>::deserialize(d)? {
        None => Ok(None),
        Some(Raw::Number(v)) => Ok(Some(v)),
        Some(Raw::String(s)) if s.is_empty() => Ok(None),
        Some(Raw::String(s)) => s.parse().map(Some).map_err(serde::de::Error::custom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_messages_and_events_in_one_frame() {
        let frame = r#"{
            "im":[{"community_id":"9","channel_id":"1","user_id":"94821959711330304","author":{"avatar":"a.png","bot":false,"nickname":"yuxuan","username":"yuxuan9506"},"message_id":"2","channel_type":0,"flags":"0","content":"/guide","nonce":"5","attachments":"[{\"filename\":\"a.png\",\"url\":\"https://x/a.png\",\"size\":3}]"}],
            "event":[
                {"action":"Join","community_id":"9","user_id":"5","data":{"event_id":"x","join_method":"direct"},"created_at":"100"},
                {"action":"Unknown","data":{"k":1}},
                {"action":"Reaction","data":{"name":"👍"},"channel_id":"1","message_id":"2","user_id":"5"}
            ]
        }"#;
        let events = parse_frame(frame);
        assert_eq!(events.len(), 4);
        let Event::Message(message) = &events[0] else {
            panic!("{:?}", events[0])
        };
        assert_eq!(message.community_id, Some(CommunityId::new(9)));
        assert_eq!(message.nonce, Some(5));
        assert_eq!(
            message.author.as_ref().unwrap().nickname.as_deref(),
            Some("yuxuan")
        );
        assert_eq!(message.attachments().unwrap()[0].filename, "a.png");
        let Event::MemberJoin(join) = &events[1] else {
            panic!("{:?}", events[1])
        };
        assert_eq!(join.created_at, Some(100));
        assert_eq!(join.data["join_method"], "direct");
        assert!(matches!(&events[2], Event::Unknown { action, .. } if action == "Unknown"));
        assert!(matches!(&events[3], Event::Reaction(_)));
    }

    #[test]
    fn bad_items_do_not_poison_the_frame() {
        let events = parse_frame(
            r#"{"im":[{"oops":1},{"message_id":"2","channel_id":"1","user_id":"3","channel_type":0}]}"#,
        );
        assert!(matches!(&events[0], Event::Unknown { action, .. } if action == "im"));
        assert!(matches!(&events[1], Event::Message(_)));
        assert!(
            matches!(&parse_frame("not json")[0], Event::Unknown { action, .. } if action == "frame")
        );
    }
}
