# teamgaga-bot (TypeScript)

[English](README.md) | 简体中文

TeamGaGa 开放平台的 TypeScript Bot SDK。它把平台的 **Bot 接口**逐个映射为可以直接调用的 async 方法，并通过**推送连接**实时接收消息和事件。只需一个 Bot Token。同一仓库里还有行为一致的 [Rust SDK](../rust) 和 [Python SDK](../python)。

- 要求 Node.js 22+，ESM，基于全局 `fetch` 与 [`ws`](https://github.com/websockets/ws)，图片处理用 [`sharp`](https://sharp.pixelplumbing.com)
- 整个程序共用一个 `Client`，随处调用
- 每个接口一个方法，参数一律用一个对象按名字传
- 完整类型标注；ID 是字符串，每种 ID 有独立的品牌类型（branded type）
- 不自动重试

## 快速上手

包发布在公司 GitLab 的 npm 仓库。先在项目的 `.npmrc` 里把 `@teamgaga` 作用域指过去（只需配置一次）：

```ini
@teamgaga:registry=https://git.teamgaga.com/api/v4/packages/npm/
//git.teamgaga.com/api/v4/packages/npm/:_authToken=${GITLAB_TOKEN}
```

`GITLAB_TOKEN` 是带 `read_api` 权限的 GitLab 个人令牌或部署令牌。然后安装：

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
    await client.sendMessage({ channelId: event.channelId, content: "收到" });
  }
}
```

更多示例见 [`examples/`](examples)：

| 示例 | 内容 |
|---|---|
| `echo_bot.ts` | 通过推送连接收消息并自动回复 |
| `send_markdown.ts` | 发送 Markdown 消息 |
| `register_commands.ts` | 安装斜杠命令并处理命令事件 |
| `list_members.ts` | 分页遍历社区成员和身份组成员 |
| `smoke.ts` | 对真实环境逐个调用全部接口的冒烟测试，见下文 |

```sh
TGG_BOT_TOKEN=xxx npx tsx examples/echo_bot.ts
```

## 配置

```ts
import { Client, Config } from "@teamgaga/bot";

// 只给 Token，其余用缺省值
const client = new Client("your-bot-token");

// 自定义服务地址和超时
const custom = new Client({
  token: "your-bot-token",
  baseUrl: "https://test.example.com/api",
  timeoutMs: 10_000,
});

// 从环境变量读取
const fromEnv = Client.fromEnv();

// 用自己构造或从别处读来的 Config
const fromConfig = Client.fromConfig(Config.fromEnv());
```

| 配置 | 缺省值 | 环境变量 |
|---|---|---|
| Bot Token `token` | 无，必填 | `TGG_BOT_TOKEN` |
| 服务地址 `baseUrl` | `https://open.teamgaga.com/api`（生产） | `TGG_BASE_URL` |
| 请求超时 `timeoutMs` | 30 秒 | — |
| 连接超时 `connectTimeoutMs` | 10 秒 | — |
| 日志 `logger` | 告警输出到 `console.warn` | — |

- **服务地址必须带 `/api` 前缀**，网关只转发这个路径下的请求。自定义地址时请保留它，否则 SDK 会通过 `logger` 打一条告警。
- SDK 不内置测试环境地址，连测试环境时请自行设置。
- Token 不会出现在 `String()`、`JSON.stringify`、`util.inspect`、日志和错误信息里。
- `timeoutMs` 覆盖一次 HTTP 请求的全过程，包括建连。推送连接的握手最长可用 `connectTimeoutMs + timeoutMs`。
- 传 `fetch:`（任何与 `fetch` 兼容的函数）可以走代理，或在测试里模拟服务端。

### 连接复用

`Client` 自己不持有连接，请求共用 Node 的全局 HTTP 连接池。**请在整个程序里复用同一个 `Client`**，在任何地方并发调用都可以，也不需要关闭。

## 调用接口

```ts
const sent = await client.sendMessage({ channelId: "123", content: "hello", quote: "456" });
console.log(sent.messageId);
```

- 参数按名字传，两个 ID 不会因为位置写反而传错。
- 参数取值非法时，返回的 promise 以 `BuildError` 拒绝，**不会发出请求**。消息长度、命令数量、卡槽格式、链接格式等规则都在本地校验。长度按 Unicode 字符计算（与服务端一致），不是 UTF-16 码元。
- 平台 ID 是 64 位整数，超出 JavaScript 的安全整数范围，所以 **SDK 返回的 ID 一律是字符串**。`ChannelId`、`MessageId`、`UserId`、`CommunityId`、`RoleId`、`BotId`、`CommandId`、`PostId`、`TopicId` 都是品牌字符串类型，类型检查器能拦住把一种 ID 当作另一种用。方法接受纯数字字符串、`bigint`，或安全整数范围内的 `number`。
- 权限位（`Bot.permissions`、`Role.permissions`）是 `bigint`。即使服务端把 ID 当 JSON 数字发来，解析响应时也不会丢精度。

### 接口一览

| 分类 | 方法 |
|---|---|
| Bot | `getMe` |
| 社区 | `getCommunity`、`getMemberCount`、`getCommunityOwner`、`getInviteCodeStatus` |
| 成员 | `listMembers`、`listRoleMembers`、`listRoles`、`updateMemberRoles`、`muteMember`、`unmuteMember`、`unbanMember` |
| 频道 | `listChannels`、`createLinkChannel`、`updateLinkChannel` |
| 消息 | `sendMessage`、`sendMarkdownMessage`、`batchSendMessage`、`getMessage`、`editMessage`、`retractMessage`、`setReaction`、`setMessageSlots` |
| 用户 | `getUser`、`setUserCard`、`deleteUserCard` |
| 图片 | `uploadImage`、`attachmentFromUrl` |
| 圈子 | `listTopics`、`createPost` |
| 斜杠命令 | `installCommands`、`updateCommand`、`deleteCommand` |
| 推送 | `push` |

几个容易踩的点：

- `sendMessage` **不设置 `allowUserReactions` 时，服务端会禁止用户给这条消息新增表态**。需要用户表态请显式传 `true`。
- `batchSendMessage` 不会以业务错误拒绝，发送失败的频道在 `failedChannelIds` 里；一次最多处理 10 个频道，超出部分直接计入失败。
- `installCommands` 是**覆盖式**的：本次传入的命令集合会替换 Bot 现有的全部命令，最多 25 个。命令接口需要 `botId`，可以从 `getMe` 拿到。
- `User.registeredAt` 是**账号注册时间**，不是入群时间；入群时间是 `communityJoinedAt`，只在带社区查询且用户是成员时才有。
- Markdown 方言对齐 Discord：加粗只认 `**文字**`，`__文字__` 是下划线；单个换行即换行；暂不支持提及用户与身份组。

### 分页

列表接口只做单页查询，翻页由你自己控制。两个分页接口的规则不同：

| 接口 | 翻页方式 | 何时结束 |
|---|---|---|
| `listMembers` 社区成员 | `page: n`，页码从 1 开始 | 返回数量少于 `limit` |
| `listRoleMembers` 身份组成员 | `after: userId`，传上一页最后一个成员 | **只能以返回空页判断**。服务端会过滤部分用户，不满一页不代表结束 |

- 社区成员列表的排序不稳定，翻页过程中如果有成员进出，结果可能重复或遗漏。
- 身份组成员列表每页最多 50 条；带关键词搜索时分页参数无效，固定返回前 20 条。

完整写法见 [`examples/list_members.ts`](examples/list_members.ts)。

### 发布带图动态

动态发在圈子里，必须有标题、正文和**封面**。先上传图片，再用上传结果的 `bestUrl` 和手里的图片字节生成附件，最后发布：

```ts
import { readFile } from "node:fs/promises";
import { attachmentFromImageBytes } from "@teamgaga/bot";

const bytes = await readFile("cat.png");
const uploaded = await client.uploadImage({ image: bytes });
const image = await attachmentFromImageBytes(uploaded.bestUrl, bytes);
const post = await client.createPost({
  circleId: "123",
  title: "你好",
  content: "第一条动态",
  cover: image,
  attachments: [image],
});
console.log(post.postId);
```

- 圈子 ID 就是圈子频道的 ID，所以 `circleId` 传 `ChannelId`。`listTopics` 返回圈子的话题，把其中一个作为 `topicId` 传入，动态就归到这个话题下。
- 封面不会自动加入附件。想让同一张图也出现在动态正文里，请把它同时放进 `attachments`。
- `attachmentFromImageBytes` 会算出大小、MIME 类型、宽高和模糊哈希。`client.attachmentFromUrl(url)` 针对已经托管在别处的图片做同样的事，只是要先下载。两者失败时都以 `ImageError` 拒绝，`kind` 标明原因。
- 只接受 JPEG、PNG、WebP（按文件头识别），单张不超过 5MB。这些在发出请求前本地校验。
- 平台会审核每一张上传的图片，没过审时以 kind 为 `ImageRejected` 的错误失败。
- 每个 Bot 每天默认可上传 10 张。超出后 `uploadImage` 以 kind 为 `DailyLimitExceeded` 的错误失败（业务码 1012）。它是 `ServiceError`，不是 429 的 `RateLimitedError`。
- **`attachmentFromUrl` 会请求你传入的任意地址**。不要把不可信用户给的 URL 直接传进去，先确认它指向哪里。下载时不会把 Bot Token 发给对方主机，超过 5MB 或达到 `Client` 的请求超时就中止。
- `sharp` 是必选依赖，带有平台相关的原生二进制，所以 SDK 只能跑在 Node.js 上，并且要在部署的目标平台上（或针对它）执行 `npm install`。

## 错误处理

所有失败都以 `SdkError` 的子类拒绝。某个接口特有的失败是 `ServiceError`，它的 `kind` 标明原因：

```ts
import { SdkError, ServiceError, ServiceErrorKind } from "@teamgaga/bot";

try {
  const message = await client.getMessage({ channelId, messageId });
} catch (err) {
  if (err instanceof ServiceError && err.kind === ServiceErrorKind.NotFound) {
    console.log("消息不存在或已撤回");
  } else if (err instanceof ServiceError && err.kind === null) {
    console.log(`未识别的业务码 ${err.code}: ${err.serverMessage}`);
  } else if (err instanceof SdkError && err.retryable) {
    console.log(`稍后重试: ${err.message}`);
  } else {
    throw err;
  }
}
```

所有接口共有的错误是下面这些 `SdkError` 子类：

| 错误 | 含义 | 可重试 |
|---|---|---|
| `BuildError` | 参数非法，请求未发出 | 否 |
| `UnauthorizedError` | Bot Token 无效 | 否 |
| `AppDisabledError` | 应用已停用 | 否 |
| `RateLimitedError` | 被限流 | 是 |
| `RequestTimeoutError` | 请求超时 | 是 |
| `NetworkError` | 网络错误 | 是 |
| `HttpStatusError` | 非预期的 HTTP 状态码 | 5xx 是 |
| `DecodeError` | 响应无法解析 | 否 |
| `ServiceError` | 接口自己的业务错误 | 视情况 |
| `ImageError` | 图片无法转成附件 | 超时、网络错误、5xx 是 |

- 每个方法的文档注释列出了它可能返回的 `ServiceErrorKind`。**SDK 不认识的业务码 `kind` 为 `null`**，保留原始的 `code`，服务端的提示在 `serverMessage`。
- 以后可能补充新的 kind，判断 `kind` 时请保留兜底分支。
- 由 SDK 自己产生的 kind（如 `NotDelivered`）的 `code` 为 `null`。

### 不自动重试

SDK 不内置任何重试。发消息、改身份组等写接口没有幂等保护，自动重试可能导致重复执行。`retryable` 告诉你这类错误重试后是否可能成功，是否重试、怎么退避由你决定。注意**写接口超时后，请求可能已经在服务端执行过**。

## 推送连接

```ts
import { PushError, PushFilter } from "@teamgaga/bot";

const stream = client.push({ filter: PushFilter.All });
await stream.connect();
for await (const event of stream) {
  switch (event.type) {
    case "message":
      break; // 频道消息
    case "interactionCreate":
      break; // 斜杠命令；event.data 是命令数据
    case "reaction":
    case "memberJoin":
      break;
    case "reconnecting":
      break; // 断线，即将重连：event.attempt、event.delayMs、event.reason
    case "reconnected":
      break; // 已重连
    case "unknown":
      break; // SDK 不认识的内容：event.action、event.rawJson
    default:
      break;
  }
}
```

- 握手、回应心跳、断线自动重连由 SDK 处理。重连间隔从 1 秒起倍增，最长 60 秒，每次重连前后都会通过 `reconnecting` / `reconnected` 事件通知你。
- 90 秒收不到任何数据（服务端每 30 秒发一次心跳）即判定连接已断并重连，可用 `idleTimeoutMs` 调整。
- 首次连接失败时，`connect()` 以 `PushError` 拒绝。之后遇到无法恢复的情况（Token 无效、应用停用、平台未开启推送）会停止重连：循环抛出 `PushError` 后结束。`err.kind` 说明原因，`err.fatal` 说明重试是否有用。服务端连接数已满时会等待后重连。
- `await stream.close()` 关闭连接并结束循环。用 `break`、`return` 或异常提前离开循环也会关闭连接。也支持 `await using`（TypeScript 5.2+ 或 Node.js 24+）。

### 需要知道的限制

- **离线期间的内容会排队**：平台给每个 Bot 留一个队列（最多 10000 条，超出丢最旧的），断线或程序没运行时产生的消息和事件，重连后会一次性送达。所以刚连上时可能先收到一批旧事件，请按 `createdAt` 判断时效。
- **最多投递一次**：内容从队列取出后即删除，没有序号也没有确认机制；如果 SDK 已收到、你的程序还没处理完就崩溃，这些内容就丢了。
- **同一个 Bot 同一时间只应保持一条推送连接**：新连接会接管旧连接，旧连接随后被关闭。同一个 Bot 部署多个实例时，它们会互相顶掉。
- **及时消费**：SDK 边迭代边读取，你忙的时候 SDK 会暂停读 socket。读得太慢时服务端会判定为慢客户端并断开。不要在循环里 `await` 耗时的处理，启动它之后继续读下一条。
- **默认只推送 @ 了 Bot 的频道消息**。要收到频道里的全部消息，需要在开发者后台把 Bot 的隐私模式字段 `privacy_mode` 设为 1。注意服务端的语义和字段名相反：1 表示**接收全部消息**，0（缺省）表示只收 @ 消息。私信和群聊不受影响。
- **表态事件只推给被表态消息的作者**：只有用户给 **Bot 自己发的消息**表态时，Bot 才会收到 `reaction`。
- `interactionCreate` 的 `communityId` 目前为空，服务端没有填；频道 ID 在 `channelId`，命令数据在 `data.data`。
- Bot 自己发的消息不会推送给自己。
- SDK 不认识的事件会以 `unknown` 原样交给你，不会丢弃。但服务端目前会把它不认识的事件名统一改写成 `Unknown`，所以 `action` 往往拿不到原始事件名，只有 `rawJson` 里的事件数据。

## 对真实环境做冒烟测试

```sh
# 在仓库根目录执行
cp smoke.env.example smoke.env   # 填写 Token 和测试用的社区、频道、成员
scripts/smoke.sh typescript      # 输出每个接口的 PASS / FAIL / SKIP
```

`smoke.env` 放在仓库根目录，与 Rust、Python SDK 共用，已被 `.gitignore` 忽略。会留下痕迹的步骤（建链接频道、覆盖安装命令）默认不执行。

圈子相关的步骤只在设置了 `TGG_CIRCLE_ID` 时执行：`listTopics` 总是执行，`uploadImage` 和 `createPost` 还需要 `TGG_SMOKE_CIRCLE=1`。开启后每跑一次消耗 1 次当日上传额度，并发布一条标题为 `sdk-smoke` 的动态。动态没有删除接口，需手动删除。

## 开发

```sh
cd typescript
npm install             # sharp，以及开发工具：TypeScript、Vitest、Biome、tsx
npm test                # 单元测试，不需要网络
npm run lint            # Biome 代码检查与格式检查
npm run typecheck       # 对 src、测试和示例做严格类型检查
npm run build           # 编译到 dist/
```

### 发布

同时修改 `package.json` 和 `src/version.ts` 里的版本号，给提交打上 `typescript-v<版本号>` 标签，再用有项目包仓库写权限的令牌发布：

```sh
cd typescript
npm publish   # 会先自动构建；发布地址取自 publishConfig
```

## 不包含的内容

- **内部接口**：内部接口使用全局共享的内部密钥，无法按调用方隔离权限，不能对外提供。
- **HTTP 拉消息**（`GET /v1/messages`）：与推送连接互斥，统一使用推送连接接收消息。
- **开发者后台和 OAuth 接口**：不属于 Bot 场景。
- **封禁成员、取消消息卡槽**：这两个接口目前在服务端每次调用都会失败，服务端修好后再加，届时不算破坏性升级。
- **浏览器和只支持 CommonJS 的运行时**：SDK 面向 Node.js 22+。在 Node.js 22.12+ 上也可以用 `require()` 加载。

## 服务端已知问题

以下是平台当前的行为，SDK 已在客户端兜底，服务端修复后行为不变：

| 服务端行为 | SDK 的处理 |
|---|---|
| 限流时返回 429 纯文本，没有标准信封 | 识别为 `RateLimitedError` |
| 应用被禁用时返回 403 + 「不存在」业务码 | 识别为 `AppDisabledError` |
| 发送消息偶尔报成功、但消息 ID 为 0 | 以 kind 为 `NotDelivered` 的 `ServiceError` 拒绝 |
| 命令超过 25 个时返回笼统的失败 | 发送前本地校验 |
| 主服务不认识的业务码（如「内容过长」）被统一压成 1009 | `kind` 为 `null`；正文长度在本地校验 |
| 社区不存在时各接口表现不一：频道列表返回空、成员数返回 0、社区信息返回 0、社区主返回 1004 | 按实际表现处理，见各方法文档；含义不明确的业务码不命名，`kind` 为 `null` |
| 用户不存在时返回 1009，与主服务超时共用 | `kind` 为 `null` |

## 许可证

采用 [MIT 许可证](../LICENSE)。

目前没有发布到公共 npm 仓库，请按[快速上手](#快速上手)的方式从公司 GitLab 安装。
