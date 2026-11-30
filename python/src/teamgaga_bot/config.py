"""Client configuration."""

from __future__ import annotations

import logging
import os

__all__ = [
    "DEFAULT_BASE_URL",
    "DEFAULT_CONNECT_TIMEOUT",
    "DEFAULT_TIMEOUT",
    "ENV_BASE_URL",
    "ENV_TOKEN",
    "Config",
    "ConfigError",
    "Token",
]

logger = logging.getLogger("teamgaga_bot")

DEFAULT_BASE_URL = "https://open.teamgaga.com/api"
"""Default service URL: production.

It must include the ``/api`` prefix. The gateway only forwards requests under that path.
"""

DEFAULT_TIMEOUT = 30.0
"""Default request timeout, in seconds."""

DEFAULT_CONNECT_TIMEOUT = 10.0
"""Default connect timeout, in seconds."""

ENV_TOKEN = "TGG_BOT_TOKEN"
"""Environment variable that holds the Bot Token."""

ENV_BASE_URL = "TGG_BASE_URL"
"""Environment variable that holds the service URL."""


class ConfigError(ValueError):
    """The configuration is invalid: no Bot Token, or a service URL that is not http(s)."""


class Token:
    """A Bot Token. ``repr`` and ``str`` hide the value, so the token never appears in logs."""

    __slots__ = ("_value",)

    def __init__(self, token: str) -> None:
        token = token.strip()
        if token.startswith("Bot "):
            token = token[len("Bot ") :].strip()
        self._value = token

    def authorization(self) -> str:
        """The value of the ``Authorization`` header."""
        return f"Bot {self._value}"

    def __bool__(self) -> bool:
        return bool(self._value)

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Token) and other._value == self._value

    def __hash__(self) -> int:
        return hash(self._value)

    def __repr__(self) -> str:
        return "Token(***)"

    __str__ = __repr__


class Config:
    """Client configuration.

    Build it directly, or read it from the environment with :meth:`Config.from_env`.
    Values are validated and normalized on construction. A ``Config`` is immutable.

    Args:
        token: Bot Token. Required. The value may or may not include the ``Bot `` prefix.
        base_url: Service URL. Defaults to :data:`DEFAULT_BASE_URL`. **It must include the
            ``/api`` prefix**, for example ``https://example.com/api``. Otherwise the gateway
            will not forward the request.
        timeout: Overall timeout for a single request, in seconds.
        connect_timeout: Timeout for establishing a connection, in seconds.

    Raises:
        ConfigError: The token is empty, or the service URL is not http(s).
    """

    __slots__ = ("_base_url", "_connect_timeout", "_timeout", "_token")

    def __init__(
        self,
        token: str | Token,
        *,
        base_url: str | None = None,
        timeout: float = DEFAULT_TIMEOUT,
        connect_timeout: float = DEFAULT_CONNECT_TIMEOUT,
    ) -> None:
        if not isinstance(token, Token):
            if not isinstance(token, str):
                raise ConfigError("bot token must be a string")
            token = Token(token)
        if not token:
            raise ConfigError(f"bot token is missing (set it explicitly or via `{ENV_TOKEN}`)")
        url = (base_url if base_url is not None else DEFAULT_BASE_URL).strip().rstrip("/")
        if not (url.startswith("https://") or url.startswith("http://")):
            raise ConfigError(f"base_url must start with http:// or https://, got `{url}`")
        if not url.endswith("/api"):
            logger.warning(
                "base_url %s does not end with `/api`; "
                "the gateway only forwards requests under `/api`",
                url,
            )
        if timeout <= 0 or connect_timeout <= 0:
            raise ConfigError("timeouts must be positive")
        self._token = token
        self._base_url = url
        self._timeout = float(timeout)
        self._connect_timeout = float(connect_timeout)

    @property
    def token(self) -> Token:
        """The Bot Token."""
        return self._token

    @property
    def base_url(self) -> str:
        """The service URL, without a trailing slash."""
        return self._base_url

    @property
    def timeout(self) -> float:
        """The request timeout, in seconds."""
        return self._timeout

    @property
    def connect_timeout(self) -> float:
        """The connect timeout, in seconds."""
        return self._connect_timeout

    def __repr__(self) -> str:
        return (
            f"Config(token=Token(***), base_url={self._base_url!r}, "
            f"timeout={self._timeout}, connect_timeout={self._connect_timeout})"
        )

    @classmethod
    def from_env(
        cls,
        *,
        timeout: float = DEFAULT_TIMEOUT,
        connect_timeout: float = DEFAULT_CONNECT_TIMEOUT,
    ) -> Config:
        """Read configuration from the environment. ``TGG_BOT_TOKEN`` is required.

        If ``TGG_BASE_URL`` is unset, the default production URL is used.
        """
        token = os.environ.get(ENV_TOKEN)
        if token is None:
            raise ConfigError(f"bot token is missing (set it explicitly or via `{ENV_TOKEN}`)")
        base_url = os.environ.get(ENV_BASE_URL, "").strip() or None
        return cls(token, base_url=base_url, timeout=timeout, connect_timeout=connect_timeout)
