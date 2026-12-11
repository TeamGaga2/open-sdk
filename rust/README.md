# teamgaga-bot

English | [简体中文](README.zh-CN.md)

A Rust Bot SDK for the TeamGaGa open platform. A [Python SDK](../python) and a [TypeScript SDK](../typescript) with the same behavior live in the same repository. It maps each **Bot API** to a method you can call directly, and receives messages and events in real time over a **push connection**. All you need is a Bot Token.

- Async only, built on tokio and reqwest, with TLS via rustls
- One `Client` holds one HTTP connection pool and can be shared with `clone`
- The call style follows the AWS SDK: one method per API, chain the parameters, then `send()`
- No automatic retries by default

## Quick start

The crate is published only on the company GitLab for now. Depend on it by git and pin a release tag:

```toml
[dependencies]
teamgaga-bot = { git = "https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git", tag = "v0.2.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Fetching the private repository requires git credentials for git.teamgaga.com on this machine. If cargo reports an authentication failure, add this to `~/.cargo/config.toml`:

```toml
[net]
git-fetch-with-cli = true
```

```rust
use teamgaga_bot::push::Event;
use teamgaga_bot::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new("your-bot-token")?;

    let mut stream = client.push().connect().await?;
    while let Some(item) = stream.next().await {
        if let Event::Message(message) = item? {
            client
                .send_message()
                .channel_id(message.channel_id)
                .content("got it")
                .send()
                .await?;
        }
    }
    Ok(())
}
```

More examples are in [`examples/`](examples):

| Example | What it does |
|---|---|
| `echo_bot` | Receive messages over the push connection and reply automatically |
| `send_markdown` | Send a Markdown message |
| `register_commands` | Install slash commands and handle command events |
| `list_members` | Page through community members and role members |
| `smoke` | Call every API against a real environment; see below |

```sh
TGG_BOT_TOKEN=xxx cargo run --example echo_bot
```

## Configuration

```rust
use std::time::Duration;
use teamgaga_bot::{Client, Config};

// Token only; everything else uses defaults
let client = Client::new("your-bot-token")?;

// Custom base URL and timeout
let config = Config::builder()
    .token("your-bot-token")
    .base_url("https://test.example.com/api")
    .timeout(Duration::from_secs(10))
    .build()?;
let client = Client::from_config(config)?;

// Read from environment variables
let client = Client::from_env()?;
```

| Setting | Default | Environment variable |
|---|---|---|
| Bot Token | none, required | `TGG_BOT_TOKEN` |
| Service URL `base_url` | `https://open.teamgaga.com/api` (production) | `TGG_BASE_URL` |
| Request timeout `timeout` | 30 seconds | — |
| Connect timeout `connect_timeout` | 10 seconds | — |

- **The service URL must include the `/api` prefix.** The gateway only forwards requests under that path. Keep it when you set a custom URL, or the SDK logs a warning.
- The SDK does not ship a built-in test-environment URL. Set one yourself when talking to a test environment.
- The token never appears in `Debug` output, logs, or error messages.

### Connection reuse

A `Client` holds a single connection pool, and cloned instances share it. **Reuse one `Client` for the whole program.** Clone it into tasks. Do not build a new client for every request.

## Calling an API

```rust
use teamgaga_bot::{ChannelId, MessageId};

let sent = client
    .send_message()
    .channel_id(ChannelId::new(123))
    .content("hello")
    .quote(MessageId::new(456))
    .send()
    .await?;
println!("{}", sent.message_id);
```

- If a required parameter is missing or a value is invalid, `send()` returns `SdkError::Build` and **does not send a request**. Message length, command count, slot format, and link format are all checked locally.
- Channel, message, user, community, and role IDs each have their own type (`ChannelId`, `MessageId`, `UserId`, `CommunityId`, `RoleId`, `BotId`, `CommandId`, `PostId`, `TopicId`), so passing the wrong ID is a compile error. They all implement `From<u64>` and `FromStr`.

### API overview

| Group | Methods |
|---|---|
| Bot | `get_me` |
| Community | `get_community`, `get_member_count`, `get_community_owner`, `get_invite_code_status` |
| Members | `list_members`, `list_role_members`, `list_roles`, `update_member_roles`, `mute_member`, `unmute_member`, `unban_member` |
| Channels | `list_channels`, `create_link_channel`, `update_link_channel` |
| Messages | `send_message`, `send_markdown_message`, `batch_send_message`, `get_message`, `edit_message`, `retract_message`, `set_reaction`, `set_message_slots` |
| Users | `get_user`, `set_user_card`, `delete_user_card` |
| Slash commands | `install_commands`, `update_command`, `delete_command` |
| Images | `upload_image`, `attachment_from_url` |
| Circles | `list_topics`, `create_post` |
| Push | `push` |

A few easy mistakes:

- If `send_message` **does not set `allow_user_reactions`, the server forbids users from adding new reactions** to that message. Pass `true` explicitly when users should be able to react.
- `batch_send_message` does not return a service error. Channels that fail to send are listed in `failed_channel_ids`. One call handles at most 10 channels; the rest are counted as failures immediately.
- `install_commands` is a **full replace**: the command set you pass replaces every command the bot currently has, up to 25. Command APIs need a `bot_id`, which you can get from `get_me`.
- `User::registered_at` is the **account registration time**, not the time the user joined the community. Join time is `community_joined_at`, and it is present only when the query includes a community and the user is a member.
- The Markdown dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single newline is a line break. Mentions of users and roles are not supported yet.

### Posting to a circle

A circle is a channel that holds posts, so its ID is a `ChannelId`. A post needs a title, a body, and a **cover**. The cover and the attachments are `Attachment` values that carry the image's size, dimensions, and blur hash:

```rust
use teamgaga_bot::model::Attachment;
use teamgaga_bot::ChannelId;

let bytes = std::fs::read("cover.jpg")?;
let uploaded = client.upload_image().image(bytes.clone()).send().await?;
let picture = Attachment::from_image_bytes(uploaded.best_url(), &bytes)?;

let post = client
    .create_post()
    .circle_id(ChannelId::new(123))
    .title("Weekly update")
    .content("What changed this week")
    .cover(picture.clone())
    .attachment(picture)
    .send()
    .await?;
println!("{}", post.post_id);
```

- `Attachment::from_image_bytes(url, &bytes)` computes the metadata from bytes you already hold. `client.attachment_from_url(url)` downloads the image first; use it for an image that is already hosted. Both return `ImageError` on failure, and both decode the whole image, which is why the `image` crate is a required dependency.
- Images must be JPEG, PNG, or WebP, at most 5 MB. This applies to uploads and to both attachment helpers.
- The platform reviews every uploaded image. A rejected image returns `UploadImageError::ImageRejected` and is not stored.
- **Each bot may upload 10 images per day by default.** Past that, `upload_image` returns `UploadImageError::DailyLimitExceeded` (service code 1012), not `RateLimited`. Retrying the same day will not help.
- `attachment_from_url` requests whatever URL you pass, without the Bot Token. Do not hand it a URL supplied by an untrusted user without checking where it points.
- The cover is not added to the attachments. To show the same image inside the post, pass it to both, as above.
- `list_topics` returns the topics of a circle; pass one to `.topic_id()` to file the post under it.

### Pagination

List APIs return a single page. You control paging. The two paginated APIs follow different rules:

| API | How to page | When to stop |
|---|---|---|
| `list_members` (community members) | `.page(n)`, pages start at 1 | The returned count is less than `.limit()` |
| `list_role_members` (role members) | `.after(user_id)`, pass the last member of the previous page | **Stop only on an empty page.** The server filters some users, so a short page does not mean you are done |

- Community member order is unstable. If members join or leave while you page, results can repeat or skip people.
- Role member pages hold at most 50 entries. With a keyword search, paging parameters are ignored and the API always returns the first 20 matches.

See [`examples/list_members.rs`](examples/list_members.rs) for a complete example.

## Error handling

Every API returns `Result<T, SdkError<E>>`, where `E` is that API's own error enum:

```rust
use teamgaga_bot::operation::message::GetMessageError;
use teamgaga_bot::SdkError;

match client.get_message().channel_id(c).message_id(m).send().await {
    Ok(message) => println!("{}", message.content),
    Err(SdkError::Service(GetMessageError::NotFound)) => println!("message does not exist or was retracted"),
    Err(SdkError::Service(GetMessageError::Unhandled { code, message })) => {
        println!("unrecognized service code {code}: {message}")
    }
    Err(err) if err.is_retryable() => println!("retry later: {err}"),
    Err(err) => return Err(err.into()),
}
```

Errors shared by every API are variants of `SdkError`:

| Variant | Meaning | Retryable |
|---|---|---|
| `Build` | A parameter is missing or invalid; the request was not sent | No |
| `Unauthorized` | The Bot Token is invalid | No |
| `AppDisabled` | The app is disabled | No |
| `RateLimited` | The request was rate limited | Yes |
| `Timeout` | The request timed out | Yes |
| `Network` | A network error | Yes |
| `Http` | An unexpected HTTP status | Yes for 5xx |
| `Decode` | The response could not be parsed | No |
| `Service(E)` | A service error specific to this API | Depends |

- An API error enum names only the failure reasons that are known to occur. **Service codes the SDK does not recognize all fall into `Unhandled { code, message }`**, which keeps the original code and message.
- Every error enum is `#[non_exhaustive]`. Adding a named variant later is not a breaking change. Keep a wildcard arm when you match.
- Variants produced by local validation (for example `SendMessageError::NotDelivered`) return `None` from `code()`.

### No automatic retries

The SDK never retries on its own. Write APIs such as sending a message or changing roles have no idempotency protection, so an automatic retry can run the operation twice. `is_retryable()` tells you whether a retry might succeed. Whether to retry, and how to back off, is up to you. After a write times out, **the request may already have run on the server**.

## Push connection

```rust
use teamgaga_bot::push::{Event, PushFilter};

let mut stream = client.push().filter(PushFilter::All).connect().await?;
while let Some(item) = stream.next().await {
    match item? {
        Event::Message(message) => { /* channel message */ }
        Event::InteractionCreate(e) => { /* slash command; e.data is the command payload */ }
        Event::Reaction(e) | Event::MemberJoin(e) | Event::MemberLeave(e) => { /* ... */ }
        Event::Reconnecting { attempt, delay, reason } => { /* disconnected, about to reconnect */ }
        Event::Reconnected => { /* reconnected */ }
        Event::Unknown { action, raw_json } => { /* content the SDK does not recognize */ }
        _ => {}
    }
}
```

- The SDK handles the handshake, heartbeat replies, and automatic reconnects. The reconnect delay starts at 1 second and doubles, up to 60 seconds. You are notified with `Reconnecting` / `Reconnected` around each attempt.
- If no data arrives for 90 seconds (the server sends a heartbeat every 30 seconds), the connection is treated as dead and reconnected. Adjust this with `.idle_timeout()`.
- Unrecoverable cases (invalid token, disabled app, push not enabled on the platform) stop reconnecting. The stream yields `Err(PushError)` and then ends. When the server connection limit is full, the SDK waits and reconnects.
- `PushStream` implements `futures::Stream`. You can also call `stream.next().await` directly. Dropping it closes the connection.

### Limits to know about

- **Content produced while you are offline is queued.** The platform keeps one queue per bot (at most 10000 items; older items are dropped). Messages and events created while you are disconnected, or while the program is not running, are delivered all at once after reconnect. Right after connecting you may receive a batch of old events. Use `created_at` to judge whether they are still current.
- **At most once.** An item is deleted from the queue when it is taken out. There is no sequence number and no acknowledgement. If the SDK has received an item and your program crashes before it finishes handling it, that item is lost.
- **One bot should keep only one push connection at a time.** A new connection takes over the old one, and the old connection is then closed. Multiple instances of the same bot kick each other off.
- **Consume promptly.** The SDK's internal buffer is limited. If you read too slowly, the server treats you as a slow client and disconnects. `tokio::spawn` any work that takes time.
- **By default, only channel messages that mention the bot are pushed.** To receive every message in a channel, set the bot's privacy-mode field `privacy_mode` to 1 in the developer console. The server's meaning is the opposite of the field name: 1 means **receive every message**, and 0 (the default) means mentions only. Direct messages and group chats are unaffected.
- **Reaction events are pushed only to the author of the message that was reacted to.** The bot receives `Event::Reaction` only when a user reacts to **a message the bot itself sent**.
- `community_id` on `Event::InteractionCreate` is currently empty; the server does not fill it. The channel ID is `channel_id`, and the command payload is `data.data`.
- Messages the bot sends itself are not pushed back to it.
- Events the SDK does not recognize are handed to you as `Event::Unknown` and are not dropped. The server currently rewrites event names it does not recognize to `Unknown`, so `action` often does not contain the original event name. The event data is only in `raw_json`.

## Smoke test against a real environment

```sh
# from the repository root
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh rust            # prints PASS / FAIL / SKIP for each API
```

`smoke.env` lives at the repository root, is shared with the Python and TypeScript SDKs, and is ignored by `.gitignore`. Steps that leave a trace (creating a link channel, replacing installed commands, uploading an image and publishing a post) are skipped by default. Set `TGG_CIRCLE_ID` to list a circle's topics, and `TGG_SMOKE_CIRCLE=1` to also upload one image and publish one post there; posts cannot be deleted through the API, and each run uses one of the day's image uploads.

## What is not included

- **Internal APIs.** They use a shared internal secret and cannot isolate permissions per caller, so they are not exposed.
- **HTTP message pull** (`GET /v1/messages`). It is mutually exclusive with the push connection. Use the push connection to receive messages.
- **Developer console and OAuth APIs.** They are outside the bot use case.
- **Banning a member and clearing message slots.** Both APIs currently fail on every call on the server. The first release does not include them. They will be added after the server is fixed, and that will not be a breaking change.

## Known server behavior

These are current platform behaviors. The SDK already handles them on the client, and the behavior stays the same after the server is fixed:

| Server behavior | What the SDK does |
|---|---|
| Rate limiting returns 429 as plain text, with no standard envelope | Recognized as `RateLimited` |
| A disabled app returns 403 plus a "not found" service code | Recognized as `AppDisabled` |
| Sending a message sometimes reports success with message ID 0 | Treated as a `NotDelivered` error |
| More than 25 commands returns a generic failure | Validated locally before the request is sent |
| Service codes the main service does not recognize (such as "content too long") are collapsed into 1009 | They land in `Unhandled`; body length is validated locally |
| A missing community looks different on each API: the channel list is empty, the member count is 0, community info returns 0, and the owner returns 1004 | Handled as each method actually behaves; see the method docs. Ambiguous service codes are not named and land in `Unhandled` |
| A missing user returns 1009, the same code used for a main-service timeout | Lands in `Unhandled` |

## License

Licensed under the [MIT License](../LICENSE).

The crate is not published to crates.io yet (`Cargo.toml` sets `publish = false`). Depend on it by git from the company GitLab, as shown in [Quick start](#quick-start).
