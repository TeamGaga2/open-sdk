# teamgaga-bot

[English](README.md) | 简体中文

TeamGaGa 开放平台的 Rust Bot SDK。它把平台的 **Bot 接口**逐个映射为可以直接调用的方法，并通过**推送连接**实时接收消息和事件。只需一个 Bot Token。同一仓库里还有行为一致的 [Python SDK](../python) 和 [TypeScript SDK](../typescript)。

- 只提供 async 接口，基于 tokio 与 reqwest，TLS 使用 rustls
- 一个 `Client` 内部持有一个 HTTP 连接池，可 `clone` 共享
- 调用方式参照 AWS SDK：每个接口一个方法，链式设置参数，`send()` 发出
- 默认不自动重试

## 快速上手

目前只在公司 GitLab 发布，用 git 依赖引用，固定到发布标签：

```toml
[dependencies]
teamgaga-bot = { git = "https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git", tag = "v0.2.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

拉取私有仓库需要本机 git 有 git.teamgaga.com 的凭据。若 cargo 报认证失败，在 `~/.cargo/config.toml` 里加上：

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
                .content("收到")
                .send()
                .await?;
        }
    }
    Ok(())
}
```

更多示例见 [`examples/`](examples)：

| 示例 | 内容 |
|---|---|
| `echo_bot` | 用推送连接收消息并自动回复 |
| `send_markdown` | 发送 Markdown 消息 |
| `register_commands` | 安装斜杠命令，处理命令事件 |
| `list_members` | 分页查询社区成员和身份组成员 |
| `smoke` | 对真实环境逐个调用全部接口的冒烟测试，见下文 |

```sh
TGG_BOT_TOKEN=xxx cargo run --example echo_bot
```

## 配置

```rust
use std::time::Duration;
use teamgaga_bot::{Client, Config};

// 只需 Token，其余取缺省值
let client = Client::new("your-bot-token")?;

// 自定义地址与超时
let config = Config::builder()
    .token("your-bot-token")
    .base_url("https://test.example.com/api")
    .timeout(Duration::from_secs(10))
    .build()?;
let client = Client::from_config(config)?;

// 从环境变量读取
let client = Client::from_env()?;
```

| 配置 | 缺省值 | 环境变量 |
|---|---|---|
| Bot Token | 无，必填 | `TGG_BOT_TOKEN` |
| 服务地址 `base_url` | `https://open.teamgaga.com/api`（生产） | `TGG_BASE_URL` |
| 请求超时 `timeout` | 30 秒 | — |
| 连接超时 `connect_timeout` | 10 秒 | — |

- **服务地址必须带 `/api` 前缀**，网关只转发这个路径下的请求。自定义地址时请保留它，否则 SDK 会打一条告警日志。
- SDK 不内置测试环境地址，连测试环境时请自行设置。
- Token 不会出现在 `Debug` 输出、日志和错误信息里。

### 连接复用

`Client` 内部只有一个连接池，`clone` 出来的实例共享它。**请在整个程序里复用同一个 `Client`**，把它 `clone` 给各个任务，不要每次请求都新建。

## 调用接口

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

- 必填参数缺失或取值非法时，`send()` 直接返回 `SdkError::Build`，**不会发出请求**。消息长度、命令数量、卡槽格式、链接格式等规则都在本地校验。
- 频道、消息、用户、社区、身份组等 ID 各有独立类型（`ChannelId`、`MessageId`、`UserId`、`CommunityId`、`RoleId`、`BotId`、`CommandId`、`PostId`、`TopicId`），编译期就能拦住传错 ID。它们都实现了 `From<u64>` 和 `FromStr`。

### 接口一览

| 分类 | 方法 |
|---|---|
| Bot | `get_me` |
| 社区 | `get_community`、`get_member_count`、`get_community_owner`、`get_invite_code_status` |
| 成员 | `list_members`、`list_role_members`、`list_roles`、`update_member_roles`、`mute_member`、`unmute_member`、`unban_member` |
| 频道 | `list_channels`、`create_link_channel`、`update_link_channel` |
| 消息 | `send_message`、`send_markdown_message`、`batch_send_message`、`get_message`、`edit_message`、`retract_message`、`set_reaction`、`set_message_slots` |
| 用户 | `get_user`、`set_user_card`、`delete_user_card` |
| 斜杠命令 | `install_commands`、`update_command`、`delete_command` |
| 图片 | `upload_image`、`attachment_from_url` |
| 圈子 | `list_topics`、`create_post` |
| 推送 | `push` |

几个容易踩的点：

- `send_message` **不设置 `allow_user_reactions` 时，服务端会禁止用户给这条消息新增表态**。需要用户表态请显式传 `true`。
- `batch_send_message` 不返回业务错误，发送失败的频道在 `failed_channel_ids` 里；一次最多处理 10 个频道，超出部分直接计入失败。
- `install_commands` 是**覆盖式**的：本次传入的命令集合会替换 Bot 现有的全部命令，最多 25 个。命令接口需要 `bot_id`，可以从 `get_me` 拿到。
- `User::registered_at` 是**账号注册时间**，不是入群时间；入群时间是 `community_joined_at`，只在带社区查询且用户是成员时才有。
- Markdown 方言对齐 Discord：加粗只认 `**文字**`，`__文字__` 是下划线；单个换行即换行；暂不支持提及用户与身份组。

### 在圈子里发布动态

圈子是存放动态的频道，所以它的 ID 就是 `ChannelId`。一条动态需要标题、正文和**封面**。封面和附件都是 `Attachment`，里面带着图片的大小、宽高和模糊哈希：

```rust
use teamgaga_bot::model::Attachment;
use teamgaga_bot::ChannelId;

let bytes = std::fs::read("cover.jpg")?;
let uploaded = client.upload_image().image(bytes.clone()).send().await?;
let picture = Attachment::from_image_bytes(uploaded.best_url(), &bytes)?;

let post = client
    .create_post()
    .circle_id(ChannelId::new(123))
    .title("本周更新")
    .content("这一周的变化")
    .cover(picture.clone())
    .attachment(picture)
    .send()
    .await?;
println!("{}", post.post_id);
```

- `Attachment::from_image_bytes(url, &bytes)` 用手里已有的字节算出元数据。`client.attachment_from_url(url)` 会先把图片下载下来，适合图片已经在线上的情况。两者失败时都返回 `ImageError`，并且都要解码整张图片，所以 `image` crate 是必选依赖。
- 图片只支持 JPEG、PNG、WebP，最大 5 MB。上传和两个附件辅助方法都受这个限制。
- 平台会审核每一张上传的图片。未通过审核的图片返回 `UploadImageError::ImageRejected`，不会被保存。
- **每个 Bot 每天默认只能上传 10 张图片。** 超出后 `upload_image` 返回 `UploadImageError::DailyLimitExceeded`（业务码 1012），不是 `RateLimited`。当天重试没有用。
- `attachment_from_url` 会请求你传入的任何地址，请求里不带 Bot Token。不要把不可信用户给的 URL 不加检查就传进来。
- 封面不会自动加入附件。想让同一张图也出现在动态正文里，要像上面那样两处都传。
- `list_topics` 返回圈子的话题列表，把其中一个传给 `.topic_id()` 就能把动态归到该话题下。

### 分页

列表接口只做单页查询，翻页由你自己控制。两个分页接口的规则不同：

| 接口 | 翻页方式 | 何时结束 |
|---|---|---|
| `list_members` 社区成员 | `.page(n)`，页码从 1 开始 | 返回数量少于 `.limit()` |
| `list_role_members` 身份组成员 | `.after(user_id)`，传上一页最后一个成员 | **只能以返回空页判断**。服务端会过滤部分用户，不满一页不代表结束 |

- 社区成员列表的排序不稳定，翻页过程中如果有成员进出，结果可能重复或遗漏。
- 身份组成员列表每页最多 50 条；带关键词搜索时分页参数无效，固定返回前 20 条。

完整写法见 [`examples/list_members.rs`](examples/list_members.rs)。

## 错误处理

每个接口返回 `Result<T, SdkError<E>>`，`E` 是该接口自己的错误枚举：

```rust
use teamgaga_bot::operation::message::GetMessageError;
use teamgaga_bot::SdkError;

match client.get_message().channel_id(c).message_id(m).send().await {
    Ok(message) => println!("{}", message.content),
    Err(SdkError::Service(GetMessageError::NotFound)) => println!("消息不存在或已撤回"),
    Err(SdkError::Service(GetMessageError::Unhandled { code, message })) => {
        println!("未识别的业务码 {code}: {message}")
    }
    Err(err) if err.is_retryable() => println!("可以稍后重试: {err}"),
    Err(err) => return Err(err.into()),
}
```

所有接口共有的错误是 `SdkError` 的变体：

| 变体 | 含义 | 可重试 |
|---|---|---|
| `Build` | 参数缺失或非法，请求未发出 | 否 |
| `Unauthorized` | Bot Token 无效 | 否 |
| `AppDisabled` | 应用已停用 | 否 |
| `RateLimited` | 被限流 | 是 |
| `Timeout` | 请求超时 | 是 |
| `Network` | 网络错误 | 是 |
| `Http` | 非预期的 HTTP 状态码 | 5xx 是 |
| `Decode` | 响应无法解析 | 否 |
| `Service(E)` | 接口自己的业务错误 | 视情况 |

- 接口错误枚举只为确定会出现的失败原因命名变体，**SDK 不认识的业务码统一落入 `Unhandled { code, message }`**，保留原始业务码和信息。
- 所有错误枚举都是 `#[non_exhaustive]`，以后补充具名变体不算破坏性升级，匹配时请保留通配分支。
- 本地校验失败的变体（如 `SendMessageError::NotDelivered`）的 `code()` 返回 `None`。

### 不自动重试

SDK 不内置任何重试。发消息、改身份组等写接口没有幂等保护，自动重试可能导致重复执行。`is_retryable()` 告诉你这类错误重试后是否可能成功，是否重试、怎么退避由你决定。注意**写接口超时后，请求可能已经在服务端执行过**。

## 推送连接

```rust
use teamgaga_bot::push::{Event, PushFilter};

let mut stream = client.push().filter(PushFilter::All).connect().await?;
while let Some(item) = stream.next().await {
    match item? {
        Event::Message(message) => { /* 频道消息 */ }
        Event::InteractionCreate(e) => { /* 斜杠命令，e.data 为命令数据 */ }
        Event::Reaction(e) | Event::MemberJoin(e) | Event::MemberLeave(e) => { /* ... */ }
        Event::Reconnecting { attempt, delay, reason } => { /* 断线，即将重连 */ }
        Event::Reconnected => { /* 重连成功 */ }
        Event::Unknown { action, raw_json } => { /* SDK 不认识的内容 */ }
        _ => {}
    }
}
```

- 握手、回应心跳、断线自动重连由 SDK 处理。重连间隔从 1 秒起倍增，最长 60 秒，每次重连前后都会通过 `Reconnecting` / `Reconnected` 通知你。
- 90 秒收不到任何数据（服务端每 30 秒发一次心跳）即判定连接已断并重连，可用 `.idle_timeout()` 调整。
- 遇到无法恢复的情况（Token 无效、应用停用、平台未开启推送）会停止重连，流里给出 `Err(PushError)` 后结束。服务端连接数已满时会等待后重连。
- `PushStream` 实现了 `futures::Stream`，也可以直接调用 `stream.next().await`。丢弃它即关闭连接。

### 需要知道的限制

- **离线期间的内容会排队**：平台给每个 Bot 留一个队列（最多 10000 条，超出丢最旧的），断线或程序没运行时产生的消息和事件，重连后会一次性送达。所以刚连上时可能先收到一批旧事件，请按 `created_at` 判断时效。
- **最多投递一次**：内容从队列取出后即删除，没有序号也没有确认机制；如果 SDK 已收到、你的程序还没处理完就崩溃，这些内容就丢了。
- **同一个 Bot 同一时间只应保持一条推送连接**：新连接会接管旧连接，旧连接随后被关闭。同一个 Bot 部署多个实例时，它们会互相顶掉。
- **及时消费**：SDK 内部缓冲有限，读得太慢时服务端会判定为慢客户端并断开。耗时的处理请 `tokio::spawn` 出去。
- **默认只推送 @ 了 Bot 的频道消息**。要收到频道里的全部消息，需要在开发者后台把 Bot 的隐私模式字段 `privacy_mode` 设为 1。注意服务端的语义和字段名相反：1 表示**接收全部消息**，0（缺省）表示只收 @ 消息。私信和群聊不受影响。
- **表态事件只推给被表态消息的作者**：只有用户给 **Bot 自己发的消息**表态时，Bot 才会收到 `Event::Reaction`。
- `Event::InteractionCreate` 的 `community_id` 目前为空，服务端没有填；频道 ID 在 `channel_id`，命令数据在 `data.data`。
- Bot 自己发的消息不会推送给自己。
- SDK 不认识的事件会以 `Event::Unknown` 原样交给你，不会丢弃。但服务端目前会把它不认识的事件名统一改写成 `Unknown`，所以 `action` 往往拿不到原始事件名，只有 `raw_json` 里的事件数据。

## 对真实环境做冒烟测试

```sh
# 在仓库根目录执行
cp smoke.env.example smoke.env   # 填写 Token 和测试用的社区、频道、成员
scripts/smoke.sh rust            # 输出每个接口的 PASS / FAIL / SKIP
```

`smoke.env` 放在仓库根目录，与 Python、TypeScript SDK 共用，已被 `.gitignore` 忽略。会留下痕迹的步骤（建链接频道、覆盖安装命令、上传图片并发布动态）默认不执行。设置 `TGG_CIRCLE_ID` 会列出该圈子的话题；再设 `TGG_SMOKE_CIRCLE=1` 才会在该圈子上传一张图片并发布一条动态。动态无法通过接口删除，每跑一次还会用掉当天的一次图片上传额度。

## 不包含的内容

- **内部接口**：内部接口使用全局共享的内部密钥，无法按调用方隔离权限，不能对外提供。
- **HTTP 拉消息**（`GET /v1/messages`）：与推送连接互斥，统一使用推送连接接收消息。
- **开发者后台和 OAuth 接口**：不属于 Bot 场景。
- **封禁成员、取消消息卡槽**：这两个接口目前在服务端每次调用都会失败，首版不提供，服务端修好后再加，届时不算破坏性升级。

## 服务端已知问题

以下是平台当前的行为，SDK 已在客户端兜底，服务端修复后行为不变：

| 服务端行为 | SDK 的处理 |
|---|---|
| 限流时返回 429 纯文本，没有标准信封 | 识别为 `RateLimited` |
| 应用被禁用时返回 403 + 「不存在」业务码 | 识别为 `AppDisabled` |
| 发送消息偶尔报成功、但消息 ID 为 0 | 视为 `NotDelivered` 错误 |
| 命令超过 25 个时返回笼统的失败 | 发送前本地校验 |
| 主服务不认识的业务码（如「内容过长」）被统一压成 1009 | 进 `Unhandled`；正文长度在本地校验 |
| 社区不存在时各接口表现不一：频道列表返回空、成员数返回 0、社区信息返回 0、社区主返回 1004 | 按实际表现处理，见各方法文档；含义不明确的业务码不命名，进 `Unhandled` |
| 用户不存在时返回 1009，与主服务超时共用 | 进 `Unhandled` |

## 许可证

采用 [MIT 许可证](../LICENSE)。

目前尚未发布到 crates.io（`Cargo.toml` 里设置了 `publish = false`），请按[快速上手](#快速上手)的方式通过公司 GitLab 以 git 依赖引用。
