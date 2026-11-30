from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

import httpx
import pytest

from teamgaga_bot import Client

TOKEN = "test-token"
BASE_URL = "http://teamgaga.test/api"


@pytest.fixture
def anyio_backend() -> str:
    return "asyncio"


def ok(data: Any) -> httpx.Response:
    """A success envelope."""
    return httpx.Response(
        200,
        json={"status": True, "code": 1000, "message": "Ok", "data": data, "request_id": "r"},
    )


def fail(code: int) -> httpx.Response:
    """A failure envelope."""
    return httpx.Response(
        200,
        json={
            "status": False,
            "code": code,
            "message": f"error {code}",
            "data": None,
            "request_id": "r",
        },
    )


@dataclass
class FakeServer:
    """Stands in for the platform. Records every request and answers with ``respond``."""

    respond: Callable[[httpx.Request], httpx.Response] = lambda _req: ok(None)
    requests: list[httpx.Request] = field(default_factory=list)

    def handle(self, request: httpx.Request) -> httpx.Response:
        self.requests.append(request)
        return self.respond(request)

    def client(self, **kwargs: Any) -> Client:
        return Client(
            TOKEN, base_url=BASE_URL, transport=httpx.MockTransport(self.handle), **kwargs
        )

    @property
    def last(self) -> httpx.Request:
        assert self.requests, "no request was sent"
        return self.requests[-1]

    def last_json(self) -> Any:
        return json.loads(self.last.content)


@pytest.fixture
def server() -> FakeServer:
    return FakeServer()
