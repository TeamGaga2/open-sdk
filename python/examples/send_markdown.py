"""Send a Markdown message.

TGG_BOT_TOKEN=xxx uv run python examples/send_markdown.py <channel_id>
"""

from __future__ import annotations

import asyncio
import sys

from teamgaga_bot import Client

# The dialect matches Discord: bold is only **text**, __text__ is underline,
# and a single newline is a line break.
CONTENT = """\
## This week's event
**Signup deadline**: Friday 20:00
- Check in for points
- Invite a friend for an extra +50
> Details: <#123456>"""


async def main(channel_id: int) -> None:
    async with Client.from_env() as client:
        sent = await client.send_markdown_message(
            channel_id=channel_id, title="Event notice", content=CONTENT
        )
        print(f"sent message {sent.message_id}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: send_markdown.py <channel_id>")
    asyncio.run(main(int(sys.argv[1])))
