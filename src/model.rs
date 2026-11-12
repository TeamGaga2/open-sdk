//! 接口的请求与响应类型。只包含对外字段。

use serde::{Deserialize, Deserializer, Serialize};

use crate::id::{BotId, ChannelId, CommandId, CommunityId, MessageId, RoleId, UserId};

// ---------------------------------------------------------------------------
// Bot
// ---------------------------------------------------------------------------

/// Bot 自身信息。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Bot {
    /// Bot ID，同时也是应用 ID（安装斜杠命令时用到）。
    pub bot_id: BotId,
    /// 名称。
    pub name: String,
    /// TeamGaGa 短 ID。
    #[serde(default)]
    pub username: Option<String>,
    /// 权限值（位掩码）。
    #[serde(deserialize_with = "u64_from_string_or_number")]
    pub permissions: u64,
    /// 类型：0 工具、1 游戏、2 影音。
    #[serde(rename = "type", default)]
    pub bot_type: i8,
    /// 头像。
    #[serde(default)]
    pub avatar: Option<String>,
    /// 接收消息范围：0 私聊 + @，1 全量。
    #[serde(default)]
    pub privacy_mode: i8,
    /// 创建时间（Unix 秒）。
    #[serde(default)]
    pub created_at: i64,
    /// 服务条款链接。
    #[serde(default)]
    pub terms_of_service: Option<String>,
    /// 隐私政策链接。
    #[serde(default)]
    pub privacy_policy: Option<String>,
}

// ---------------------------------------------------------------------------
// 社区、频道、身份组
// ---------------------------------------------------------------------------

/// 社区基本信息。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Community {
    /// 社区 ID。
    pub community_id: CommunityId,
    /// 社区主。
    pub owner_id: UserId,
    /// 名称。
    pub name: String,
    /// 图标。
    #[serde(default)]
    pub icon: String,
    /// 横幅图。
    #[serde(default)]
    pub banner_image: Option<String>,
    /// 简介。
    #[serde(default)]
    pub description: String,
    /// 是否私密社区。
    #[serde(default)]
    pub private: bool,
    /// Bot 在该社区的昵称。
    #[serde(default)]
    pub nickname: Option<String>,
}

/// 频道类型。保留原始数值，常用取值见关联常量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChannelType(pub i8);

impl ChannelType {
    /// 文字频道。
    pub const TEXT: Self = Self(0);
    /// 链接频道。
    pub const LINK: Self = Self(13);
    /// 分类。
    pub const CATEGORY: Self = Self(i8::MAX);
}

/// 频道。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Channel {
    /// 频道 ID。
    pub channel_id: ChannelId,
    /// 所属社区。
    pub community_id: CommunityId,
    /// 所属分类。分类也是一种频道；不在任何分类下时为 0。
    pub parent_id: ChannelId,
    /// 名称。
    pub name: String,
    /// 排序位置。
    #[serde(default)]
    pub position: i32,
    /// 频道类型。
    #[serde(rename = "type")]
    pub channel_type: ChannelType,
    /// 描述。
    #[serde(default)]
    pub description: String,
    /// 是否私密频道。
    #[serde(default)]
    pub private: Option<bool>,
    /// 链接频道的跳转链接。
    #[serde(default)]
    pub link: Option<String>,
}

/// 身份组。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Role {
    /// 所属社区。
    pub community_id: CommunityId,
    /// 身份组 ID。
    pub role_id: RoleId,
    /// 名称。
    pub name: String,
    /// 颜色（RGB）。
    #[serde(default)]
    pub color: u32,
    /// 是否在成员列表单独展示。
    #[serde(default)]
    pub visible: bool,
    /// 身份组类型。
    #[serde(rename = "type", default)]
    pub role_type: i8,
    /// 是否可被提及。
    #[serde(default)]
    pub mentionable: bool,
    /// 权限值（位掩码）。
    #[serde(deserialize_with = "u64_from_string_or_number")]
    pub permissions: u64,
    /// 排序位置。
    #[serde(default)]
    pub position: i32,
}

/// 用户。来自用户信息、社区成员列表、身份组成员列表。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct User {
    /// 用户 ID。
    pub user_id: UserId,
    /// 用户名。
    pub username: String,
    /// 个人昵称。
    pub nickname: String,
    /// 头像。
    #[serde(default)]
    pub avatar: Option<String>,
    /// **账号注册时间**（Unix 秒），不是入群时间。入群时间见 `community_joined_at`。
    #[serde(rename = "joined_at", default)]
    pub registered_at: Option<i64>,
    /// 在社区内拥有的身份组。
    #[serde(default)]
    pub role_ids: Option<Vec<RoleId>>,
    /// 社区昵称。
    #[serde(default)]
    pub community_nickname: Option<String>,
    /// 入群时间（Unix 秒）。只有带社区查询、且该用户是社区成员时才有。
    #[serde(default)]
    pub community_joined_at: Option<i64>,
    /// 是否是 Bot。
    #[serde(rename = "bot", default, deserialize_with = "bool_from_flag")]
    pub is_bot: Option<bool>,
}

/// 邀请码状态。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InviteCodeState {
    /// 有效。
    Valid,
    /// 已过期或次数用完。
    Expired,
    /// 无效：不存在、已被刷新替换、暂停邀请，或不是本 Bot 所在社区的码。
    Invalid,
    /// SDK 不认识的状态，保留原始值。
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

/// 邀请码查询结果。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct InviteCodeStatus {
    /// 状态。
    pub status: InviteCodeState,
    /// 邀请码所属社区。
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// 邀请人。
    #[serde(default)]
    pub inviter_id: Option<UserId>,
    /// 过期时间（Unix 秒）。永久有效时为 `None`。
    #[serde(default)]
    pub expires_at: Option<i64>,
}

// ---------------------------------------------------------------------------
// 消息
// ---------------------------------------------------------------------------

/// 消息类型。保留原始数值，常用取值见关联常量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MessageType(pub i8);

impl MessageType {
    /// 文本消息（缺省）。
    pub const TEXT: Self = Self(0);
    /// 富文本消息，正文为 JSON 字符串。Markdown 消息发出后也是这个类型。
    pub const RICH_TEXT: Self = Self(7);
    /// 签到消息。
    pub const SIGN_IN: Self = Self(15);
    /// 活动任务卡片，正文为卡片 JSON。
    pub const ACTIVITY_TASK: Self = Self(18);
}

/// 按 ID 查询到的频道消息。撤回、删除的消息不会返回。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct ChannelMessage {
    /// 消息 ID。
    pub message_id: MessageId,
    /// 所在频道。
    pub channel_id: ChannelId,
    /// 所在社区。私聊消息为 `None`。
    #[serde(default)]
    pub community_id: Option<CommunityId>,
    /// 发送者。
    pub author_id: UserId,
    /// 消息类型。
    #[serde(rename = "type")]
    pub message_type: MessageType,
    /// 正文。富文本消息为 JSON 字符串。
    #[serde(default)]
    pub content: String,
    /// 是否被编辑过。
    #[serde(default)]
    pub is_updated: bool,
}

/// 消息附件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Attachment {
    /// 文件名。
    pub filename: String,
    /// 文件地址。
    pub url: String,
    /// 文件大小（字节）。
    pub size: u32,
    /// MIME 类型。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// 图片、视频宽度。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// 图片、视频高度。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// 缩略图地址。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// 音视频时长（秒）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<f32>,
}

impl Attachment {
    /// 创建附件，可选字段用链式方法设置。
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
        }
    }

    /// MIME 类型。
    pub fn content_type(mut self, value: impl Into<String>) -> Self {
        self.content_type = Some(value.into());
        self
    }

    /// 宽高。
    pub fn dimensions(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// 缩略图地址。
    pub fn thumbnail(mut self, value: impl Into<String>) -> Self {
        self.thumbnail = Some(value.into());
        self
    }

    /// 音视频时长（秒）。
    pub fn duration_secs(mut self, value: f32) -> Self {
        self.duration_secs = Some(value);
        self
    }
}

// ---------------------------------------------------------------------------
// 用户卡片
// ---------------------------------------------------------------------------

/// 用户卡片：展示在用户资料上的第三方信息，每个用户在每个社区最多 5 张。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCard {
    /// 主信息。
    pub primary: UserCardPrimary,
    /// 附加信息行。
    pub secondary: Vec<UserCardLine>,
}

impl UserCard {
    /// 创建卡片，`upper` 为主信息的第一行。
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

    /// 主信息的第二行。
    pub fn lower(mut self, lower: impl Into<String>) -> Self {
        self.primary.lower = Some(lower.into());
        self
    }

    /// 主信息的图片。
    pub fn image(mut self, image: UserCardImage) -> Self {
        self.primary.image = Some(image);
        self
    }

    /// 追加一行附加信息。
    pub fn secondary(mut self, upper: impl Into<String>, lower: impl Into<String>) -> Self {
        self.secondary.push(UserCardLine {
            upper: upper.into(),
            lower: lower.into(),
        });
        self
    }
}

/// 用户卡片的主信息。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardPrimary {
    /// 第一行。
    pub upper: String,
    /// 第二行。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lower: Option<String>,
    /// 图片。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<UserCardImage>,
}

/// 用户卡片的附加信息行。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardLine {
    /// 上行。
    pub upper: String,
    /// 下行。
    pub lower: String,
}

/// 用户卡片图片。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct UserCardImage {
    /// 文件名。
    pub file_name: String,
    /// 大小（字节）。
    pub size: u64,
    /// 地址。
    pub url: String,
    /// 宽度。
    pub width: u64,
    /// 高度。
    pub height: u64,
    /// MIME 类型。
    pub content_type: String,
}

impl UserCardImage {
    /// 创建卡片图片。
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
// 斜杠命令
// ---------------------------------------------------------------------------

/// 命令的交互类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommandType {
    /// 打开小程序。
    MiniProgram,
    /// 打开 H5 页面。
    H5,
    /// 命令调用：用户触发后 Bot 通过推送连接收到 `InteractionCreate` 事件。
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

/// 命令的可见范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum VisibleLevel {
    /// 全部可见（缺省）。
    #[default]
    All,
    /// 私聊可见。
    DirectMessage,
    /// 社区管理员可见。
    CommunityManager,
    /// 社区可见。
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

/// 命令的展示位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum DisplayMode {
    /// 显示在命令集中（缺省）。
    #[default]
    Normal,
    /// 展示在应用客态页面上。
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

/// 命令选项的取值类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommandOptionType {
    /// 字符串。
    String,
    /// 整数。
    Integer,
    /// 布尔。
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

/// 命令选项的预设值。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CommandOptionValue {
    /// 字符串。
    String(String),
    /// 整数。
    Integer(i64),
    /// 布尔。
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

/// 命令选项。
#[derive(Debug, Clone, PartialEq)]
pub struct CommandOption {
    name: String,
    description: Option<String>,
    option_type: CommandOptionType,
    required: bool,
    choices: Vec<(String, CommandOptionValue)>,
}

impl CommandOption {
    /// 创建选项。
    pub fn new(name: impl Into<String>, option_type: CommandOptionType) -> Self {
        Self {
            name: name.into(),
            description: None,
            option_type,
            required: false,
            choices: Vec::new(),
        }
    }

    /// 描述。
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// 是否必填，缺省为 `false`。
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// 追加一个预设值。预设值的类型必须与选项类型一致。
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

/// 斜杠命令的定义，用于安装和修改命令。
///
/// ```
/// use teamgaga_bot::model::{Command, CommandOption, CommandOptionType, CommandType};
///
/// let command = Command::new("roll", CommandType::ApplicationCommand)
///     .description("掷骰子")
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
    /// 创建命令。命令名在同一个 Bot 内必须唯一。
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

    /// 已有命令的 ID。安装命令时带上 ID 表示保留原命令，不带表示新增。
    pub fn command_id(mut self, id: impl Into<CommandId>) -> Self {
        self.command_id = Some(id.into());
        self
    }

    /// 简介。
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// 可见范围，缺省为全部可见。
    pub fn visible_level(mut self, level: VisibleLevel) -> Self {
        self.visible_level = level;
        self
    }

    /// 展示位置。
    pub fn display_mode(mut self, mode: DisplayMode) -> Self {
        self.display_mode = Some(mode);
        self
    }

    /// 置顶时间戳（Unix 秒），用于排序。
    pub fn pin(mut self, timestamp: i64) -> Self {
        self.pin = Some(timestamp);
        self
    }

    /// 命令内容，例如小程序、H5 的访问链接。结构由命令类型决定。
    pub fn content(mut self, content: serde_json::Value) -> Self {
        self.content = Some(content);
        self
    }

    /// 追加一个选项。只有 [`CommandType::ApplicationCommand`] 可以带选项。
    pub fn option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }

    /// 本地校验，规则与服务端一致。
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
// serde 辅助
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
        // 权限值以 i64 存储，最高位被置上时会是负数，按位转换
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
