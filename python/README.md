# teamgaga-bot (Python)

English | [简体中文](README.zh-CN.md)

A Python Bot SDK for the TeamGaGa open platform. It maps each **Bot API** to an async method you can call directly, and receives messages and events in real time over a **push connection**. All you need is a Bot Token. A [Rust SDK](../rust) and a [TypeScript SDK](../typescript) with the same behavior live in the same repository.

- Python 3.10+, async only, built on httpx and websockets; Pillow reads images
- One `Client` holds one HTTP connection pool; share it across tasks
- One method per API, keyword arguments only
- Fully typed (`py.typed`); IDs are `int` with a distinct `NewType` per kind
- No automatic retries

## Quick start

The package is published only on the company GitLab for now. Install it from git and pin a release tag:

```sh
pip install "teamgaga-bot @ git+https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git@python-v0.2.0#subdirectory=python"
# or, with uv
uv add "teamgaga-bot @ git+https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git@python-v0.2.0#subdirectory=python"
```

Fetching the private repository requires git credentials for git.teamgaga.com on this machine.

```python
import asyncio

from teamgaga_bot import Client
from teamgaga_bot.push import Message


async def main() -> None:
    async with Client("your-bot-token") as client:
        async with client.push() as stream:
            async for event in stream:
                if isinstance(event, Message):
                    await client.send_message(channel_id=event.channel_id, content="got it")


asyncio.run(main())
```

More examples are in [`examples/`](examples):

| Example | What it does |
|---|---|
| `echo_bot.py` | Receive messages over the push connection and reply automatically |
| `send_markdown.py` | Send a Markdown message |
| `register_commands.py` | Install slash commands and handle command events |
| `list_members.py` | Page through community members and role members |
| `smoke.py` | Call every API against a real environment; see below |

```sh
TGG_BOT_TOKEN=xxx uv run python examples/echo_bot.py
```

## Configuration

```python
from teamgaga_bot import Client, Config

# Token only; everything else uses defaults
client = Client("your-bot-token")

# Custom base URL and timeout
client = Client(
    "your-bot-token",
    base_url="https://test.example.com/api",
    timeout=10,
)

# Read from environment variables
client = Client.from_env()

# From a Config you built or read elsewhere
client = Client.from_config(Config.from_env())
```

| Setting | Default | Environment variable |
|---|---|---|
| Bot Token | none, required | `TGG_BOT_TOKEN` |
| Service URL `base_url` | `https://open.teamgaga.com/api` (production) | `TGG_BASE_URL` |
| Request timeout `timeout` | 30 seconds | — |
| Connect timeout `connect_timeout` | 10 seconds | — |

- **The service URL must include the `/api` prefix.** The gateway only forwards requests under that path. Keep it when you set a custom URL, or the SDK logs a warning on the `teamgaga_bot` logger.
- The SDK does not ship a built-in test-environment URL. Set one yourself when talking to a test environment.
- The token never appears in `repr`, logs, or error messages.
- Pass `transport=` (an `httpx.AsyncBaseTransport`) to route through a proxy or to mock the server in tests.

### Connection reuse

A `Client` holds a single connection pool. **Reuse one `Client` for the whole program**, share it across tasks, and close it when you are done with `async with` or `await client.aclose()`. Do not build a new client for every request.

## Calling an API

```python
sent = await client.send_message(channel_id=123, content="hello", quote=456)
print(sent.message_id)
```

- Every argument is keyword-only, so two IDs cannot be swapped by position.
- If a parameter is invalid, the method raises `BuildError` (also a `ValueError`) and **does not send a request**. Message length, command count, slot format, and link format are all checked locally. A missing required argument is a plain `TypeError` from Python.
- IDs are `int`. The types `ChannelId`, `MessageId`, `UserId`, `CommunityId`, `RoleId`, `BotId`, `CommandId`, `PostId`, and `TopicId` are `NewType`s, so a type checker flags a value of one kind used as another. A circle ID is a `ChannelId`. A string of digits is also accepted.

### API overview

| Group | Methods |
|---|---|
| Bot | `get_me` |
| Community | `get_community`, `get_member_count`, `get_community_owner`, `get_invite_code_status` |
| Members | `list_members`, `list_role_members`, `list_roles`, `update_member_roles`, `mute_member`, `unmute_member`, `unban_member` |
| Channels | `list_channels`, `create_link_channel`, `update_link_channel` |
| Messages | `send_message`, `send_markdown_message`, `batch_send_message`, `get_message`, `edit_message`, `retract_message`, `set_reaction`, `set_message_slots` |
| Users | `get_user`, `set_user_card`, `delete_user_card` |
| Images | `upload_image`, `attachment_from_url` |
| Circles | `list_topics`, `create_post` |
| Slash commands | `install_commands`, `update_command`, `delete_command` |
| Push | `push` |

A few easy mistakes:

- If `send_message` **does not set `allow_user_reactions`, the server forbids users from adding new reactions** to that message. Pass `True` explicitly when users should be able to react.
- `batch_send_message` does not raise a service error. Channels that fail to send are listed in `failed_channel_ids`. One call handles at most 10 channels; the rest are counted as failures immediately.
- `install_commands` is a **full replace**: the command set you pass replaces every command the bot currently has, up to 25. Command APIs need a `bot_id`, which you can get from `get_me`.
- `User.registered_at` is the **account registration time**, not the time the user joined the community. Join time is `community_joined_at`, and it is present only when the query includes a community and the user is a member.
- The Markdown dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single newline is a line break. Mentions of users and roles are not supported yet.

### Pagination

List APIs return a single page. You control paging. The two paginated APIs follow different rules:

| API | How to page | When to stop |
|---|---|---|
| `list_members` (community members) | `page=n`, pages start at 1 | The returned count is less than `limit` |
| `list_role_members` (role members) | `after=user_id`, pass the last member of the previous page | **Stop only on an empty page.** The server filters some users, so a short page does not mean you are done |

- Community member order is unstable. If members join or leave while you page, results can repeat or skip people.
- Role member pages hold at most 50 entries. With a keyword search, paging parameters are ignored and the API always returns the first 20 matches.

See [`examples/list_members.py`](examples/list_members.py) for a complete example.

### Publishing a post with an image

A post in a circle needs a title, a body, and a cover. Upload the image, turn it into an attachment, then publish:

```python
from pathlib import Path

from teamgaga_bot import Attachment

data = Path("cover.png").read_bytes()
uploaded = await client.upload_image(image=data)
cover = Attachment.from_image_bytes(uploaded.best_url, data)
post = await client.create_post(
    circle_id=circle_id,
    title="Release notes",
    content="What changed this week",
    cover=cover,  # required
    attachments=[cover],  # the cover is shown inside the post only when it is also listed here
)
print(post.post_id)
```

- `Attachment.from_image_bytes(url, data)` computes the size, MIME type, dimensions, and blur hash from bytes you already hold; nothing is downloaded. `await client.attachment_from_url(url)` downloads the image first. Both raise `ImageError`, which is not an `SdkError`; `err.kind` says why.
- `uploaded.best_url` is the CDN URL when the platform returns one, otherwise the origin URL.
- **Only JPEG, PNG, and WebP, up to 5 MB.** The format is read from the file header, not the file name. Both limits are checked locally before anything is sent.
- Every uploaded image is reviewed. A rejected image fails with kind `IMAGE_REJECTED`; a rejected title or body fails `create_post` with kind `CONTENT_REJECTED`.
- **Each bot may upload 10 images per day by default.** Past that, `upload_image` raises `ServiceError` with kind `DAILY_LIMIT_EXCEEDED` (service code 1012). It is not an HTTP 429, so it is not a `RateLimitedError`.
- `attachment_from_url` requests whatever URL you pass. **Do not pass a URL supplied by an untrusted user** without checking where it points. The Bot Token is not sent to that host.
- The cover is required, so a text-only post cannot be published. To file the post under a topic, pass a `topic_id` from `list_topics`.
- Pillow is a required dependency. It decodes the image to get the dimensions and the blur hash.

## Error handling

Every failure raises a subclass of `SdkError`. A failure specific to one API is a `ServiceError` whose `kind` names the reason:

```python
from teamgaga_bot import SdkError, ServiceError, ServiceErrorKind

try:
    message = await client.get_message(channel_id=c, message_id=m)
except ServiceError as err:
    if err.kind is ServiceErrorKind.NOT_FOUND:
        print("message does not exist or was retracted")
    elif err.kind is None:
        print(f"unrecognized service code {err.code}: {err.message}")
    else:
        raise
except SdkError as err:
    if not err.retryable:
        raise
    print(f"retry later: {err}")
```

Errors shared by every API are these subclasses of `SdkError`:

| Exception | Meaning | Retryable |
|---|---|---|
| `BuildError` | A parameter is invalid; the request was not sent | No |
| `UnauthorizedError` | The Bot Token is invalid | No |
| `AppDisabledError` | The app is disabled | No |
| `RateLimitedError` | The request was rate limited | Yes |
| `RequestTimeoutError` | The request timed out | Yes |
| `NetworkError` | A network error | Yes |
| `HttpStatusError` | An unexpected HTTP status | Yes for 5xx |
| `DecodeError` | The response could not be parsed | No |
| `ServiceError` | A service error specific to this API | Depends |

- Each method's docstring lists the `ServiceErrorKind` values it can return. **Service codes the SDK does not recognize have `kind` `None`**, and keep the original `code` and `message`.
- More kinds may be added later. Keep a fallback branch when you check `kind`.
- Kinds produced by the SDK itself (for example `NOT_DELIVERED`) have `code` `None`.

### No automatic retries

The SDK never retries on its own. Write APIs such as sending a message or changing roles have no idempotency protection, so an automatic retry can run the operation twice. `retryable` tells you whether a retry might succeed. Whether to retry, and how to back off, is up to you. After a write times out, **the request may already have run on the server**.

## Push connection

```python
from teamgaga_bot import PushError, PushFilter
from teamgaga_bot.push import (
    InteractionCreate,
    MemberJoin,
    Message,
    Reaction,
    Reconnected,
    Reconnecting,
    Unknown,
)

async with client.push(filter=PushFilter.ALL) as stream:
    async for event in stream:
        match event:
            case Message():
                ...  # channel message
            case InteractionCreate():
                ...  # slash command; event.data is the command payload
            case Reaction() | MemberJoin():
                ...
            case Reconnecting(attempt=attempt, delay=delay, reason=reason):
                ...  # disconnected, about to reconnect
            case Reconnected():
                ...  # reconnected
            case Unknown(action=action, raw_json=raw_json):
                ...  # content the SDK does not recognize
            case _:
                pass
```

- The SDK handles the handshake, heartbeat replies, and automatic reconnects. The reconnect delay starts at 1 second and doubles, up to 60 seconds. You are notified with `Reconnecting` / `Reconnected` around each attempt.
- If no data arrives for 90 seconds (the server sends a heartbeat every 30 seconds), the connection is treated as dead and reconnected. Adjust this with `idle_timeout=`.
- A failure on the first connect raises `PushError` from `async with`. Unrecoverable cases later on (invalid token, disabled app, push not enabled on the platform) stop reconnecting: the iteration raises `PushError` and then ends. `err.kind` says why and `err.fatal` whether a retry could help. When the server connection limit is full, the SDK waits and reconnects.
- Leaving `async with` closes the connection.

### Limits to know about

- **Content produced while you are offline is queued.** The platform keeps one queue per bot (at most 10000 items; older items are dropped). Messages and events created while you are disconnected, or while the program is not running, are delivered all at once after reconnect. Right after connecting you may receive a batch of old events. Use `created_at` to judge whether they are still current.
- **At most once.** An item is deleted from the queue when it is taken out. There is no sequence number and no acknowledgement. If the SDK has received an item and your program crashes before it finishes handling it, that item is lost.
- **One bot should keep only one push connection at a time.** A new connection takes over the old one, and the old connection is then closed. Multiple instances of the same bot kick each other off.
- **Consume promptly.** Frames are read as you iterate. If you read too slowly, the server treats you as a slow client and disconnects. Hand any work that takes time to `asyncio.create_task`.
- **By default, only channel messages that mention the bot are pushed.** To receive every message in a channel, set the bot's privacy-mode field `privacy_mode` to 1 in the developer console. The server's meaning is the opposite of the field name: 1 means **receive every message**, and 0 (the default) means mentions only. Direct messages and group chats are unaffected.
- **Reaction events are pushed only to the author of the message that was reacted to.** The bot receives `Reaction` only when a user reacts to **a message the bot itself sent**.
- `community_id` on `InteractionCreate` is currently empty; the server does not fill it. The channel ID is `channel_id`, and the command payload is `data["data"]`.
- Messages the bot sends itself are not pushed back to it.
- Events the SDK does not recognize are handed to you as `Unknown` and are not dropped. The server currently rewrites event names it does not recognize to `Unknown`, so `action` often does not contain the original event name. The event data is only in `raw_json`.

## Smoke test against a real environment

```sh
# from the repository root
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh python          # prints PASS / FAIL / SKIP for each API
```

`smoke.env` lives at the repository root, is shared with the Rust and TypeScript SDKs, and is ignored by `.gitignore`. Steps that leave a trace (creating a link channel, replacing installed commands, publishing a post) are skipped by default.

Set `TGG_CIRCLE_ID` to list the topics of a circle. With `TGG_SMOKE_CIRCLE=1` as well, the run uploads one image and publishes a post titled `sdk-smoke` in that circle. Posts have no delete API, so remove it by hand. Each run uses one of the bot's daily image uploads.

## Development

```sh
cd python
uv sync                 # create .venv with the dev tools
uv run pytest           # unit tests; no network needed
uv run ruff check . && uv run ruff format --check .
uv run mypy             # strict type check of src and examples
```

## What is not included

- **Internal APIs.** They use a shared internal secret and cannot isolate permissions per caller, so they are not exposed.
- **HTTP message pull** (`GET /v1/messages`). It is mutually exclusive with the push connection. Use the push connection to receive messages.
- **Developer console and OAuth APIs.** They are outside the bot use case.
- **Banning a member and clearing message slots.** Both APIs currently fail on every call on the server. They will be added after the server is fixed, and that will not be a breaking change.
- **A synchronous client.** Wrap calls in `asyncio.run()` from synchronous code.

## Known server behavior

These are current platform behaviors. The SDK already handles them on the client, and the behavior stays the same after the server is fixed:

| Server behavior | What the SDK does |
|---|---|
| Rate limiting returns 429 as plain text, with no standard envelope | Recognized as `RateLimitedError` |
| A disabled app returns 403 plus a "not found" service code | Recognized as `AppDisabledError` |
| Sending a message sometimes reports success with message ID 0 | Raised as `ServiceError` with kind `NOT_DELIVERED` |
| More than 25 commands returns a generic failure | Validated locally before the request is sent |
| Service codes the main service does not recognize (such as "content too long") are collapsed into 1009 | They have `kind` `None`; body length is validated locally |
| A missing community looks different on each API: the channel list is empty, the member count is 0, community info returns 0, and the owner returns 1004 | Handled as each method actually behaves; see the method docs. Ambiguous service codes are not named and have `kind` `None` |
| A missing user returns 1009, the same code used for a main-service timeout | Has `kind` `None` |

## License

Licensed under the [MIT License](../LICENSE).

The package is not published to PyPI yet. Install it from the company GitLab, as shown in [Quick start](#quick-start).
