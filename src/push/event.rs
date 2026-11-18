//! Content received on the push connection.

use serde::{Deserialize, Deserializer};

use crate::id::{ChannelId, CommunityId, MessageId, UserId};
use crate::model::{Attachment, ChannelType};

/// One item from the push connection: a message, an event, or a connection-state change.
///
/// The enum is `#[non_exhaustive]`. Keep a wildcard arm when you match.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// A message a user sent in a channel.
    ///
    /// In a community channel, only messages that mention the bot are pushed by default.
    /// To receive every message, set `privacy_mode` to 1 in the developer console (the
    /// server's meaning is the opposite of the field name). Messages the bot sends itself
    /// are not pushed.
    Message(Message),
    /// A reaction. Pushed only when a user reacts to **a message the bot itself sent**.
    /// `data` contains `name` (the emoji name, such as `thumbs_up`) and `enable`
    /// (`true` to add, `false` to remove).
    Reaction(EventPayload),
    /// A member joined the community. `data` contains `event_id`, `joined_at`, and `join_method`
    /// (`invite_code` / `exclusive_invite_code` / `direct` / `create` / `bot`).
    /// A join via invite code also includes `inviter` and `code`.
    MemberJoin(EventPayload),
    /// A member left the community (they left, or they were removed). `data` contains `event_id` and `left_at`. A removal also includes `executor`.
    MemberLeave(EventPayload),
    /// A message was deleted.
    MessageDelete(EventPayload),
    /// A user ran a slash command. `data` contains `app_id`, `channel_id`, and the command
    /// payload `data` (`command_id`, options, and so on).
    ///
    /// The server does not fill `community_id` today, so it is always `None`.
    InteractionCreate(EventPayload),
    /// A user callback.
    Callback(EventPayload),
    /// Content the SDK does not recognize, handed to you as-is.
    ///
    /// The server currently rewrites event names it does not recognize to `"Unknown"`,
    /// so `action` here often does not contain the original event name. The event data
    /// is only in `raw_json`.
    Unknown {
        /// The event name. An unparseable message uses `"im"`.
        action: String,
        /// The raw JSON.
        raw_json: String,
    },
    /// The connection dropped and will reconnect for the `attempt`-th time after `delay`.
    ///
    /// Messages and events the platform produces while disconnected stay in the platform
    /// queue (at most 10000 items) and are delivered after reconnect.
    Reconnecting {
        /// Which attempt this is, starting at 1.
        attempt: u32,
        /// How long to wait before this reconnect.
        delay: std::time::Duration,
        /// Why the connection dropped, or why the previous reconnect failed.
        reason: String,
    },
    /// Reconnected successfully.
    Reconnected,
}

/// A pushed message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Message {
    /// Message ID.
    pub message_id: MessageId,
    /// The channel it is in.
    pub channel_id: ChannelId,
    /// Channel type.
    pub channel_type: ChannelType,
    /// The community it is in. `None` for a direct message.
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// The sender.
    pub user_id: UserId,
    /// The sender's profile.
    #[serde(default)]
    pub author: Option<Author>,
    /// The body.
    #[serde(default)]
    pub content: Option<String>,
    /// The nonce supplied by the sender.
    #[serde(default, deserialize_with = "opt_i64_from_string_or_number")]
    pub nonce: Option<i64>,
    /// The raw JSON string of the attachments. Parse it with [`Message::attachments`].
    #[serde(default, rename = "attachments")]
    pub attachments_json: Option<String>,
    /// When it was sent.
    #[serde(default)]
    pub created_at: Option<String>,
}

impl Message {
    /// Parse the attachments. Returns an empty list when there are none.
    pub fn attachments(&self) -> Result<Vec<Attachment>, serde_json::Error> {
        match self.attachments_json.as_deref().map(str::trim) {
            None | Some("") | Some("null") => Ok(Vec::new()),
            Some(raw) => serde_json::from_str(raw),
        }
    }
}

/// Profile of the message sender.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Author {
    /// Community nickname.
    #[serde(default)]
    pub nickname: Option<String>,
    /// Username.
    #[serde(default)]
    pub username: Option<String>,
    /// Avatar.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Whether this is a bot.
    #[serde(default)]
    pub bot: Option<bool>,
}

/// Fields shared by events, plus the payload they carry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct EventPayload {
    /// Community.
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// Channel.
    #[serde(default)]
    pub channel_id: Option<ChannelId>,
    /// The user who triggered the event.
    #[serde(default)]
    pub user_id: Option<UserId>,
    /// The related message.
    #[serde(default)]
    pub message_id: Option<MessageId>,
    /// Event time (Unix seconds).
    #[serde(default, deserialize_with = "opt_i64_from_string_or_number")]
    pub created_at: Option<i64>,
    /// Data carried by the event. The shape depends on the event kind.
    #[serde(default)]
    pub data: serde_json::Value,
}

/// One push frame: `im` holds messages and `event` holds events. Both can appear together.
#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    im: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    event: Option<Vec<serde_json::Value>>,
}

/// Split one frame into items. A single item that fails to parse does not affect the others in the same frame.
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
