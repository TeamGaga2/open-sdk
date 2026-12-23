<p align="center">
  <img src="assets/teamgaga-open-sdk-icon.svg" width="96" height="96" alt="TeamGaGa Open SDK" />
</p>

# open-sdk

English | [简体中文](README.zh-CN.md)

Bot SDKs for the TeamGaGa open platform. Each SDK maps every **Bot API** to a method you can call directly, and receives messages and events in real time over a **push connection**. All you need is a Bot Token.

| SDK | Directory | Install | Docs |
|---|---|---|---|
| Rust | [`rust/`](rust) | `cargo add tgg-open-sdk`, tag `v*` | [README](rust/README.md) |
| Python | [`python/`](python) | `pip install` from git, tag `python-v*` | [README](python/README.md) |
| TypeScript | [`typescript/`](typescript) | `npm install @teamgaga/open-sdk`, tag `typescript-v*` | [README](typescript/README.md) |
| Go | [`go/`](go) | `go get github.com/TeamGaga2/open-sdk/go`, tag `go-v*` | [README](go/README.md) |

All four SDKs cover the same Bot APIs and behave the same way: the same local validation, the same mapping from service codes to errors, the same push reconnect and idle rules, and no automatic retries. When the platform changes, update all of them together.

## Repository layout

```text
.
├── rust/               Rust crate (Cargo.toml, src, tests, examples)
├── python/             Python package (pyproject.toml, src/open_sdk, tests, examples)
├── typescript/         TypeScript package (package.json, src, test, examples)
├── go/                 Go module (go.mod, *.go, examples)
├── scripts/smoke.sh    Run one SDK's smoke test against a real environment
├── smoke.env.example   Smoke-test settings shared by every SDK
├── docs/adr/           Decisions that are hard to reverse, and why they were made
├── assets/             Project icon used in the READMEs
├── GLOSSARY.md         Canonical terms for code, docs, and every README
└── LICENSE
```

## Development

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

Smoke test against a real environment, from the repository root:

```sh
cp smoke.env.example smoke.env   # fill in the token and the community, channel, and member used for the test
scripts/smoke.sh rust            # or: scripts/smoke.sh python / typescript / go
```

Every README has an English and a Chinese version with the same structure. A test in each SDK fails when the two drift apart. Use the terms in [GLOSSARY.md](GLOSSARY.md).

## License

Licensed under the [MIT License](LICENSE).
