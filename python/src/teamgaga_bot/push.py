"""Push connection: the platform pushes messages and events to the bot over a long-lived
connection.

The SDK handles the handshake, heartbeat replies, and automatic reconnects. You only read
events in order::

    from teamgaga_bot.push import Message, Reconnecting

    async with client.push() as stream:
        async for event in stream:
            match event:
                case Message():
                    print(event.content)
                case Reconnecting():
                    print(f"disconnected ({event.reason}), reconnect #{event.attempt}")

Limits to know about:

- **Content produced while you are offline is queued.** The platform keeps a queue of at most
  10000 items per bot. Content created while you are disconnected is delivered all at once
  after reconnect, so right after connecting you may receive a batch of old events.
- **At most once.** An item is deleted from the queue when it is taken out. There is no
  sequence number and no acknowledgement, so it is lost if the program crashes before it is
  handled.
- **One bot should keep only one push connection at a time.** A new connection takes over the
  old one, and the server then closes the old connection. Multiple instances of the same bot
  kick each other off.
- **Consume promptly.** Frames are read as you iterate. If you read too slowly, the server
  treats you as a slow client and disconnects. Hand slow work to ``asyncio.create_task``.
"""

from __future__ import annotations

import asyncio
import json
import logging
import random
from collections.abc import AsyncIterator, Mapping
from dataclasses import dataclass, field
from enum import Enum
from types import TracebackType
from typing import Any, TypeAlias, cast

from websockets.asyncio.client import ClientConnection, connect
from websockets.exceptions import ConnectionClosed, InvalidStatus, InvalidURI, WebSocketException
from websockets.frames import Frame

from . import _parse as p
from .config import Config
from .errors import truncate_body
from .ids import ChannelId, CommunityId, MessageId, UserId
from .models import Attachment

__all__ = [
    "DEFAULT_IDLE_TIMEOUT",
    "MAX_BATCH_LIMIT",
    "MAX_RECONNECT_DELAY",
    "Author",
    "Callback",
    "Event",
    "EventPayload",
    "InteractionCreate",
    "MemberJoin",
    "MemberLeave",
    "Message",
    "MessageDelete",
    "PushError",
    "PushErrorKind",
    "PushFilter",
    "PushStream",
    "Reaction",
    "Reconnected",
    "Reconnecting",
    "Unknown",
]

logger = logging.getLogger("teamgaga_bot")

DEFAULT_IDLE_TIMEOUT = 90.0
"""Seconds with no data before the connection is treated as dead.

The server sends a heartbeat every 30 seconds.
"""
MAX_RECONNECT_DELAY = 60.0
"""Upper bound on the reconnect delay, in seconds."""
MAX_BATCH_LIMIT = 500
"""Upper bound on the number of items fetched in one pull."""

# Service codes seen during the handshake.
_CODE_NOT_FOUND = 1002
_CODE_TOKEN_ERROR = 1103
_CODE_APP_DISABLED = 4003
_CODE_WS_LIMIT = 4301


# ---------------------------------------------------------------------------
# Events
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Author:
    """Profile of the message sender."""

    nickname: str | None = None
    """Community nickname."""
    username: str | None = None
    """Username."""
    avatar: str | None = None
    """Avatar."""
    bot: bool | None = None
    """Whether this is a bot."""


@dataclass(frozen=True)
class Message:
    """A message a user sent in a channel.

    In a community channel, only messages that mention the bot are pushed by default. To
    receive every message, set ``privacy_mode`` to 1 in the developer console (the server's
    meaning is the opposite of the field name). Messages the bot sends itself are not pushed.
    """

    message_id: MessageId
    """Message ID."""
    channel_id: ChannelId
    """The channel it is in."""
    channel_type: int
    """Channel type. Compare with :class:`~teamgaga_bot.models.ChannelType`."""
    user_id: UserId
    """The sender."""
    community_id: CommunityId | None = None
    """The community it is in. ``None`` for a direct message."""
    author: Author | None = None
    """The sender's profile."""
    content: str | None = None
    """The body."""
    nonce: int | None = None
    """The nonce supplied by the sender."""
    attachments_json: str | None = None
    """The raw JSON string of the attachments. Parse it with :meth:`attachments`."""
    created_at: str | None = None
    """When it was sent."""

    def attachments(self) -> list[Attachment]:
        """Parse the attachments. Returns an empty list when there are none.

        Raises:
            ValueError: The attachment JSON is malformed.
        """
        raw = (self.attachments_json or "").strip()
        if raw in ("", "null"):
            return []
        return [Attachment.from_json(item) for item in p.as_list(json.loads(raw), "attachments")]


@dataclass(frozen=True)
class EventPayload:
    """Fields shared by events, plus the payload they carry."""

    community_id: CommunityId | None = None
    """Community."""
    channel_id: ChannelId | None = None
    """Channel."""
    user_id: UserId | None = None
    """The user who triggered the event."""
    message_id: MessageId | None = None
    """The related message."""
    created_at: int | None = None
    """Event time (Unix seconds)."""
    data: Any = None
    """Data carried by the event. The shape depends on the event kind."""


@dataclass(frozen=True)
class Reaction(EventPayload):
    """A reaction. Pushed only when a user reacts to **a message the bot itself sent**.

    ``data`` contains ``name`` (the emoji name, such as ``thumbs_up``) and ``enable``
    (``True`` to add, ``False`` to remove).
    """


@dataclass(frozen=True)
class MemberJoin(EventPayload):
    """A member joined the community.

    ``data`` contains ``event_id``, ``joined_at``, and ``join_method`` (``invite_code`` /
    ``exclusive_invite_code`` / ``direct`` / ``create`` / ``bot``). A join via invite code also
    includes ``inviter`` and ``code``.
    """


@dataclass(frozen=True)
class MemberLeave(EventPayload):
    """A member left the community (they left, or they were removed).

    ``data`` contains ``event_id`` and ``left_at``. A removal also includes ``executor``.
    """


@dataclass(frozen=True)
class MessageDelete(EventPayload):
    """A message was deleted."""


@dataclass(frozen=True)
class InteractionCreate(EventPayload):
    """A user ran a slash command.

    ``data`` contains ``app_id``, ``channel_id``, and the command payload ``data``
    (``command_id``, options, and so on). The server does not fill ``community_id`` today, so
    it is always ``None``.
    """


@dataclass(frozen=True)
class Callback(EventPayload):
    """A user callback."""


@dataclass(frozen=True)
class Unknown:
    """Content the SDK does not recognize, handed to you as-is.

    The server currently rewrites event names it does not recognize to ``"Unknown"``, so
    ``action`` here often does not contain the original event name. The event data is only
    in ``raw_json``.
    """

    action: str
    """The event name. An unparseable message uses ``"im"``; an unparseable frame ``"frame"``."""
    raw_json: str
    """The raw JSON."""


@dataclass(frozen=True)
class Reconnecting:
    """The connection dropped and will reconnect for the ``attempt``-th time after ``delay``.

    Messages and events the platform produces while disconnected stay in the platform queue
    (at most 10000 items) and are delivered after reconnect.
    """

    attempt: int
    """Which attempt this is, starting at 1."""
    delay: float
    """Seconds to wait before this reconnect."""
    reason: str
    """Why the connection dropped, or why the previous reconnect failed."""


@dataclass(frozen=True)
class Reconnected:
    """Reconnected successfully."""


Event: TypeAlias = (
    Message
    | Reaction
    | MemberJoin
    | MemberLeave
    | MessageDelete
    | InteractionCreate
    | Callback
    | Unknown
    | Reconnecting
    | Reconnected
)
"""One item from the push connection: a message, an event, or a connection-state change.

New kinds may be added later. Keep a fallback ``case _:`` when you match.
"""

_EVENT_TYPES: Mapping[str, type[EventPayload]] = {
    "Reaction": Reaction,
    "Join": MemberJoin,
    "Leave": MemberLeave,
    "DeleteMessage": MessageDelete,
    "InteractionCreate": InteractionCreate,
    "Callback": Callback,
}


def _compact(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def _opt_id(d: Mapping[str, Any], key: str) -> Any:
    try:
        return p.opt_id_value(d.get(key))
    except p.ParseError as err:
        raise p.ParseError(f"field `{key}`: {err}") from None


def _parse_message(raw: Any) -> Message:
    d = p.as_dict(raw, "message")
    author_raw = d.get("author")
    author = None
    if author_raw is not None:
        a = p.as_dict(author_raw, "author")
        author = Author(
            nickname=p.optional(a, "nickname", p.str_value),
            username=p.optional(a, "username", p.str_value),
            avatar=p.optional(a, "avatar", p.str_value),
            bot=p.optional(a, "bot", p.bool_value),
        )
    return Message(
        message_id=p.required(d, "message_id", p.id_value),  # type: ignore[arg-type]
        channel_id=p.required(d, "channel_id", p.id_value),  # type: ignore[arg-type]
        channel_type=p.required(d, "channel_type", p.int_value),
        user_id=p.required(d, "user_id", p.id_value),  # type: ignore[arg-type]
        community_id=_opt_id(d, "community_id"),
        author=author,
        content=p.optional(d, "content", p.str_value),
        nonce=p.optional(d, "nonce", p.flex_int_value),
        attachments_json=p.optional(d, "attachments", p.str_value),
        created_at=p.optional(d, "created_at", p.str_value),
    )


def _parse_event(raw: Any) -> Event:
    action = raw.get("action") if isinstance(raw, dict) else None
    action = action if isinstance(action, str) else ""
    kind = _EVENT_TYPES.get(action)
    if kind is None or not isinstance(raw, dict):
        return Unknown(action=action, raw_json=_compact(raw))
    try:
        payload = kind(
            community_id=_opt_id(raw, "community_id"),
            channel_id=_opt_id(raw, "channel_id"),
            user_id=_opt_id(raw, "user_id"),
            message_id=_opt_id(raw, "message_id"),
            created_at=p.optional(raw, "created_at", p.flex_int_value),
            data=raw.get("data"),
        )
        return cast("Event", payload)
    except p.ParseError:
        return Unknown(action=action, raw_json=_compact(raw))


def parse_frame(text: str) -> list[Event]:
    """Split one push frame into items.

    ``im`` holds messages and ``event`` holds events; both can appear together. A single item
    that fails to parse becomes :class:`Unknown` and does not affect the others.
    """
    try:
        frame = json.loads(text)
        if not isinstance(frame, dict):
            raise ValueError("frame is not an object")
        messages = frame.get("im")
        messages = [] if messages is None else messages
        events = frame.get("event")
        events = [] if events is None else events
        if not isinstance(messages, list) or not isinstance(events, list):
            raise ValueError("frame fields are not arrays")
    except ValueError:
        return [Unknown(action="frame", raw_json=text)]
    items: list[Event] = []
    for raw in messages:
        try:
            items.append(_parse_message(raw))
        except p.ParseError:
            items.append(Unknown(action="im", raw_json=_compact(raw)))
    items.extend(_parse_event(raw) for raw in events)
    return items


# ---------------------------------------------------------------------------
# Errors
# ---------------------------------------------------------------------------


class PushErrorKind(str, Enum):
    """Why a push connection failed."""

    UNAUTHORIZED = "unauthorized"
    """The Bot Token is invalid. The SDK does not reconnect."""
    APP_DISABLED = "app_disabled"
    """The app has been disabled. The SDK does not reconnect."""
    PUSH_DISABLED = "push_disabled"
    """Push is not enabled in this environment. The SDK does not reconnect."""
    CONNECTION_LIMIT = "connection_limit"
    """The server connection limit is full. The SDK waits and then reconnects."""
    RATE_LIMITED = "rate_limited"
    """Rate limited. The SDK waits and then reconnects."""
    HANDSHAKE = "handshake"
    """The handshake was rejected. 4xx (except 408 and 429) does not reconnect; the rest do."""
    INVALID_URL = "invalid_url"
    """The service URL could not be turned into a push URL."""
    IDLE_TIMEOUT = "idle_timeout"
    """No data arrived within the idle timeout. The SDK reconnects."""
    CLOSED = "closed"
    """The server closed the connection, for example because a new connection for the same bot
    took over. The SDK reconnects."""
    NETWORK = "network"
    """A network error. The SDK reconnects."""


_PUSH_MESSAGES = {
    PushErrorKind.UNAUTHORIZED: "bot token was rejected",
    PushErrorKind.APP_DISABLED: "the app behind this bot is disabled",
    PushErrorKind.PUSH_DISABLED: "push is not enabled on this server",
    PushErrorKind.CONNECTION_LIMIT: "the server has reached its connection limit",
    PushErrorKind.RATE_LIMITED: "rate limited",
    PushErrorKind.IDLE_TIMEOUT: "no data received within the idle timeout",
    PushErrorKind.CLOSED: "connection closed by server",
}


class PushError(Exception):
    """An error from the push connection."""

    def __init__(
        self,
        kind: PushErrorKind,
        detail: str = "",
        *,
        status: int | None = None,
        body: str = "",
    ) -> None:
        if kind is PushErrorKind.HANDSHAKE:
            text = f"handshake rejected with http status {status}"
        elif kind is PushErrorKind.INVALID_URL:
            text = f"invalid push url: {detail}"
        elif kind is PushErrorKind.NETWORK:
            text = f"network error: {detail}" if detail else "network error"
        else:
            text = _PUSH_MESSAGES[kind]
        super().__init__(text)
        self.kind = kind
        """Why it failed."""
        self.status = status
        """The HTTP status of a rejected handshake."""
        self.body = body
        """The response body of a rejected handshake, truncated to 1 KiB."""

    @property
    def fatal(self) -> bool:
        """Whether this error is unrecoverable. Unrecoverable errors do not trigger a reconnect."""
        if self.kind in (
            PushErrorKind.UNAUTHORIZED,
            PushErrorKind.APP_DISABLED,
            PushErrorKind.PUSH_DISABLED,
            PushErrorKind.INVALID_URL,
        ):
            return True
        if self.kind is PushErrorKind.HANDSHAKE and self.status is not None:
            return 400 <= self.status < 500 and self.status not in (408, 429)
        return False


def handshake_error(status: int, body: bytes) -> PushError:
    """On a failed handshake, the platform reports the reason as an HTTP status, or as HTTP 200
    plus a service envelope."""
    if status == 401:
        return PushError(PushErrorKind.UNAUTHORIZED)
    if status == 403:
        return PushError(PushErrorKind.APP_DISABLED)
    if status == 429:
        return PushError(PushErrorKind.RATE_LIMITED)
    code = None
    try:
        envelope = json.loads(body)
        if isinstance(envelope, dict):
            code = envelope.get("code")
    except ValueError:
        pass
    if code == _CODE_TOKEN_ERROR:
        return PushError(PushErrorKind.UNAUTHORIZED)
    if code == _CODE_APP_DISABLED:
        return PushError(PushErrorKind.APP_DISABLED)
    if code == _CODE_NOT_FOUND:
        return PushError(PushErrorKind.PUSH_DISABLED)
    if code == _CODE_WS_LIMIT:
        return PushError(PushErrorKind.CONNECTION_LIMIT)
    return PushError(PushErrorKind.HANDSHAKE, status=status, body=truncate_body(body))


def reconnect_delay(attempt: int) -> float:
    """Delay before reconnect attempt ``attempt``: 1s, 2s, 4s, and so on, capped at 60s, plus up
    to 25% jitter."""
    base = min(float(1 << min(max(attempt - 1, 0), 6)), MAX_RECONNECT_DELAY)
    return min(base * (1 + random.random() / 4), MAX_RECONNECT_DELAY)


# ---------------------------------------------------------------------------
# Connection
# ---------------------------------------------------------------------------


class PushFilter(str, Enum):
    """Which content to receive."""

    ALL = "all"
    """Messages and events (the default)."""
    MESSAGES = "im"
    """Messages only."""
    EVENTS = "event"
    """Events only."""


class _Connection(ClientConnection):
    """Records when the last frame of any kind arrived, heartbeat pings included.

    ``recv()`` only returns data frames, but the server's heartbeat is a ping. The idle
    timeout must count pings too, or a quiet but healthy connection looks dead.
    """

    last_frame_at: float = 0.0

    def process_event(self, event: Any) -> None:
        if isinstance(event, Frame):
            self.last_frame_at = self.loop.time()
        super().process_event(event)


@dataclass
class _Target:
    url: str
    headers: dict[str, str] = field(repr=False)
    user_agent: str
    open_timeout: float
    idle_timeout: float


class PushStream:
    """A push connection. Use it with ``async with``, then iterate it with ``async for``.

    Entering the context opens the connection; a failure on the first connect raises
    :class:`PushError` right away. Later disconnects are reconnected automatically, and you are
    told with :class:`Reconnecting` / :class:`Reconnected` around each attempt. Only an
    unrecoverable case (invalid token, disabled app, or push not enabled on the platform)
    raises :class:`PushError` from the iteration and ends it. Leaving the context closes the
    connection.

    Create it with :meth:`Client.push() <teamgaga_bot.Client.push>`.
    """

    def __init__(
        self,
        config: Config,
        *,
        filter: PushFilter,
        batch_limit: int | None,
        idle_timeout: float,
        user_agent: str,
    ) -> None:
        base = config.base_url
        if base.startswith("https://"):
            ws_base = "wss://" + base[len("https://") :]
        elif base.startswith("http://"):
            ws_base = "ws://" + base[len("http://") :]
        else:  # pragma: no cover - Config already rejects this
            raise PushError(PushErrorKind.INVALID_URL, base)
        query = []
        if filter is not PushFilter.ALL:
            query.append(f"filter={filter.value}")
        if batch_limit is not None:
            query.append(f"limit={min(max(int(batch_limit), 1), MAX_BATCH_LIMIT)}")
        url = f"{ws_base}/bot/ws" + (f"?{'&'.join(query)}" if query else "")
        self._target = _Target(
            url=url,
            headers={"Authorization": config.token.authorization()},
            user_agent=user_agent,
            # The handshake adds one more TLS and upgrade round trip than a normal request,
            # so leave extra room.
            open_timeout=config.connect_timeout + config.timeout,
            idle_timeout=idle_timeout,
        )
        self._socket: _Connection | None = None
        self._closed = False
        self._iterating = False

    def __repr__(self) -> str:
        return f"PushStream(url={self._target.url!r})"

    async def connect(self) -> None:
        """Open the connection. ``async with`` calls this for you.

        Raises:
            PushError: The first connect failed.
        """
        if self._socket is None:
            self._socket = await self._open()

    async def close(self) -> None:
        """Close the connection. ``async with`` calls this for you."""
        self._closed = True
        socket, self._socket = self._socket, None
        if socket is not None:
            await socket.close()

    async def __aenter__(self) -> PushStream:
        await self.connect()
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        await self.close()

    def __aiter__(self) -> AsyncIterator[Event]:
        if self._iterating:
            raise RuntimeError("a PushStream can only be iterated once")
        self._iterating = True
        return self._run()

    async def _open(self) -> _Connection:
        target = self._target
        try:
            socket = await connect(
                target.url,
                additional_headers=target.headers,
                user_agent_header=target.user_agent,
                open_timeout=target.open_timeout,
                # The server sends the heartbeat; the client only answers it.
                ping_interval=None,
                create_connection=_Connection,
            )
        except InvalidStatus as err:
            raise handshake_error(
                err.response.status_code, bytes(err.response.body or b"")
            ) from None
        except InvalidURI as err:
            raise PushError(PushErrorKind.INVALID_URL, str(err)) from None
        except asyncio.TimeoutError:
            raise PushError(PushErrorKind.NETWORK, "handshake timed out") from None
        except (OSError, WebSocketException) as err:
            raise PushError(PushErrorKind.NETWORK, str(err) or type(err).__name__) from err
        assert isinstance(socket, _Connection)
        socket.last_frame_at = socket.loop.time()
        return socket

    async def _recv(self, socket: _Connection) -> str:
        """Read the next data frame. Raises :class:`PushError` when the connection is lost."""
        idle = self._target.idle_timeout
        loop = asyncio.get_running_loop()
        while True:
            remaining = socket.last_frame_at + idle - loop.time()
            if remaining <= 0:
                raise PushError(PushErrorKind.IDLE_TIMEOUT)
            try:
                # Cancelling recv() is safe: no frame is lost.
                data = await asyncio.wait_for(socket.recv(), timeout=remaining)
            except asyncio.TimeoutError:
                continue  # A ping may have arrived meanwhile; recheck the deadline.
            except ConnectionClosed:
                raise PushError(PushErrorKind.CLOSED) from None
            except (OSError, WebSocketException) as err:
                raise PushError(PushErrorKind.NETWORK, str(err) or type(err).__name__) from err
            return data.decode("utf-8", "replace") if isinstance(data, bytes) else data

    async def _run(self) -> AsyncIterator[Event]:
        if self._closed:
            return
        if self._socket is None:
            raise RuntimeError("enter the PushStream with `async with` before iterating it")
        while not self._closed:
            socket = self._socket
            assert socket is not None
            try:
                while True:
                    text = await self._recv(socket)
                    for event in parse_frame(text):
                        yield event
            except PushError as err:
                if self._closed:
                    return
                cause = err
            logger.warning("teamgaga push connection lost: %s", cause)
            await socket.close()

            attempt = 0
            while True:
                attempt += 1
                delay = reconnect_delay(attempt)
                yield Reconnecting(attempt=attempt, delay=delay, reason=str(cause))
                await asyncio.sleep(delay)
                if self._closed:
                    return
                try:
                    self._socket = await self._open()
                    break
                except PushError as err:
                    if err.fatal:
                        self._closed = True
                        raise
                    cause = err
            yield Reconnected()
