//! Request and response types for the APIs. Public fields only.

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::ImageError;
use crate::id::{
    BotId, ChannelId, CommandId, CommunityId, MessageId, PostId, RoleId, TopicId, UserId,
};
use crate::imaging;

// ---------------------------------------------------------------------------
// Bot
// ---------------------------------------------------------------------------

/// The bot's own profile.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Bot {
    /// Bot ID. Also the application ID (used when installing slash commands).
    pub bot_id: BotId,
    /// Name.
    pub name: String,
    /// TeamGaGa short ID.
    #[serde(default)]
    pub username: Option<String>,
    /// Permission value (a bit mask).
    #[serde(deserialize_with = "u64_from_string_or_number")]
    pub permissions: u64,
    /// Type: 0 tool, 1 game, 2 media.
    #[serde(rename = "type", default)]
    pub bot_type: i8,
    /// Avatar.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Which messages to receive: 0 direct messages plus mentions, 1 everything.
    #[serde(default)]
    pub privacy_mode: i8,
    /// Creation time (Unix seconds).
    #[serde(default)]
    pub created_at: i64,
    /// Terms of service URL.
    #[serde(default)]
    pub terms_of_service: Option<String>,
    /// Privacy policy URL.
    #[serde(default)]
    pub privacy_policy: Option<String>,
}

// ---------------------------------------------------------------------------
// Community, channel, and role
// ---------------------------------------------------------------------------

/// Basic community information.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Community {
    /// Community ID.
    pub community_id: CommunityId,
    /// Community owner.
    pub owner_id: UserId,
    /// Name.
    pub name: String,
    /// Icon.
    #[serde(default)]
    pub icon: String,
    /// Banner image.
    #[serde(default)]
    pub banner_image: Option<String>,
    /// Description.
    #[serde(default)]
    pub description: String,
    /// Whether this is a private community.
    #[serde(default)]
    pub private: bool,
    /// The bot's nickname in this community.
    #[serde(default)]
    pub nickname: Option<String>,
}

/// Channel type. The raw number is kept. Common values are the associated constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChannelType(pub i8);

impl ChannelType {
    /// Text channel.
    pub const TEXT: Self = Self(0);
    /// Link channel.
    pub const LINK: Self = Self(13);
    /// Category.
    pub const CATEGORY: Self = Self(i8::MAX);
}

/// A channel.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Channel {
    /// Channel ID.
    pub channel_id: ChannelId,
    /// The community it belongs to.
    pub community_id: CommunityId,
    /// The category it belongs to. A category is also a channel. 0 means it is not under any category.
    pub parent_id: ChannelId,
    /// Name.
    pub name: String,
    /// Sort position.
    #[serde(default)]
    pub position: i32,
    /// Channel type.
    #[serde(rename = "type")]
    pub channel_type: ChannelType,
    /// Description.
    #[serde(default)]
    pub description: String,
    /// Whether this is a private channel.
    #[serde(default)]
    pub private: Option<bool>,
    /// Destination link of a link channel.
    #[serde(default)]
    pub link: Option<String>,
}

/// A role.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Role {
    /// The community it belongs to.
    pub community_id: CommunityId,
    /// Role ID.
    pub role_id: RoleId,
    /// Name.
    pub name: String,
    /// Color (RGB).
    #[serde(default)]
    pub color: u32,
    /// Whether it is shown separately in the member list.
    #[serde(default)]
    pub visible: bool,
    /// Role type.
    #[serde(rename = "type", default)]
    pub role_type: i8,
    /// Whether it can be mentioned.
    #[serde(default)]
    pub mentionable: bool,
    /// Permission value (a bit mask).
    #[serde(deserialize_with = "u64_from_string_or_number")]
    pub permissions: u64,
    /// Sort position.
    #[serde(default)]
    pub position: i32,
}

/// A user. Comes from a user profile, the community member list, or a role member list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct User {
    /// User ID.
    pub user_id: UserId,
    /// Username.
    pub username: String,
    /// Personal nickname.
    pub nickname: String,
    /// Avatar.
    #[serde(default)]
    pub avatar: Option<String>,
    /// **Account registration time** (Unix seconds), not the time the user joined the community. Join time is `community_joined_at`.
    #[serde(rename = "joined_at", default)]
    pub registered_at: Option<i64>,
    /// Roles the user holds in the community.
    #[serde(default)]
    pub role_ids: Option<Vec<RoleId>>,
    /// Community nickname.
    #[serde(default)]
    pub community_nickname: Option<String>,
    /// Time the user joined the community (Unix seconds). Present only when the query includes a community and the user is a member.
    #[serde(default)]
    pub community_joined_at: Option<i64>,
    /// Whether this is a bot.
    #[serde(rename = "bot", default, deserialize_with = "bool_from_flag")]
    pub is_bot: Option<bool>,
}

/// Invite-code state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InviteCodeState {
    /// Valid.
    Valid,
    /// Expired, or its use count is exhausted.
    Expired,
    /// Invalid: it does not exist, it was replaced by a refresh, invites are paused, or it is not a code for a community this bot is in.
    Invalid,
    /// A state the SDK does not recognize. The raw value is kept.
    Unknown(String),
}

impl<'de> Deserialize<'de> for InviteCodeState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "valid" => Self::Valid,
            "expired" => Self::Expired,
            "invalid" => Self::Invalid,
            _ => Self::Unknown(raw),
        })
    }
}

/// Result of looking up an invite code.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct InviteCodeStatus {
    /// State.
    pub status: InviteCodeState,
    /// The community the invite code belongs to.
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// The inviter.
    #[serde(default)]
    pub inviter_id: Option<UserId>,
    /// Expiry time (Unix seconds). `None` when it never expires.
    #[serde(default)]
    pub expires_at: Option<i64>,
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/// Message type. The raw number is kept. Common values are the associated constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MessageType(pub i8);

impl MessageType {
    /// Text message (the default).
    pub const TEXT: Self = Self(0);
    /// Rich-text message. The body is a JSON string. A Markdown message is this type after it is sent.
    pub const RICH_TEXT: Self = Self(7);
    /// Check-in message.
    pub const SIGN_IN: Self = Self(15);
    /// Activity-task card. The body is the card JSON.
    pub const ACTIVITY_TASK: Self = Self(18);
}

/// A channel message looked up by ID. Retracted and deleted messages are not returned.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct ChannelMessage {
    /// Message ID.
    pub message_id: MessageId,
    /// The channel it is in.
    pub channel_id: ChannelId,
    /// The community it is in. `None` for a direct message.
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// The sender.
    pub author_id: UserId,
    /// Message type.
    #[serde(rename = "type")]
    pub message_type: MessageType,
    /// The body. A JSON string for a rich-text message.
    #[serde(default)]
    pub content: String,
    /// Whether it has been edited.
    #[serde(default)]
    pub is_updated: bool,
}

/// An attachment on a message or a post.
///
/// For an image, build it with [`Attachment::from_image_bytes`] or
/// [`Client::attachment_from_url`](crate::Client::attachment_from_url), which fill in the
/// size, MIME type, dimensions, and blur hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Attachment {
    /// File name.
    pub filename: String,
    /// File URL.
    pub url: String,
    /// File size, in bytes.
    pub size: u32,
    /// MIME type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Width of an image or video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Height of an image or video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Thumbnail URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// Duration of audio or video, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<f32>,
    /// Blur hash of an image: a blurred preview shown while the image loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_hash: Option<String>,
}

impl Attachment {
    /// Create an attachment. Set optional fields with the chain methods.
    pub fn new(filename: impl Into<String>, url: impl Into<String>, size: u32) -> Self {
        Self {
            filename: filename.into(),
            url: url.into(),
            size,
            content_type: None,
            width: None,
            height: None,
            thumbnail: None,
            duration_secs: None,
            blur_hash: None,
        }
    }

    /// Build an attachment for an image whose bytes you already have, such as one you just
    /// uploaded with [`Client::upload_image`](crate::Client::upload_image).
    ///
    /// `url` is where the image is hosted. It is not downloaded. The size, MIME type,
    /// dimensions, and blur hash are computed from `bytes`. The file name is the last path
    /// segment of `url`, or `image.<ext>` when the URL has none.
    ///
    /// Only JPEG, PNG, and WebP are supported, up to 5 MB. This decodes the whole image, so
    /// in async code call it from `tokio::task::spawn_blocking` when the image is large.
    pub fn from_image_bytes(url: impl Into<String>, bytes: &[u8]) -> Result<Self, ImageError> {
        let url = url.into();
        let info = imaging::inspect(bytes)?;
        Ok(Self {
            filename: imaging::filename_for(&url, info.format),
            url,
            size: bytes.len() as u32,
            content_type: Some(info.format.content_type().to_string()),
            width: Some(info.width),
            height: Some(info.height),
            thumbnail: None,
            duration_secs: None,
            blur_hash: Some(info.blur_hash),
        })
    }

    /// MIME type.
    pub fn content_type(mut self, value: impl Into<String>) -> Self {
        self.content_type = Some(value.into());
        self
    }

    /// Width and height.
    pub fn dimensions(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// Thumbnail URL.
    pub fn thumbnail(mut self, value: impl Into<String>) -> Self {
        self.thumbnail = Some(value.into());
        self
    }

    /// Duration of audio or video, in seconds.
    pub fn duration_secs(mut self, value: f32) -> Self {
        self.duration_secs = Some(value);
        self
    }

    /// Blur hash of an image.
    pub fn blur_hash(mut self, value: impl Into<String>) -> Self {
        self.blur_hash = Some(value.into());
        self
    }
}

// ---------------------------------------------------------------------------
// Images, circles, and posts
// ---------------------------------------------------------------------------

/// An image stored by [`Client::upload_image`](crate::Client::upload_image).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct UploadedImage {
    /// URL of the image at its origin storage.
    pub url: String,
    /// CDN URL of the image. Absent when the platform has no CDN configured.
    #[serde(default)]
    pub cloudfront_url: Option<String>,
    /// Storage path of the image.
    #[serde(default)]
    pub path: String,
    /// MD5 of the uploaded bytes, in lowercase hex.
    #[serde(default)]
    pub md5: String,
}

impl UploadedImage {
    /// The URL to put in an attachment: the CDN URL when there is one, otherwise `url`.
    pub fn best_url(&self) -> &str {
        self.cloudfront_url
            .as_deref()
            .filter(|url| !url.is_empty())
            .unwrap_or(&self.url)
    }
}

/// A topic in a circle.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Topic {
    /// Topic ID.
    pub topic_id: TopicId,
    /// Name.
    #[serde(default)]
    pub name: String,
    /// Number of posts filed under the topic.
    #[serde(default)]
    pub post_number: i32,
    /// Total views of those posts.
    #[serde(default)]
    pub post_pv_number: i32,
    /// Total likes of those posts.
    #[serde(default)]
    pub post_like_number: i32,
    /// Sort position within the circle.
    #[serde(default)]
    pub position: i32,
}

/// A newly published post.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct CreatedPost {
    /// ID of the new post.
    pub post_id: PostId,
    /// The community the circle belongs to.
    pub community_id: CommunityId,
    /// The circle. A circle ID is a channel ID.
    pub channel_id: ChannelId,
    /// The topic the post was filed under.
    #[serde(default)]
    pub topic_id: Option<TopicId>,
}

// ---------------------------------------------------------------------------
// User cards
// ---------------------------------------------------------------------------

/// A user card: third-party information shown on a user's profile. At most 5 per user per community.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCard {
    /// Primary information.
    pub primary: UserCardPrimary,
    /// Extra information lines.
    pub secondary: Vec<UserCardLine>,
}

impl UserCard {
    /// Create a card. `upper` is the first line of the primary information.
    pub fn new(upper: impl Into<String>) -> Self {
        Self {
            primary: UserCardPrimary {
                upper: upper.into(),
                lower: None,
                image: None,
            },
            secondary: Vec::new(),
        }
    }

    /// The second line of the primary information.
    pub fn lower(mut self, lower: impl Into<String>) -> Self {
        self.primary.lower = Some(lower.into());
        self
    }

    /// The image on the primary information.
    pub fn image(mut self, image: UserCardImage) -> Self {
        self.primary.image = Some(image);
        self
    }

    /// Append one extra information line.
    pub fn secondary(mut self, upper: impl Into<String>, lower: impl Into<String>) -> Self {
        self.secondary.push(UserCardLine {
            upper: upper.into(),
            lower: lower.into(),
        });
        self
    }
}

/// Primary information on a user card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardPrimary {
    /// First line.
    pub upper: String,
    /// Second line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lower: Option<String>,
    /// Image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<UserCardImage>,
}

/// An extra information line on a user card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardLine {
    /// Upper line.
    pub upper: String,
    /// Lower line.
    pub lower: String,
}

/// An image on a user card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardImage {
    /// File name.
    pub file_name: String,
    /// Size, in bytes.
    pub size: u64,
    /// URL.
    pub url: String,
    /// Width.
    pub width: u64,
    /// Height.
    pub height: u64,
    /// MIME type.
    pub content_type: String,
}

impl UserCardImage {
    /// Create a card image.
    pub fn new(
        url: impl Into<String>,
        file_name: impl Into<String>,
        content_type: impl Into<String>,
        size: u64,
        width: u64,
        height: u64,
    ) -> Self {
        Self {
            file_name: file_name.into(),
            size,
            url: url.into(),
            width,
            height,
            content_type: content_type.into(),
        }
    }
}

// ---------------------------------------------------------------------------
// Slash commands
// ---------------------------------------------------------------------------

/// How a command interacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommandType {
    /// Open a mini program.
    MiniProgram,
    /// Open an H5 page.
    H5,
    /// An application command: when a user runs it, the bot receives an `InteractionCreate` event on the push connection.
    ApplicationCommand,
}

impl CommandType {
    fn value(self) -> i8 {
        match self {
            Self::MiniProgram => 0,
            Self::H5 => 1,
            Self::ApplicationCommand => 3,
        }
    }
}

/// Who can see the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum VisibleLevel {
    /// Visible to everyone (the default).
    #[default]
    All,
    /// Visible in direct messages.
    DirectMessage,
    /// Visible to community managers.
    CommunityManager,
    /// Visible in the community.
    Community,
}

impl VisibleLevel {
    fn value(self) -> i8 {
        match self {
            Self::All => 0,
            Self::DirectMessage => 1,
            Self::CommunityManager => 2,
            Self::Community => 3,
        }
    }
}

/// Where the command is displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum DisplayMode {
    /// Shown in the command list (the default).
    #[default]
    Normal,
    /// Shown on the app's public profile page.
    Commonly,
}

impl DisplayMode {
    fn value(self) -> i8 {
        match self {
            Self::Normal => 0,
            Self::Commonly => 1,
        }
    }
}

/// The value type of a command option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommandOptionType {
    /// A string.
    String,
    /// An integer.
    Integer,
    /// A boolean.
    Boolean,
}

impl CommandOptionType {
    fn value(self) -> i8 {
        match self {
            Self::String => 3,
            Self::Integer => 4,
            Self::Boolean => 5,
        }
    }
}

/// A preset value for a command option.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CommandOptionValue {
    /// A string.
    String(String),
    /// An integer.
    Integer(i64),
    /// A boolean.
    Boolean(bool),
}

impl CommandOptionValue {
    fn to_json(&self) -> serde_json::Value {
        match self {
            Self::String(v) => v.clone().into(),
            Self::Integer(v) => (*v).into(),
            Self::Boolean(v) => (*v).into(),
        }
    }

    fn matches(&self, option_type: CommandOptionType) -> bool {
        matches!(
            (self, option_type),
            (Self::String(_), CommandOptionType::String)
                | (Self::Integer(_), CommandOptionType::Integer)
                | (Self::Boolean(_), CommandOptionType::Boolean)
        )
    }
}

impl From<&str> for CommandOptionValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_string())
    }
}

impl From<String> for CommandOptionValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

impl From<i64> for CommandOptionValue {
    fn from(v: i64) -> Self {
        Self::Integer(v)
    }
}

impl From<bool> for CommandOptionValue {
    fn from(v: bool) -> Self {
        Self::Boolean(v)
    }
}

/// A command option.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandOption {
    name: String,
    description: Option<String>,
    option_type: CommandOptionType,
    required: bool,
    choices: Vec<(String, CommandOptionValue)>,
}

impl CommandOption {
    /// Create an option.
    pub fn new(name: impl Into<String>, option_type: CommandOptionType) -> Self {
        Self {
            name: name.into(),
            description: None,
            option_type,
            required: false,
            choices: Vec::new(),
        }
    }

    /// Description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Whether it is required. Defaults to `false`.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Append a preset value. The value's type must match the option type.
    pub fn choice(mut self, name: impl Into<String>, value: impl Into<CommandOptionValue>) -> Self {
        self.choices.push((name.into(), value.into()));
        self
    }

    fn to_json(&self) -> serde_json::Value {
        let mut value = serde_json::json!({
            "name": self.name,
            "description": self.description,
            "type": self.option_type.value(),
            "required": self.required,
        });
        if !self.choices.is_empty() {
            value["choices"] = self
                .choices
                .iter()
                .map(|(name, v)| serde_json::json!({ "name": name, "value": v.to_json() }))
                .collect();
        }
        value
    }
}

/// A slash-command definition, used to install and update commands.
///
/// ```
/// use tgg_open_sdk::model::{Command, CommandOption, CommandOptionType, CommandType};
///
/// let command = Command::new("roll", CommandType::ApplicationCommand)
///     .description("Roll a die")
///     .option(CommandOption::new("sides", CommandOptionType::Integer).required(true));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub(crate) command_id: Option<CommandId>,
    name: String,
    description: Option<String>,
    command_type: CommandType,
    visible_level: VisibleLevel,
    display_mode: Option<DisplayMode>,
    pin: Option<i64>,
    content: Option<serde_json::Value>,
    options: Vec<CommandOption>,
}

impl Command {
    /// Create a command. The name must be unique within one bot.
    pub fn new(name: impl Into<String>, command_type: CommandType) -> Self {
        Self {
            command_id: None,
            name: name.into(),
            description: None,
            command_type,
            visible_level: VisibleLevel::default(),
            display_mode: None,
            pin: None,
            content: None,
            options: Vec::new(),
        }
    }

    /// ID of an existing command. Including it when installing keeps that command; omitting it creates a new one.
    pub fn command_id(mut self, id: impl Into<CommandId>) -> Self {
        self.command_id = Some(id.into());
        self
    }

    /// Description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Who can see it. Defaults to everyone.
    pub fn visible_level(mut self, level: VisibleLevel) -> Self {
        self.visible_level = level;
        self
    }

    /// Where it is displayed.
    pub fn display_mode(mut self, mode: DisplayMode) -> Self {
        self.display_mode = Some(mode);
        self
    }

    /// Pin timestamp (Unix seconds), used for sorting.
    pub fn pin(mut self, timestamp: i64) -> Self {
        self.pin = Some(timestamp);
        self
    }

    /// Command content, for example the URL of a mini program or an H5 page. The shape depends on the command type.
    pub fn content(mut self, content: serde_json::Value) -> Self {
        self.content = Some(content);
        self
    }

    /// Append an option. Only [`CommandType::ApplicationCommand`] may have options.
    pub fn option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }

    /// Local validation. The rules match the server.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("command name must not be empty".to_string());
        }
        if !self.options.is_empty() && self.command_type != CommandType::ApplicationCommand {
            return Err(format!(
                "command `{}`: only ApplicationCommand commands may have options",
                self.name
            ));
        }
        for option in &self.options {
            if let Some((name, _)) = option
                .choices
                .iter()
                .find(|(_, v)| !v.matches(option.option_type))
            {
                return Err(format!(
                    "command `{}` option `{}`: choice `{name}` does not match the option type",
                    self.name, option.name
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        let mut value = serde_json::json!({
            "name": self.name,
            "description": self.description,
            "visible_level": self.visible_level.value(),
            "type": self.command_type.value(),
        });
        if let Some(id) = self.command_id {
            value["command_id"] = id.to_string().into();
        }
        if let Some(mode) = self.display_mode {
            value["display_mode"] = mode.value().into();
        }
        if let Some(pin) = self.pin {
            value["pin"] = pin.into();
        }
        if let Some(content) = &self.content {
            value["content"] = content.clone();
        }
        if !self.options.is_empty() {
            value["options"] = self.options.iter().map(CommandOption::to_json).collect();
        }
        value
    }
}

// ---------------------------------------------------------------------------
// serde helpers
// ---------------------------------------------------------------------------

pub(crate) fn u64_from_string_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(u64),
        Signed(i64),
        String(String),
    }
    match Raw::deserialize(d)? {
        Raw::Number(v) => Ok(v),
        // Permission values are stored as i64. When the high bit is set the number is negative; convert it bitwise.
        Raw::Signed(v) => Ok(v as u64),
        Raw::String(s) => s
            .parse::<u64>()
            .or_else(|_| s.parse::<i64>().map(|v| v as u64))
            .map_err(serde::de::Error::custom),
    }
}

fn bool_from_flag<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Bool(bool),
        Number(i64),
    }
    Ok(Option::<Raw>::deserialize(d)?.map(|raw| match raw {
        Raw::Bool(v) => v,
        Raw::Number(v) => v != 0,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_maps_joined_at_to_registered_at() {
        let user: User = serde_json::from_str(
            r#"{"user_id":"7","username":"u","nickname":"n","joined_at":100,"community_joined_at":200,"bot":1,"role_ids":["3"]}"#,
        )
        .unwrap();
        assert_eq!(user.registered_at, Some(100));
        assert_eq!(user.community_joined_at, Some(200));
        assert_eq!(user.is_bot, Some(true));
        assert_eq!(user.role_ids, Some(vec![RoleId::new(3)]));
    }

    #[test]
    fn bot_ignores_token_field() {
        let bot: Bot = serde_json::from_str(
            r#"{"bot_id":"20","name":"b","token":"secret","permissions":"8","type":0,"privacy_mode":1,"created_at":1}"#,
        )
        .unwrap();
        assert_eq!(bot.bot_id, BotId::new(20));
        assert_eq!(bot.permissions, 8);
        assert!(!format!("{bot:?}").contains("secret"));
    }

    #[test]
    fn invite_code_state_keeps_unknown() {
        let s: InviteCodeStatus =
            serde_json::from_str(r#"{"status":"paused","community_id":"9"}"#).unwrap();
        assert_eq!(s.status, InviteCodeState::Unknown("paused".into()));
    }

    #[test]
    fn command_validation_matches_server_rules() {
        let ok = Command::new("roll", CommandType::ApplicationCommand)
            .option(CommandOption::new("sides", CommandOptionType::Integer).choice("six", 6i64));
        assert!(ok.validate().is_ok());
        let json = ok.to_json();
        assert_eq!(json["type"], 3);
        assert_eq!(json["options"][0]["type"], 4);
        assert_eq!(json["options"][0]["choices"][0]["value"], 6);

        let h5_with_options = Command::new("web", CommandType::H5)
            .option(CommandOption::new("x", CommandOptionType::String));
        assert!(h5_with_options.validate().is_err());

        let mismatched = Command::new("roll", CommandType::ApplicationCommand)
            .option(CommandOption::new("sides", CommandOptionType::Integer).choice("six", "6"));
        assert!(mismatched.validate().is_err());
    }
}
