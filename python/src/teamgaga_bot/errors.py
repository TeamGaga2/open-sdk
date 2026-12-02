"""Error types.

Every Bot API method raises a subclass of :class:`SdkError` on failure:

- The shared subclasses cover failures every API can hit: an invalid parameter
  (:class:`BuildError`), authentication failure, a disabled app, rate limiting, timeout,
  a network error, or a response that cannot be parsed.
- :class:`ServiceError` is a service error specific to one Bot API. Its :attr:`~ServiceError.kind`
  names the failure reasons known to occur for that API. Service codes the SDK does not
  recognize have ``kind`` ``None`` and keep the original ``code`` and ``message``.

The SDK never retries a request. :attr:`SdkError.retryable` tells you whether a retry might
succeed.
"""

from __future__ import annotations

from enum import Enum

__all__ = [
    "AppDisabledError",
    "BuildError",
    "DecodeError",
    "HttpStatusError",
    "ImageError",
    "ImageErrorKind",
    "NetworkError",
    "RateLimitedError",
    "RequestTimeoutError",
    "SdkError",
    "ServiceError",
    "ServiceErrorKind",
    "UnauthorizedError",
]

_BODY_LIMIT = 1024


def truncate_body(body: bytes | str) -> str:
    """Truncate a response body to 1 KiB of UTF-8 for use in error messages."""
    raw = body.encode("utf-8", "replace") if isinstance(body, str) else body
    if len(raw) <= _BODY_LIMIT:
        return raw.decode("utf-8", "replace")
    return raw[:_BODY_LIMIT].decode("utf-8", "ignore") + "…"


class SdkError(Exception):
    """Base class of every error raised by a Bot API call."""

    @property
    def retryable(self) -> bool:
        """Whether a retry might succeed: rate limiting, timeout, network errors, and 5xx.

        The SDK itself never retries. Write APIs have no idempotency protection, so retrying
        after a timeout can run the operation twice. The caller decides whether to retry.
        """
        return False


class BuildError(SdkError, ValueError):
    """The request was rejected before it was sent: a parameter is missing or invalid.

    No network request was made.
    """

    def __init__(self, field: str, reason: str) -> None:
        super().__init__(f"invalid field `{field}`: {reason}")
        self.field = field
        """The parameter name."""
        self.reason = reason
        """Why it was rejected."""


class UnauthorizedError(SdkError):
    """The Bot Token is invalid. Retrying will not help; check the token."""

    def __init__(self) -> None:
        super().__init__("bot token was rejected")


class AppDisabledError(SdkError):
    """The app behind this bot has been disabled."""

    def __init__(self) -> None:
        super().__init__("the app behind this bot is disabled")


class RateLimitedError(SdkError):
    """The request was rate limited. Retry later."""

    def __init__(self) -> None:
        super().__init__("rate limited")

    @property
    def retryable(self) -> bool:
        return True


class RequestTimeoutError(SdkError):
    """The request timed out. After a write times out, it may already have run on the server."""

    def __init__(self) -> None:
        super().__init__("request timed out")

    @property
    def retryable(self) -> bool:
        return True


class NetworkError(SdkError):
    """A network error, such as a failed or dropped connection. The cause is ``__cause__``."""

    def __init__(self, detail: str) -> None:
        super().__init__(f"network error: {detail}")

    @property
    def retryable(self) -> bool:
        return True


class DecodeError(SdkError):
    """The response could not be parsed."""

    def __init__(self, reason: str, body: str = "") -> None:
        super().__init__(f"failed to decode response: {reason}")
        self.reason = reason
        """What was wrong with the response."""
        self.body = body
        """The raw response body, truncated to 1 KiB."""


class HttpStatusError(SdkError):
    """The server returned an unexpected HTTP status, and the body is not in the standard format."""

    def __init__(self, status: int, body: str) -> None:
        super().__init__(f"unexpected http status {status}")
        self.status = status
        """The HTTP status code."""
        self.body = body
        """The raw response body, truncated to 1 KiB."""

    @property
    def retryable(self) -> bool:
        return self.status >= 500


class ServiceErrorKind(str, Enum):
    """A named service-error reason. Each API documents which kinds it can return.

    Being a ``str`` enum, a kind also compares equal to its value, for example
    ``err.kind == "not_found"``.
    """

    NOT_FOUND = "not_found"
    """The channel or message does not exist, or the message was retracted or deleted."""
    CHANNEL_NOT_FOUND = "channel_not_found"
    """The channel does not exist."""
    COMMAND_NOT_FOUND = "command_not_found"
    """The command does not exist."""
    MESSAGE_NOT_FOUND = "message_not_found"
    """The message does not exist, was deleted, or already has reactions."""
    PERMISSION_DENIED = "permission_denied"
    """The bot lacks a permission, is not in the community, or does not own the given bot ID."""
    INVALID_COMMAND = "invalid_command"
    """The command definition is invalid."""
    INVALID_CARD = "invalid_card"
    """The user card contents are invalid."""
    INVALID_REQUEST = "invalid_request"
    """The parameters are invalid."""
    SEARCH_UNAVAILABLE = "search_unavailable"
    """Member search failed, or the page is out of range."""
    BOT_BANNED = "bot_banned"
    """The bot has been banned."""
    UNKNOWN_CHANNEL_TYPE = "unknown_channel_type"
    """Unknown channel type."""
    USER_LOGOFF = "user_logoff"
    """The other user in this direct message has deleted their account."""
    TOO_FREQUENT = "too_frequent"
    """Too many requests for this message."""
    DIRECT_MESSAGE_DISABLED = "direct_message_disabled"
    """The community has disabled direct messages."""
    BLOCKED = "blocked"
    """One side of the direct message has blocked the other."""
    NO_SHARED_COMMUNITY = "no_shared_community"
    """The two sides of the direct message share no community."""
    INVALID_IMAGE = "invalid_image"
    """The server did not accept the file: it is not a JPEG, PNG, or WebP image, or it is larger
    than 5 MB."""
    IMAGE_REJECTED = "image_rejected"
    """The image did not pass content review and was not stored."""
    DAILY_LIMIT_EXCEEDED = "daily_limit_exceeded"
    """The bot has used up its image uploads for today. Try again tomorrow."""
    CIRCLE_NOT_FOUND = "circle_not_found"
    """The channel does not exist or is not a circle."""
    CONTENT_REJECTED = "content_rejected"
    """The title or body of the post did not pass content review."""
    NOT_DELIVERED = "not_delivered"
    """The server reported success but returned no message ID, so the message was not sent.

    Produced by the SDK, so :attr:`ServiceError.code` is ``None``.
    """


class ServiceError(SdkError):
    """A service error specific to one Bot API."""

    def __init__(
        self,
        operation: str,
        kind: ServiceErrorKind | None,
        code: int | None,
        message: str,
    ) -> None:
        if kind is None:
            text = f"{operation}: unhandled service error (code {code}): {message}"
        else:
            text = f"{operation}: {kind.value} (code {code}): {message}"
        super().__init__(text)
        self.operation = operation
        """The method that failed, for example ``"get_message"``."""
        self.kind = kind
        """The named reason, or ``None`` for a service code the SDK has not named yet."""
        self.code = code
        """The service code returned by the server. ``None`` for errors the SDK produced locally."""
        self.message = message
        """The message returned by the server."""


class ImageErrorKind(str, Enum):
    """Why an image could not be turned into an attachment."""

    INVALID_URL = "invalid_url"
    """The URL cannot be parsed, or its scheme is not ``http`` or ``https``."""
    TOO_LARGE = "too_large"
    """The image is larger than 5 MB."""
    UNSUPPORTED_FORMAT = "unsupported_format"
    """The bytes are not a JPEG, PNG, or WebP image."""
    DECODE = "decode"
    """The image is damaged and cannot be decoded. The cause is ``__cause__``."""
    TIMEOUT = "timeout"
    """The download timed out."""
    NETWORK = "network"
    """A network error while downloading. The cause is ``__cause__``."""
    HTTP = "http"
    """The server hosting the image returned a non-success HTTP status."""


_IMAGE_MESSAGES = {
    ImageErrorKind.TOO_LARGE: "image is larger than 5 MB",
    ImageErrorKind.UNSUPPORTED_FORMAT: "only JPEG, PNG, and WebP images are supported",
    ImageErrorKind.TIMEOUT: "image download timed out",
}


class ImageError(Exception):
    """An image could not be turned into an attachment.

    Raised by :meth:`Attachment.from_image_bytes <teamgaga_bot.models.Attachment.from_image_bytes>`
    and :meth:`Client.attachment_from_url <teamgaga_bot.client.Client.attachment_from_url>`.
    It is not an :class:`SdkError`: no Bot API call is involved.
    """

    def __init__(
        self, kind: ImageErrorKind, detail: str = "", *, status: int | None = None
    ) -> None:
        if kind is ImageErrorKind.INVALID_URL:
            text = f"invalid image url: {detail}"
        elif kind is ImageErrorKind.DECODE:
            text = f"failed to decode image: {detail}" if detail else "failed to decode image"
        elif kind is ImageErrorKind.NETWORK:
            text = "network error while downloading image"
            text = f"{text}: {detail}" if detail else text
        elif kind is ImageErrorKind.HTTP:
            text = f"image download returned http status {status}"
        else:
            text = _IMAGE_MESSAGES[kind]
        super().__init__(text)
        self.kind = kind
        """Why it failed."""
        self.status = status
        """The HTTP status of a failed download. ``None`` for every other kind."""
