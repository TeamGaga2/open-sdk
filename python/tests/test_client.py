"""Behavior shared by every API: configuration, request headers, common errors, timeouts, and
network errors."""

from __future__ import annotations

import asyncio
import logging

import httpx
import pytest

from teamgaga_bot import (
    DEFAULT_BASE_URL,
    DEFAULT_TIMEOUT,
    AppDisabledError,
    Client,
    Config,
    ConfigError,
    HttpStatusError,
    NetworkError,
    RequestTimeoutError,
    UnauthorizedError,
    __version__,
)

from .conftest import TOKEN, FakeServer, fail, ok

BOT = {"bot_id": "1", "name": "b", "permissions": "0"}


# -- Configuration -----------------------------------------------------------


def test_defaults_and_normalization() -> None:
    config = Config("Bot abc")
    assert config.base_url == DEFAULT_BASE_URL
    assert config.timeout == DEFAULT_TIMEOUT
    assert config.token.authorization() == "Bot abc"
    assert Config(" abc ", base_url="http://localhost:9090/api/").base_url == (
        "http://localhost:9090/api"
    )


def test_rejects_bad_input() -> None:
    with pytest.raises(ConfigError):
        Config("  ")
    with pytest.raises(ConfigError):
        Config("t", base_url="open.teamgaga.com/api")
    with pytest.raises(ConfigError):
        Config("t", timeout=0)


def test_warns_without_api_prefix(caplog: pytest.LogCaptureFixture) -> None:
    with caplog.at_level(logging.WARNING, logger="teamgaga_bot"):
        Config("t", base_url="https://open.teamgaga.com")
    assert "/api" in caplog.text


def test_from_env(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("TGG_BOT_TOKEN", raising=False)
    with pytest.raises(ConfigError):
        Config.from_env()
    monkeypatch.setenv("TGG_BOT_TOKEN", "abc")
    monkeypatch.setenv("TGG_BASE_URL", " ")
    assert Config.from_env().base_url == DEFAULT_BASE_URL
    monkeypatch.setenv("TGG_BASE_URL", "https://test.example.com/api")
    assert Config.from_env(timeout=5).base_url == "https://test.example.com/api"


def test_token_is_redacted() -> None:
    config = Config("secret-token")
    assert "secret-token" not in repr(config)
    assert "secret-token" not in str(config.token)
    assert "secret-token" not in repr(Client("secret-token"))


# -- HTTP core ---------------------------------------------------------------


@pytest.mark.anyio
async def test_sends_bot_token_and_user_agent(server: FakeServer) -> None:
    server.respond = lambda _req: ok(BOT)
    async with server.client() as client:
        await client.get_me()
    assert server.last.headers["authorization"] == f"Bot {TOKEN}"
    assert server.last.headers["user-agent"] == f"teamgaga-bot-python/{__version__}"


@pytest.mark.anyio
async def test_token_and_app_disabled_codes_map_to_common_errors(server: FakeServer) -> None:
    async with server.client() as client:
        server.respond = lambda _req: fail(1103)
        with pytest.raises(UnauthorizedError):
            await client.get_me()
        server.respond = lambda _req: fail(4003)
        with pytest.raises(AppDisabledError):
            await client.get_me()
        server.respond = lambda _req: httpx.Response(401, text="")
        with pytest.raises(UnauthorizedError):
            await client.get_me()
        # A disabled app returns 403 + 1002 NotFound.
        server.respond = lambda _req: httpx.Response(
            403, json={"status": False, "code": 1002, "message": ""}
        )
        with pytest.raises(AppDisabledError):
            await client.get_me()


@pytest.mark.anyio
async def test_unexpected_status_keeps_the_body(server: FakeServer) -> None:
    server.respond = lambda _req: httpx.Response(502, text="bad gateway " + "x" * 2000)
    async with server.client() as client:
        with pytest.raises(HttpStatusError) as info:
            await client.get_me()
    assert info.value.status == 502
    assert info.value.retryable
    assert info.value.body.startswith("bad gateway")
    assert len(info.value.body.encode()) <= 1024 + len("…".encode())


@pytest.mark.anyio
async def test_timeout_is_reported_and_retryable() -> None:
    async def slow(_request: httpx.Request) -> httpx.Response:
        await asyncio.sleep(2)
        return ok(BOT)

    client = Client(
        TOKEN, base_url="http://x/api", timeout=0.2, transport=httpx.MockTransport(slow)
    )
    async with client:
        with pytest.raises(RequestTimeoutError) as info:
            await client.get_me()
    assert info.value.retryable


@pytest.mark.anyio
async def test_connection_refused_is_network_error() -> None:
    async with Client(TOKEN, base_url="http://127.0.0.1:1/api") as client:
        with pytest.raises(NetworkError) as info:
            await client.get_me()
    assert info.value.retryable
    assert isinstance(info.value.__cause__, httpx.ConnectError)


@pytest.mark.anyio
async def test_one_client_serves_concurrent_calls(server: FakeServer) -> None:
    server.respond = lambda _req: ok(1)
    async with server.client() as client:
        counts = await asyncio.gather(*(client.get_member_count(community_id=9) for _ in range(10)))
    assert counts == [1] * 10
    assert len(server.requests) == 10


@pytest.mark.anyio
async def test_error_messages_do_not_leak_the_token(server: FakeServer) -> None:
    server.respond = lambda _req: httpx.Response(500, text="boom")
    async with server.client() as client:
        with pytest.raises(HttpStatusError) as info:
            await client.get_me()
    assert TOKEN not in f"{info.value!r} {info.value}"
