<p align="center">
  <img src="assets/teamgaga-open-sdk-icon.svg" width="96" height="96" alt="TeamGaGa Open SDK" />
</p>

# open-sdk

[English](README.md) | 简体中文

TeamGaGa 开放平台的 Bot SDK。每个 SDK 都把平台的 **Bot 接口**逐个映射为可以直接调用的方法，并通过**推送连接**实时接收消息和事件。只需一个 Bot Token。

| SDK | 目录 | 安装 | 文档 |
|---|---|---|---|
| Rust | [`rust/`](rust) | `cargo add tgg-open-sdk`，标签 `v*` | [README](rust/README.zh-CN.md) |
| Python | [`python/`](python) | 从 git `pip install`，标签 `python-v*` | [README](python/README.zh-CN.md) |
| TypeScript | [`typescript/`](typescript) | `npm install @teamgaga/open-sdk`，标签 `typescript-v*` | [README](typescript/README.zh-CN.md) |
| Go | [`go/`](go) | `go get github.com/TeamGaga2/open-sdk/go`，标签 `go-v*` | [README](go/README.zh-CN.md) |

四个 SDK 覆盖相同的 Bot 接口，行为也一致：相同的本地校验、相同的业务码到错误的映射、相同的推送重连与空闲判定规则，都不自动重试。平台有变化时请几个 SDK 一起改。

## 仓库结构

```text
.
├── rust/               Rust crate（Cargo.toml、src、tests、examples）
├── python/             Python 包（pyproject.toml、src/open_sdk、tests、examples）
├── typescript/         TypeScript 包（package.json、src、test、examples）
├── go/                 Go 模块（go.mod、*.go、examples）
├── scripts/smoke.sh    对真实环境运行某个 SDK 的冒烟测试
├── smoke.env.example   所有 SDK 共用的冒烟测试配置
├── docs/adr/           难以反悔的决定，以及当时为什么这么定
├── assets/             README 使用的项目图标
├── GLOSSARY.md         代码、文档和所有 README 统一使用的术语
└── LICENSE
```

## 开发

```sh
# Rust
cd rust && cargo test

# Python
cd python && uv sync && uv run pytest

# TypeScript
cd typescript && npm install && npm run check

# Go
cd go && go test ./...
```

在仓库根目录对真实环境做冒烟测试：

```sh
cp smoke.env.example smoke.env   # 填写 Token 和测试用的社区、频道、成员
scripts/smoke.sh rust            # 或者：scripts/smoke.sh python / typescript / go
```

每份 README 都有结构相同的中英文两版，两版不一致时各 SDK 的测试会失败。术语请以 [GLOSSARY.md](GLOSSARY.md) 为准。

## 许可证

采用 [MIT 许可证](LICENSE)。
