# teamgaga-bot (TypeScript)

English | [简体中文](README.zh-CN.md)

A TypeScript Bot SDK for the TeamGaGa open platform. It maps each **Bot API** to an async method you can call directly, and receives messages and events in real time over a **push connection**. All you need is a Bot Token. A [Rust SDK](../rust) and a [Python SDK](../python) with the same behavior live in the same repository.

- Node.js 22+, ESM, built on the global `fetch`, [`ws`](https://github.com/websockets/ws), and [`sharp`](https://sharp.pixelplumbing.com) for images
- One `Client` serves the whole program; share it freely
- One method per API, each taking a single object of named arguments
- Fully typed; IDs are strings with a distinct branded type per kind
- No automatic retries

## Quick start

The package is published to the company GitLab npm registry. Point the `@teamgaga` scope at it once, in your project's `.npmrc`:

```ini
@teamgaga:registry=https://git.teamgaga.com/api/v4/packages/npm/
//git.teamgaga.com/api/v4/packages/npm/:_authToken=${GITLAB_TOKEN}
```

`GITLAB_TOKEN` is a GitLab personal or deploy token with the `read_api` scope. Then install it:

```sh
npm install @teamgaga/bot
```

```ts
import { Client } from "@teamgaga/bot";

const client = new Client({ token: "your-bot-token" });
const stream = client.push();
await stream.connect();
for await (const event of stream) {
  if (event.type === "message") {
    await client.sendMessage({ channelId: event.channelId, content: "got it" });
  }
}
```

More examples are in [`examples/`](examples):

| Example | What it does |
|---|---|
| `echo_bot.ts` | Receive messages over the push connection and reply automatically |
| `send_markdown.ts` | Send a Markdown message |
| `register_commands.ts` | Install slash commands and handle command events |
| `list_members.ts` | Page through community members and role members |
| `smoke.ts` | Call every API against a real environment; see below |

```sh
TGG_BOT_TOKEN=xxx npx tsx examples/echo_bot.ts
```

## Configuration

```ts
import { Client, Config } from "@teamgaga/bot";

// Token only; everything else uses defaults
const client = new Client("your-bot-token");

// Custom base URL and timeout
const custom = new Client({
  token: "your-bot-token",
  baseUrl: "https://test.example.com/api",
  timeoutMs: 10_000,
});

// Read from environment variables
const fromEnv = Client.fromEnv();

// From a Config you built or read elsewhere
const fromConfig = Client.fromConfig(Config.fromEnv());
```

| Setting | Default | Environment variable |
|---|---|---|
| Bot Token `token` | none, required | `TGG_BOT_TOKEN` |
| Service URL `baseUrl` | `https://open.teamgaga.com/api` (production) | `TGG_BASE_URL` |
| Request timeout `timeoutMs` | 30 seconds | — |
| Connect timeout `connectTimeoutMs` | 10 seconds | — |
| Logger `logger` | warnings to `console.warn` | — |

- **The service URL must include the `/api` prefix.** The gateway only forwards requests under that path. Keep it when you set a custom URL, or the SDK logs a warning through `logger`.
- The SDK does not ship a built-in test-environment URL. Set one yourself when talking to a test environment.
- The token never appears in `String()`, `JSON.stringify`, `util.inspect`, logs, or error messages.
- `timeoutMs` covers a whole HTTP request, connecting included. The push handshake may take `connectTimeoutMs + timeoutMs`.
- Pass `fetch:` (any `fetch`-compatible function) to route through a proxy or to mock the server in tests.

### Connection reuse

A `Client` holds no connection of its own: requests share Node's global HTTP connection pool. **Reuse one `Client` for the whole program** and call it from anywhere, concurrently. There is nothing to close.

## Calling an API

```ts
const sent = await client.sendMessage({ channelId: "123", content: "hello", quote: "456" });
console.log(sent.messageId);
```

- Arguments are named, so two IDs cannot be swapped by position.
- If a parameter is invalid, the returned promise rejects with `BuildError` and **no request is sent**. Message length, command count, slot format, and link format are all checked locally. Lengths count Unicode characters, the way the server does, not UTF-16 code units.
- Platform IDs are 64-bit and exceed JavaScript's safe integer range, so **every ID the SDK returns is a string**. The types `ChannelId`, `MessageId`, `UserId`, `CommunityId`, `RoleId`, `BotId`, `CommandId`, `PostId`, and `TopicId` are branded strings, so a type checker flags a value of one kind used as another. Methods accept a string of digits, a `bigint`, or a `number` within the safe integer range.
- Permission masks (`Bot.permissions`, `Role.permissions`) are `bigint`. Responses are parsed without precision loss, even when the server sends an ID as a JSON number.

### API overview

| Group | Methods |
|---|---|
| Bot | `getMe` |
| Community | `getCommunity`, `getMemberCount`, `getCommunityOwner`, `getInviteCodeStatus` |
| Members | `listMembers`, `listRoleMembers`, `listRoles`, `updateMemberRoles`, `muteMember`, `unmuteMember`, `unbanMember` |
| Channels | `listChannels`, `createLinkChannel`, `updateLinkChannel` |
| Messages | `sendMessage`, `sendMarkdownMessage`, `batchSendMessage`, `getMessage`, `editMessage`, `retractMessage`, `setReaction`, `setMessageSlots` |
| Users | `getUser`, `setUserCard`, `deleteUserCard` |
| Images | `uploadImage`, `attachmentFromUrl` |
| Circles | `listTopics`, `createPost` |
| Slash commands | `installCommands`, `updateCommand`, `deleteCommand` |
| Push | `push` |

A few easy mistakes:

- If `sendMessage` **does not set `allowUserReactions`, the server forbids users from adding new reactions** to that message. Pass `true` explicitly when users should be able to react.
- `batchSendMessage` does not reject with a service error. Channels that fail to send are listed in `failedChannelIds`. One call handles at most 10 channels; the rest are counted as failures immediately.
- `installCommands` is a **full replace**: the command set you pass replaces every command the bot currently has, up to 25. Command APIs need a `botId`, which you can get from `getMe`.
- `User.registeredAt` is the **account registration time**, not the time the user joined the community. Join time is `communityJoinedAt`, and it is present only when the query includes a community and the user is a member.
- The Markdown dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single newline is a line break. Mentions of users and roles are not supported yet.

### Pagination

List APIs return a single page. You control paging. The two paginated APIs follow different rules:

| API | How to page | When to stop |
|---|---|---|
| `listMembers` (community members) | `page: n`, pages start at 1 | The returned count is less than `limit` |
| `listRoleMembers` (role members) | `after: userId`, pass the last member of the previous page | **Stop only on an empty page.** The server filters some users, so a short page does not mean you are done |

- Community member order is unstable. If members join or leave while you page, results can repeat or skip people.
- Role member pages hold at most 50 entries. With a keyword search, paging parameters are ignored and the API always returns the first 20 matches.

See [`examples/list_members.ts`](examples/list_members.ts) for a complete example.

### Publishing a post with images

A post lives in a circle and needs a title, a body, and a **cover**. Upload the image, build an attachment from the upload's `bestUrl` and the bytes you already hold, then publish:

```ts
import { readFile } from "node:fs/promises";
import { attachmentFromImageBytes } from "@teamgaga/bot";

const bytes = await readFile("cat.png");
const uploaded = await client.uploadImage({ image: bytes });
const image = await attachmentFromImageBytes(uploaded.bestUrl, bytes);
const post = await client.createPost({
  circleId: "123",
  title: "Hello",
  content: "My first post",
  cover: image,
  attachments: [image],
});
console.log(post.postId);
```

- A circle ID is the ID of a circle channel, so `circleId` takes a `ChannelId`. `listTopics` returns the circle's topics; pass one as `topicId` to file the post under it.
- The cover is not added to the attachments. To show the same image inside the post, pass it in `attachments` too.
- `attachmentFromImageBytes` fills in the size, MIME type, dimensions, and blur hash. `client.attachmentFromUrl(url)` does the same for an image that is already hosted, by downloading it first. Both reject with `ImageError`; its `kind` says why.
- Only JPEG, PNG, and WebP are accepted, identified by the file header, up to 5 MB. This is checked locally before anything is sent.
- The platform reviews every uploaded image. A rejected image fails with kind `ImageRejected`.
- Each bot may upload 10 images per day by default. Past that, `uploadImage` fails with kind `DailyLimitExceeded` (service code 1012). It is a `ServiceError`, not a 429 `RateLimitedError`.
- **`attachmentFromUrl` requests whatever URL you pass.** Do not hand it a URL supplied by an untrusted user without checking where it points. The Bot Token is not sent to that host, and the download stops past 5 MB or at the client's request timeout.
- `sharp` is a required dependency and ships a native binary per platform, so the SDK runs only on Node.js, and `npm install` must run on (or for) the platform you deploy to.

## Error handling

Every failure rejects with a subclass of `SdkError`. A failure specific to one API is a `ServiceError` whose `kind` names the reason:

```ts
import { SdkError, ServiceError, ServiceErrorKind } from "@teamgaga/bot";

try {
  const message = await client.getMessage({ channelId, messageId });
} catch (err) {
  if (err instanceof ServiceError && err.kind === ServiceErrorKind.NotFound) {
    console.log("message does not exist or was retracted");
  } else if (err instanceof ServiceError && err.kind === null) {
    console.log(`unrecognized service code ${err.code}: ${err.serverMessage}`);
  } else if (err instanceof SdkError && err.retryable) {
    console.log(`retry later: ${err.message}`);
  } else {
    throw err;
  }
}
```

Errors shared by every API are these subclasses of `SdkError`:

| Error | Meaning | Retryable |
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
| `ImageError` | An image could not be turned into an attachment | Yes for a timeout, a network error, or a 5xx |

- Each method's doc comment lists the `ServiceErrorKind` values it can return. **Service codes the SDK does not recognize have `kind` `null`**, and keep the original `code` and the server's message in `serverMessage`.
- More kinds may be added later. Keep a fallback branch when you check `kind`.
- Kinds produced by the SDK itself (for example `NotDelivered`) have `code` `null`.

### No automatic retries

The SDK never retries on its own. Write APIs such as sending a message or changing roles have no idempotency protection, so an automatic retry can run the operation twice. `retryable` tells you whether a retry might succeed. Whether to retry, and how to back off, is up to you. After a write times out, **the request may already have run on the server**.

## Push connection

```ts
import { PushError, PushFilter } from "@teamgaga/bot";

const stream = client.push({ filter: PushFilter.All });
await stream.connect();
for await (const event of stream) {
  switch (event.type) {
    case "message":
      break; // channel message
    case "interactionCreate":
      break; // slash command; event.data is the command payload
    case "reaction":
    case "memberJoin":
      break;
    case "reconnecting":
      break; // disconnected, about to reconnect: event.attempt, event.delayMs, event.reason
    case "reconnected":
      break; // reconnected
    case "unknown":
      break; // content the SDK does not recognize: event.action, event.rawJson
    default:
      break;
  }
}
```

- The SDK handles the handshake, heartbeat replies, and automatic reconnects. The reconnect delay starts at 1 second and doubles, up to 60 seconds. You are notified with `reconnecting` / `reconnected` events around each attempt.
- If no data arrives for 90 seconds (the server sends a heartbeat every 30 seconds), the connection is treated as dead and reconnected. Adjust this with `idleTimeoutMs`.
- A failure on the first connect rejects `connect()` with `PushError`. Unrecoverable cases later on (invalid token, disabled app, push not enabled on the platform) stop reconnecting: the loop throws `PushError` and the stream ends. `err.kind` says why and `err.fatal` whether a retry could help. When the server connection limit is full, the SDK waits and reconnects.
- `await stream.close()` closes the connection and ends the loop. Leaving the loop early with `break`, `return`, or an exception closes it too. The stream also supports `await using` (TypeScript 5.2+ or Node.js 24+).

### Limits to know about

- **Content produced while you are offline is queued.** The platform keeps one queue per bot (at most 10000 items; older items are dropped). Messages and events created while you are disconnected, or while the program is not running, are delivered all at once after reconnect. Right after connecting you may receive a batch of old events. Use `createdAt` to judge whether they are still current.
- **At most once.** An item is deleted from the queue when it is taken out. There is no sequence number and no acknowledgement. If the SDK has received an item and your program crashes before it finishes handling it, that item is lost.
- **One bot should keep only one push connection at a time.** A new connection takes over the old one, and the old connection is then closed. Multiple instances of the same bot kick each other off.
- **Consume promptly.** Frames are read as you iterate, and the SDK stops reading from the socket while you are busy. If you read too slowly, the server treats you as a slow client and disconnects. Do not `await` slow work inside the loop; start it and move on.
- **By default, only channel messages that mention the bot are pushed.** To receive every message in a channel, set the bot's privacy-mode field `privacy_mode` to 1 in the developer console. The server's meaning is the opposite of the field name: 1 means **receive every message**, and 0 (the default) means mentions only. Direct messages and group chats are unaffected.
- **Reaction events are pushed only to the author of the message that was reacted to.** The bot receives `reaction` only when a user reacts to **a message the bot itself sent**.
- `communityId` on `interactionCreate` is currently empty; the server does not fill it. The channel ID is `channelId`, and the command payload is `data.data`.
- Messages the bot sends itself are not pushed back to it.
- Events the SDK does not recognize are handed to you as `unknown` and are not dropped. The server currently rewrites event names it does not recognize to `Unknown`, so `action` often does not contain the original event name. The event data is only in `rawJson`.

## Smoke test against a real environment

```sh
# from the repository root
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh typescript      # prints PASS / FAIL / SKIP for each API
```

`smoke.env` lives at the repository root, is shared with the Rust and Python SDKs, and is ignored by `.gitignore`. Steps that leave a trace (creating a link channel, replacing installed commands) are skipped by default.

The circle steps run only when `TGG_CIRCLE_ID` is set: `listTopics` always runs, and `uploadImage` and `createPost` run only with `TGG_SMOKE_CIRCLE=1`. Each such run uses one of the bot's daily image uploads and publishes a post titled `sdk-smoke`. There is no API to delete a post; remove it by hand.

## Development

```sh
cd typescript
npm install             # sharp, plus dev tools: TypeScript, Vitest, Biome, tsx
npm test                # unit tests; no network needed
npm run lint            # Biome lint and format check
npm run typecheck       # strict type check of src, tests, and examples
npm run build           # compile to dist/
```

### Releasing

Bump `version` in `package.json` and `src/version.ts`, tag the commit `typescript-v<version>`, then publish with a token that can write to the project's package registry:

```sh
cd typescript
npm publish   # runs the build first; the registry comes from publishConfig
```

## What is not included

- **Internal APIs.** They use a shared internal secret and cannot isolate permissions per caller, so they are not exposed.
- **HTTP message pull** (`GET /v1/messages`). It is mutually exclusive with the push connection. Use the push connection to receive messages.
- **Developer console and OAuth APIs.** They are outside the bot use case.
- **Banning a member and clearing message slots.** Both APIs currently fail on every call on the server. They will be added after the server is fixed, and that will not be a breaking change.
- **Browsers and CommonJS-only runtimes.** The SDK targets Node.js 22+. On Node.js 22.12+ it can also be loaded with `require()`.

## Known server behavior

These are current platform behaviors. The SDK already handles them on the client, and the behavior stays the same after the server is fixed:

| Server behavior | What the SDK does |
|---|---|
| Rate limiting returns 429 as plain text, with no standard envelope | Recognized as `RateLimitedError` |
| A disabled app returns 403 plus a "not found" service code | Recognized as `AppDisabledError` |
| Sending a message sometimes reports success with message ID 0 | Rejected as `ServiceError` with kind `NotDelivered` |
| More than 25 commands returns a generic failure | Validated locally before the request is sent |
| Service codes the main service does not recognize (such as "content too long") are collapsed into 1009 | They have `kind` `null`; body length is validated locally |
| A missing community looks different on each API: the channel list is empty, the member count is 0, community info returns 0, and the owner returns 1004 | Handled as each method actually behaves; see the method docs. Ambiguous service codes are not named and have `kind` `null` |
| A missing user returns 1009, the same code used for a main-service timeout | Has `kind` `null` |

## License

Licensed under the [MIT License](../LICENSE).

The package is not published to the public npm registry. Install it from the company GitLab, as shown in [Quick start](#quick-start).
