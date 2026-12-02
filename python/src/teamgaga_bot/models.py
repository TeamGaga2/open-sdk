"""Request and response types for the Bot APIs."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from enum import Enum, IntEnum
from typing import Any, TypeAlias

from . import _imaging
from . import _parse as p
from .ids import BotId, ChannelId, CommunityId, MessageId, PostId, RoleId, TopicId, UserId

__all__ = [
    "Attachment",
    "BatchSendResult",
    "Bot",
    "Channel",
    "ChannelMessage",
    "ChannelType",
    "Command",
    "CommandChoice",
    "CommandOption",
    "CommandOptionType",
    "CommandType",
    "Community",
    "CreatedChannel",
    "CreatedPost",
    "DisplayMode",
    "InviteCodeState",
    "InviteCodeStatus",
    "MessageType",
    "Role",
    "SentMessage",
    "Topic",
    "UploadedImage",
    "User",
    "UserCard",
    "UserCardImage",
    "UserCardLine",
    "VisibleLevel",
]


def _id(value: Any) -> Any:
    return p.id_value(value)


def _opt_id(data: Mapping[str, Any], key: str) -> Any:
    value = data.get(key)
    try:
        return p.opt_id_value(value)
    except p.ParseError as err:
        raise p.ParseError(f"field `{key}`: {err}") from None


# ---------------------------------------------------------------------------
# Bot
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Bot:
    """The bot's own profile."""

    bot_id: BotId
    """Bot ID. Also the application ID (used when installing slash commands)."""
    name: str
    """Name."""
    permissions: int
    """Permission value (a bit mask)."""
    username: str | None = None
    """TeamGaGa short ID."""
    bot_type: int = 0
    """Type: 0 tool, 1 game, 2 media."""
    avatar: str | None = None
    """Avatar."""
    privacy_mode: int = 0
    """Which messages to receive: 0 direct messages plus mentions, 1 everything."""
    created_at: int = 0
    """Creation time (Unix seconds)."""
    terms_of_service: str | None = None
    """Terms of service URL."""
    privacy_policy: str | None = None
    """Privacy policy URL."""

    @classmethod
    def from_json(cls, raw: Any) -> Bot:
        d = p.as_dict(raw, "bot")
        return cls(
            bot_id=p.required(d, "bot_id", _id),
            name=p.required(d, "name", p.str_value),
            permissions=p.required(d, "permissions", p.permissions_value),
            username=p.optional(d, "username", p.str_value),
            bot_type=p.default(d, "type", p.int_value, 0),
            avatar=p.optional(d, "avatar", p.str_value),
            privacy_mode=p.default(d, "privacy_mode", p.int_value, 0),
            created_at=p.default(d, "created_at", p.int_value, 0),
            terms_of_service=p.optional(d, "terms_of_service", p.str_value),
            privacy_policy=p.optional(d, "privacy_policy", p.str_value),
        )


# ---------------------------------------------------------------------------
# Community, channel, and role
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Community:
    """Basic community information."""

    community_id: CommunityId
    """Community ID."""
    owner_id: UserId
    """Community owner."""
    name: str
    """Name."""
    icon: str = ""
    """Icon."""
    banner_image: str | None = None
    """Banner image."""
    description: str = ""
    """Description."""
    private: bool = False
    """Whether this is a private community."""
    nickname: str | None = None
    """The bot's nickname in this community."""

    @classmethod
    def from_json(cls, raw: Any) -> Community:
        d = p.as_dict(raw, "community")
        return cls(
            community_id=p.required(d, "community_id", _id),
            owner_id=p.required(d, "owner_id", _id),
            name=p.required(d, "name", p.str_value),
            icon=p.default(d, "icon", p.str_value, ""),
            banner_image=p.optional(d, "banner_image", p.str_value),
            description=p.default(d, "description", p.str_value, ""),
            private=p.default(d, "private", p.bool_value, False),
            nickname=p.optional(d, "nickname", p.str_value),
        )


class ChannelType(IntEnum):
    """Common channel types.

    :attr:`Channel.channel_type` keeps the raw number, so a value not listed here is still an
    ``int`` and compares with these members.
    """

    TEXT = 0
    """Text channel."""
    LINK = 13
    """Link channel."""
    CATEGORY = 127
    """Category."""


@dataclass(frozen=True)
class Channel:
    """A channel."""

    channel_id: ChannelId
    """Channel ID."""
    community_id: CommunityId
    """The community it belongs to."""
    parent_id: ChannelId
    """The category it belongs to. A category is also a channel. 0 means no category."""
    name: str
    """Name."""
    channel_type: int
    """Channel type. Compare with :class:`ChannelType`."""
    position: int = 0
    """Sort position."""
    description: str = ""
    """Description."""
    private: bool | None = None
    """Whether this is a private channel."""
    link: str | None = None
    """Destination link of a link channel."""

    @classmethod
    def from_json(cls, raw: Any) -> Channel:
        d = p.as_dict(raw, "channel")
        return cls(
            channel_id=p.required(d, "channel_id", _id),
            community_id=p.required(d, "community_id", _id),
            parent_id=p.required(d, "parent_id", _id),
            name=p.required(d, "name", p.str_value),
            channel_type=p.required(d, "type", p.int_value),
            position=p.default(d, "position", p.int_value, 0),
            description=p.default(d, "description", p.str_value, ""),
            private=p.optional(d, "private", p.bool_value),
            link=p.optional(d, "link", p.str_value),
        )


@dataclass(frozen=True)
class Role:
    """A role."""

    community_id: CommunityId
    """The community it belongs to."""
    role_id: RoleId
    """Role ID."""
    name: str
    """Name."""
    permissions: int
    """Permission value (a bit mask)."""
    color: int = 0
    """Color (RGB)."""
    visible: bool = False
    """Whether it is shown separately in the member list."""
    role_type: int = 0
    """Role type."""
    mentionable: bool = False
    """Whether it can be mentioned."""
    position: int = 0
    """Sort position."""

    @classmethod
    def from_json(cls, raw: Any) -> Role:
        d = p.as_dict(raw, "role")
        return cls(
            community_id=p.required(d, "community_id", _id),
            role_id=p.required(d, "role_id", _id),
            name=p.required(d, "name", p.str_value),
            permissions=p.required(d, "permissions", p.permissions_value),
            color=p.default(d, "color", p.int_value, 0),
            visible=p.default(d, "visible", p.bool_value, False),
            role_type=p.default(d, "type", p.int_value, 0),
            mentionable=p.default(d, "mentionable", p.bool_value, False),
            position=p.default(d, "position", p.int_value, 0),
        )


@dataclass(frozen=True)
class User:
    """A user. Comes from a user profile, the community member list, or a role member list."""

    user_id: UserId
    """User ID."""
    username: str
    """Username."""
    nickname: str
    """Personal nickname."""
    avatar: str | None = None
    """Avatar."""
    registered_at: int | None = None
    """**Account registration time** (Unix seconds), not the time the user joined the community.

    Join time is :attr:`community_joined_at`.
    """
    role_ids: list[RoleId] | None = None
    """Roles the user holds in the community."""
    community_nickname: str | None = None
    """Community nickname."""
    community_joined_at: int | None = None
    """Time the user joined the community (Unix seconds).

    Present only when the query includes a community and the user is a member.
    """
    is_bot: bool | None = None
    """Whether this is a bot."""

    @classmethod
    def from_json(cls, raw: Any) -> User:
        d = p.as_dict(raw, "user")
        role_ids = p.optional(d, "role_ids", lambda v: [_id(x) for x in p.as_list(v, "role_ids")])
        return cls(
            user_id=p.required(d, "user_id", _id),
            username=p.required(d, "username", p.str_value),
            nickname=p.required(d, "nickname", p.str_value),
            avatar=p.optional(d, "avatar", p.str_value),
            registered_at=p.optional(d, "joined_at", p.int_value),
            role_ids=role_ids,
            community_nickname=p.optional(d, "community_nickname", p.str_value),
            community_joined_at=p.optional(d, "community_joined_at", p.int_value),
            is_bot=p.optional(d, "bot", p.flag_value),
        )


class InviteCodeState(str, Enum):
    """Invite-code state. A state the SDK does not recognize is kept as a plain ``str``."""

    VALID = "valid"
    """Valid."""
    EXPIRED = "expired"
    """Expired, or its use count is exhausted."""
    INVALID = "invalid"
    """Invalid: it does not exist, was replaced by a refresh, invites are paused, or it is not
    a code for a community this bot is in."""


@dataclass(frozen=True)
class InviteCodeStatus:
    """Result of looking up an invite code."""

    status: InviteCodeState | str
    """State. An unrecognized state is kept as the raw string."""
    community_id: CommunityId | None = None
    """The community the invite code belongs to."""
    inviter_id: UserId | None = None
    """The inviter."""
    expires_at: int | None = None
    """Expiry time (Unix seconds). ``None`` when it never expires."""

    @classmethod
    def from_json(cls, raw: Any) -> InviteCodeStatus:
        d = p.as_dict(raw, "invite code status")
        status_raw = p.required(d, "status", p.str_value)
        status: InviteCodeState | str
        try:
            status = InviteCodeState(status_raw)
        except ValueError:
            status = status_raw
        return cls(
            status=status,
            community_id=_opt_id(d, "community_id"),
            inviter_id=_opt_id(d, "inviter_id"),
            expires_at=p.optional(d, "expires_at", p.int_value),
        )


@dataclass(frozen=True)
class CreatedChannel:
    """A newly created channel."""

    channel_id: ChannelId
    """ID of the new channel."""


# ---------------------------------------------------------------------------
# Messages
# ---------------------------------------------------------------------------


class MessageType(IntEnum):
    """Common message types.

    :attr:`ChannelMessage.message_type` keeps the raw number, so a value not listed here is still
    an ``int``.
    """

    TEXT = 0
    """Text message (the default)."""
    RICH_TEXT = 7
    """Rich-text message. The body is a JSON string. A Markdown message is this type once sent."""
    SIGN_IN = 15
    """Check-in message."""
    ACTIVITY_TASK = 18
    """Activity-task card. The body is the card JSON."""


@dataclass(frozen=True)
class ChannelMessage:
    """A channel message looked up by ID. Retracted and deleted messages are not returned."""

    message_id: MessageId
    """Message ID."""
    channel_id: ChannelId
    """The channel it is in."""
    author_id: UserId
    """The sender."""
    message_type: int
    """Message type. Compare with :class:`MessageType`."""
    community_id: CommunityId | None = None
    """The community it is in. ``None`` for a direct message."""
    content: str = ""
    """The body. A JSON string for a rich-text message."""
    is_updated: bool = False
    """Whether it has been edited."""

    @classmethod
    def from_json(cls, raw: Any) -> ChannelMessage:
        d = p.as_dict(raw, "message")
        return cls(
            message_id=p.required(d, "message_id", _id),
            channel_id=p.required(d, "channel_id", _id),
            author_id=p.required(d, "author_id", _id),
            message_type=p.required(d, "type", p.int_value),
            community_id=_opt_id(d, "community_id"),
            content=p.default(d, "content", p.str_value, ""),
            is_updated=p.default(d, "is_updated", p.bool_value, False),
        )


@dataclass(frozen=True)
class SentMessage:
    """A message that was sent."""

    message_id: MessageId
    """ID of the new message."""


@dataclass(frozen=True)
class BatchSendResult:
    """Result of a batch send."""

    failed_channel_ids: list[ChannelId]
    """Channels that failed to send. Empty means every channel succeeded.

    The server does not return a per-channel reason.
    """


@dataclass(frozen=True)
class Attachment:
    """An attachment on a message or a post.

    For an image, build it with :meth:`from_image_bytes` or
    :meth:`Client.attachment_from_url <teamgaga_bot.client.Client.attachment_from_url>`, which
    fill in the size, MIME type, dimensions, and blur hash.
    """

    filename: str
    """File name."""
    url: str
    """File URL."""
    size: int
    """File size, in bytes."""
    content_type: str | None = None
    """MIME type."""
    width: int | None = None
    """Width of an image or video."""
    height: int | None = None
    """Height of an image or video."""
    thumbnail: str | None = None
    """Thumbnail URL."""
    duration_secs: float | None = None
    """Duration of audio or video, in seconds."""
    blur_hash: str | None = None
    """Blur hash of an image: a blurred preview shown while the image loads."""

    @classmethod
    def from_image_bytes(cls, url: str, data: bytes) -> Attachment:
        """Build an attachment for an image whose bytes you already have, such as one you just
        uploaded with :meth:`Client.upload_image <teamgaga_bot.client.Client.upload_image>`.

        ``url`` is where the image is hosted. It is not downloaded. The size, MIME type,
        dimensions, and blur hash are computed from ``data``. The file name is the last path
        segment of ``url``, or ``image.<ext>`` when the URL has none.

        Only JPEG, PNG, and WebP are supported, up to 5 MB. This decodes the whole image, so in
        async code call it through ``asyncio.to_thread`` when the image is large.

        Raises:
            ImageError: The image is too large, not a supported format, or damaged.
        """
        info = _imaging.inspect(data)
        return cls(
            filename=_imaging.filename_for(url, info.format),
            url=url,
            size=len(data),
            content_type=info.format.content_type,
            width=info.width,
            height=info.height,
            blur_hash=info.blur_hash,
        )

    def to_json(self) -> dict[str, Any]:
        body: dict[str, Any] = {"filename": self.filename, "url": self.url, "size": self.size}
        for key in ("content_type", "width", "height", "thumbnail", "duration_secs", "blur_hash"):
            value = getattr(self, key)
            if value is not None:
                body[key] = value
        return body

    @classmethod
    def from_json(cls, raw: Any) -> Attachment:
        d = p.as_dict(raw, "attachment")
        return cls(
            filename=p.required(d, "filename", p.str_value),
            url=p.required(d, "url", p.str_value),
            size=p.required(d, "size", p.int_value),
            content_type=p.optional(d, "content_type", p.str_value),
            width=p.optional(d, "width", p.int_value),
            height=p.optional(d, "height", p.int_value),
            thumbnail=p.optional(d, "thumbnail", p.str_value),
            duration_secs=p.optional(d, "duration_secs", p.float_value),
            blur_hash=p.optional(d, "blur_hash", p.str_value),
        )


# ---------------------------------------------------------------------------
# Images, circles, and posts
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class UploadedImage:
    """An image stored by :meth:`Client.upload_image <teamgaga_bot.client.Client.upload_image>`."""

    url: str
    """URL of the image at its origin storage."""
    cloudfront_url: str | None = None
    """CDN URL of the image. ``None`` when the platform has no CDN configured."""
    path: str = ""
    """Storage path of the image."""
    md5: str = ""
    """MD5 of the uploaded bytes, in lowercase hex."""

    @property
    def best_url(self) -> str:
        """The URL to put in an attachment: the CDN URL when there is one, otherwise ``url``."""
        return self.cloudfront_url or self.url

    @classmethod
    def from_json(cls, raw: Any) -> UploadedImage:
        d = p.as_dict(raw, "uploaded image")
        return cls(
            url=p.required(d, "url", p.str_value),
            cloudfront_url=p.optional(d, "cloudfront_url", p.str_value),
            path=p.default(d, "path", p.str_value, ""),
            md5=p.default(d, "md5", p.str_value, ""),
        )


@dataclass(frozen=True)
class Topic:
    """A topic in a circle."""

    topic_id: TopicId
    """Topic ID."""
    name: str = ""
    """Name."""
    post_number: int = 0
    """Number of posts filed under the topic."""
    post_pv_number: int = 0
    """Total views of those posts."""
    post_like_number: int = 0
    """Total likes of those posts."""
    position: int = 0
    """Sort position within the circle."""

    @classmethod
    def from_json(cls, raw: Any) -> Topic:
        d = p.as_dict(raw, "topic")
        return cls(
            topic_id=p.required(d, "topic_id", _id),
            name=p.default(d, "name", p.str_value, ""),
            post_number=p.default(d, "post_number", p.int_value, 0),
            post_pv_number=p.default(d, "post_pv_number", p.int_value, 0),
            post_like_number=p.default(d, "post_like_number", p.int_value, 0),
            position=p.default(d, "position", p.int_value, 0),
        )


@dataclass(frozen=True)
class CreatedPost:
    """A newly published post."""

    post_id: PostId
    """ID of the new post."""
    community_id: CommunityId
    """The community the circle belongs to."""
    channel_id: ChannelId
    """The circle. A circle ID is a channel ID."""
    topic_id: TopicId | None = None
    """The topic the post was filed under."""

    @classmethod
    def from_json(cls, raw: Any) -> CreatedPost:
        d = p.as_dict(raw, "post")
        return cls(
            post_id=p.required(d, "post_id", _id),
            community_id=p.required(d, "community_id", _id),
            channel_id=p.required(d, "channel_id", _id),
            topic_id=_opt_id(d, "topic_id"),
        )


# ---------------------------------------------------------------------------
# User cards
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class UserCardImage:
    """An image on a user card."""

    url: str
    """URL."""
    file_name: str
    """File name."""
    content_type: str
    """MIME type."""
    size: int
    """Size, in bytes."""
    width: int
    """Width."""
    height: int
    """Height."""

    def to_json(self) -> dict[str, Any]:
        return {
            "file_name": self.file_name,
            "size": self.size,
            "url": self.url,
            "width": self.width,
            "height": self.height,
            "content_type": self.content_type,
        }


@dataclass(frozen=True)
class UserCardLine:
    """An extra information line on a user card."""

    upper: str
    """Upper line."""
    lower: str
    """Lower line."""


@dataclass(frozen=True)
class UserCard:
    """A user card: third-party information shown on a user's profile.

    At most 5 per user per community.
    """

    upper: str
    """First line of the primary information."""
    lower: str | None = None
    """Second line of the primary information."""
    image: UserCardImage | None = None
    """The image on the primary information."""
    secondary: Sequence[UserCardLine] = ()
    """Extra information lines."""

    def to_json(self) -> dict[str, Any]:
        primary: dict[str, Any] = {"upper": self.upper}
        if self.lower is not None:
            primary["lower"] = self.lower
        if self.image is not None:
            primary["image"] = self.image.to_json()
        return {
            "primary": primary,
            "secondary": [{"upper": line.upper, "lower": line.lower} for line in self.secondary],
        }


# ---------------------------------------------------------------------------
# Slash commands
# ---------------------------------------------------------------------------


class CommandType(IntEnum):
    """How a command interacts."""

    MINI_PROGRAM = 0
    """Open a mini program."""
    H5 = 1
    """Open an H5 page."""
    APPLICATION_COMMAND = 3
    """An application command: when a user runs it, the bot receives an ``InteractionCreate``
    event on the push connection."""


class VisibleLevel(IntEnum):
    """Who can see the command."""

    ALL = 0
    """Visible to everyone (the default)."""
    DIRECT_MESSAGE = 1
    """Visible in direct messages."""
    COMMUNITY_MANAGER = 2
    """Visible to community managers."""
    COMMUNITY = 3
    """Visible in the community."""


class DisplayMode(IntEnum):
    """Where the command is displayed."""

    NORMAL = 0
    """Shown in the command list (the default)."""
    COMMONLY = 1
    """Shown on the app's public profile page."""


class CommandOptionType(IntEnum):
    """The value type of a command option."""

    STRING = 3
    """A string."""
    INTEGER = 4
    """An integer."""
    BOOLEAN = 5
    """A boolean."""


CommandOptionValue: TypeAlias = str | int | bool


@dataclass(frozen=True)
class CommandChoice:
    """A preset value for a command option."""

    name: str
    """Display name."""
    value: CommandOptionValue
    """The value. Its type must match the option type."""

    def matches(self, option_type: CommandOptionType) -> bool:
        # bool is a subclass of int, so check it first.
        if isinstance(self.value, bool):
            return option_type is CommandOptionType.BOOLEAN
        if isinstance(self.value, int):
            return option_type is CommandOptionType.INTEGER
        return isinstance(self.value, str) and option_type is CommandOptionType.STRING


@dataclass(frozen=True)
class CommandOption:
    """A command option."""

    name: str
    """Option name."""
    option_type: CommandOptionType
    """Value type."""
    description: str | None = None
    """Description."""
    required: bool = False
    """Whether it is required."""
    choices: Sequence[CommandChoice] = ()
    """Preset values. Each value's type must match :attr:`option_type`."""

    def to_json(self) -> dict[str, Any]:
        body: dict[str, Any] = {
            "name": self.name,
            "description": self.description,
            "type": int(self.option_type),
            "required": self.required,
        }
        if self.choices:
            body["choices"] = [{"name": c.name, "value": c.value} for c in self.choices]
        return body


@dataclass(frozen=True)
class Command:
    """A slash-command definition, used to install and update commands.

    >>> Command(
    ...     "roll",
    ...     CommandType.APPLICATION_COMMAND,
    ...     description="Roll a die",
    ...     options=[CommandOption("sides", CommandOptionType.INTEGER, required=True)],
    ... ).name
    'roll'
    """

    name: str
    """Command name. Must be unique within one bot."""
    command_type: CommandType
    """How the command interacts."""
    description: str | None = None
    """Description."""
    command_id: int | None = None
    """ID of an existing command. Including it when installing keeps that command; omitting it
    creates a new one."""
    visible_level: VisibleLevel = VisibleLevel.ALL
    """Who can see it."""
    display_mode: DisplayMode | None = None
    """Where it is displayed."""
    pin: int | None = None
    """Pin timestamp (Unix seconds), used for sorting."""
    content: Any = None
    """Command content, for example the URL of a mini program or an H5 page. The shape depends
    on the command type."""
    options: Sequence[CommandOption] = field(default=())
    """Options. Only :attr:`CommandType.APPLICATION_COMMAND` may have options."""

    def validate(self) -> str | None:
        """Local validation, using the same rules as the server. Returns the problem, if any."""
        if not self.name.strip():
            return "command name must not be empty"
        if self.options and self.command_type is not CommandType.APPLICATION_COMMAND:
            return f"command `{self.name}`: only APPLICATION_COMMAND commands may have options"
        for option in self.options:
            for choice in option.choices:
                if not choice.matches(option.option_type):
                    return (
                        f"command `{self.name}` option `{option.name}`: "
                        f"choice `{choice.name}` does not match the option type"
                    )
        return None

    def to_json(self, command_id: int | None = None) -> dict[str, Any]:
        body: dict[str, Any] = {
            "name": self.name,
            "description": self.description,
            "visible_level": int(self.visible_level),
            "type": int(self.command_type),
        }
        effective_id = command_id if command_id is not None else self.command_id
        if effective_id is not None:
            body["command_id"] = str(effective_id)
        if self.display_mode is not None:
            body["display_mode"] = int(self.display_mode)
        if self.pin is not None:
            body["pin"] = self.pin
        if self.content is not None:
            body["content"] = self.content
        if self.options:
            body["options"] = [option.to_json() for option in self.options]
        return body
