# teamgaga-bot (Python)

[English](README.md) | 简体中文

TeamGaGa 开放平台的 Python Bot SDK。它把平台的 **Bot 接口**逐个映射为可以直接调用的 async 方法，并通过**推送连接**实时接收消息和事件。只需一个 Bot Token。同一仓库里还有行为一致的 [Rust SDK](../rust) 和 [TypeScript SDK](../typescript)。

- 要求 Python 3.10+，只提供 async 接口，基于 httpx 与 websockets；图片由 Pillow 读取
- 一个 `Client` 内部持有一个 HTTP 连接池，可在多个任务间共享
- 每个接口一个方法，参数一律用关键字传
- 完整类型标注（带 `py.typed`）；ID 是 `int`，每种 ID 有独立的 `NewType`
- 不自动重试

## 快速上手

目前只在公司 GitLab 发布，从 git 安装，固定到发布标签：

```sh
pip install "teamgaga-bot @ git+https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git@python-v0.2.0#subdirectory=python"
# 或者用 uv
uv add "teamgaga-bot @ git+https://git.teamgaga.com/teamgaga/server/teamgaga-bot.git@python-v0.2.0#subdirectory=python"
```

拉取私有仓库需要本机 git 有 git.teamgaga.com 的凭据。

```python
import asyncio

from teamgaga_bot import Client
from teamgaga_bot.push import Message


async def main() -> None:
    async with Client("your-bot-token") as client:
        async with client.push() as stream:
            async for event in stream:
                if isinstance(event, Message):
                    await client.send_message(channel_id=event.channel_id, content="收到")


asyncio.run(main())
```

更多示例见 [`examples/`](examples)：

| 示例 | 内容 |
|---|---|
| `echo_bot.py` | 通过推送连接收消息并自动回复 |
| `send_markdown.py` | 发送 Markdown 消息 |
| `register_commands.py` | 安装斜杠命令并处理命令事件 |
| `list_members.py` | 分页遍历社区成员和身份组成员 |
| `smoke.py` | 对真实环境逐个调用全部接口的冒烟测试，见下文 |

```sh
TGG_BOT_TOKEN=xxx uv run python examples/echo_bot.py
```

## 配置

```python
from teamgaga_bot import Client, Config

# 只给 Token，其余用缺省值
client = Client("your-bot-token")

# 自定义服务地址和超时
client = Client(
    "your-bot-token",
    base_url="https://test.example.com/api",
    timeout=10,
)

# 从环境变量读取
client = Client.from_env()

# 用自己构造或从别处读来的 Config
client = Client.from_config(Config.from_env())
```

| 配置 | 缺省值 | 环境变量 |
|---|---|---|
| Bot Token | 无，必填 | `TGG_BOT_TOKEN` |
| 服务地址 `base_url` | `https://open.teamgaga.com/api`（生产） | `TGG_BASE_URL` |
| 请求超时 `timeout` | 30 秒 | — |
| 连接超时 `connect_timeout` | 10 秒 | — |

- **服务地址必须带 `/api` 前缀**，网关只转发这个路径下的请求。自定义地址时请保留它，否则 SDK 会在 `teamgaga_bot` logger 上打一条告警日志。
- SDK 不内置测试环境地址，连测试环境时请自行设置。
- Token 不会出现在 `repr`、日志和错误信息里。
- 传 `transport=`（一个 `httpx.AsyncBaseTransport`）可以走代理，或在测试里模拟服务端。

### 连接复用

`Client` 内部只有一个连接池。**请在整个程序里复用同一个 `Client`**，在各个任务间共享，用完后通过 `async with` 或 `await client.aclose()` 关闭。不要每次请求都新建。

## 调用接口

```python
sent = await client.send_message(channel_id=123, content="hello", quote=456)
print(sent.message_id)
```

- 所有参数都只能用关键字传，两个 ID 不会因为位置写反而传错。
- 参数取值非法时，方法直接抛出 `BuildError`（它也是 `ValueError`），**不会发出请求**。消息长度、命令数量、卡槽格式、链接格式等规则都在本地校验。漏传必填参数则是 Python 自己抛出的 `TypeError`。
- ID 是 `int`。`ChannelId`、`MessageId`、`UserId`、`CommunityId`、`RoleId`、`BotId`、`CommandId`、`PostId`、`TopicId` 都是 `NewType`，类型检查器能拦住把一种 ID 当作另一种用。圈子 ID 就是 `ChannelId`。也接受纯数字的字符串。

### 接口一览

| 分类 | 方法 |
|---|---|
| Bot | `get_me` |
| 社区 | `get_community`、`get_member_count`、`get_community_owner`、`get_invite_code_status` |
| 成员 | `list_members`、`list_role_members`、`list_roles`、`update_member_roles`、`mute_member`、`unmute_member`、`unban_member` |
| 频道 | `list_channels`、`create_link_channel`、`update_link_channel` |
| 消息 | `send_message`、`send_markdown_message`、`batch_send_message`、`get_message`、`edit_message`、`retract_message`、`set_reaction`、`set_message_slots` |
| 用户 | `get_user`、`set_user_card`、`delete_user_card` |
| 图片 | `upload_image`、`attachment_from_url` |
| 圈子 | `list_topics`、`create_post` |
| 斜杠命令 | `install_commands`、`update_command`、`delete_command` |
| 推送 | `push` |

几个容易踩的点：

- `send_message` **不设置 `allow_user_reactions` 时，服务端会禁止用户给这条消息新增表态**。需要用户表态请显式传 `True`。
- `batch_send_message` 不抛业务错误，发送失败的频道在 `failed_channel_ids` 里；一次最多处理 10 个频道，超出部分直接计入失败。
- `install_commands` 是**覆盖式**的：本次传入的命令集合会替换 Bot 现有的全部命令，最多 25 个。命令接口需要 `bot_id`，可以从 `get_me` 拿到。
- `User.registered_at` 是**账号注册时间**，不是入群时间；入群时间是 `community_joined_at`，只在带社区查询且用户是成员时才有。
- Markdown 方言对齐 Discord：加粗只认 `**文字**`，`__文字__` 是下划线；单个换行即换行；暂不支持提及用户与身份组。

### 分页

列表接口只做单页查询，翻页由你自己控制。两个分页接口的规则不同：

| 接口 | 翻页方式 | 何时结束 |
|---|---|---|
| `list_members` 社区成员 | `page=n`，页码从 1 开始 | 返回数量少于 `limit` |
| `list_role_members` 身份组成员 | `after=user_id`，传上一页最后一个成员 | **只能以返回空页判断**。服务端会过滤部分用户，不满一页不代表结束 |

- 社区成员列表的排序不稳定，翻页过程中如果有成员进出，结果可能重复或遗漏。
- 身份组成员列表每页最多 50 条；带关键词搜索时分页参数无效，固定返回前 20 条。

完整写法见 [`examples/list_members.py`](examples/list_members.py)。

### 发布带图动态

圈子里的动态需要标题、正文和封面。先上传图片，把它转成附件，再发布：

```python
from pathlib import Path

from teamgaga_bot import Attachment

data = Path("cover.png").read_bytes()
uploaded = await client.upload_image(image=data)
cover = Attachment.from_image_bytes(uploaded.best_url, data)
post = await client.create_post(
    circle_id=circle_id,
    title="更新说明",
    content="本周改了什么",
    cover=cover,  # 必填
    attachments=[cover],  # 封面只有同时列在这里，才会出现在动态正文里
)
print(post.post_id)
```

- `Attachment.from_image_bytes(url, data)` 用你手里已有的字节算出大小、MIME 类型、宽高和模糊哈希，不会下载。`await client.attachment_from_url(url)` 则先下载图片。两者都抛出 `ImageError`，它不是 `SdkError`；原因看 `err.kind`。
- `uploaded.best_url` 在平台返回了 CDN 地址时取 CDN 地址，否则取源站地址。
- **只支持 JPEG、PNG、WebP，单张不超过 5MB**。格式按文件头判断，不看文件名。这两条都在发送前本地校验。
- 上传的图片都要过审。图片未过审时 kind 为 `IMAGE_REJECTED`；标题或正文未过审时，`create_post` 的 kind 为 `CONTENT_REJECTED`。
- **每个 Bot 每天默认只能上传 10 张图片**。超出后 `upload_image` 抛出 kind 为 `DAILY_LIMIT_EXCEEDED` 的 `ServiceError`（业务码 1012）。它不是 HTTP 429，所以不是 `RateLimitedError`。
- `attachment_from_url` 会请求你传入的任意地址。**不要把不可信用户给的 URL 直接传进来**，先确认它指向哪里。Bot Token 不会发给那个地址。
- 封面必填，所以发不了纯文字动态。要把动态归到某个话题下，传 `list_topics` 返回的 `topic_id`。
- Pillow 是必选依赖，用来解码图片，得到宽高和模糊哈希。

## 错误处理

所有失败都抛出 `SdkError` 的子类。某个接口特有的失败是 `ServiceError`，它的 `kind` 标明原因：

```python
from teamgaga_bot import SdkError, ServiceError, ServiceErrorKind

try:
    message = await client.get_message(channel_id=c, message_id=m)
except ServiceError as err:
    if err.kind is ServiceErrorKind.NOT_FOUND:
        print("消息不存在或已撤回")
    elif err.kind is None:
        print(f"未识别的业务码 {err.code}: {err.message}")
    else:
        raise
except SdkError as err:
    if not err.retryable:
        raise
    print(f"稍后重试: {err}")
```

所有接口共有的错误是下面这些 `SdkError` 子类：

| 异常 | 含义 | 可重试 |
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

- 每个方法的 docstring 列出了它可能返回的 `ServiceErrorKind`。**SDK 不认识的业务码 `kind` 为 `None`**，保留原始的 `code` 和 `message`。
- 以后可能补充新的 kind，判断 `kind` 时请保留兜底分支。
- 由 SDK 自己产生的 kind（如 `NOT_DELIVERED`）的 `code` 为 `None`。

### 不自动重试

SDK 不内置任何重试。发消息、改身份组等写接口没有幂等保护，自动重试可能导致重复执行。`retryable` 告诉你这类错误重试后是否可能成功，是否重试、怎么退避由你决定。注意**写接口超时后，请求可能已经在服务端执行过**。

## 推送连接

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
                ...  # 频道消息
            case InteractionCreate():
                ...  # 斜杠命令；event.data 是命令数据
            case Reaction() | MemberJoin():
                ...
            case Reconnecting(attempt=attempt, delay=delay, reason=reason):
                ...  # 断线，即将重连
            case Reconnected():
                ...  # 已重连
            case Unknown(action=action, raw_json=raw_json):
                ...  # SDK 不认识的内容
            case _:
                pass
```

- 握手、回应心跳、断线自动重连由 SDK 处理。重连间隔从 1 秒起倍增，最长 60 秒，每次重连前后都会通过 `Reconnecting` / `Reconnected` 通知你。
- 90 秒收不到任何数据（服务端每 30 秒发一次心跳）即判定连接已断并重连，可用 `idle_timeout=` 调整。
- 首次连接失败时，`async with` 直接抛出 `PushError`。之后遇到无法恢复的情况（Token 无效、应用停用、平台未开启推送）会停止重连：迭代抛出 `PushError` 后结束。`err.kind` 说明原因，`err.fatal` 说明重试是否有用。服务端连接数已满时会等待后重连。
- 离开 `async with` 即关闭连接。

### 需要知道的限制

- **离线期间的内容会排队**：平台给每个 Bot 留一个队列（最多 10000 条，超出丢最旧的），断线或程序没运行时产生的消息和事件，重连后会一次性送达。所以刚连上时可能先收到一批旧事件，请按 `created_at` 判断时效。
- **最多投递一次**：内容从队列取出后即删除，没有序号也没有确认机制；如果 SDK 已收到、你的程序还没处理完就崩溃，这些内容就丢了。
- **同一个 Bot 同一时间只应保持一条推送连接**：新连接会接管旧连接，旧连接随后被关闭。同一个 Bot 部署多个实例时，它们会互相顶掉。
- **及时消费**：SDK 边迭代边读取。读得太慢时服务端会判定为慢客户端并断开。耗时的处理请用 `asyncio.create_task` 放到后台。
- **默认只推送 @ 了 Bot 的频道消息**。要收到频道里的全部消息，需要在开发者后台把 Bot 的隐私模式字段 `privacy_mode` 设为 1。注意服务端的语义和字段名相反：1 表示**接收全部消息**，0（缺省）表示只收 @ 消息。私信和群聊不受影响。
- **表态事件只推给被表态消息的作者**：只有用户给 **Bot 自己发的消息**表态时，Bot 才会收到 `Reaction`。
- `InteractionCreate` 的 `community_id` 目前为空，服务端没有填；频道 ID 在 `channel_id`，命令数据在 `data["data"]`。
- Bot 自己发的消息不会推送给自己。
- SDK 不认识的事件会以 `Unknown` 原样交给你，不会丢弃。但服务端目前会把它不认识的事件名统一改写成 `Unknown`，所以 `action` 往往拿不到原始事件名，只有 `raw_json` 里的事件数据。

## 对真实环境做冒烟测试

```sh
# 在仓库根目录执行
cp smoke.env.example smoke.env   # 填写 Token 和测试用的社区、频道、成员
scripts/smoke.sh python          # 输出每个接口的 PASS / FAIL / SKIP
```

`smoke.env` 放在仓库根目录，与 Rust、TypeScript SDK 共用，已被 `.gitignore` 忽略。会留下痕迹的步骤（建链接频道、覆盖安装命令、发布动态）默认不执行。

设置 `TGG_CIRCLE_ID` 后会拉取该圈子的话题列表。再加上 `TGG_SMOKE_CIRCLE=1`，还会上传 1 张图片，并在该圈子发布一条标题为 `sdk-smoke` 的动态。动态没有删除接口，需要手动删除。每跑一次消耗 Bot 当天的 1 次图片上传额度。

## 开发

```sh
cd python
uv sync                 # 创建 .venv 并装好开发工具
uv run pytest           # 单元测试，不需要网络
uv run ruff check . && uv run ruff format --check .
uv run mypy             # 对 src 和 examples 做严格类型检查
```

## 不包含的内容

- **内部接口**：内部接口使用全局共享的内部密钥，无法按调用方隔离权限，不能对外提供。
- **HTTP 拉消息**（`GET /v1/messages`）：与推送连接互斥，统一使用推送连接接收消息。
- **开发者后台和 OAuth 接口**：不属于 Bot 场景。
- **封禁成员、取消消息卡槽**：这两个接口目前在服务端每次调用都会失败，服务端修好后再加，届时不算破坏性升级。
- **同步客户端**：在同步代码里请用 `asyncio.run()` 包一层。

## 服务端已知问题

以下是平台当前的行为，SDK 已在客户端兜底，服务端修复后行为不变：

| 服务端行为 | SDK 的处理 |
|---|---|
| 限流时返回 429 纯文本，没有标准信封 | 识别为 `RateLimitedError` |
| 应用被禁用时返回 403 + 「不存在」业务码 | 识别为 `AppDisabledError` |
| 发送消息偶尔报成功、但消息 ID 为 0 | 抛出 kind 为 `NOT_DELIVERED` 的 `ServiceError` |
| 命令超过 25 个时返回笼统的失败 | 发送前本地校验 |
| 主服务不认识的业务码（如「内容过长」）被统一压成 1009 | `kind` 为 `None`；正文长度在本地校验 |
| 社区不存在时各接口表现不一：频道列表返回空、成员数返回 0、社区信息返回 0、社区主返回 1004 | 按实际表现处理，见各方法文档；含义不明确的业务码不命名，`kind` 为 `None` |
| 用户不存在时返回 1009，与主服务超时共用 | `kind` 为 `None` |

## 许可证

采用 [MIT 许可证](../LICENSE)。

目前尚未发布到 PyPI，请按[快速上手](#快速上手)的方式从公司 GitLab 安装。
