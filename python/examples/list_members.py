"""Page through community members. The SDK fetches one page at a time; you control paging.

TGG_BOT_TOKEN=xxx uv run python examples/list_members.py <community_id> [role_id]
"""

from __future__ import annotations

import asyncio
import sys

from teamgaga_bot import Client

PAGE_SIZE = 50


async def main(community_id: int, role_id: int | None) -> None:
    async with Client.from_env() as client:
        if role_id is None:
            # Community members: page by number, starting at 1. A page shorter than the page
            # size is the last page. Order is unstable, so members who join or leave while
            # you page can be repeated or skipped.
            page = 1
            while True:
                members = await client.list_members(
                    community_id=community_id, page=page, limit=PAGE_SIZE
                )
                for member in members:
                    print(f"{member.user_id}\t{member.nickname}")
                if len(members) < PAGE_SIZE:
                    break
                page += 1
        else:
            # Role members: page by cursor, passing the last member ID of the previous page.
            # Stop only on an empty page. A short page does not mean you are done.
            after: int | None = None
            while True:
                members = await client.list_role_members(
                    community_id=community_id, role_id=role_id, after=after, limit=PAGE_SIZE
                )
                if not members:
                    break
                after = members[-1].user_id
                for member in members:
                    print(f"{member.user_id}\t{member.nickname}")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit("usage: list_members.py <community_id> [role_id]")
    asyncio.run(main(int(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) == 3 else None))
