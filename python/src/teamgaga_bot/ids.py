"""Distinct types for each kind of ID.

Each ID is an ``int`` at runtime. The ``NewType`` wrappers let a type checker catch mistakes
such as passing a channel ID where a message ID is required. IDs are sent to the server as
strings (snowflake IDs exceed JavaScript's safe integer range), and both strings and numbers
are accepted when reading responses.
"""

from __future__ import annotations

from typing import NewType

__all__ = [
    "BotId",
    "ChannelId",
    "CommandId",
    "CommunityId",
    "MessageId",
    "PostId",
    "RoleId",
    "TopicId",
    "UserId",
]

BotId = NewType("BotId", int)
"""Bot ID. Same as the application ID."""

CommunityId = NewType("CommunityId", int)
"""Community ID."""

ChannelId = NewType("ChannelId", int)
"""Channel ID. A category is also a channel, so a category ID uses this type too.
A circle ID is also a channel ID."""

MessageId = NewType("MessageId", int)
"""Message ID."""

UserId = NewType("UserId", int)
"""User ID."""

RoleId = NewType("RoleId", int)
"""Role ID."""

CommandId = NewType("CommandId", int)
"""Slash command ID."""

PostId = NewType("PostId", int)
"""Post ID."""

TopicId = NewType("TopicId", int)
"""Topic ID."""
