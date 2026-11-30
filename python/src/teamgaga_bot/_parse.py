"""Helpers that read loosely typed JSON from the server into strict Python values.

Every helper raises :class:`ParseError` on a value it cannot accept. The HTTP core turns that
into :class:`~teamgaga_bot.errors.DecodeError`; the push connection turns it into an
``Unknown`` event.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import Any, TypeVar

T = TypeVar("T")

_U64_MAX = (1 << 64) - 1


class ParseError(ValueError):
    """A response value has the wrong shape."""


def as_dict(value: Any, what: str) -> Mapping[str, Any]:
    if not isinstance(value, dict):
        raise ParseError(f"{what} is not an object")
    return value


def as_list(value: Any, what: str) -> list[Any]:
    if not isinstance(value, list):
        raise ParseError(f"{what} is not an array")
    return value


def id_value(value: Any) -> int:
    """An unsigned 64-bit ID, sent as a string or a number."""
    if isinstance(value, bool):
        raise ParseError(f"expected an id, got {value!r}")
    if isinstance(value, int):
        number = value
    elif isinstance(value, str) and value.isascii() and value.isdigit():
        number = int(value)
    else:
        raise ParseError(f"expected an id, got {value!r}")
    if not 0 <= number <= _U64_MAX:
        raise ParseError(f"id {value!r} is out of range")
    return number


def opt_id_value(value: Any) -> int | None:
    """An optional ID. An empty string counts as absent."""
    if value is None or value == "":
        return None
    return id_value(value)


def int_value(value: Any) -> int:
    if isinstance(value, bool) or not isinstance(value, int):
        raise ParseError(f"expected an integer, got {value!r}")
    return value


def flex_int_value(value: Any) -> int | None:
    """A signed integer sent as a number or a string. An empty string counts as absent."""
    if value is None or value == "":
        return None
    if isinstance(value, str):
        try:
            return int(value)
        except ValueError as err:
            raise ParseError(f"expected an integer, got {value!r}") from err
    return int_value(value)


def permissions_value(value: Any) -> int:
    """A permission bit mask sent as a number or a string.

    Permission values are stored as i64 on the server. When the high bit is set the number is
    negative; it is converted bitwise to an unsigned value.
    """
    number = flex_int_value(value)
    if number is None:
        raise ParseError("permissions is empty")
    if number < 0:
        number &= _U64_MAX
    if number > _U64_MAX:
        raise ParseError(f"permissions {value!r} is out of range")
    return number


def str_value(value: Any) -> str:
    if not isinstance(value, str):
        raise ParseError(f"expected a string, got {value!r}")
    return value


def bool_value(value: Any) -> bool:
    if not isinstance(value, bool):
        raise ParseError(f"expected a boolean, got {value!r}")
    return value


def flag_value(value: Any) -> bool:
    """A boolean sent as ``true``/``false`` or as a number."""
    if isinstance(value, bool):
        return value
    return int_value(value) != 0


def float_value(value: Any) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ParseError(f"expected a number, got {value!r}")
    return float(value)


def required(data: Mapping[str, Any], key: str, convert: Callable[[Any], T]) -> T:
    """A field that must be present and not null."""
    value = data.get(key)
    if value is None:
        raise ParseError(f"missing field `{key}`")
    try:
        return convert(value)
    except ParseError as err:
        raise ParseError(f"field `{key}`: {err}") from None


def optional(data: Mapping[str, Any], key: str, convert: Callable[[Any], T]) -> T | None:
    """A field that may be missing or null."""
    value = data.get(key)
    if value is None:
        return None
    try:
        return convert(value)
    except ParseError as err:
        raise ParseError(f"field `{key}`: {err}") from None


def default(data: Mapping[str, Any], key: str, convert: Callable[[Any], T], fallback: T) -> T:
    """A field that falls back to a default when missing or null."""
    value = optional(data, key, convert)
    return fallback if value is None else value
