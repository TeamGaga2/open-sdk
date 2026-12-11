# Glossary / 术语表

Canonical terms for the Rust, Python, TypeScript, and Go SDKs, with the Chinese wording used in every `README.zh-CN.md`.
Use these exact terms in code comments, docs, and all READMEs.

Rust、Python、TypeScript、Go 四个 SDK 的标准术语及其在中文文档中的固定译法。写注释、文档和所有 README 时统一使用这里的说法。

| English | 中文 | Meaning |
|---|---|---|
| Bot | Bot | An application account on the TeamGaGa open platform that acts through the Bot APIs. Its ID is the same as the application ID. |
| Bot Token | Bot Token | The credential that authenticates every request and push connection as one bot. |
| Bot API | Bot 接口 | One HTTP operation the open platform exposes to bots. The SDK maps each one to a method. |
| push connection | 推送连接 | The long-lived connection over which the platform delivers messages and events to a bot. |
| event | 事件 | One item delivered over the push connection: a message, a slash-command interaction, a reaction, a member joining or leaving, or a connection state change. |
| service code | 业务码 | The platform's numeric result code inside a response body, distinct from the HTTP status. |
| service error | 业务错误 | A failure the platform reports through a service code, specific to one Bot API. |
| community | 社区 | A space that contains channels, members, and roles. |
| channel | 频道 | A place inside a community where messages are sent. A category is also a channel. |
| link channel | 链接频道 | A channel that points to an external URL instead of holding messages. |
| circle | 圈子 | A channel that holds posts instead of messages. Its ID is a channel ID. |
| post | 动态 | One piece of content published in a circle, with a title, a body, a cover, and attachments. |
| topic | 话题 | A category inside a circle that a post can be filed under. |
| attachment | 附件 | A file carried by a message or a post, described by its URL and metadata such as size, dimensions, and blur hash. |
| blur hash | 模糊哈希 | A short string that encodes a blurred preview of an image, shown while the image loads. |
| member | 成员 | A user who belongs to a community. |
| role | 身份组 | A named group of members within a community. |
| user | 用户 | A platform account, independent of any community. |
| user card | 用户卡片 | Third-party information a bot shows on a user's profile within a community. |
| slash command | 斜杠命令 | A command a bot installs so users can invoke it by typing `/`. |
| interaction | 交互 | The event a bot receives when a user invokes one of its slash commands. |
| reaction | 表态 | An emoji response a user attaches to a message. |
| message slot | 消息卡槽 | A clickable cell on a card message, such as a vote counter or a signup placeholder. A bot can click it on behalf of a member. |
| retract | 撤回 | Remove a sent message so it is no longer visible. |
| mute | 禁言 | Temporarily stop a member from sending messages. |
| privacy mode | 隐私模式 | The bot setting that decides whether it receives every channel message or only those that mention it. |
