"""Register slash commands and handle the events fired when a user runs one.

TGG_BOT_TOKEN=xxx uv run python examples/register_commands.py
"""

from __future__ import annotations

import asyncio

from teamgaga_bot import (
    Client,
    Command,
    CommandChoice,
    CommandOption,
    CommandOptionType,
    CommandType,
    PushFilter,
)
from teamgaga_bot.push import InteractionCreate


async def main() -> None:
    async with Client.from_env() as client:
        # Command API paths include the application ID, which is the bot ID.
        me = await client.get_me()

        # Full replace: the commands given here become the bot's entire command set.
        await client.install_commands(
            bot_id=me.bot_id,
            commands=[
                Command(
                    "roll",
                    CommandType.APPLICATION_COMMAND,
                    description="Roll a die",
                    options=[
                        CommandOption(
                            "sides",
                            CommandOptionType.INTEGER,
                            description="Number of sides",
                            choices=[
                                CommandChoice("Six-sided", 6),
                                CommandChoice("Twenty-sided", 20),
                            ],
                        )
                    ],
                )
            ],
        )
        print("commands installed")

        async with client.push(filter=PushFilter.EVENTS) as stream:
            async for event in stream:
                if isinstance(event, InteractionCreate):
                    # The shape of `data` depends on the command. This example only prints it.
                    print(
                        f"user {event.user_id} in channel {event.channel_id} "
                        f"ran a command: {event.data}"
                    )


if __name__ == "__main__":
    asyncio.run(main())
