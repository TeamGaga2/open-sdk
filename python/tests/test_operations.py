"""Success and failure cases for each API, checked against the tgg-open route table's path,
method, and body."""

from __future__ import annotations

from collections.abc import Awaitable, Callable
from datetime import timedelta
from typing import Any

import httpx
import pytest

from teamgaga_bot import (
    Attachment,
    BatchSendResult,
    BuildError,
    ChannelMessage,
    ChannelType,
    Client,
    Command,
    CommandChoice,
    CommandOption,
    CommandOptionType,
    CommandType,
    CreatedChannel,
    DecodeError,
    InviteCodeState,
    MessageType,
    RateLimitedError,
    SentMessage,
    ServiceError,
    ServiceErrorKind,
    UnauthorizedError,
    UserCard,
    UserCardImage,
    UserCardLine,
    VisibleLevel,
)

from .conftest import FakeServer, fail, ok

pytestmark = pytest.mark.anyio

C, CH, M, U, BOT, ROLE = 9, 1, 2, 7, 20, 3

Call = Callable[[Client], Awaitable[Any]]

USER = {"user_id": "7", "username": "u", "nickname": "n"}


# ---------------------------------------------------------------------------
# Request shape: method, path, query, body; and how the response is parsed.
# ---------------------------------------------------------------------------

ROUTES: list[tuple[str, Call, str, str, dict[str, str], Any, Any, Callable[[Any], object]]] = [
    (
        "get_me",
        lambda c: c.get_me(),
        "GET",
        "/v1/me",
        {},
        None,
        {"bot_id": "20", "name": "b", "token": "secret", "permissions": "8", "privacy_mode": 1},
        lambda r: (r.bot_id == BOT and r.permissions == 8 and r.privacy_mode == 1) or _fail(r),
    ),
    (
        "get_user",
        lambda c: c.get_user(user_id=U, community_id=C),
        "GET",
        "/v1/users/7",
        {"community_id": "9"},
        None,
        {**USER, "joined_at": 100, "community_joined_at": 200, "bot": 1, "role_ids": ["3"]},
        lambda r: (
            (
                r.registered_at == 100
                and r.community_joined_at == 200
                and r.is_bot is True
                and r.role_ids == [3]
            )
            or _fail(r)
        ),
    ),
    (
        "set_user_card",
        lambda c: c.set_user_card(
            user_id=U,
            community_id=C,
            card=UserCard(
                "Level 30",
                lower="Top 1%",
                image=UserCardImage("https://x/i.png", "i.png", "image/png", 10, 1, 2),
                secondary=[UserCardLine("Rank", "Gold")],
            ),
            provider_user_id="p1",
        ),
        "POST",
        "/v1/users/7/cards",
        {},
        {
            "community_id": "9",
            "data": {
                "primary": {
                    "upper": "Level 30",
                    "lower": "Top 1%",
                    "image": {
                        "file_name": "i.png",
                        "size": 10,
                        "url": "https://x/i.png",
                        "width": 1,
                        "height": 2,
                        "content_type": "image/png",
                    },
                },
                "secondary": [{"upper": "Rank", "lower": "Gold"}],
            },
            "provider_user_id": "p1",
        },
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "delete_user_card",
        lambda c: c.delete_user_card(user_id=U, community_id=C),
        "DELETE",
        "/v1/users/7/cards",
        {"community_id": "9"},
        None,
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "list_channels",
        lambda c: c.list_channels(community_id=C),
        "GET",
        "/v1/communities/9/channels",
        {},
        None,
        [
            {
                "channel_id": "1",
                "community_id": "9",
                "parent_id": "0",
                "name": "general",
                "type": 13,
                "link": "https://x",
            }
        ],
        lambda r: (r[0].channel_type == ChannelType.LINK and r[0].parent_id == 0) or _fail(r),
    ),
    (
        "list_channels(null)",
        lambda c: c.list_channels(community_id=C),
        "GET",
        "/v1/communities/9/channels",
        {},
        None,
        None,
        lambda r: r == [] or _fail(r),
    ),
    (
        "create_link_channel",
        lambda c: c.create_link_channel(
            community_id=C, name="  docs ", link=" https://x.com ", parent_id=5
        ),
        "POST",
        "/v1/communities/9/channels",
        {},
        {"name": "docs", "link": "https://x.com", "parent_id": "5"},
        {"channel_id": "44"},
        lambda r: r == CreatedChannel(channel_id=44) or _fail(r),  # type: ignore[arg-type]
    ),
    (
        "update_link_channel",
        lambda c: c.update_link_channel(community_id=C, channel_id=CH, link="teamgaga://x"),
        "PATCH",
        "/v1/communities/9/channels/1",
        {},
        {"link": "teamgaga://x"},
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "get_community",
        lambda c: c.get_community(community_id=C),
        "GET",
        "/v1/communities/9",
        {},
        None,
        {"community_id": "9", "owner_id": "7", "name": "c", "private": True},
        lambda r: (r.owner_id == U and r.private and r.icon == "") or _fail(r),
    ),
    (
        "get_member_count",
        lambda c: c.get_member_count(community_id=C),
        "GET",
        "/v1/communities/9/members/count",
        {},
        None,
        42,
        lambda r: r == 42 or _fail(r),
    ),
    (
        "get_member_count(negative)",
        lambda c: c.get_member_count(community_id=C),
        "GET",
        "/v1/communities/9/members/count",
        {},
        None,
        -1,
        lambda r: r == 0 or _fail(r),
    ),
    (
        "get_community_owner",
        lambda c: c.get_community_owner(community_id=C),
        "GET",
        "/v1/communities/9/owner",
        {},
        None,
        "7",
        lambda r: r == U or _fail(r),
    ),
    (
        "list_members",
        lambda c: c.list_members(community_id=C, page=2, limit=50, keyword="yu"),
        "GET",
        "/v1/communities/9/members",
        {"limit": "50", "after": "2", "keyword": "yu"},
        None,
        [USER],
        lambda r: (len(r) == 1 and r[0].user_id == U) or _fail(r),
    ),
    (
        "list_members(defaults)",
        lambda c: c.list_members(community_id=C),
        "GET",
        "/v1/communities/9/members",
        {},
        None,
        None,
        lambda r: r == [] or _fail(r),
    ),
    (
        "list_roles",
        lambda c: c.list_roles(community_id=C),
        "GET",
        "/v1/communities/9/roles",
        {},
        None,
        [{"community_id": "9", "role_id": "3", "name": "r", "permissions": -1}],
        lambda r: r[0].permissions == (1 << 64) - 1 or _fail(r),
    ),
    (
        "list_role_members",
        lambda c: c.list_role_members(community_id=C, role_id=ROLE, after=U, limit=50),
        "GET",
        "/v1/communities/9/roles/3/members",
        {"limit": "50", "after": "7"},
        None,
        [USER],
        lambda r: len(r) == 1 or _fail(r),
    ),
    (
        "update_member_roles",
        lambda c: c.update_member_roles(community_id=C, member_id=U, add=[3, 4], remove=[5]),
        "PATCH",
        "/v1/communities/9/roles",
        {},
        {"member_id": "7", "add_role_ids": ["3", "4"], "del_role_ids": ["5"]},
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "unban_member",
        lambda c: c.unban_member(community_id=C, user_id=U),
        "DELETE",
        "/v1/communities/9/ban",
        {"user_id": "7"},
        None,
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "mute_member",
        lambda c: c.mute_member(
            community_id=C, user_id=U, duration=timedelta(minutes=1), channel_id=CH
        ),
        "POST",
        "/v1/communities/9/members/7/mute",
        {},
        {"mute_time": 60, "channel_id": "1"},
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "unmute_member",
        lambda c: c.unmute_member(community_id=C, user_id=U),
        "DELETE",
        "/v1/communities/9/members/7/mute",
        {},
        None,
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "get_invite_code_status",
        lambda c: c.get_invite_code_status(code="abc-1_X"),
        "GET",
        "/v1/invite-codes/abc-1_X",
        {},
        None,
        {"status": "valid", "community_id": "9", "inviter_id": "7", "expires_at": None},
        lambda r: (r.status is InviteCodeState.VALID and r.community_id == C) or _fail(r),
    ),
    (
        "get_invite_code_status(unknown state)",
        lambda c: c.get_invite_code_status(code="abc"),
        "GET",
        "/v1/invite-codes/abc",
        {},
        None,
        {"status": "paused"},
        lambda r: r.status == "paused" or _fail(r),
    ),
    (
        "send_message",
        lambda c: c.send_message(
            channel_id=CH,
            content="hi",
            attachments=[Attachment("a.png", "https://x/a.png", 3, width=1, height=2)],
            ephemeral_to=[U],
            allow_user_reactions=True,
            reactions=["👍"],
            message_type=MessageType.RICH_TEXT,
            quote=M,
            nonce=99,
        ),
        "POST",
        "/v1/messages",
        {},
        {
            "channel_id": "1",
            "content": "hi",
            "attachments": [
                {"filename": "a.png", "url": "https://x/a.png", "size": 3, "width": 1, "height": 2}
            ],
            "ephemeral": True,
            "user_ids": ["7"],
            "disable_reactions": False,
            "reactions": [{"name": "👍"}],
            "type": 7,
            "quote_id": "2",
            "nonce": "99",
        },
        {"message_id": "123"},
        lambda r: r == SentMessage(message_id=123) or _fail(r),  # type: ignore[arg-type]
    ),
    (
        "send_message(minimal)",
        lambda c: c.send_message(channel_id=CH, content="hi"),
        "POST",
        "/v1/messages",
        {},
        {"channel_id": "1", "content": "hi"},
        {"message_id": 5},
        lambda r: r.message_id == 5 or _fail(r),
    ),
    (
        "send_markdown_message",
        lambda c: c.send_markdown_message(
            channel_id=CH, content="**hi**", title="T", ephemeral_to=[U], quote=M, nonce=-3
        ),
        "POST",
        "/v1/md_messages",
        {},
        {
            "channel_id": "1",
            "content": "**hi**",
            "title": "T",
            "ephemeral": True,
            "user_ids": ["7"],
            "quote_id": "2",
            "nonce": "-3",
        },
        {"message_id": "124"},
        lambda r: r.message_id == 124 or _fail(r),
    ),
    (
        "batch_send_message",
        lambda c: c.batch_send_message(channel_ids=[1, 4], content="hi"),
        "POST",
        "/v1/messages/batch",
        {},
        {"items": [{"content": "hi", "channel_ids": ["1", "4"]}]},
        ["4"],
        lambda r: r == BatchSendResult(failed_channel_ids=[4]) or _fail(r),  # type: ignore[list-item]
    ),
    (
        "get_message",
        lambda c: c.get_message(channel_id=CH, message_id=M),
        "GET",
        "/v1/channels/1/messages/2",
        {},
        None,
        {"message_id": "2", "channel_id": "1", "author_id": "7", "type": 0, "content": "x"},
        lambda r: (
            r
            == ChannelMessage(message_id=2, channel_id=1, author_id=7, message_type=0, content="x")  # type: ignore[arg-type]
            or _fail(r)
        ),
    ),
    (
        "edit_message",
        lambda c: c.edit_message(
            channel_id=CH, message_id=M, content="new", attachments=[Attachment("f", "u", 1)]
        ),
        "PATCH",
        "/v1/messages/2",
        {},
        {
            "channel_id": "1",
            "content": "new",
            "attachments": [{"filename": "f", "url": "u", "size": 1}],
        },
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "retract_message",
        lambda c: c.retract_message(channel_id=CH, message_id=M),
        "DELETE",
        "/v1/channels/1/messages/2",
        {},
        None,
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "set_reaction",
        lambda c: c.set_reaction(channel_id=CH, message_id=M, name="👍", enabled=False),
        "PATCH",
        "/v1/channels/1/messages/2/reaction",
        {},
        {"name": "👍", "enable": False},
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "set_message_slots",
        lambda c: c.set_message_slots(
            channel_id=CH, message_id=M, member_id=U, slots=["count_1", "user_2"]
        ),
        "POST",
        "/v1/messages/keys",
        {},
        {"keys": ["count_1", "user_2"], "member_id": "7", "message_id": "2", "channel_id": "1"},
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "install_commands",
        lambda c: c.install_commands(
            bot_id=BOT,
            commands=[
                Command(
                    "roll",
                    CommandType.APPLICATION_COMMAND,
                    description="Roll a die",
                    visible_level=VisibleLevel.COMMUNITY,
                    options=[
                        CommandOption(
                            "sides",
                            CommandOptionType.INTEGER,
                            required=True,
                            choices=[CommandChoice("Six-sided", 6)],
                        )
                    ],
                ),
                Command(
                    "web",
                    CommandType.H5,
                    command_id=8,
                    content={"url": "https://x.com"},
                ),
            ],
        ),
        "PUT",
        "/v1/apps/20/commands",
        {},
        [
            {
                "name": "roll",
                "description": "Roll a die",
                "visible_level": 3,
                "type": 3,
                "options": [
                    {
                        "name": "sides",
                        "description": None,
                        "type": 4,
                        "required": True,
                        "choices": [{"name": "Six-sided", "value": 6}],
                    }
                ],
            },
            {
                "name": "web",
                "description": None,
                "visible_level": 0,
                "type": 1,
                "command_id": "8",
                "content": {"url": "https://x.com"},
            },
        ],
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "update_command",
        lambda c: c.update_command(
            bot_id=BOT, command_id=8, command=Command("roll", CommandType.H5, pin=5)
        ),
        "PATCH",
        "/v1/apps/20/commands",
        {},
        {
            "name": "roll",
            "description": None,
            "visible_level": 0,
            "type": 1,
            "command_id": "8",
            "pin": 5,
        },
        None,
        lambda r: r is None or _fail(r),
    ),
    (
        "delete_command",
        lambda c: c.delete_command(bot_id=BOT, command_id=8),
        "DELETE",
        "/v1/apps/20/commands/8",
        {},
        None,
        None,
        lambda r: r is None or _fail(r),
    ),
]


def _fail(result: Any) -> bool:
    raise AssertionError(f"unexpected result: {result!r}")


@pytest.mark.parametrize(
    ("call", "method", "path", "query", "body", "data", "check"),
    [route[1:] for route in ROUTES],
    ids=[route[0] for route in ROUTES],
)
async def test_route(
    server: FakeServer,
    call: Call,
    method: str,
    path: str,
    query: dict[str, str],
    body: Any,
    data: Any,
    check: Callable[[Any], object],
) -> None:
    server.respond = lambda _req: ok(data)
    async with server.client() as client:
        result = await call(client)
    request = server.last
    assert request.method == method
    assert request.url.path == f"/api/bot{path}"
    assert dict(request.url.params) == query
    if body is None:
        assert request.content == b""
    else:
        assert server.last_json() == body
    check(result)


def test_every_api_has_a_route_case() -> None:
    covered = {name.split("(")[0] for name, *_ in ROUTES}
    public = {
        name
        for name in dir(Client)
        if not name.startswith("_")
        and name not in {"aclose", "config", "push"}
        and name not in {"from_config", "from_env"}
        # Images, circles, and posts are covered in test_circle.py.
        and name not in {"upload_image", "attachment_from_url", "list_topics", "create_post"}
    }
    assert public == covered, public ^ covered


# ---------------------------------------------------------------------------
# Service codes: each API names the reasons known to occur; the rest stay unnamed.
# ---------------------------------------------------------------------------

K = ServiceErrorKind

SERVICE_ERRORS: list[tuple[str, Call, int, ServiceErrorKind | None]] = [
    ("get_me", lambda c: c.get_me(), 1009, None),
    ("get_user", lambda c: c.get_user(user_id=U), 1009, None),
    (
        "set_user_card",
        lambda c: c.set_user_card(user_id=U, community_id=C, card=UserCard("x")),
        1003,
        K.INVALID_CARD,
    ),
    (
        "set_user_card",
        lambda c: c.set_user_card(user_id=U, community_id=C, card=UserCard("x")),
        1200,
        K.PERMISSION_DENIED,
    ),
    (
        "delete_user_card",
        lambda c: c.delete_user_card(user_id=U, community_id=C),
        1003,
        K.INVALID_REQUEST,
    ),
    ("get_community", lambda c: c.get_community(community_id=C), 0, None),
    ("get_community_owner", lambda c: c.get_community_owner(community_id=C), 1004, None),
    ("list_members", lambda c: c.list_members(community_id=C), 1010, K.SEARCH_UNAVAILABLE),
    (
        "update_member_roles",
        lambda c: c.update_member_roles(community_id=C, member_id=U, add=[3]),
        1200,
        K.PERMISSION_DENIED,
    ),
    (
        "mute_member",
        lambda c: c.mute_member(community_id=C, user_id=U, duration=60),
        1200,
        K.PERMISSION_DENIED,
    ),
    (
        "unmute_member",
        lambda c: c.unmute_member(community_id=C, user_id=U),
        1200,
        K.PERMISSION_DENIED,
    ),
    ("unban_member", lambda c: c.unban_member(community_id=C, user_id=U), 1004, None),
    (
        "create_link_channel",
        lambda c: c.create_link_channel(community_id=C, name="n", link="https://x"),
        1200,
        K.PERMISSION_DENIED,
    ),
    (
        "update_link_channel",
        lambda c: c.update_link_channel(community_id=C, channel_id=CH, link="https://x"),
        1002,
        K.CHANNEL_NOT_FOUND,
    ),
    ("get_message", lambda c: c.get_message(channel_id=CH, message_id=M), 1002, K.NOT_FOUND),
    ("get_message", lambda c: c.get_message(channel_id=CH, message_id=M), 1212, K.BOT_BANNED),
    ("get_message", lambda c: c.get_message(channel_id=CH, message_id=M), 1119, K.USER_LOGOFF),
    (
        "edit_message",
        lambda c: c.edit_message(channel_id=CH, message_id=M, content="x"),
        1009,
        None,
    ),
    (
        "set_reaction",
        lambda c: c.set_reaction(channel_id=CH, message_id=M, name="x"),
        1002,
        None,
    ),
    (
        "set_message_slots",
        lambda c: c.set_message_slots(channel_id=CH, message_id=M, member_id=U, slots=["x_1"]),
        2403,
        K.MESSAGE_NOT_FOUND,
    ),
    (
        "set_message_slots",
        lambda c: c.set_message_slots(channel_id=CH, message_id=M, member_id=U, slots=["x_1"]),
        2405,
        K.BLOCKED,
    ),
    (
        "install_commands",
        lambda c: c.install_commands(bot_id=BOT, commands=[]),
        1200,
        K.PERMISSION_DENIED,
    ),
    (
        "update_command",
        lambda c: c.update_command(bot_id=BOT, command_id=8, command=Command("x", CommandType.H5)),
        1002,
        K.COMMAND_NOT_FOUND,
    ),
    (
        "delete_command",
        lambda c: c.delete_command(bot_id=BOT, command_id=8),
        1002,
        K.COMMAND_NOT_FOUND,
    ),
]


@pytest.mark.parametrize(
    ("operation", "call", "code", "kind"),
    SERVICE_ERRORS,
    ids=[f"{op}-{code}" for op, _, code, _ in SERVICE_ERRORS],
)
async def test_service_error(
    server: FakeServer, operation: str, call: Call, code: int, kind: ServiceErrorKind | None
) -> None:
    server.respond = lambda _req: fail(code)
    async with server.client() as client:
        with pytest.raises(ServiceError) as info:
            await call(client)
    err = info.value
    assert (err.operation, err.code, err.kind) == (operation, code, kind)
    assert err.message == f"error {code}"
    assert not err.retryable


@pytest.mark.parametrize(
    "call",
    [
        lambda c: c.send_message(channel_id=CH, content="hi"),
        lambda c: c.send_markdown_message(channel_id=CH, content="hi"),
    ],
    ids=["send_message", "send_markdown_message"],
)
async def test_zero_message_id_is_not_delivered(server: FakeServer, call: Call) -> None:
    server.respond = lambda _req: ok({"message_id": "0"})
    async with server.client() as client:
        with pytest.raises(ServiceError) as info:
            await call(client)
    assert info.value.kind is ServiceErrorKind.NOT_DELIVERED
    assert info.value.code is None


async def test_shared_errors_take_precedence(server: FakeServer) -> None:
    async with server.client() as client:
        server.respond = lambda _req: httpx.Response(429, text="Too Many Requests")
        with pytest.raises(RateLimitedError) as info:
            await client.get_member_count(community_id=C)
        assert info.value.retryable
        server.respond = lambda _req: fail(1103)
        with pytest.raises(UnauthorizedError):
            await client.list_roles(community_id=C)


async def test_missing_field_and_bad_json_are_decode_errors(server: FakeServer) -> None:
    async with server.client() as client:
        server.respond = lambda _req: ok([{"channel_id": "1"}])
        with pytest.raises(DecodeError) as info:
            await client.list_channels(community_id=C)
        assert "community_id" in str(info.value)

        server.respond = lambda _req: httpx.Response(200, text="not json")
        with pytest.raises(DecodeError) as info:
            await client.retract_message(channel_id=CH, message_id=M)
        assert info.value.body == "not json"

        server.respond = lambda _req: ok(None)
        with pytest.raises(DecodeError):
            await client.get_me()


# ---------------------------------------------------------------------------
# Local validation: rejected before anything is sent.
# ---------------------------------------------------------------------------

LONG = "x" * 5_001

INVALID: list[tuple[str, Call, str]] = [
    ("content too long", lambda c: c.send_message(channel_id=CH, content=LONG), "content"),
    ("bad channel id", lambda c: c.send_message(channel_id="abc", content="x"), "channel_id"),  # type: ignore[arg-type]
    ("negative id", lambda c: c.get_message(channel_id=-1, message_id=M), "channel_id"),
    ("bool id", lambda c: c.get_message(channel_id=True, message_id=M), "channel_id"),
    (
        "empty ephemeral",
        lambda c: c.send_message(channel_id=CH, content="x", ephemeral_to=[]),
        "ephemeral_to",
    ),
    (
        "markdown too long",
        lambda c: c.send_markdown_message(channel_id=CH, content="x" * 6_001),
        "content",
    ),
    (
        "no batch channels",
        lambda c: c.batch_send_message(channel_ids=[], content="x"),
        "channel_ids",
    ),
    (
        "edit too long",
        lambda c: c.edit_message(channel_id=CH, message_id=M, content=LONG),
        "content",
    ),
    (
        "no slots",
        lambda c: c.set_message_slots(channel_id=CH, message_id=M, member_id=U, slots=[]),
        "slots",
    ),
    (
        "too many slots",
        lambda c: c.set_message_slots(
            channel_id=CH, message_id=M, member_id=U, slots=["a_1", "a_2", "a_3", "a_4"]
        ),
        "slots",
    ),
    (
        "bad slot",
        lambda c: c.set_message_slots(channel_id=CH, message_id=M, member_id=U, slots=["a'b_1"]),
        "slots",
    ),
    ("page 0", lambda c: c.list_members(community_id=C, page=0), "page"),
    (
        "role page too big",
        lambda c: c.list_role_members(community_id=C, role_id=ROLE, limit=51),
        "limit",
    ),
    ("no roles", lambda c: c.update_member_roles(community_id=C, member_id=U), "add"),
    ("mute 0s", lambda c: c.mute_member(community_id=C, user_id=U, duration=0), "duration"),
    (
        "mute 11y",
        lambda c: c.mute_member(community_id=C, user_id=U, duration=timedelta(days=11 * 365)),
        "duration",
    ),
    ("bad invite code", lambda c: c.get_invite_code_status(code="a/b"), "code"),
    ("long invite code", lambda c: c.get_invite_code_status(code="a" * 65), "code"),
    (
        "empty channel name",
        lambda c: c.create_link_channel(community_id=C, name="  ", link="https://x"),
        "name",
    ),
    (
        "http link",
        lambda c: c.create_link_channel(community_id=C, name="n", link="http://x"),
        "link",
    ),
    (
        "long link",
        lambda c: c.update_link_channel(
            community_id=C, channel_id=CH, link="https://" + "x" * 1020
        ),
        "link",
    ),
    (
        "26 commands",
        lambda c: c.install_commands(
            bot_id=BOT, commands=[Command(f"c{i}", CommandType.H5) for i in range(26)]
        ),
        "commands",
    ),
    (
        "options on H5",
        lambda c: c.install_commands(
            bot_id=BOT,
            commands=[
                Command(
                    "web", CommandType.H5, options=[CommandOption("x", CommandOptionType.STRING)]
                )
            ],
        ),
        "commands",
    ),
    (
        "mismatched choice",
        lambda c: c.update_command(
            bot_id=BOT,
            command_id=8,
            command=Command(
                "roll",
                CommandType.APPLICATION_COMMAND,
                options=[
                    CommandOption(
                        "sides", CommandOptionType.INTEGER, choices=[CommandChoice("six", "6")]
                    )
                ],
            ),
        ),
        "command",
    ),
    (
        "bool is not an integer choice",
        lambda c: c.update_command(
            bot_id=BOT,
            command_id=8,
            command=Command(
                "roll",
                CommandType.APPLICATION_COMMAND,
                options=[
                    CommandOption(
                        "sides", CommandOptionType.INTEGER, choices=[CommandChoice("yes", True)]
                    )
                ],
            ),
        ),
        "command",
    ),
    (
        "empty command name",
        lambda c: c.install_commands(bot_id=BOT, commands=[Command(" ", CommandType.H5)]),
        "commands",
    ),
]


@pytest.mark.parametrize(
    ("call", "field"), [case[1:] for case in INVALID], ids=[case[0] for case in INVALID]
)
async def test_validates_locally_and_sends_nothing(
    server: FakeServer, call: Call, field: str
) -> None:
    async with server.client() as client:
        with pytest.raises(BuildError) as info:
            await call(client)
    assert info.value.field == field
    assert isinstance(info.value, ValueError)
    assert server.requests == []


async def test_ids_accept_digit_strings(server: FakeServer) -> None:
    async with server.client() as client:
        await client.retract_message(channel_id="94821959711330304", message_id=2)  # type: ignore[arg-type]
    assert server.last.url.path == "/api/bot/v1/channels/94821959711330304/messages/2"
