"""The client: the HTTP call core and one method per Bot API."""

from __future__ import annotations

import asyncio
import json
import logging
from collections.abc import Callable, Iterable, Mapping, Sequence
from datetime import timedelta
from types import TracebackType
from typing import TYPE_CHECKING, Any, TypeVar, cast

import httpx

from . import _imaging
from . import _parse as p
from ._imaging import MAX_IMAGE_BYTES
from ._version import __version__
from .config import DEFAULT_CONNECT_TIMEOUT, DEFAULT_TIMEOUT, Config, Token
from .errors import (
    AppDisabledError,
    BuildError,
    DecodeError,
    HttpStatusError,
    ImageError,
    ImageErrorKind,
    NetworkError,
    RateLimitedError,
    RequestTimeoutError,
    ServiceError,
    ServiceErrorKind,
    UnauthorizedError,
    truncate_body,
)
from .ids import ChannelId, MessageId, UserId
from .models import (
    Attachment,
    BatchSendResult,
    Bot,
    Channel,
    ChannelMessage,
    Command,
    Community,
    CreatedChannel,
    CreatedPost,
    InviteCodeStatus,
    Role,
    SentMessage,
    Topic,
    UploadedImage,
    User,
    UserCard,
)

if TYPE_CHECKING:
    from .push import PushFilter, PushStream

__all__ = [
    "MAX_BATCH_CHANNELS",
    "MAX_COMMANDS",
    "MAX_CONTENT_CHARS",
    "MAX_MARKDOWN_CHARS",
    "MAX_MESSAGE_SLOTS",
    "MAX_ROLE_MEMBERS_PAGE",
    "Client",
]

logger = logging.getLogger("teamgaga_bot")

T = TypeVar("T")

USER_AGENT = f"teamgaga-bot-python/{__version__}"
"""User-Agent sent on every request. The gateway WAF returns 403 for requests with no UA."""

MAX_CONTENT_CHARS = 5_000
"""Maximum body length of a normal message or an edit, in characters."""
MAX_MARKDOWN_CHARS = 6_000
"""Maximum length of Markdown source, in characters."""
MAX_BATCH_CHANNELS = 10
"""The most channels one batch send handles. Anything beyond that is counted as a failure."""
MAX_MESSAGE_SLOTS = 3
"""The most message slots that can be set in one call."""
MAX_COMMANDS = 25
"""The most commands one bot can install."""
MAX_ROLE_MEMBERS_PAGE = 50
"""Maximum page size for a role member list."""

_CHANNEL_NAME_MAX = 100
_CHANNEL_LINK_MAX = 1024
_MAX_MUTE_SECS = 10 * 365 * 24 * 3600
"""Upper bound on a mute: 10 years. The server stores now + duration as i32."""
_U64_MAX = (1 << 64) - 1

_CODE_TOKEN_ERROR = 1103
_CODE_APP_DISABLED = 4003

K = ServiceErrorKind
_ErrorTable = Mapping[int, ServiceErrorKind]
_NO_ERRORS: _ErrorTable = {}


# ---------------------------------------------------------------------------
# Argument helpers
# ---------------------------------------------------------------------------


def _id(value: object, field: str) -> str:
    """Validate an ID argument and return it in the string form the server expects."""
    if isinstance(value, bool):
        raise BuildError(field, "must be an integer id")
    if isinstance(value, int):
        number = value
    elif isinstance(value, str) and value.isascii() and value.isdigit():
        number = int(value)
    else:
        raise BuildError(field, "must be an integer id")
    if not 0 <= number <= _U64_MAX:
        raise BuildError(field, "is out of range")
    return str(number)


def _ids(values: Iterable[object], field: str) -> list[str]:
    if isinstance(values, (str, bytes)):
        raise BuildError(field, "must be a list of ids, not a string")
    return [_id(value, field) for value in values]


def _check_length(field: str, text: str, limit: int) -> None:
    if not isinstance(text, str):
        raise BuildError(field, "must be a string")
    if len(text) > limit:
        raise BuildError(field, f"{len(text)} characters exceeds the limit of {limit}")


def _check_link(link: str) -> str:
    if not isinstance(link, str):
        raise BuildError("link", "must be a string")
    link = link.strip()
    if not 1 <= len(link) <= _CHANNEL_LINK_MAX:
        raise BuildError("link", "must be 1-1024 characters")
    if not (link.startswith("https://") or link.startswith("teamgaga://")):
        raise BuildError("link", "must start with https:// or teamgaga://")
    return link


def _valid_slot(slot: object) -> bool:
    """Slot format: an alphanumeric prefix, ``_``, and a number.

    The prefix is limited to ASCII letters and digits so special characters are not sent.
    """
    if not isinstance(slot, str) or slot.count("_") != 1:
        return False
    prefix, index = slot.split("_")
    return (
        prefix.isascii()
        and prefix.isalnum()
        and index.isascii()
        and index.isdigit()
        and int(index) <= 2**31 - 1
    )


def _valid_invite_code(code: object) -> bool:
    return (
        isinstance(code, str)
        and 1 <= len(code) <= 64
        and code.isascii()
        and all(c.isalnum() or c in "-_" for c in code)
    )


def _require(data: Any) -> Any:
    if data is None:
        raise p.ParseError("response is missing the `data` field")
    return data


def _list_of(convert: Callable[[Any], T]) -> Callable[[Any], list[T]]:
    def parse(data: Any) -> list[T]:
        if data is None:
            return []
        return [convert(item) for item in p.as_list(data, "data")]

    return parse


def _ignore(_data: Any) -> None:
    return None


def _json_text(value: Any) -> str:
    """Compact JSON text, for fields the server expects as a JSON string."""
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def _message_body(
    *,
    content: str,
    attachments: Sequence[Attachment],
    ephemeral_to: Iterable[int] | None,
    allow_user_reactions: bool | None,
    reactions: Sequence[str],
    message_type: int | None,
) -> dict[str, Any]:
    """Body fields shared by a normal message and a batch message."""
    _check_length("content", content, MAX_CONTENT_CHARS)
    body: dict[str, Any] = {"content": content}
    if attachments:
        body["attachments"] = [a.to_json() for a in attachments]
    if ephemeral_to is not None:
        users = _ids(ephemeral_to, "ephemeral_to")
        if not users:
            raise BuildError("ephemeral_to", "needs at least one user")
        body["ephemeral"] = True
        body["user_ids"] = users
    if allow_user_reactions is not None:
        body["disable_reactions"] = not allow_user_reactions
    if reactions:
        body["reactions"] = [{"name": name} for name in reactions]
    if message_type is not None:
        body["type"] = int(message_type)
    return body


# ---------------------------------------------------------------------------
# Client
# ---------------------------------------------------------------------------


class Client:
    """TeamGaGa Bot client.

    Holds one HTTP connection pool, shared by every API. **Reuse one ``Client`` for the whole
    program**, and close it when you are done, either with ``async with`` or
    :meth:`aclose`. Do not build a new client for every request, or connections cannot be
    reused.

    Every method is a coroutine and takes keyword arguments only::

        async with Client("your-bot-token") as client:
            me = await client.get_me()
            await client.send_message(channel_id=123, content=f"hello from {me.name}")

    Args:
        token: Bot Token. The value may or may not include the ``Bot `` prefix.
        base_url: Service URL. Must include the ``/api`` prefix. Defaults to production.
        timeout: Overall timeout for a single request, in seconds.
        connect_timeout: Timeout for establishing a connection, in seconds.
        transport: A custom httpx transport, for example to route through a proxy or to mock
            the server in tests.

    Raises:
        ConfigError: The token is empty, or the service URL is not http(s).
    """

    def __init__(
        self,
        token: str | Token,
        *,
        base_url: str | None = None,
        timeout: float = DEFAULT_TIMEOUT,
        connect_timeout: float = DEFAULT_CONNECT_TIMEOUT,
        transport: httpx.AsyncBaseTransport | None = None,
    ) -> None:
        config = Config(token, base_url=base_url, timeout=timeout, connect_timeout=connect_timeout)
        self._init(config, transport)

    @classmethod
    def from_config(
        cls, config: Config, *, transport: httpx.AsyncBaseTransport | None = None
    ) -> Client:
        """Create a client from a full configuration."""
        client = cls.__new__(cls)
        client._init(config, transport)
        return client

    @classmethod
    def from_env(
        cls,
        *,
        timeout: float = DEFAULT_TIMEOUT,
        connect_timeout: float = DEFAULT_CONNECT_TIMEOUT,
        transport: httpx.AsyncBaseTransport | None = None,
    ) -> Client:
        """Create a client from environment variables. See :meth:`Config.from_env`."""
        config = Config.from_env(timeout=timeout, connect_timeout=connect_timeout)
        return cls.from_config(config, transport=transport)

    def _init(self, config: Config, transport: httpx.AsyncBaseTransport | None) -> None:
        self._config = config
        timeout = httpx.Timeout(config.timeout, connect=config.connect_timeout)
        self._http = httpx.AsyncClient(
            headers={"Authorization": config.token.authorization(), "User-Agent": USER_AGENT},
            timeout=timeout,
            transport=transport,
        )
        # A second client without the Authorization header, so the Bot Token is never sent to
        # the third-party hosts that images are downloaded from.
        self._plain_http = httpx.AsyncClient(
            headers={"User-Agent": USER_AGENT},
            timeout=timeout,
            transport=transport,
            follow_redirects=True,
        )

    @property
    def config(self) -> Config:
        """The current configuration."""
        return self._config

    def __repr__(self) -> str:
        return f"Client(base_url={self._config.base_url!r})"

    async def aclose(self) -> None:
        """Close the connection pool. The client cannot be used afterwards."""
        await self._http.aclose()
        await self._plain_http.aclose()

    async def __aenter__(self) -> Client:
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        await self.aclose()

    # -- HTTP core ----------------------------------------------------------

    async def _call(
        self,
        operation: str,
        method: str,
        path: str,
        parse: Callable[[Any], T],
        *,
        query: Mapping[str, object | None] | None = None,
        body: Any = None,
        file: tuple[str, bytes, str] | None = None,
        errors: _ErrorTable = _NO_ERRORS,
    ) -> T:
        """Send a Bot API request and parse the ``data`` field of the envelope.

        ``path`` is the part after ``/bot``. ``file`` is ``(filename, bytes, content_type)``: it
        sends a multipart form with a single ``file`` field instead of a JSON body.
        """
        url = f"{self._config.base_url}/bot{path}"
        params = {k: str(v) for k, v in (query or {}).items() if v is not None}
        logger.debug("teamgaga request %s %s", method, path)
        try:
            response = await asyncio.wait_for(
                self._http.request(
                    method,
                    url,
                    params=params or None,
                    json=body,
                    files=None if file is None else {"file": file},
                ),
                timeout=self._config.timeout,
            )
        except (asyncio.TimeoutError, httpx.TimeoutException):
            raise RequestTimeoutError() from None
        except httpx.DecodingError as err:
            raise DecodeError(str(err)) from err
        except httpx.TransportError as err:
            raise NetworkError(str(err) or type(err).__name__) from err

        return _parse_response(operation, response.status_code, response.content, parse, errors)

    # -- Bot and users ------------------------------------------------------

    async def get_me(self) -> Bot:
        """Look up the bot's own profile. ``GET /bot/v1/me``"""
        return await self._call("get_me", "GET", "/v1/me", lambda d: Bot.from_json(_require(d)))

    async def get_user(self, *, user_id: int, community_id: int | None = None) -> User:
        """Look up a user's basic profile. ``GET /bot/v1/users/{user_id}``

        Including a community also returns the community nickname, roles, and join time.
        When the user does not exist, the server returns service code 1009 (shared with a
        main-service timeout), which lands in ``ServiceError`` with ``kind`` ``None``.
        """
        uid = _id(user_id, "user_id")
        cid = None if community_id is None else _id(community_id, "community_id")
        return await self._call(
            "get_user",
            "GET",
            f"/v1/users/{uid}",
            lambda d: User.from_json(_require(d)),
            query={"community_id": cid},
        )

    async def set_user_card(
        self,
        *,
        user_id: int,
        community_id: int,
        card: UserCard,
        provider_user_id: str | None = None,
    ) -> None:
        """Set a user card. ``POST /bot/v1/users/{user_id}/cards``

        Each user can have at most 5 cards in each community.

        Service error kinds: ``INVALID_CARD``, ``PERMISSION_DENIED`` (the bot or the user is not
        in the community, or the user already has 5 cards).

        Args:
            user_id: The user.
            community_id: The community.
            card: The card contents.
            provider_user_id: This user's ID on the third-party platform.
        """
        uid = _id(user_id, "user_id")
        body: dict[str, Any] = {
            "community_id": _id(community_id, "community_id"),
            "data": card.to_json(),
        }
        if provider_user_id is not None:
            body["provider_user_id"] = provider_user_id
        await self._call(
            "set_user_card",
            "POST",
            f"/v1/users/{uid}/cards",
            _ignore,
            body=body,
            errors={1003: K.INVALID_CARD, 1200: K.PERMISSION_DENIED},
        )

    async def delete_user_card(self, *, user_id: int, community_id: int) -> None:
        """Delete a user card. ``DELETE /bot/v1/users/{user_id}/cards``

        Service error kinds: ``INVALID_REQUEST``, ``PERMISSION_DENIED`` (the bot or the user is
        not in the community).
        """
        uid = _id(user_id, "user_id")
        await self._call(
            "delete_user_card",
            "DELETE",
            f"/v1/users/{uid}/cards",
            _ignore,
            query={"community_id": _id(community_id, "community_id")},
            errors={1003: K.INVALID_REQUEST, 1200: K.PERMISSION_DENIED},
        )

    # -- Communities and members --------------------------------------------

    async def get_community(self, *, community_id: int) -> Community:
        """Look up basic community information. ``GET /bot/v1/communities/{community_id}``

        When the community does not exist, the server returns a generic failure (service code
        0), which lands in ``ServiceError`` with ``kind`` ``None``.
        """
        cid = _id(community_id, "community_id")
        return await self._call(
            "get_community",
            "GET",
            f"/v1/communities/{cid}",
            lambda d: Community.from_json(_require(d)),
        )

    async def get_member_count(self, *, community_id: int) -> int:
        """Look up the community member count.
        ``GET /bot/v1/communities/{community_id}/members/count``

        A community that does not exist returns 0, not an error.
        """
        cid = _id(community_id, "community_id")
        return await self._call(
            "get_member_count",
            "GET",
            f"/v1/communities/{cid}/members/count",
            lambda d: 0 if d is None else max(p.int_value(d), 0),
        )

    async def get_community_owner(self, *, community_id: int) -> UserId:
        """Look up the community owner's user ID.
        ``GET /bot/v1/communities/{community_id}/owner``

        When the community does not exist, the server returns service code 1004 (treated as a
        database error), which lands in ``ServiceError`` with ``kind`` ``None``.
        """
        cid = _id(community_id, "community_id")
        return await self._call(
            "get_community_owner",
            "GET",
            f"/v1/communities/{cid}/owner",
            lambda d: UserId(p.id_value(_require(d))),
        )

    async def list_members(
        self,
        *,
        community_id: int,
        page: int | None = None,
        limit: int | None = None,
        keyword: str | None = None,
    ) -> list[User]:
        """Community member list, one page at a time.
        ``GET /bot/v1/communities/{community_id}/members``

        Page by number, starting at 1. **A page shorter than the page size is the last page.**
        Order is unstable. If members join or leave while you page, results can repeat or skip
        people.

        Service error kinds: ``SEARCH_UNAVAILABLE`` (member search failed, or the page is out
        of range).

        Args:
            community_id: The community.
            page: Page number, starting at 1. Defaults to 1.
            limit: Page size. Defaults to 20.
            keyword: Search members by keyword.
        """
        cid = _id(community_id, "community_id")
        if page is not None and page < 1:
            raise BuildError("page", "pages start at 1")
        return await self._call(
            "list_members",
            "GET",
            f"/v1/communities/{cid}/members",
            _list_of(User.from_json),
            query={"limit": limit, "after": page, "keyword": keyword},
            errors={1010: K.SEARCH_UNAVAILABLE},
        )

    async def list_roles(self, *, community_id: int) -> list[Role]:
        """List a community's roles. ``GET /bot/v1/communities/{community_id}/roles``

        A community that does not exist returns only the default roles.
        """
        cid = _id(community_id, "community_id")
        return await self._call(
            "list_roles", "GET", f"/v1/communities/{cid}/roles", _list_of(Role.from_json)
        )

    async def list_role_members(
        self,
        *,
        community_id: int,
        role_id: int,
        after: int | None = None,
        limit: int | None = None,
        keyword: str | None = None,
    ) -> list[User]:
        """Members of a role, one page at a time.
        ``GET /bot/v1/communities/{community_id}/roles/{role_id}/members``

        Page by cursor: pass the last member ID of the previous page as ``after``.
        **Stop only on an empty page.** The server filters some users, so a short page does
        not mean you are done. A page holds at most :data:`MAX_ROLE_MEMBERS_PAGE` entries.
        With a keyword search, paging parameters are ignored and the first 20 matches are
        returned.

        Args:
            community_id: The community.
            role_id: The role.
            after: Cursor: the last member ID of the previous page. Omit it for the first page.
            limit: Page size. Defaults to 20, at most :data:`MAX_ROLE_MEMBERS_PAGE`.
            keyword: Search by keyword.
        """
        cid = _id(community_id, "community_id")
        rid = _id(role_id, "role_id")
        if limit is not None and limit > MAX_ROLE_MEMBERS_PAGE:
            raise BuildError("limit", f"at most {MAX_ROLE_MEMBERS_PAGE}")
        return await self._call(
            "list_role_members",
            "GET",
            f"/v1/communities/{cid}/roles/{rid}/members",
            _list_of(User.from_json),
            query={
                "limit": limit,
                "after": None if after is None else _id(after, "after"),
                "keyword": keyword,
            },
        )

    async def update_member_roles(
        self,
        *,
        community_id: int,
        member_id: int,
        add: Iterable[int] = (),
        remove: Iterable[int] = (),
    ) -> None:
        """Change a member's roles. One call can add and remove at the same time.
        ``PATCH /bot/v1/communities/{community_id}/roles``

        The bot needs the Manage Roles permission.

        Service error kinds: ``PERMISSION_DENIED`` (the bot lacks the Manage Roles permission,
        or is not in the community).

        Args:
            community_id: The community.
            member_id: The member.
            add: Roles to add.
            remove: Roles to remove.
        """
        cid = _id(community_id, "community_id")
        add_ids = _ids(add, "add")
        remove_ids = _ids(remove, "remove")
        if not add_ids and not remove_ids:
            raise BuildError("add", "add or remove at least one role")
        body: dict[str, Any] = {"member_id": _id(member_id, "member_id")}
        if add_ids:
            body["add_role_ids"] = add_ids
        if remove_ids:
            body["del_role_ids"] = remove_ids
        await self._call(
            "update_member_roles",
            "PATCH",
            f"/v1/communities/{cid}/roles",
            _ignore,
            body=body,
            errors={1200: K.PERMISSION_DENIED},
        )

    async def unban_member(self, *, community_id: int, user_id: int) -> None:
        """Unban a member. ``DELETE /bot/v1/communities/{community_id}/ban``"""
        cid = _id(community_id, "community_id")
        await self._call(
            "unban_member",
            "DELETE",
            f"/v1/communities/{cid}/ban",
            _ignore,
            query={"user_id": _id(user_id, "user_id")},
        )

    async def mute_member(
        self,
        *,
        community_id: int,
        user_id: int,
        duration: float | timedelta,
        channel_id: int | None = None,
    ) -> None:
        """Mute a member. ``POST /bot/v1/communities/{community_id}/members/{user_id}/mute``

        Service error kinds: ``PERMISSION_DENIED`` (the bot lacks the mute-members permission,
        or is not in the community).

        Args:
            community_id: The community.
            user_id: The member to mute.
            duration: How long to mute, in seconds or as a ``timedelta``. Precision is one
                second; between 1 second and 10 years.
            channel_id: Mute in one channel only. Omit it to mute across the whole community.
        """
        cid = _id(community_id, "community_id")
        uid = _id(user_id, "user_id")
        if isinstance(duration, timedelta):
            seconds = int(duration.total_seconds())
        elif isinstance(duration, (int, float)) and not isinstance(duration, bool):
            seconds = int(duration)
        else:
            raise BuildError("duration", "must be a number of seconds or a timedelta")
        if not 0 < seconds <= _MAX_MUTE_SECS:
            raise BuildError("duration", "must be between 1 second and 10 years")
        body: dict[str, Any] = {"mute_time": seconds}
        if channel_id is not None:
            body["channel_id"] = _id(channel_id, "channel_id")
        await self._call(
            "mute_member",
            "POST",
            f"/v1/communities/{cid}/members/{uid}/mute",
            _ignore,
            body=body,
            errors={1200: K.PERMISSION_DENIED},
        )

    async def unmute_member(self, *, community_id: int, user_id: int) -> None:
        """Remove a mute. ``DELETE /bot/v1/communities/{community_id}/members/{user_id}/mute``

        Service error kinds: ``PERMISSION_DENIED``.
        """
        cid = _id(community_id, "community_id")
        uid = _id(user_id, "user_id")
        await self._call(
            "unmute_member",
            "DELETE",
            f"/v1/communities/{cid}/members/{uid}/mute",
            _ignore,
            errors={1200: K.PERMISSION_DENIED},
        )

    async def get_invite_code_status(self, *, code: str) -> InviteCodeStatus:
        """Look up an invite code's state. ``GET /bot/v1/invite-codes/{code}``

        Args:
            code: The invite code. Only letters, digits, ``-``, and ``_``, at most 64
                characters.
        """
        if not _valid_invite_code(code):
            raise BuildError("code", "only letters, digits, `-` and `_`, at most 64")
        return await self._call(
            "get_invite_code_status",
            "GET",
            f"/v1/invite-codes/{code}",
            lambda d: InviteCodeStatus.from_json(_require(d)),
        )

    # -- Channels -----------------------------------------------------------

    async def list_channels(self, *, community_id: int) -> list[Channel]:
        """List a community's channels. ``GET /bot/v1/communities/{community_id}/channels``

        A community that does not exist returns an empty list, not an error.
        """
        cid = _id(community_id, "community_id")
        return await self._call(
            "list_channels",
            "GET",
            f"/v1/communities/{cid}/channels",
            _list_of(Channel.from_json),
        )

    async def create_link_channel(
        self,
        *,
        community_id: int,
        name: str,
        link: str,
        parent_id: int | None = None,
    ) -> CreatedChannel:
        """Create a link channel. ``POST /bot/v1/communities/{community_id}/channels``

        Only link channels can be created. The bot needs the Manage Channels permission.

        Service error kinds: ``PERMISSION_DENIED``.

        Args:
            community_id: The community.
            name: Channel name, 1-100 characters.
            link: Destination link, 1-1024 characters. Only ``https://`` or ``teamgaga://``.
            parent_id: Which category to place it under. It must belong to this community.
        """
        cid = _id(community_id, "community_id")
        if not isinstance(name, str) or not 1 <= len(name.strip()) <= _CHANNEL_NAME_MAX:
            raise BuildError("name", "must be 1-100 characters")
        body: dict[str, Any] = {"name": name.strip(), "link": _check_link(link)}
        if parent_id is not None:
            body["parent_id"] = _id(parent_id, "parent_id")

        def parse(data: Any) -> CreatedChannel:
            d = p.as_dict(_require(data), "data")
            return CreatedChannel(channel_id=p.required(d, "channel_id", p.id_value))  # type: ignore[arg-type]

        return await self._call(
            "create_link_channel",
            "POST",
            f"/v1/communities/{cid}/channels",
            parse,
            body=body,
            errors={1200: K.PERMISSION_DENIED},
        )

    async def update_link_channel(self, *, community_id: int, channel_id: int, link: str) -> None:
        """Update the destination link of a link channel.
        ``PATCH /bot/v1/communities/{community_id}/channels/{channel_id}``

        Only the link of a link channel can be changed. The bot needs the Manage Channels
        permission.

        Service error kinds: ``CHANNEL_NOT_FOUND``, ``PERMISSION_DENIED``.
        """
        cid = _id(community_id, "community_id")
        chid = _id(channel_id, "channel_id")
        await self._call(
            "update_link_channel",
            "PATCH",
            f"/v1/communities/{cid}/channels/{chid}",
            _ignore,
            body={"link": _check_link(link)},
            errors={1002: K.CHANNEL_NOT_FOUND, 1200: K.PERMISSION_DENIED},
        )

    # -- Messages -----------------------------------------------------------

    async def send_message(
        self,
        *,
        channel_id: int,
        content: str,
        attachments: Sequence[Attachment] = (),
        ephemeral_to: Iterable[int] | None = None,
        allow_user_reactions: bool | None = None,
        reactions: Sequence[str] = (),
        message_type: int | None = None,
        quote: int | None = None,
        nonce: int | None = None,
    ) -> SentMessage:
        """Send a message. ``POST /bot/v1/messages``

        Service error kinds: ``NOT_DELIVERED`` (the server reported success but returned no
        message ID, so the message was not sent).

        Args:
            channel_id: Destination channel.
            content: Body, at most :data:`MAX_CONTENT_CHARS` characters. Rich text and card
                messages are a JSON string.
            attachments: Attachments.
            ephemeral_to: Send it as an ephemeral message that only these users can see.
            allow_user_reactions: Whether users may add new reactions to this message.
                **If unset, the server forbids users from adding reactions.** Pass ``True``
                explicitly when they should be able to.
            reactions: Reactions the bot adds after sending. A failed reaction does not fail
                the send.
            message_type: Message type. Defaults to text. See :class:`MessageType`.
            quote: Quote this message.
            nonce: A client-defined nonce.
        """
        chid = _id(channel_id, "channel_id")
        body = _message_body(
            content=content,
            attachments=attachments,
            ephemeral_to=ephemeral_to,
            allow_user_reactions=allow_user_reactions,
            reactions=reactions,
            message_type=message_type,
        )
        body["channel_id"] = chid
        if quote is not None:
            body["quote_id"] = _id(quote, "quote")
        if nonce is not None:
            body["nonce"] = str(int(nonce))
        return await self._call(
            "send_message",
            "POST",
            "/v1/messages",
            lambda d: _sent_message("send_message", d),
            body=body,
        )

    async def send_markdown_message(
        self,
        *,
        channel_id: int,
        content: str,
        title: str | None = None,
        ephemeral_to: Iterable[int] | None = None,
        quote: int | None = None,
        nonce: int | None = None,
    ) -> SentMessage:
        """Send a Markdown message. ``POST /bot/v1/md_messages``

        The dialect matches Discord: bold is only ``**text**``, and ``__text__`` is underline.
        A single newline is a line break. A channel reference is written ``<#channel_id>``.
        Mentions of users and roles are not supported yet.

        Service error kinds: ``NOT_DELIVERED``.

        Args:
            channel_id: Destination channel.
            content: Markdown source, at most :data:`MAX_MARKDOWN_CHARS` characters.
            title: Title.
            ephemeral_to: Send it as an ephemeral message that only these users can see.
            quote: Quote this message.
            nonce: A client-defined nonce.
        """
        chid = _id(channel_id, "channel_id")
        _check_length("content", content, MAX_MARKDOWN_CHARS)
        body: dict[str, Any] = {"channel_id": chid, "content": content}
        if title is not None:
            body["title"] = title
        if ephemeral_to is not None:
            users = _ids(ephemeral_to, "ephemeral_to")
            if not users:
                raise BuildError("ephemeral_to", "needs at least one user")
            body["ephemeral"] = True
            body["user_ids"] = users
        if quote is not None:
            body["quote_id"] = _id(quote, "quote")
        if nonce is not None:
            body["nonce"] = str(int(nonce))
        return await self._call(
            "send_markdown_message",
            "POST",
            "/v1/md_messages",
            lambda d: _sent_message("send_markdown_message", d),
            body=body,
        )

    async def batch_send_message(
        self,
        *,
        channel_ids: Iterable[int],
        content: str,
        attachments: Sequence[Attachment] = (),
        ephemeral_to: Iterable[int] | None = None,
        allow_user_reactions: bool | None = None,
        reactions: Sequence[str] = (),
        message_type: int | None = None,
    ) -> BatchSendResult:
        """Send the same message to several channels. ``POST /bot/v1/messages/batch``

        This API does not raise a service error. Channels that fail to send are listed in
        :attr:`BatchSendResult.failed_channel_ids`. One call handles at most
        :data:`MAX_BATCH_CHANNELS` channels; the rest are counted as failures immediately.

        The other arguments are the same as :meth:`send_message`.
        """
        channels = _ids(channel_ids, "channel_ids")
        if not channels:
            raise BuildError("channel_ids", "needs at least one channel")
        item = _message_body(
            content=content,
            attachments=attachments,
            ephemeral_to=ephemeral_to,
            allow_user_reactions=allow_user_reactions,
            reactions=reactions,
            message_type=message_type,
        )
        item["channel_ids"] = channels

        def parse(data: Any) -> BatchSendResult:
            failed = _list_of(p.id_value)(data)
            return BatchSendResult(failed_channel_ids=cast("list[ChannelId]", failed))

        return await self._call(
            "batch_send_message", "POST", "/v1/messages/batch", parse, body={"items": [item]}
        )

    async def get_message(self, *, channel_id: int, message_id: int) -> ChannelMessage:
        """Look up a channel message by ID. A retracted or deleted message is treated as missing.
        ``GET /bot/v1/channels/{channel_id}/messages/{message_id}``

        Service error kinds: ``NOT_FOUND``, ``PERMISSION_DENIED`` (the bot may not view this
        channel), ``BOT_BANNED``, ``UNKNOWN_CHANNEL_TYPE``, ``USER_LOGOFF`` (the other user in
        this direct message has deleted their account).
        """
        chid = _id(channel_id, "channel_id")
        mid = _id(message_id, "message_id")
        return await self._call(
            "get_message",
            "GET",
            f"/v1/channels/{chid}/messages/{mid}",
            lambda d: ChannelMessage.from_json(_require(d)),
            errors={
                1002: K.NOT_FOUND,
                1200: K.PERMISSION_DENIED,
                1212: K.BOT_BANNED,
                2402: K.UNKNOWN_CHANNEL_TYPE,
                1119: K.USER_LOGOFF,
            },
        )

    async def edit_message(
        self,
        *,
        channel_id: int,
        message_id: int,
        content: str,
        attachments: Sequence[Attachment] | None = None,
    ) -> None:
        """Edit a message. ``PATCH /bot/v1/messages/{message_id}``

        Args:
            channel_id: The channel it is in.
            message_id: Message ID.
            content: The new body, at most :data:`MAX_CONTENT_CHARS` characters.
            attachments: When given, these replace the original message's attachments.
        """
        chid = _id(channel_id, "channel_id")
        mid = _id(message_id, "message_id")
        _check_length("content", content, MAX_CONTENT_CHARS)
        body: dict[str, Any] = {"channel_id": chid, "content": content}
        if attachments is not None:
            body["attachments"] = [a.to_json() for a in attachments]
        await self._call("edit_message", "PATCH", f"/v1/messages/{mid}", _ignore, body=body)

    async def retract_message(self, *, channel_id: int, message_id: int) -> None:
        """Retract a message. ``DELETE /bot/v1/channels/{channel_id}/messages/{message_id}``"""
        chid = _id(channel_id, "channel_id")
        mid = _id(message_id, "message_id")
        await self._call(
            "retract_message", "DELETE", f"/v1/channels/{chid}/messages/{mid}", _ignore
        )

    async def set_reaction(
        self, *, channel_id: int, message_id: int, name: str, enabled: bool = True
    ) -> None:
        """Add or remove a reaction on a message.
        ``PATCH /bot/v1/channels/{channel_id}/messages/{message_id}/reaction``

        Args:
            channel_id: The channel it is in.
            message_id: Message ID.
            name: Reaction name.
            enabled: ``True`` adds the reaction (the default). ``False`` removes it.
        """
        chid = _id(channel_id, "channel_id")
        mid = _id(message_id, "message_id")
        await self._call(
            "set_reaction",
            "PATCH",
            f"/v1/channels/{chid}/messages/{mid}/reaction",
            _ignore,
            body={"name": name, "enable": enabled},
        )

    async def set_message_slots(
        self, *, channel_id: int, message_id: int, member_id: int, slots: Sequence[str]
    ) -> None:
        """Set message slots: click the cells on a card message on behalf of a member.
        ``POST /bot/v1/messages/keys``

        There are two kinds of slot: counters ``count_N`` (a vote or a signup count) and
        placeholders ``user_N`` (a seat that records one member). After they are set, every
        client refreshes the display.

        - **It fails when the message already has reactions** (``MESSAGE_NOT_FOUND``). Once a
          user reacts, later slot updates fail too, so a card message should not ship with
          preset reactions and should not allow user reactions.
        - A slot the member has already clicked is ignored. Setting it again returns success.

        Service error kinds: ``CHANNEL_NOT_FOUND``, ``PERMISSION_DENIED``,
        ``MESSAGE_NOT_FOUND``, ``TOO_FREQUENT``, ``DIRECT_MESSAGE_DISABLED``, ``BLOCKED``,
        ``NO_SHARED_COMMUNITY``.

        Args:
            channel_id: The channel it is in.
            message_id: Card message ID.
            member_id: Which member to click for.
            slots: Slots such as ``count_1`` or ``user_2``, at most :data:`MAX_MESSAGE_SLOTS`.
                A slot is an alphanumeric prefix, an underscore, and a number.
        """
        chid = _id(channel_id, "channel_id")
        mid = _id(message_id, "message_id")
        uid = _id(member_id, "member_id")
        if isinstance(slots, str):
            raise BuildError("slots", "must be a list of slots, not a string")
        slot_list = list(slots)
        if not slot_list:
            raise BuildError("slots", "needs at least one slot")
        if len(slot_list) > MAX_MESSAGE_SLOTS:
            raise BuildError("slots", f"at most {MAX_MESSAGE_SLOTS} slots")
        for slot in slot_list:
            if not _valid_slot(slot):
                raise BuildError("slots", f"`{slot}` is not like `count_1` or `user_1`")
        await self._call(
            "set_message_slots",
            "POST",
            "/v1/messages/keys",
            _ignore,
            body={"keys": slot_list, "member_id": uid, "message_id": mid, "channel_id": chid},
            errors={
                1002: K.CHANNEL_NOT_FOUND,
                1200: K.PERMISSION_DENIED,
                2403: K.MESSAGE_NOT_FOUND,
                1012: K.TOO_FREQUENT,
                2404: K.DIRECT_MESSAGE_DISABLED,
                2405: K.BLOCKED,
                2406: K.NO_SHARED_COMMUNITY,
            },
        )

    # -- Images -------------------------------------------------------------

    async def upload_image(self, *, image: bytes, filename: str | None = None) -> UploadedImage:
        """Upload an image. ``POST /bot/v1/upload/images``

        Only JPEG, PNG, and WebP are accepted, up to 5 MB. The platform reviews every image and
        rejects the ones that break its content rules. Each bot may upload a limited number of
        images per day (10 by default); past that the API fails with ``DAILY_LIMIT_EXCEEDED``.

        The result holds only the URL. To post the image, turn it into an attachment with
        :meth:`Attachment.from_image_bytes`.

        Service error kinds: ``INVALID_IMAGE``, ``IMAGE_REJECTED`` (the image did not pass
        content review), ``DAILY_LIMIT_EXCEEDED``.

        Args:
            image: The image bytes. JPEG, PNG, or WebP, up to 5 MB.
            filename: File name sent with the upload. Defaults to ``image.<ext>``. The server
                names the stored file itself, so this does not affect the URL.
        """
        if not isinstance(image, (bytes, bytearray, memoryview)):
            raise BuildError("image", "must be bytes")
        data = bytes(image)
        if len(data) > MAX_IMAGE_BYTES:
            raise BuildError("image", "must be at most 5 MB")
        image_format = _imaging.sniff(data)
        if image_format is None:
            raise BuildError("image", "must be a JPEG, PNG, or WebP image")
        if filename is None:
            filename = f"image.{image_format.extension}"
        elif not isinstance(filename, str):
            raise BuildError("filename", "must be a string")
        return await self._call(
            "upload_image",
            "POST",
            "/v1/upload/images",
            lambda d: UploadedImage.from_json(_require(d)),
            file=(filename, data, image_format.content_type),
            errors={
                1003: K.INVALID_IMAGE,
                1011: K.IMAGE_REJECTED,
                1012: K.DAILY_LIMIT_EXCEEDED,
            },
        )

    async def attachment_from_url(self, url: str) -> Attachment:
        """Download an image and build an attachment for it.

        The size, MIME type, dimensions, and blur hash are computed from the downloaded bytes.
        Only ``http`` and ``https`` URLs are accepted, the image must be JPEG, PNG, or WebP, and
        the download stops past 5 MB. The Bot Token is not sent to the host.

        The SDK requests whatever URL you pass. Do not pass a URL supplied by an untrusted user
        without checking where it points.

        If you already hold the bytes, use :meth:`Attachment.from_image_bytes` instead and skip
        the download.

        Raises:
            ImageError: The URL is invalid, the download failed, or the image is too large, not
                a supported format, or damaged. See :class:`ImageErrorKind`.
        """
        data = await self._download_image(url)
        # Decoding is CPU-bound; keep it off the event loop.
        return await asyncio.to_thread(Attachment.from_image_bytes, url, data)

    async def _download_image(self, url: str) -> bytes:
        """Download an image from any ``http`` or ``https`` URL, without the Bot Token.

        Stops as soon as the body exceeds the 5 MB limit.
        """
        if not isinstance(url, str):
            raise ImageError(ImageErrorKind.INVALID_URL, "must be a string")
        try:
            parsed = httpx.URL(url)
        except httpx.InvalidURL as err:
            raise ImageError(ImageErrorKind.INVALID_URL, str(err)) from None
        if parsed.scheme not in ("http", "https") or not parsed.host:
            raise ImageError(ImageErrorKind.INVALID_URL, "only http and https are supported")

        async def fetch() -> bytes:
            async with self._plain_http.stream("GET", parsed) as response:
                if not response.is_success:
                    raise ImageError(ImageErrorKind.HTTP, status=response.status_code)
                declared = response.headers.get("content-length", "")
                if declared.isdigit() and int(declared) > MAX_IMAGE_BYTES:
                    raise ImageError(ImageErrorKind.TOO_LARGE)
                chunks: list[bytes] = []
                total = 0
                async for chunk in response.aiter_bytes():
                    total += len(chunk)
                    if total > MAX_IMAGE_BYTES:
                        raise ImageError(ImageErrorKind.TOO_LARGE)
                    chunks.append(chunk)
                return b"".join(chunks)

        try:
            return await asyncio.wait_for(fetch(), timeout=self._config.timeout)
        except (asyncio.TimeoutError, httpx.TimeoutException):
            raise ImageError(ImageErrorKind.TIMEOUT) from None
        except httpx.HTTPError as err:
            raise ImageError(ImageErrorKind.NETWORK, str(err) or type(err).__name__) from err

    # -- Circles ------------------------------------------------------------

    async def list_topics(
        self,
        *,
        circle_id: int,
        page: int | None = None,
        limit: int | None = None,
        topic_id: int | None = None,
    ) -> list[Topic]:
        """List the topics of a circle. ``GET /bot/v1/circle/topic/{circle_id}``

        The bot needs permission to view the circle.

        Service error kinds: ``CIRCLE_NOT_FOUND``, ``PERMISSION_DENIED`` (the bot cannot view
        the circle, or is not in the community).

        Args:
            circle_id: The circle. A circle ID is the ID of a circle channel.
            page: Page number, starting at 1.
            limit: Entries per page.
            topic_id: Return only this topic.
        """
        cid = _id(circle_id, "circle_id")
        return await self._call(
            "list_topics",
            "GET",
            f"/v1/circle/topic/{cid}",
            _list_of(Topic.from_json),
            query={
                "page": page,
                "size": limit,
                "topic_id": None if topic_id is None else _id(topic_id, "topic_id"),
            },
            errors={1002: K.CIRCLE_NOT_FOUND, 1200: K.PERMISSION_DENIED},
        )

    async def create_post(
        self,
        *,
        circle_id: int,
        title: str,
        content: str,
        cover: Attachment,
        topic_id: int | None = None,
        mentions: Iterable[int] = (),
        mention_roles: Iterable[int] = (),
        attachments: Sequence[Attachment] = (),
    ) -> CreatedPost:
        """Publish a post in a circle. ``POST /bot/v1/circle/post/{circle_id}``

        A post needs a title, a body, and a cover image. The bot needs permission to post in
        the circle.

        Service error kinds: ``CIRCLE_NOT_FOUND``, ``CONTENT_REJECTED`` (the title or body did
        not pass content review), ``PERMISSION_DENIED`` (the bot lacks permission to post in the
        circle, or is not in the community).

        Args:
            circle_id: The circle. A circle ID is the ID of a circle channel.
            title: Title. Must not be blank.
            content: Body.
            cover: Cover image. The cover is not added to the attachments; to show the same
                image inside the post, also pass it in ``attachments``.
            topic_id: File the post under a topic. See :meth:`list_topics`.
            mentions: Users to mention.
            mention_roles: Roles to mention.
            attachments: Attachments.
        """
        cid = _id(circle_id, "circle_id")
        if not isinstance(title, str):
            raise BuildError("title", "must be a string")
        if not title.strip():
            raise BuildError("title", "must not be blank")
        if not isinstance(content, str):
            raise BuildError("content", "must be a string")
        if not isinstance(cover, Attachment):
            raise BuildError("cover", "must be an Attachment")
        attachment_list = list(attachments)
        # The cover and the attachments travel as JSON text inside the JSON body.
        body: dict[str, Any] = {
            "title": title,
            "content": content,
            "cover": _json_text(cover.to_json()),
        }
        if topic_id is not None:
            body["topic_id"] = _id(topic_id, "topic_id")
        user_ids = _ids(mentions, "mentions")
        if user_ids:
            body["mentions"] = user_ids
        role_ids = _ids(mention_roles, "mention_roles")
        if role_ids:
            body["mention_roles"] = role_ids
        if attachment_list:
            body["attachments"] = _json_text([a.to_json() for a in attachment_list])
        return await self._call(
            "create_post",
            "POST",
            f"/v1/circle/post/{cid}",
            lambda d: CreatedPost.from_json(_require(d)),
            body=body,
            errors={
                1002: K.CIRCLE_NOT_FOUND,
                1011: K.CONTENT_REJECTED,
                1200: K.PERMISSION_DENIED,
            },
        )

    # -- Slash commands -----------------------------------------------------

    async def install_commands(self, *, bot_id: int, commands: Sequence[Command]) -> None:
        """Install commands, as a **full replace**: the set you pass replaces every command the
        bot currently has. ``PUT /bot/v1/apps/{bot_id}/commands``

        A command with :attr:`Command.command_id` keeps the existing command; one without it is
        new. At most :data:`MAX_COMMANDS` commands, checked locally. An empty list clears every
        command on the bot.

        Service error kinds: ``INVALID_COMMAND``, ``PERMISSION_DENIED`` (``bot_id`` is not the
        bot that owns the current token).

        Args:
            bot_id: ID of the current bot. See :meth:`get_me`.
            commands: The full command set.
        """
        bid = _id(bot_id, "bot_id")
        command_list = list(commands)
        if len(command_list) > MAX_COMMANDS:
            raise BuildError("commands", f"at most {MAX_COMMANDS} commands")
        for command in command_list:
            problem = command.validate()
            if problem is not None:
                raise BuildError("commands", problem)
        await self._call(
            "install_commands",
            "PUT",
            f"/v1/apps/{bid}/commands",
            _ignore,
            body=[command.to_json() for command in command_list],
            errors={1003: K.INVALID_COMMAND, 1200: K.PERMISSION_DENIED},
        )

    async def update_command(self, *, bot_id: int, command_id: int, command: Command) -> None:
        """Update an existing command. ``PATCH /bot/v1/apps/{bot_id}/commands``

        Service error kinds: ``COMMAND_NOT_FOUND``, ``INVALID_COMMAND``, ``PERMISSION_DENIED``.

        Args:
            bot_id: ID of the current bot. See :meth:`get_me`.
            command_id: The command to update.
            command: The new command definition.
        """
        bid = _id(bot_id, "bot_id")
        command_id_str = _id(command_id, "command_id")
        problem = command.validate()
        if problem is not None:
            raise BuildError("command", problem)
        await self._call(
            "update_command",
            "PATCH",
            f"/v1/apps/{bid}/commands",
            _ignore,
            body=command.to_json(command_id=int(command_id_str)),
            errors={
                1002: K.COMMAND_NOT_FOUND,
                1003: K.INVALID_COMMAND,
                1200: K.PERMISSION_DENIED,
            },
        )

    async def delete_command(self, *, bot_id: int, command_id: int) -> None:
        """Delete a command. ``DELETE /bot/v1/apps/{bot_id}/commands/{command_id}``

        Service error kinds: ``COMMAND_NOT_FOUND``, ``PERMISSION_DENIED``.
        """
        bid = _id(bot_id, "bot_id")
        cmd = _id(command_id, "command_id")
        await self._call(
            "delete_command",
            "DELETE",
            f"/v1/apps/{bid}/commands/{cmd}",
            _ignore,
            errors={1002: K.COMMAND_NOT_FOUND, 1200: K.PERMISSION_DENIED},
        )

    # -- Push ---------------------------------------------------------------

    def push(
        self,
        *,
        filter: PushFilter | None = None,
        batch_limit: int | None = None,
        idle_timeout: float | None = None,
    ) -> PushStream:
        """Create a push connection. It opens when you enter it with ``async with``.

        See :class:`~teamgaga_bot.push.PushStream`.

        Args:
            filter: Which content to receive. Defaults to messages and events.
            batch_limit: How many items the server pulls at once, from 1 to
                :data:`~teamgaga_bot.push.MAX_BATCH_LIMIT`. The server decides if unset.
            idle_timeout: Seconds with no data before the connection is treated as dead and
                reconnected. Defaults to :data:`~teamgaga_bot.push.DEFAULT_IDLE_TIMEOUT`.
        """
        from .push import DEFAULT_IDLE_TIMEOUT, PushFilter, PushStream

        return PushStream(
            self._config,
            filter=filter if filter is not None else PushFilter.ALL,
            batch_limit=batch_limit,
            idle_timeout=idle_timeout if idle_timeout is not None else DEFAULT_IDLE_TIMEOUT,
            user_agent=USER_AGENT,
        )


# ---------------------------------------------------------------------------
# Response parsing
# ---------------------------------------------------------------------------


def _sent_message(operation: str, data: Any) -> SentMessage:
    d = p.as_dict(_require(data), "data")
    message_id = p.required(d, "message_id", p.id_value)
    # When the main service returns an empty result, tgg-open still reports success with
    # message_id 0, and the message was not sent.
    if message_id == 0:
        raise ServiceError(
            operation,
            ServiceErrorKind.NOT_DELIVERED,
            None,
            "the server reported success but returned no message id",
        )
    return SentMessage(message_id=MessageId(message_id))


def _parse_response(
    operation: str,
    status: int,
    content: bytes,
    parse: Callable[[Any], T],
    errors: _ErrorTable,
) -> T:
    # These three statuses are decided from the status code, ignoring the body:
    # - 429: the rate-limit middleware returns plain text, with no envelope.
    # - 401: authentication failed.
    # - 403: a disabled app returns 403 + 1002 NotFound, not AppDisabled.
    if status == 429:
        raise RateLimitedError()
    if status == 401:
        raise UnauthorizedError()
    if status == 403:
        raise AppDisabledError()

    success = 200 <= status < 300
    try:
        envelope = json.loads(content)
        if not isinstance(envelope, dict) or not isinstance(envelope.get("status"), bool):
            raise ValueError("not a response envelope")
    except ValueError as err:
        if success:
            raise DecodeError(str(err), truncate_body(content)) from None
        raise HttpStatusError(status, truncate_body(content)) from None

    if envelope["status"]:
        try:
            return parse(envelope.get("data"))
        except p.ParseError as err:
            raise DecodeError(str(err), truncate_body(content)) from None

    code = envelope.get("code", 0)
    if isinstance(code, bool) or not isinstance(code, int):
        raise DecodeError("`code` is not an integer", truncate_body(content))
    message = envelope.get("message")
    message = message if isinstance(message, str) else ""
    if code == _CODE_TOKEN_ERROR:
        raise UnauthorizedError()
    if code == _CODE_APP_DISABLED:
        raise AppDisabledError()
    raise ServiceError(operation, errors.get(code), code, message)
