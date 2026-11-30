"""Bot SDK for the TeamGaGa open platform.

Maps each Bot API to an async method, and provides a push connection that receives messages
and events. All you need is a Bot Token::

    import asyncio
    from teamgaga_bot import Client

    async def main() -> None:
        async with Client("your-bot-token") as client:
            await client.send_message(channel_id=123, content="hello from teamgaga-bot")

    asyncio.run(main())

- Configuration: :class:`Config`
- API overview: methods on :class:`Client`
- Error handling: :class:`SdkError` and its subclasses in :mod:`teamgaga_bot.errors`
- Receiving messages: :mod:`teamgaga_bot.push`

The SDK covers only Bot APIs authenticated with a Bot Token. It does not include the
developer console, OAuth, or internal APIs. The SDK does not retry any request. See
:attr:`SdkError.retryable`.
"""

from ._version import __version__
from .client import (
    MAX_BATCH_CHANNELS,
    MAX_COMMANDS,
    MAX_CONTENT_CHARS,
    MAX_MARKDOWN_CHARS,
    MAX_MESSAGE_SLOTS,
    MAX_ROLE_MEMBERS_PAGE,
    Client,
)
from .config import (
    DEFAULT_BASE_URL,
    DEFAULT_CONNECT_TIMEOUT,
    DEFAULT_TIMEOUT,
    ENV_BASE_URL,
    ENV_TOKEN,
    Config,
    ConfigError,
    Token,
)
from .errors import (
    AppDisabledError,
    BuildError,
    DecodeError,
    HttpStatusError,
    NetworkError,
    RateLimitedError,
    RequestTimeoutError,
    SdkError,
    ServiceError,
    ServiceErrorKind,
    UnauthorizedError,
)
from .ids import BotId, ChannelId, CommandId, CommunityId, MessageId, RoleId, UserId
from .models import (
    Attachment,
    BatchSendResult,
    Bot,
    Channel,
    ChannelMessage,
    ChannelType,
    Command,
    CommandChoice,
    CommandOption,
    CommandOptionType,
    CommandType,
    Community,
    CreatedChannel,
    DisplayMode,
    InviteCodeState,
    InviteCodeStatus,
    MessageType,
    Role,
    SentMessage,
    User,
    UserCard,
    UserCardImage,
    UserCardLine,
    VisibleLevel,
)
from .push import PushError, PushErrorKind, PushFilter, PushStream

__all__ = [
    "DEFAULT_BASE_URL",
    "DEFAULT_CONNECT_TIMEOUT",
    "DEFAULT_TIMEOUT",
    "ENV_BASE_URL",
    "ENV_TOKEN",
    "MAX_BATCH_CHANNELS",
    "MAX_COMMANDS",
    "MAX_CONTENT_CHARS",
    "MAX_MARKDOWN_CHARS",
    "MAX_MESSAGE_SLOTS",
    "MAX_ROLE_MEMBERS_PAGE",
    "AppDisabledError",
    "Attachment",
    "BatchSendResult",
    "Bot",
    "BotId",
    "BuildError",
    "Channel",
    "ChannelId",
    "ChannelMessage",
    "ChannelType",
    "Client",
    "Command",
    "CommandChoice",
    "CommandId",
    "CommandOption",
    "CommandOptionType",
    "CommandType",
    "Community",
    "CommunityId",
    "Config",
    "ConfigError",
    "CreatedChannel",
    "DecodeError",
    "DisplayMode",
    "HttpStatusError",
    "InviteCodeState",
    "InviteCodeStatus",
    "MessageId",
    "MessageType",
    "NetworkError",
    "PushError",
    "PushErrorKind",
    "PushFilter",
    "PushStream",
    "RateLimitedError",
    "RequestTimeoutError",
    "Role",
    "RoleId",
    "SdkError",
    "SentMessage",
    "ServiceError",
    "ServiceErrorKind",
    "Token",
    "UnauthorizedError",
    "User",
    "UserCard",
    "UserCardImage",
    "UserCardLine",
    "UserId",
    "VisibleLevel",
    "__version__",
]
