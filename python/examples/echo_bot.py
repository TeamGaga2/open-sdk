"""A bot that replies automatically when it receives a message.

TGG_BOT_TOKEN=xxx uv run python examples/echo_bot.py
"""

from __future__ import annotations

import asyncio

from teamgaga_bot import Client, PushFilter, SdkError
from teamgaga_bot.push import Message, Reconnected, Reconnecting


async def reply(client: Client, message: Message, content: str) -> None:
    try:
        await client.send_message(
            channel_id=message.channel_id, content=f"echo: {content}", quote=message.message_id
        )
    except SdkError as err:
        print(f"reply failed: {err}")


async def main() -> None:
    # Create one Client for the whole process and reuse it everywhere.
    async with Client.from_env() as client:
        me = await client.get_me()
        print(f"logged in as {me.name} ({me.bot_id})")

        tasks: set[asyncio.Task[None]] = set()
        async with client.push(filter=PushFilter.MESSAGES) as stream:
            async for event in stream:
                match event:
                    case Message(author=author, user_id=user_id, content=content):
                        # Do not reply to this bot (or any other bot), or the replies loop forever.
                        if (author and author.bot) or int(user_id) == int(me.bot_id) or not content:
                            continue
                        # Reply in the background so the push connection keeps being read.
                        task = asyncio.create_task(reply(client, event, content))
                        tasks.add(task)
                        task.add_done_callback(tasks.discard)
                    case Reconnecting(attempt=attempt, delay=delay, reason=reason):
                        print(f"connection lost ({reason}), reconnect #{attempt} in {delay:.1f}s")
                    case Reconnected():
                        print("reconnected")
                    case _:
                        pass


if __name__ == "__main__":
    asyncio.run(main())
