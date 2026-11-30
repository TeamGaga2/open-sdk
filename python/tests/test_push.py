"""Push connection: frame parsing, receiving, reconnecting, handshake failures, and idle
detection. A local WebSocket server stands in for the platform."""

from __future__ import annotations

import asyncio
import json
from collections.abc import AsyncIterator, Awaitable, Callable
from contextlib import asynccontextmanager

import pytest
from websockets.asyncio.server import ServerConnection, serve

from teamgaga_bot import Client, PushError, PushErrorKind, PushFilter, PushStream
from teamgaga_bot import push as push_module
from teamgaga_bot.push import (
    Event,
    InteractionCreate,
    MemberJoin,
    Message,
    Reaction,
    Reconnected,
    Reconnecting,
    Unknown,
    handshake_error,
    parse_frame,
    reconnect_delay,
)

TOKEN = "push-token"

FRAME = json.dumps(
    {
        "im": [
            {
                "message_id": "2",
                "channel_id": "1",
                "user_id": "7",
                "channel_type": 0,
                "content": "hi",
            }
        ],
        "event": [
            {
                "action": "Reaction",
                "channel_id": "1",
                "message_id": "2",
                "user_id": "7",
                "data": {"name": "👍"},
            }
        ],
    }
)


# ---------------------------------------------------------------------------
# Frame parsing
# ---------------------------------------------------------------------------


def test_parses_messages_and_events_in_one_frame() -> None:
    frame = json.dumps(
        {
            "im": [
                {
                    "community_id": "9",
                    "channel_id": "1",
                    "user_id": "94821959711330304",
                    "author": {
                        "avatar": "a.png",
                        "bot": False,
                        "nickname": "yuxuan",
                        "username": "yuxuan9506",
                    },
                    "message_id": "2",
                    "channel_type": 0,
                    "flags": "0",
                    "content": "/guide",
                    "nonce": "5",
                    "attachments": '[{"filename":"a.png","url":"https://x/a.png","size":3}]',
                }
            ],
            "event": [
                {
                    "action": "Join",
                    "community_id": "9",
                    "user_id": "5",
                    "data": {"event_id": "x", "join_method": "direct"},
                    "created_at": "100",
                },
                {"action": "Unknown", "data": {"k": 1}},
                {"action": "Reaction", "data": {"name": "👍"}, "channel_id": "1"},
                {"action": "InteractionCreate", "community_id": "", "data": {"data": {}}},
            ],
        }
    )
    events = parse_frame(frame)
    assert len(events) == 5
    message = events[0]
    assert isinstance(message, Message)
    assert message.community_id == 9
    assert message.user_id == 94821959711330304
    assert message.nonce == 5
    assert message.author is not None and message.author.nickname == "yuxuan"
    assert message.attachments()[0].filename == "a.png"
    join = events[1]
    assert isinstance(join, MemberJoin)
    assert join.created_at == 100
    assert join.data["join_method"] == "direct"
    assert events[2] == Unknown(action="Unknown", raw_json='{"action":"Unknown","data":{"k":1}}')
    assert isinstance(events[3], Reaction)
    interaction = events[4]
    assert isinstance(interaction, InteractionCreate) and interaction.community_id is None


def test_bad_items_do_not_poison_the_frame() -> None:
    events = parse_frame(
        '{"im":[{"oops":1},{"message_id":"2","channel_id":"1","user_id":"3","channel_type":0}]}'
    )
    assert isinstance(events[0], Unknown) and events[0].action == "im"
    assert isinstance(events[1], Message)
    assert events[1].attachments() == []
    for text in ("not json", "[]", '{"im":{}}'):
        only = parse_frame(text)
        assert len(only) == 1 and isinstance(only[0], Unknown) and only[0].action == "frame"
    assert parse_frame('{"im":null,"event":null}') == []


def test_handshake_errors() -> None:
    assert handshake_error(401, b"").kind is PushErrorKind.UNAUTHORIZED
    assert handshake_error(403, b'{"status":false,"code":1002}').kind is PushErrorKind.APP_DISABLED
    assert (
        handshake_error(200, b'{"status":false,"code":1002,"message":""}').kind
        is PushErrorKind.PUSH_DISABLED
    )
    limit = handshake_error(200, b'{"status":false,"code":4301}')
    assert limit.kind is PushErrorKind.CONNECTION_LIMIT and not limit.fatal
    assert handshake_error(405, b"Request method must be `CONNECT`").fatal
    assert not handshake_error(502, b"bad gateway").fatal
    assert not handshake_error(408, b"").fatal


def test_reconnect_delay_grows_and_caps() -> None:
    assert 1 <= reconnect_delay(1) < 2
    assert 4 <= reconnect_delay(3) <= 5
    assert reconnect_delay(20) == push_module.MAX_RECONNECT_DELAY


def test_push_url() -> None:
    client = Client(TOKEN, base_url="https://open.teamgaga.com/api")
    stream = client.push(filter=PushFilter.EVENTS, batch_limit=10_000)
    assert (
        repr(stream)
        == "PushStream(url='wss://open.teamgaga.com/api/bot/ws?filter=event&limit=500')"
    )
    assert TOKEN not in repr(stream)


# ---------------------------------------------------------------------------
# Against a local server
# ---------------------------------------------------------------------------

Handler = Callable[[ServerConnection], Awaitable[None]]


@asynccontextmanager
async def ws_server(*handlers: Handler) -> AsyncIterator[tuple[Client, list[ServerConnection]]]:
    """Serve one handler per incoming connection, in order. Yields a client pointed at it."""
    seen: list[ServerConnection] = []
    queue = list(handlers)

    async def handle(ws: ServerConnection) -> None:
        seen.append(ws)
        handler = queue.pop(0) if queue else hold
        await handler(ws)

    async with serve(handle, "127.0.0.1", 0, ping_interval=None) as server:
        port = server.sockets[0].getsockname()[1]
        yield Client(TOKEN, base_url=f"http://127.0.0.1:{port}/api"), seen


async def hold(ws: ServerConnection) -> None:
    await ws.wait_closed()


async def reject_server(responses: list[tuple[str, str]]) -> tuple[asyncio.Server, int]:
    """Answer each TCP connection with a raw HTTP response, simulating a rejected handshake."""

    async def handle(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        await reader.readuntil(b"\r\n\r\n")
        status_line, body = responses.pop(0)
        writer.write(
            (
                f"HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\n"
                f"content-length: {len(body)}\r\nconnection: close\r\n\r\n{body}"
            ).encode()
        )
        await writer.drain()
        writer.close()

    server = await asyncio.start_server(handle, "127.0.0.1", 0)
    return server, server.sockets[0].getsockname()[1]


async def next_event(iterator: AsyncIterator[Event]) -> Event:
    return await asyncio.wait_for(iterator.__anext__(), timeout=10)


@pytest.fixture
def fast_reconnect(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(push_module, "reconnect_delay", lambda attempt: 0.05)


@pytest.mark.anyio
async def test_receives_messages_and_events_and_answers_heartbeat() -> None:
    answered = asyncio.get_running_loop().create_future()

    async def handler(ws: ServerConnection) -> None:
        pong = await ws.ping()
        await ws.send(FRAME)
        try:
            await asyncio.wait_for(pong, timeout=5)
            answered.set_result(True)
        except asyncio.TimeoutError:
            answered.set_result(False)
        await ws.wait_closed()

    async with ws_server(handler) as (client, seen):
        async with client.push(filter=PushFilter.MESSAGES, batch_limit=100) as stream:
            events = aiter(stream)
            message = await next_event(events)
            assert isinstance(message, Message)
            assert message.channel_id == 1 and message.content == "hi"
            assert isinstance(await next_event(events), Reaction)
            assert await asyncio.wait_for(answered, 5), "client did not answer the heartbeat"
        request = seen[0].request
        assert request is not None
        assert request.path == "/api/bot/ws?filter=im&limit=100"
        assert request.headers["Authorization"] == f"Bot {TOKEN}"
        assert request.headers["User-Agent"].startswith("teamgaga-bot-python/")


@pytest.mark.anyio
async def test_reconnects_after_server_closes() -> None:
    async def first(ws: ServerConnection) -> None:
        # Push one frame, then close (a stand-in for a takeover or a gateway drop).
        await ws.send(FRAME)
        await ws.close()

    async def second(ws: ServerConnection) -> None:
        await ws.send(FRAME)
        await ws.wait_closed()

    async with ws_server(first, second) as (client, seen), client.push() as stream:
        events = aiter(stream)
        assert isinstance(await next_event(events), Message)
        assert isinstance(await next_event(events), Reaction)
        notice = await next_event(events)
        assert isinstance(notice, Reconnecting)
        assert notice.attempt == 1
        assert notice.delay >= 1
        assert notice.reason == "connection closed by server"
        assert isinstance(await next_event(events), Reconnected)
        assert isinstance(await next_event(events), Message)
        assert len(seen) == 2


@pytest.mark.anyio
async def test_idle_connection_is_detected(fast_reconnect: None) -> None:
    async def silent(ws: ServerConnection) -> None:
        # Say nothing after the connection is up: a half-open connection.
        await asyncio.sleep(10)

    async with ws_server(silent, silent) as (client, _), client.push(idle_timeout=0.3) as stream:
        notice = await next_event(aiter(stream))
        assert isinstance(notice, Reconnecting)
        assert notice.reason == str(PushError(PushErrorKind.IDLE_TIMEOUT))


@pytest.mark.anyio
async def test_heartbeat_pings_keep_a_quiet_connection_alive() -> None:
    async def pings_only(ws: ServerConnection) -> None:
        for _ in range(10):
            await asyncio.sleep(0.1)
            await ws.ping()
        await ws.send(FRAME)
        await ws.wait_closed()

    async with ws_server(pings_only) as (client, _), client.push(idle_timeout=0.3) as stream:
        # A full second of pings and no data must not look idle.
        first = await next_event(aiter(stream))
        assert isinstance(first, Message), first


@pytest.mark.anyio
@pytest.mark.parametrize(
    ("status_line", "body", "kind"),
    [
        ("200 OK", '{"status":false,"code":1002,"message":"","data":null}', "push_disabled"),
        ("200 OK", '{"status":false,"code":4301,"message":"","data":null}', "connection_limit"),
        ("401 Unauthorized", '{"status":false,"code":1103}', "unauthorized"),
        ("403 Forbidden", '{"status":false,"code":1002}', "app_disabled"),
        ("405 Method Not Allowed", "Request method must be `CONNECT`", "handshake"),
    ],
)
async def test_handshake_business_codes(status_line: str, body: str, kind: str) -> None:
    server, port = await reject_server([(status_line, body)])
    async with server:
        client = Client(TOKEN, base_url=f"http://127.0.0.1:{port}/api")
        with pytest.raises(PushError) as info:
            async with client.push():
                pass
    assert info.value.kind == kind


@pytest.mark.anyio
async def test_first_connect_network_error() -> None:
    client = Client(TOKEN, base_url="http://127.0.0.1:1/api")
    with pytest.raises(PushError) as info:
        await client.push().connect()
    assert info.value.kind is PushErrorKind.NETWORK
    assert not info.value.fatal


@pytest.mark.anyio
async def test_fatal_error_during_reconnect_ends_the_stream(fast_reconnect: None) -> None:
    reject, reject_port = await reject_server([("401 Unauthorized", "{}")])

    async def close_then_reset_token(ws: ServerConnection) -> None:
        await ws.close()

    async with reject, ws_server(close_then_reset_token) as (client, _):
        stream = client.push()
        async with stream:
            # The token is reset in the meantime: the next handshake goes to the rejecting server.
            stream._target.url = f"ws://127.0.0.1:{reject_port}/api/bot/ws"
            events = aiter(stream)
            assert isinstance(await next_event(events), Reconnecting)
            with pytest.raises(PushError) as info:
                await next_event(events)
            assert info.value.kind is PushErrorKind.UNAUTHORIZED
            with pytest.raises(StopAsyncIteration):
                await next_event(events)


@pytest.mark.anyio
async def test_leaving_the_context_closes_the_connection() -> None:
    closed = asyncio.get_running_loop().create_future()

    async def handler(ws: ServerConnection) -> None:
        await ws.wait_closed()
        closed.set_result(True)

    async with ws_server(handler) as (client, _):
        async with client.push():
            pass
        assert await asyncio.wait_for(closed, timeout=5)


@pytest.mark.anyio
async def test_iterating_requires_entering_first() -> None:
    stream: PushStream = Client(TOKEN).push()
    with pytest.raises(RuntimeError):
        await aiter(stream).__anext__()
    with pytest.raises(RuntimeError):
        aiter(stream)
