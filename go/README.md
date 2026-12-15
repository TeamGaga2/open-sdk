# teamgaga-bot (Go)

English | [简体中文](README.zh-CN.md)

A Go Bot SDK for the TeamGaGa open platform. It maps each **Bot API** to a method that takes a `context.Context`, and receives messages and events in real time over a **push connection**. All you need is a Bot Token. The [Rust](../rust), [Python](../python), and [TypeScript](../typescript) SDKs with the same behavior live in the same repository.

- Go 1.26+, standard `net/http`, [`gorilla/websocket`](https://github.com/gorilla/websocket), and [`golang.org/x/image`](https://pkg.go.dev/golang.org/x/image) for decoding WebP images
- Constructors return interfaces, so you can mock them and the implementation stays free to change
- Every blocking operation takes a `context.Context` as its first argument
- Dependencies such as the HTTP client and logger are injected through `Config`; the SDK reads no global state
- No automatic retries

## Quick start

The module is served from the company GitLab. Tell Go that the domain is private, then install it and pin a release tag:

```sh
GOPRIVATE=git.teamgaga.com go get git.teamgaga.com/teamgaga/server/teamgaga-bot/go@go-v0.2.0
```

Set it once instead with `go env -w GOPRIVATE=git.teamgaga.com` if you prefer. This keeps the private module away from the public proxy and checksum database. Git must be able to authenticate to `git.teamgaga.com`, for example through a credential helper or `~/.netrc`.

```go
import (
	"context"
	"errors"
	"io"
	"log"

	teamgaga "git.teamgaga.com/teamgaga/server/teamgaga-bot/go"
)

ctx := context.Background()
client, err := teamgaga.NewClientFromEnv()
if err != nil {
	log.Fatal(err)
}
stream, err := client.Push(ctx, teamgaga.PushOptions{Filter: teamgaga.PushFilterMessages})
if err != nil {
	log.Fatal(err)
}
defer stream.Close()
for {
	event, err := stream.Next(ctx)
	if errors.Is(err, io.EOF) {
		return
	}
	if err != nil {
		log.Fatal(err)
	}
	if message, ok := event.(teamgaga.MessageEvent); ok {
		if message.Content != nil {
			_, _ = client.SendMessage(ctx, teamgaga.SendMessageParams{
				ChannelID: message.ChannelID,
				Content:   "got it: " + *message.Content,
			})
		}
	}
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
TGG_BOT_TOKEN=xxx go run ./examples/echo_bot
```

## Configuration

```go
client, err := teamgaga.NewClient("your-bot-token") // token only
cfg, err := teamgaga.NewConfig(teamgaga.ConfigOptions{
	Token:   "your-bot-token",
	BaseURL: "https://test.example.com/api",
	Timeout: 10 * time.Second,
})
client, err = teamgaga.NewClientWithConfig(cfg)
envClient, err := teamgaga.NewClientFromEnv()
```

| Setting | Field | Default | Environment variable |
|---|---|---|---|
| Bot Token | `Token` | none, required | `TGG_BOT_TOKEN` |
| Service URL | `BaseURL` | `https://open.teamgaga.com/api` (production) | `TGG_BASE_URL` |
| Request timeout | `Timeout` | 30 seconds | — |
| Connect timeout | `ConnectTimeout` | 10 seconds | — |
| HTTP client | `HTTPClient` | a private `http.Client` with the configured timeouts | — |
| Logger | `Logger` | a `slog.Logger` that discards output | — |

- **The service URL must include the `/api` prefix.** The gateway only forwards requests under that path. The SDK logs a warning through `Logger` when it does not.
- The token never appears in `String`, `GoString`, `MarshalJSON`, logs, or error messages. `Token` prints as `Token(***)`.
- `Timeout` covers a whole HTTP request, connecting included. The push handshake may take `ConnectTimeout + Timeout`.
- To route through a proxy or mock the server in tests, pass `HTTPClient`. To observe warnings, pass `Logger`; both are plain dependencies, not globals.

### Connection reuse

A `Client` is safe for concurrent use and holds no resources that you must close: HTTP requests share the injected `http.Client`'s connection pool. **Create one `Client` for the whole program** and pass it around. Use `PushStream.Close` only for push connections.

## Calling an API

```go
sent, err := client.SendMessage(ctx, teamgaga.SendMessageParams{
	ChannelID:         123,
	Content:           "hello",
	QuoteID:           new(teamgaga.MessageID(456)),
	AllowUserReactions: new(true),
})
```

- Arguments are named fields of a parameter struct, so two IDs cannot be swapped by position.
- If a parameter is invalid, the method returns a `*BuildError` and **no request is sent**. Message length, command count, slot format, and link format are all checked locally. Lengths count Unicode characters, the way the server does.
- IDs are distinct `uint64` types (`BotID`, `CommunityID`, `ChannelID`, `MessageID`, `UserID`, `RoleID`, `CommandID`, `PostID`, `TopicID`), so a channel ID cannot be passed where a message ID belongs. Convert with a plain type conversion: `teamgaga.ChannelID(123)`. They marshal to decimal JSON strings and unmarshal from either a string or a number.
- Optional fields are pointers; the Go 1.26 `new(expression)` form keeps call sites short.

### API overview

| Group | Methods |
|---|---|
| Bot | `GetMe` |
| Community | `GetCommunity`, `GetMemberCount`, `GetCommunityOwner`, `GetInviteCodeStatus` |
| Members | `ListMembers`, `ListRoleMembers`, `ListRoles`, `UpdateMemberRoles`, `MuteMember`, `UnmuteMember`, `UnbanMember` |
| Channels | `ListChannels`, `CreateLinkChannel`, `UpdateLinkChannel` |
| Messages | `SendMessage`, `SendMarkdownMessage`, `BatchSendMessage`, `GetMessage`, `EditMessage`, `RetractMessage`, `SetReaction`, `SetMessageSlots` |
| Users | `GetUser`, `SetUserCard`, `DeleteUserCard` |
| Images | `UploadImage`, `AttachmentFromURL` |
| Circles | `ListTopics`, `CreatePost` |
| Slash commands | `InstallCommands`, `UpdateCommand`, `DeleteCommand` |
| Push | `Push` |

A few easy mistakes:

- If `SendMessageParams.AllowUserReactions` is nil, **the server forbids users from adding new reactions** to that message. Set it to `new(true)` when users should be able to react.
- `BatchSendMessage` does not return a service error. Channels that fail to send are listed in `BatchSendResult.FailedChannelIDs`. One call handles at most 10 channels; the rest are counted as failures immediately.
- `InstallCommands` is a **full replace**: the command set you pass replaces every command the bot currently has, up to 25. Command APIs need a `BotID`, which you can get from `GetMe`.
- `Role.RoleType == teamgaga.RoleTypeBot` identifies a bot's identity role. Bot roles also carry `Tags` (the raw JSON, including the owning `bot_id`), but a non-empty `Tags` is not a strict test: ordinary role creation also accepts a `tags` value.
- `User.RegisteredAt` is the **account registration time**, not the time the user joined the community. Join time is `CommunityJoinedAt`, and it is present only when the query includes a community and the user is a member.
- The Markdown dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single newline is a line break. Mentions of users and roles are not supported yet.

### Posting to a circle

A circle is a channel that holds posts, so its ID is a `ChannelID`. A post needs a title, a body, and a **cover**. Upload the image, turn it into an attachment, then publish:

```go
imageBytes, err := os.ReadFile("cover.png")
if err != nil {
	log.Fatal(err)
}
uploaded, err := client.UploadImage(ctx, teamgaga.UploadImageParams{Image: imageBytes})
if err != nil {
	log.Fatal(err)
}
picture, err := teamgaga.NewAttachmentFromImageBytes(uploaded.BestURL(), imageBytes)
if err != nil {
	log.Fatal(err)
}
post, err := client.CreatePost(ctx, teamgaga.CreatePostParams{
	CircleID:    teamgaga.ChannelID(123),
	Title:       "Weekly update",
	Content:     "What changed this week",
	Cover:       picture, // required
	Attachments: []teamgaga.Attachment{picture},
})
if err != nil {
	log.Fatal(err)
}
log.Println(post.PostID)
```

- `NewAttachmentFromImageBytes(url, data)` computes the size, MIME type, dimensions, and blur hash from bytes you already hold; it does not download anything. `client.AttachmentFromURL(ctx, url)` downloads the image first. Both return `*ImageError`, whose `Kind` says why it failed, and both decode the whole image; that is why `golang.org/x/image` is a required dependency. `golang.org/x/image` adds WebP decoding on top of the standard library's JPEG and PNG decoders.
- `UploadedImage.BestURL()` returns the CDN URL when the platform returns one, otherwise the origin URL.
- **Only JPEG, PNG, and WebP, up to 5 MB.** The format is read from the file header, not the file name. Both limits are checked locally before anything is sent.
- Every uploaded image is reviewed. A rejected image fails with kind `ServiceKindImageRejected`; a rejected title or body fails `CreatePost` with kind `ServiceKindContentRejected`.
- **Each bot may upload 10 images per day by default.** Past that, `UploadImage` returns `ServiceKindDailyLimitExceeded` (service code 1012), not `*RateLimitedError`. Retrying the same day will not help.
- `AttachmentFromURL` requests whatever URL you pass, without the Bot Token. Do not pass a URL supplied by an untrusted user without checking where it points. The download shares the client's request timeout and stops past 5 MB.
- The cover is required, so a text-only post cannot be published locally. It is not added to `Attachments`; pass it to both to show it inside the post. To file the post under a topic, pass a `TopicID` from `ListTopics`.

### Pagination

List APIs return a single page. You control paging. The two paginated APIs follow different rules:

| API | How to page | When to stop |
|---|---|---|
| `ListMembers` (community members) | `Page: n`, a 1-based page number sent as `after` | The returned count is less than `Limit` |
| `ListRoleMembers` (role members) | `After: userId`, pass the last member of the previous page | **Stop only on an empty page.** The server filters some users, so a short page does not mean you are done |

- Community member order is unstable. If members join or leave while you page, results can repeat or skip people.
- Role member pages hold at most 50 entries. With a keyword search, paging parameters are ignored and the API always returns the first 20 matches.

See [`examples/list_members`](examples/list_members) for a complete example.

## Error handling

Every failure is an `SDKError`. A failure specific to one API is a `*ServiceError` whose `Kind` names the reason:

```go
message, err := client.GetMessage(ctx, teamgaga.GetMessageParams{ChannelID: channelID, MessageID: messageID})
if err != nil {
	if serviceErr, ok := errors.AsType[*teamgaga.ServiceError](err); ok {
		switch serviceErr.Kind {
		case teamgaga.ServiceKindNotFound:
			log.Println("message does not exist or was retracted")
		case teamgaga.ServiceKindUnhandled:
			log.Printf("unrecognized service code %v: %s", serviceErr.Code, serviceErr.Message)
		}
	} else if sdkErr, ok := errors.AsType[teamgaga.SDKError](err); ok && sdkErr.Retryable() {
		log.Printf("retry later: %v", err)
	} else {
		log.Fatal(err)
	}
}
```

Errors shared by every API are these `SDKError` implementations:

| Error | Meaning | Retryable |
|---|---|---|
| `*BuildError` | A parameter is invalid; the request was not sent | No |
| `*UnauthorizedError` | The Bot Token is invalid | No |
| `*AppDisabledError` | The app is disabled | No |
| `*RateLimitedError` | The request was rate limited | Yes |
| `*RequestTimeoutError` | The request timed out | Yes |
| `*NetworkError` | A network error | Yes |
| `*HTTPStatusError` | An unexpected HTTP status | Yes for 5xx |
| `*DecodeError` | The response could not be parsed | No |
| `*ServiceError` | A service error specific to this API | No |
| `*ImageError` | An image could not be turned into an attachment | Yes for timeout, network, and 5xx |

- Each method's doc comment lists the `ServiceErrorKind` values it can return. **Service codes the SDK does not recognize have kind `ServiceKindUnhandled`**, and keep the original code and the server's message in `Code` and `Message`.
- `NewAttachmentFromImageBytes` and `AttachmentFromURL` return `*ImageError`, whose `Kind` is one of `ImageErrorInvalidURL`, `ImageErrorTooLarge`, `ImageErrorUnsupportedFormat`, `ImageErrorDecode`, `ImageErrorHTTP`, `ImageErrorTimeout`, or `ImageErrorNetwork`.
- More kinds may be added later. Keep a default branch when you check `Kind`.
- Kinds produced by the SDK itself (for example `ServiceKindNotDelivered`) have a nil `Code`.

### No automatic retries

The SDK never retries on its own. Write APIs such as sending a message or changing roles have no idempotency protection, so an automatic retry can run the operation twice. `Retryable` tells you whether a retry might succeed. Whether to retry, and how to back off, is up to you. After a write times out, **the request may already have run on the server**.

## Push connection

```go
stream, err := client.Push(ctx, teamgaga.PushOptions{
	Filter:      teamgaga.PushFilterAll,
	BatchLimit:  new(uint32(100)),
	IdleTimeout: 90 * time.Second,
})
if err != nil {
	log.Fatal(err)
}
defer stream.Close()
for {
	event, err := stream.Next(ctx)
	if errors.Is(err, io.EOF) {
		break
	}
	if err != nil {
		log.Fatal(err)
	}
	switch event := event.(type) {
	case teamgaga.MessageEvent:
		log.Printf("message from %s", event.UserID)
	case teamgaga.InteractionCreateEvent:
		log.Printf("slash command payload: %s", event.Data)
	case teamgaga.ReconnectingEvent:
		log.Printf("reconnect #%d in %s: %s", event.Attempt, event.Delay, event.Reason)
	case teamgaga.ReconnectedEvent:
		log.Println("reconnected")
	case teamgaga.UnknownEvent:
		log.Printf("unknown %s: %s", event.Action, event.RawJSON)
	}
}
```

- The SDK handles the handshake, heartbeat replies, and automatic reconnects. The reconnect delay starts at 1 second and doubles, up to 60 seconds. You are notified with `ReconnectingEvent` / `ReconnectedEvent` around each attempt.
- If no frame arrives for 90 seconds (the server sends a heartbeat every 30 seconds, and pings count as activity), the connection is treated as dead and reconnected. Adjust this with `PushOptions.IdleTimeout`.
- A failure on the first connect is returned from `Push` as a `*PushError`. Unrecoverable cases later on (invalid token, disabled app, push not enabled on the platform) stop reconnecting: the stream yields the error once and then ends. `PushError.Fatal` says whether a retry could help. When the server connection limit is full, the SDK waits and reconnects.
- `Next(ctx)` takes its own context: canceling it stops the wait but leaves the stream open. `Close` closes the connection and stops reconnecting. It does not block waiting for the background goroutine and is safe to call more than once.

### Limits to know about

- **Content produced while you are offline is queued.** The platform keeps one queue per bot (at most 10000 items; older items are dropped). Messages and events created while you are disconnected, or while the program is not running, are delivered all at once after reconnect. Right after connecting you may receive a batch of old events. Use `CreatedAt` to judge whether they are still current.
- **At most once.** An item is deleted from the queue when it is taken out. There is no sequence number and no acknowledgement. If the SDK has received an item and your program crashes before it finishes handling it, that item is lost.
- **One bot should keep only one push connection at a time.** A new connection takes over the old one, and the old connection is then closed. Multiple instances of the same bot kick each other off.
- **Consume promptly.** The SDK buffers a limited number of items and stops reading while the buffer is full. If you read too slowly, the server treats you as a slow client and disconnects. Do not block the `Next` loop on slow work; start a goroutine and move on.
- **By default, only channel messages that mention the bot are pushed.** To receive every message in a channel, set the bot's privacy-mode field `privacy_mode` to 1 in the developer console. The server's meaning is the opposite of the field name: 1 means **receive every message**, and 0 (the default) means mentions only. Direct messages and group chats are unaffected.
- **Reaction events are pushed only to the author of the message that was reacted to.** The bot receives `ReactionEvent` only when a user reacts to **a message the bot itself sent**.
- `CommunityID` on `InteractionCreateEvent` is currently empty; the server does not fill it. The channel ID is `ChannelID`, and the command payload is in `Data`.
- Messages the bot sends itself are not pushed back to it.
- Events the SDK does not recognize are handed to you as `UnknownEvent` and are not dropped. The server currently rewrites event names it does not recognize to `Unknown`, so `Action` often does not contain the original event name. The event data is only in `RawJSON`.

## Smoke test against a real environment

```sh
# from the repository root
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh go              # prints PASS / FAIL / SKIP for each API
```

`smoke.env` lives at the repository root, is shared with the Rust, Python, and TypeScript SDKs, and is ignored by `.gitignore`. Steps that leave a trace (creating a link channel, replacing installed commands, uploading an image and publishing a post) are skipped by default. Set `TGG_CIRCLE_ID` to list a circle's topics, and `TGG_SMOKE_CIRCLE=1` to also upload one image and publish one post there; posts cannot be deleted through the API, and each run uses one of the day's image uploads.

## Development

```sh
cd go
go test ./...        # unit tests; no network needed
go vet ./...         # static checks
gofmt -l .           # list files that need formatting
go run ./examples/smoke
```

### Releasing

The module path is `git.teamgaga.com/teamgaga/server/teamgaga-bot/go`. Tag a release `go-v<version>` so `go get` can resolve it, and keep `Version` in `version.go` in sync.

## What is not included

- **Internal APIs.** They use a shared internal secret and cannot isolate permissions per caller, so they are not exposed.
- **HTTP message pull** (`GET /v1/messages`). It is mutually exclusive with the push connection. Use the push connection to receive messages.
- **Developer console and OAuth APIs.** They are outside the bot use case.
- **Banning a member and clearing message slots.** Both APIs currently fail on every call on the server. They will be added after the server is fixed, and that will not be a breaking change.
- **Browsers.** The SDK targets Go 1.26+ and uses the standard library, `gorilla/websocket`, and `golang.org/x/image`.

## Known server behavior

These are current platform behaviors. The SDK already handles them on the client, and the behavior stays the same after the server is fixed:

| Server behavior | What the SDK does |
|---|---|
| Rate limiting returns 429 as plain text, with no standard envelope | Recognized as `RateLimitedError` |
| A disabled app returns 403 plus a "not found" service code | Recognized as `AppDisabledError` |
| Sending a message sometimes reports success with message ID 0 | Rejected as `ServiceError` with kind `ServiceKindNotDelivered` |
| More than 25 commands returns a generic failure | Validated locally before the request is sent |
| Service codes the main service does not recognize (such as "content too long") are collapsed into 1009 | They have kind `ServiceKindUnhandled`; body length is validated locally |
| A missing community looks different on each API: the channel list is empty, the member count is 0, community info returns 0, and the owner returns 1004 | Handled as each method actually behaves; see the method docs. Ambiguous service codes are not named and have kind `ServiceKindUnhandled` |
