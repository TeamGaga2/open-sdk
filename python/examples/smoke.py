"""Call every API against a real environment. Parameters are in ``smoke.env.example`` at the
repository root. Run it with ``scripts/smoke.sh python``.

Each step prints PASS / FAIL / SKIP, then a summary. The exit code is 1 when any step fails.
A "reachable" step only checks routing, auth, and parsing: success or that API's own service
error both pass. Shared errors (auth, rate limit, network, decode failure) fail the step.
"""

from __future__ import annotations

import asyncio
import contextlib
import io
import os
import sys
from collections.abc import Awaitable
from typing import Any, TypeVar

from PIL import Image

from teamgaga_bot import (
    Attachment,
    Client,
    Command,
    CommandType,
    PushError,
    PushFilter,
    PushStream,
    SdkError,
    ServiceError,
    UserCard,
)
from teamgaga_bot.push import Event, Message

T = TypeVar("T")


def short(value: Any) -> str:
    text = repr(value)
    return text if len(text) <= 160 else text[:160] + "…"


class Report:
    def __init__(self) -> None:
        self.passed = 0
        self.failed = 0
        self.skipped = 0

    async def ok(self, step: str, call: Awaitable[T]) -> T | None:
        """Must succeed."""
        try:
            value = await call
        except SdkError as err:
            self.failed += 1
            print(f"FAIL {step}: {type(err).__name__}: {err}")
            return None
        self.passed += 1
        print(f"PASS {step}: {short(value)}")
        return value

    async def reachable(self, step: str, call: Awaitable[Any]) -> None:
        """Success, or this API's own service error, both count as reachable."""
        try:
            value = await call
        except ServiceError as err:
            self.passed += 1
            print(f"PASS {step}: service error {err} (API is reachable)")
        except SdkError as err:
            self.failed += 1
            print(f"FAIL {step}: {type(err).__name__}: {err}")
        else:
            self.passed += 1
            print(f"PASS {step}: {short(value)}")

    def skip(self, step: str, why: str) -> None:
        self.skipped += 1
        print(f"SKIP {step}: {why}")


def env_id(name: str) -> int | None:
    raw = os.environ.get(name, "").strip()
    if not raw:
        return None
    if not raw.isdigit():
        print(f"{name}={raw} is not a number; treating it as unset", file=sys.stderr)
        return None
    return int(raw)


def env_flag(name: str) -> bool:
    return os.environ.get(name, "").strip() == "1"


def sample_png() -> bytes:
    """A small gradient image to upload."""
    image = Image.new("RGB", (64, 48))
    image.putdata([(x * 4, y * 5, 128) for y in range(48) for x in range(64)])
    out = io.BytesIO()
    image.save(out, format="PNG")
    return out.getvalue()


async def collect(stream: PushStream, seconds: float) -> list[Event]:
    events: list[Event] = []

    async def read() -> None:
        async for event in stream:
            print(f"     push received: {short(event)}")
            events.append(event)
        raise RuntimeError("push stream ended unexpectedly")

    with contextlib.suppress(asyncio.TimeoutError):
        await asyncio.wait_for(read(), timeout=seconds)
    return events


async def main() -> int:
    community = env_id("TGG_COMMUNITY_ID")
    channel = env_id("TGG_CHANNEL_ID")
    user = env_id("TGG_USER_ID")
    role = env_id("TGG_ROLE_ID")
    card_message = env_id("TGG_CARD_MESSAGE_ID")
    circle = env_id("TGG_CIRCLE_ID")
    push_wait = env_id("TGG_SMOKE_PUSH_WAIT") or 60
    r = Report()

    async with Client.from_env() as client:
        # ---- Bot ----
        me = await r.ok("get_me", client.get_me())
        if me is None:
            print(
                "\nget_me failed. The token or the service URL is wrong. Later steps will not run."
            )
            return 1

        # ---- Push: connect first so messages and events from later steps can be received ----
        stream = client.push(filter=PushFilter.ALL)
        push_task: asyncio.Task[list[Event]] | None = None
        try:
            await stream.connect()
        except PushError as err:
            r.failed += 1
            print(f"FAIL push.connect: {err}")
        else:
            r.passed += 1
            print(
                f"PASS push.connect: connected, collecting events for the next {push_wait} seconds"
            )
            print("     (you can send a message by hand in the test channel to confirm it arrives)")
            push_task = asyncio.create_task(collect(stream, push_wait))

        # ---- Community ----
        if community is not None:
            c = community
            await r.ok("get_community", client.get_community(community_id=c))
            await r.ok("get_member_count", client.get_member_count(community_id=c))
            await r.ok("get_community_owner", client.get_community_owner(community_id=c))
            await r.ok("list_members", client.list_members(community_id=c, page=1, limit=5))
            await r.ok("list_roles", client.list_roles(community_id=c))
            await r.ok("list_channels", client.list_channels(community_id=c))
            if role is not None:
                await r.ok(
                    "list_role_members",
                    client.list_role_members(community_id=c, role_id=role, limit=5),
                )
            else:
                r.skip("list_role_members", "TGG_ROLE_ID is unset")
        else:
            for step in (
                "get_community",
                "get_member_count",
                "get_community_owner",
                "list_members",
                "list_roles",
                "list_channels",
                "list_role_members",
            ):
                r.skip(step, "TGG_COMMUNITY_ID is unset")

        code = os.environ.get("TGG_INVITE_CODE", "").strip() or "sdksmoke0"
        await r.reachable("get_invite_code_status", client.get_invite_code_status(code=code))

        # ---- Messages ----
        if channel is not None:
            ch = channel
            sent = await r.ok(
                "send_message",
                client.send_message(
                    channel_id=ch,
                    content="SDK smoke test: text message (retracted shortly)",
                    allow_user_reactions=True,
                ),
            )
            if sent is not None:
                m = sent.message_id
                await r.ok("get_message", client.get_message(channel_id=ch, message_id=m))
                await r.ok(
                    "edit_message",
                    client.edit_message(
                        channel_id=ch,
                        message_id=m,
                        content="SDK smoke test: text message (edited, retracted shortly)",
                    ),
                )
                # Slots are recorded per message and member, for any message type. This text
                # message is used when no card message was given. The server rejects a message
                # that already has reactions, so this runs before set_reaction.
                if user is not None:
                    await r.ok(
                        "set_message_slots",
                        client.set_message_slots(
                            channel_id=ch,
                            message_id=card_message or m,
                            member_id=user,
                            slots=["x_1"],
                        ),
                    )
                else:
                    r.skip("set_message_slots", "TGG_USER_ID is unset")
                await r.ok(
                    "set_reaction", client.set_reaction(channel_id=ch, message_id=m, name="👍")
                )
                await r.ok("retract_message", client.retract_message(channel_id=ch, message_id=m))
            else:
                for step in (
                    "get_message",
                    "edit_message",
                    "set_reaction",
                    "set_message_slots",
                    "retract_message",
                ):
                    r.skip(step, "send_message failed")

            md = await r.ok(
                "send_markdown_message",
                client.send_markdown_message(
                    channel_id=ch,
                    title="SDK smoke test",
                    content="**Markdown** message (retracted shortly)",
                ),
            )
            if md is not None:
                await r.ok(
                    "retract_message(markdown)",
                    client.retract_message(channel_id=ch, message_id=md.message_id),
                )

            out = await r.ok(
                "batch_send_message",
                client.batch_send_message(
                    channel_ids=[ch],
                    content="SDK smoke test: batch send "
                    "(this API returns no message ID; delete it by hand)",
                ),
            )
            if out is not None and out.failed_channel_ids:
                r.passed -= 1
                r.failed += 1
                print(f"FAIL batch_send_message: channel send failed {out.failed_channel_ids}")
        else:
            for step in (
                "send_message",
                "get_message",
                "edit_message",
                "set_reaction",
                "retract_message",
                "send_markdown_message",
                "batch_send_message",
                "set_message_slots",
            ):
                r.skip(step, "TGG_CHANNEL_ID is unset")

        # ---- Users and member management ----
        if community is not None and user is not None:
            c, u = community, user
            await r.ok("get_user", client.get_user(user_id=u, community_id=c))
            await r.ok(
                "mute_member",
                client.mute_member(community_id=c, user_id=u, duration=60, channel_id=channel),
            )
            await r.ok("unmute_member", client.unmute_member(community_id=c, user_id=u))
            # A service error when the test member is not banned still counts as reachable.
            await r.reachable("unban_member", client.unban_member(community_id=c, user_id=u))
            if role is not None:
                await r.ok(
                    "update_member_roles(add)",
                    client.update_member_roles(community_id=c, member_id=u, add=[role]),
                )
                await r.ok(
                    "update_member_roles(remove)",
                    client.update_member_roles(community_id=c, member_id=u, remove=[role]),
                )
            else:
                r.skip("update_member_roles", "TGG_ROLE_ID is unset")
            await r.ok(
                "set_user_card",
                client.set_user_card(
                    user_id=u,
                    community_id=c,
                    card=UserCard("SDK smoke test", lower="deleted shortly"),
                ),
            )
            await r.ok("delete_user_card", client.delete_user_card(user_id=u, community_id=c))
        else:
            for step in (
                "get_user",
                "mute_member",
                "unmute_member",
                "unban_member",
                "update_member_roles",
                "set_user_card",
                "delete_user_card",
            ):
                r.skip(step, "TGG_COMMUNITY_ID or TGG_USER_ID is unset")

        # ---- Link channel (leaves a trace) ----
        if community is not None and env_flag("TGG_SMOKE_CREATE_CHANNEL"):
            created = await r.ok(
                "create_link_channel",
                client.create_link_channel(
                    community_id=community, name="sdk-smoke", link="https://example.com"
                ),
            )
            if created is not None:
                await r.ok(
                    "update_link_channel",
                    client.update_link_channel(
                        community_id=community,
                        channel_id=created.channel_id,
                        link="https://example.com/updated",
                    ),
                )
                print(f"     delete the link channel sdk-smoke ({created.channel_id}) by hand")
        else:
            r.skip("create_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1")
            r.skip("update_link_channel", "TGG_SMOKE_CREATE_CHANNEL is not 1")

        # ---- Circle: topics, image upload, and a post (the post leaves a trace) ----
        if circle is None:
            for step in ("list_topics", "upload_image", "create_post"):
                r.skip(step, "TGG_CIRCLE_ID is unset")
        else:
            await r.ok("list_topics", client.list_topics(circle_id=circle))
            if env_flag("TGG_SMOKE_CIRCLE"):
                data = sample_png()
                uploaded = await r.ok("upload_image", client.upload_image(image=data))
                if uploaded is not None:
                    picture = Attachment.from_image_bytes(uploaded.best_url, data)
                    post = await r.ok(
                        "create_post",
                        client.create_post(
                            circle_id=circle,
                            title="sdk-smoke",
                            content="SDK smoke test: post (delete it by hand)",
                            cover=picture,
                            attachments=[picture],
                        ),
                    )
                    if post is not None:
                        print(
                            f"     posts have no delete API; delete the post sdk-smoke "
                            f"({post.post_id}) by hand"
                        )
                else:
                    r.skip("create_post", "upload_image failed")
            else:
                r.skip("upload_image", "TGG_SMOKE_CIRCLE is not 1")
                r.skip("create_post", "TGG_SMOKE_CIRCLE is not 1")

        # ---- Slash commands ----
        if env_flag("TGG_SMOKE_COMMANDS"):
            await r.ok(
                "install_commands",
                client.install_commands(
                    bot_id=me.bot_id,
                    commands=[
                        Command(
                            "sdk_smoke",
                            CommandType.APPLICATION_COMMAND,
                            description="SDK smoke test",
                        )
                    ],
                ),
            )
        else:
            r.skip(
                "install_commands",
                "TGG_SMOKE_COMMANDS is not 1 (full replace; it wipes existing commands)",
            )
        # A missing command ID that returns "command not found" still counts as reachable and
        # changes nothing.
        if env_id("TGG_COMMAND_ID") is not None:
            r.skip(
                "update_command / delete_command",
                "a real TGG_COMMAND_ID is set; skipped so it is not deleted by mistake",
            )
        else:
            await r.reachable(
                "update_command",
                client.update_command(
                    bot_id=me.bot_id,
                    command_id=1,
                    command=Command("sdk_smoke", CommandType.APPLICATION_COMMAND, description="x"),
                ),
            )
            await r.reachable(
                "delete_command", client.delete_command(bot_id=me.bot_id, command_id=1)
            )

        # ---- Push result ----
        if push_task is not None:
            print(f"\nwaiting for push collection to finish (up to {push_wait} seconds)...")
            try:
                events = await push_task
            except (PushError, RuntimeError) as err:
                r.failed += 1
                print(f"FAIL push.stream: {err}")
            else:
                r.passed += 1
                messages = sum(isinstance(e, Message) for e in events)
                print(
                    f"PASS push.stream: the connection stayed up and received {len(events)} "
                    f"events ({messages} messages)"
                )
                if not events:
                    print(
                        "     no events arrived. If you posted in the channel, check that push "
                        "is enabled and the bot is in that channel"
                    )
            finally:
                await stream.close()

    print(f"\nsummary: PASS {r.passed}  FAIL {r.failed}  SKIP {r.skipped}")
    return 1 if r.failed else 0


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
