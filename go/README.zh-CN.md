# teamgaga-bot (Go)

[English](README.md) | 简体中文

TeamGaGa 开放平台的 Go Bot SDK。它把每个 **Bot 接口** 映射为一个接收 `context.Context` 的方法，并通过 **推送连接** 实时接收消息和事件。只需要一个 Bot Token。行为一致的 [Rust](../rust)、[Python](../python) 和 [TypeScript](../typescript) SDK 位于同一仓库。

- Go 1.26+，使用标准库 `net/http`、[`gorilla/websocket`](https://github.com/gorilla/websocket)，以及用于解码 WebP 图片的 [`golang.org/x/image`](https://pkg.go.dev/golang.org/x/image)
- 构造函数返回接口，便于 mock，也让内部实现可以自由更换
- 每个可能阻塞的操作都以 `context.Context` 作为第一个参数
- HTTP 客户端、日志器等依赖通过 `Config` 注入；SDK 不读取全局状态
- 不自动重试

## 快速开始

模块从公司 GitLab 获取。先告诉 Go 该域名是私有模块，再安装并固定发布标签：

```sh
GOPRIVATE=git.teamgaga.com go get git.teamgaga.com/teamgaga/server/teamgaga-bot/go@go-v0.2.0
```

也可以改用 `go env -w GOPRIVATE=git.teamgaga.com` 设置一次。这样私有模块不会经过公共代理和校验数据库。Git 必须能通过凭据助手或 `~/.netrc` 等方式通过 `git.teamgaga.com` 的认证。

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

更多示例位于 [`examples/`](examples)：

| 示例 | 作用 |
|---|---|
| `echo_bot` | 通过推送连接接收消息并自动回复 |
| `send_markdown` | 发送 Markdown 消息 |
| `register_commands` | 安装斜杠命令并处理命令事件 |
| `list_members` | 分页获取社区成员和身份组成员 |
| `smoke` | 对真实环境调用每个接口；见下文 |

```sh
TGG_BOT_TOKEN=xxx go run ./examples/echo_bot
```

## 配置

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

| 配置项 | 字段 | 默认值 | 环境变量 |
|---|---|---|---|
| Bot Token | `Token` | 无，必填 | `TGG_BOT_TOKEN` |
| 服务地址 | `BaseURL` | `https://open.teamgaga.com/api`（生产环境） | `TGG_BASE_URL` |
| 请求超时 | `Timeout` | 30 秒 | — |
| 连接超时 | `ConnectTimeout` | 10 秒 | — |
| HTTP 客户端 | `HTTPClient` | 使用上述超时的私有 `http.Client` | — |
| 日志器 | `Logger` | 丢弃输出的 `slog.Logger` | — |

- **服务地址必须包含 `/api` 前缀。** 网关只转发该路径下的请求；不包含时 SDK 会通过 `Logger` 输出警告。
- Token 不会出现在 `String`、`GoString`、`MarshalJSON`、日志或错误信息中。`Token` 打印为 `Token(***)`。
- `Timeout` 覆盖一次完整的 HTTP 请求，包括建立连接。推送握手最长可能需要 `ConnectTimeout + Timeout`。
- 需要走代理或在测试中模拟服务端时，传入 `HTTPClient`；需要观察警告时，传入 `Logger`。两者都是普通依赖，不是全局变量。

### 连接复用

`Client` 可以并发使用，且不持有必须关闭的资源：HTTP 请求共享注入的 `http.Client` 的连接池。**整个进程创建一个 `Client`** 并到处传递即可。只有推送连接需要调用 `PushStream.Close`。

## 调用接口

```go
sent, err := client.SendMessage(ctx, teamgaga.SendMessageParams{
	ChannelID:         123,
	Content:           "hello",
	QuoteID:           new(teamgaga.MessageID(456)),
	AllowUserReactions: new(true),
})
```

- 参数是结构体的命名字段，两个 ID 不会因为位置而被写反。
- 参数不合法时，方法返回 `*BuildError`，并且 **不会发送请求**。消息长度、命令数量、消息卡槽格式和链接格式都在本地校验。长度按 Unicode 字符数计算，与服务端一致。
- ID 是彼此独立的 `uint64` 类型（`BotID`、`CommunityID`、`ChannelID`、`MessageID`、`UserID`、`RoleID`、`CommandID`、`PostID`、`TopicID`），所以频道 ID 不会被误传到消息 ID 的位置。使用普通类型转换：`teamgaga.ChannelID(123)`。它们序列化为十进制 JSON 字符串，并能从字符串或数字反序列化。
- 可选字段使用指针；Go 1.26 的 `new(表达式)` 写法可以让调用处更简洁。

### 接口一览

| 分组 | 方法 |
|---|---|
| Bot | `GetMe` |
| 社区 | `GetCommunity`、`GetMemberCount`、`GetCommunityOwner`、`GetInviteCodeStatus` |
| 成员 | `ListMembers`、`ListRoleMembers`、`ListRoles`、`UpdateMemberRoles`、`MuteMember`、`UnmuteMember`、`UnbanMember` |
| 频道 | `ListChannels`、`CreateLinkChannel`、`UpdateLinkChannel` |
| 消息 | `SendMessage`、`SendMarkdownMessage`、`BatchSendMessage`、`GetMessage`、`EditMessage`、`RetractMessage`、`SetReaction`、`SetMessageSlots` |
| 用户 | `GetUser`、`SetUserCard`、`DeleteUserCard` |
| 图片 | `UploadImage`、`AttachmentFromURL` |
| 圈子 | `ListTopics`、`CreatePost` |
| 斜杠命令 | `InstallCommands`、`UpdateCommand`、`DeleteCommand` |
| 推送 | `Push` |

几个容易出错的地方：

- `SendMessageParams.AllowUserReactions` 为 nil 时，**服务端禁止用户给该消息添加新表态**。需要允许时应显式设置为 `new(true)`。
- `BatchSendMessage` 不会返回业务错误。发送失败的频道列在 `BatchSendResult.FailedChannelIDs` 中。一次调用最多处理 10 个频道，其余直接计为失败。
- `InstallCommands` 是 **全量替换**：传入的命令集合会替换 Bot 当前的全部命令，最多 25 个。命令接口需要 `BotID`，可以从 `GetMe` 获取。
- `Role.RoleType == teamgaga.RoleTypeBot` 表示机器人身份组。机器人身份组同时带有 `Tags`（原始 JSON，其中包含所属的 `bot_id`），但不能把“`Tags` 非空”当成严格判断：普通身份组创建时也接受 `tags` 值。
- `User.RegisteredAt` 是 **账号注册时间**，不是用户加入社区的时间。加入时间是 `CommunityJoinedAt`，只有当查询包含社区且用户是成员时才存在。
- Markdown 方言与 Discord 一致：粗体只支持 `**text**`，`__text__` 是下划线。单个换行就是换行。暂不支持提及用户和身份组。

### 在圈子里发布动态

圈子是承载动态的频道，所以它的 ID 是 `ChannelID`。一条动态需要标题、正文和 **封面**。先上传图片，转成附件，再发布：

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

- `NewAttachmentFromImageBytes(url, data)` 用手里已有的图片字节计算大小、MIME 类型、宽高和模糊哈希，不会下载。`client.AttachmentFromURL(ctx, url)` 会先下载图片。两者都返回 `*ImageError`，由 `Kind` 说明失败原因；两者都会完整解码图片，因此 `golang.org/x/image` 是必选依赖。它在标准库的 JPEG、PNG 解码器之外增加了 WebP 解码。
- 平台返回 CDN 地址时，`UploadedImage.BestURL()` 优先返回 CDN 地址，否则返回源站地址。
- **只支持 JPEG、PNG、WebP，且不超过 5 MB。** 格式按文件头识别，不看文件名。两个限制都会在发送前本地校验。
- 每张上传的图片都会经过审核。被拒绝的图片返回 kind `ServiceKindImageRejected`；被拒绝的标题或正文会让 `CreatePost` 返回 kind `ServiceKindContentRejected`。
- **每个 Bot 每天默认最多上传 10 张图片。** 超额时 `UploadImage` 返回 `ServiceKindDailyLimitExceeded`（业务码 1012），不是 `*RateLimitedError`。同一天重试没有用。
- `AttachmentFromURL` 会请求传入的任意 URL，且不会携带 Bot Token。不要直接传入不受信任用户提供的 URL，先确认它指向哪里。下载与普通请求共用超时，超过 5 MB 会停止。
- 封面必填，因此本地无法发布纯文字动态。封面不会自动加入 `Attachments`；要在正文中也显示它，需要同时传入两处。要把动态归入话题，传入 `ListTopics` 返回的 `TopicID`。

### 分页

列表接口一次返回一页，分页由调用方控制。两个分页接口的规则不同：

| 接口 | 分页方式 | 停止条件 |
|---|---|---|
| `ListMembers`（社区成员） | `Page: n`，以 `after` 发送的 1 起始页码 | 返回数量小于 `Limit` |
| `ListRoleMembers`（身份组成员） | `After: userId`，传入上一页最后一个成员 | **只在空页时停止。** 服务端会过滤部分用户，所以短页不代表结束 |

- 社区成员顺序不稳定。分页期间若有成员加入或离开，结果可能重复或遗漏。
- 身份组成员每页最多 50 条。使用关键字搜索时，分页参数会被忽略，接口始终返回前 20 个匹配项。

完整示例见 [`examples/list_members`](examples/list_members)。

## 错误处理

所有失败都实现 `SDKError`。某个接口特有的失败是 `*ServiceError`，其 `Kind` 表示原因：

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

所有接口共有的错误是以下 `SDKError` 实现：

| 错误 | 含义 | 可重试 |
|---|---|---|
| `*BuildError` | 参数不合法；请求未发送 | 否 |
| `*UnauthorizedError` | Bot Token 无效 | 否 |
| `*AppDisabledError` | 应用已禁用 | 否 |
| `*RateLimitedError` | 请求被限流 | 是 |
| `*RequestTimeoutError` | 请求超时 | 是 |
| `*NetworkError` | 网络错误 | 是 |
| `*HTTPStatusError` | 非预期的 HTTP 状态 | 5xx 时为是 |
| `*DecodeError` | 响应无法解析 | 否 |
| `*ServiceError` | 该接口特有的业务错误 | 否 |
| `*ImageError` | 图片无法转换为附件 | 超时、网络错误和 5xx 时为是 |

- 每个方法的文档注释列出了它可能返回的 `ServiceErrorKind`。**SDK 无法识别的业务码，其 kind 为 `ServiceKindUnhandled`**，原始业务码和服务端消息保留在 `Code` 和 `Message` 中。
- `NewAttachmentFromImageBytes` 和 `AttachmentFromURL` 返回 `*ImageError`，其 `Kind` 是 `ImageErrorInvalidURL`、`ImageErrorTooLarge`、`ImageErrorUnsupportedFormat`、`ImageErrorDecode`、`ImageErrorHTTP`、`ImageErrorTimeout` 或 `ImageErrorNetwork` 之一。
- 以后可能增加新的 kind。检查 `Kind` 时请保留 default 分支。
- SDK 自身产生的 kind（例如 `ServiceKindNotDelivered`）的 `Code` 为 nil。

### 不自动重试

SDK 从不自行重试。发送消息、修改身份组等写接口没有幂等保护，自动重试可能让操作执行两次。`Retryable` 告诉你重试是否可能成功；是否重试、如何退避由调用方决定。写操作超时后，**请求可能已经在服务端执行**。

## 推送连接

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

- SDK 负责握手、心跳应答和自动重连。重连延迟从 1 秒开始翻倍，最长 60 秒。每次尝试前后会分别收到 `ReconnectingEvent` / `ReconnectedEvent`。
- 90 秒内没有收到任何帧（服务端每 30 秒发送心跳，ping 也算活动），连接会被判定为断开并重连。可以通过 `PushOptions.IdleTimeout` 调整。
- 首次连接失败时，`Push` 直接返回 `*PushError`。之后的不可恢复情况（Token 无效、应用禁用、平台未开启推送）会停止重连：流先返回一次错误，然后结束。`PushError.Fatal` 表示重试是否可能有用。服务端连接数已满时，SDK 会等待后重连。
- `Next(ctx)` 有自己的 context：取消它只会停止本次等待，不会关闭流。`Close` 关闭连接并停止重连，不阻塞等待后台 goroutine，也可以重复调用。

### 注意事项

- **离线期间产生的内容会排队。** 平台为每个 Bot 维护一个队列（最多 10000 条，超出时丢弃旧内容）。断线期间或程序未运行时产生的消息和事件，会在重连后一次性送达。刚连接后可能收到一批旧事件，可以用 `CreatedAt` 判断是否仍然需要处理。
- **至多一次。** 内容从队列取出时就被删除，没有序号也没有确认。如果 SDK 已收到某条内容，而程序在处理完成前崩溃，该内容会丢失。
- **同一个 Bot 同一时间只应保持一个推送连接。** 新连接会接管旧连接，旧连接随后被关闭。同一 Bot 的多个实例会互相踢下线。
- **及时消费。** SDK 内部缓冲数量有限，缓冲满时会暂停读取。读取太慢会被服务端视为慢客户端并断开。不要在 `Next` 循环里执行耗时操作；启动 goroutine 后继续读取。
- **默认只推送提及 Bot 的频道消息。** 要接收频道内的全部消息，请在开发者控制台把 Bot 的隐私模式字段 `privacy_mode` 设为 1。服务端的含义与字段名相反：1 表示 **接收全部消息**，0（默认）表示只接收提及。私聊和群聊不受影响。
- **表态事件只推送给被表态消息的作者。** 只有当用户给 **Bot 自己发送的消息** 添加表态时，Bot 才会收到 `ReactionEvent`。
- `InteractionCreateEvent` 上的 `CommunityID` 目前为空，服务端没有填充。频道 ID 在 `ChannelID`，命令参数在 `Data`。
- Bot 自己发送的消息不会被推送回自己。
- SDK 不认识的事件会以 `UnknownEvent` 交给调用方，不会丢弃。服务端目前会把不认识的事件名改写成 `Unknown`，所以 `Action` 往往不是原始事件名。事件数据只在 `RawJSON` 中。

## 真实环境冒烟测试

```sh
# from the repository root
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh go              # prints PASS / FAIL / SKIP for each API
```

`smoke.env` 位于仓库根目录，与 Rust、Python、TypeScript SDK 共用，并已被 `.gitignore` 忽略。会产生痕迹的步骤（创建链接频道、替换已安装命令、上传图片并发布动态）默认跳过。设置 `TGG_CIRCLE_ID` 会列出该圈子的话题；再设 `TGG_SMOKE_CIRCLE=1` 才会在该圈子上传一张图片并发布一条动态。动态无法通过接口删除，每跑一次还会用掉当天的一次图片上传额度。

## 开发

```sh
cd go
go test ./...        # unit tests; no network needed
go vet ./...         # static checks
gofmt -l .           # list files that need formatting
go run ./examples/smoke
```

### 发布

模块路径是 `git.teamgaga.com/teamgaga/server/teamgaga-bot/go`。发布时打 `go-v<version>` 标签，使 `go get` 能够解析，并保持 `version.go` 中的 `Version` 一致。

## 不包含的内容

- **内部接口。** 它们使用共享的内部密钥，无法按调用方隔离权限，因此不对外暴露。
- **HTTP 消息拉取**（`GET /v1/messages`）。它与推送连接互斥。接收消息请使用推送连接。
- **开发者控制台和 OAuth 接口。** 它们不属于 Bot 使用场景。
- **封禁成员和清除消息卡槽。** 这两个接口目前在服务端每次调用都会失败。服务端修复后才会加入，且不会构成破坏性变更。
- **浏览器。** SDK 面向 Go 1.26+，使用标准库、`gorilla/websocket` 和 `golang.org/x/image`。

## 已知的服务端行为

以下是当前平台的行为。SDK 已经在客户端处理了它们，服务端修复后行为保持不变：

| 服务端行为 | SDK 的处理 |
|---|---|
| 限流返回 429 纯文本，没有标准信封 | 识别为 `RateLimitedError` |
| 应用禁用返回 403 加一个“未找到”业务码 | 识别为 `AppDisabledError` |
| 发送消息有时报告成功但消息 ID 为 0 | 以 kind 为 `ServiceKindNotDelivered` 的 `ServiceError` 拒绝 |
| 超过 25 个命令返回通用失败 | 在发送请求前本地校验 |
| 主服务不识别的业务码（例如“内容过长”）会被折叠为 1009 | 其 kind 为 `ServiceKindUnhandled`；消息长度在本地校验 |
| 社区不存在时各接口表现不同：频道列表为空、成员数为 0、社区信息返回 0、所有者返回 1004 | 按各方法的实际行为处理，详见方法文档。含义不明确的业务码不会被命名，kind 为 `ServiceKindUnhandled` |
