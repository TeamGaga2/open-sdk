"""Image inspection for attachments: format sniffing, dimensions, and blur hash."""

from __future__ import annotations

import io
import math
from dataclasses import dataclass
from enum import Enum

from PIL import Image

from .errors import ImageError, ImageErrorKind

MAX_IMAGE_BYTES = 5 * 1024 * 1024
"""Largest image the platform accepts, and the largest the SDK will download or decode."""


class Format(Enum):
    """The image formats the platform accepts."""

    JPEG = ("image/jpeg", "jpg", "JPEG")
    PNG = ("image/png", "png", "PNG")
    WEBP = ("image/webp", "webp", "WEBP")

    @property
    def content_type(self) -> str:
        return self.value[0]

    @property
    def extension(self) -> str:
        return self.value[1]

    @property
    def decoder(self) -> str:
        """The Pillow format name."""
        return self.value[2]


_PNG = b"\x89PNG\r\n\x1a\n"
_JPEG = b"\xff\xd8\xff"


def sniff(data: bytes) -> Format | None:
    """Identify the format from the file header, the same way the server does.

    The file name and any declared content type are ignored.
    """
    if data.startswith(_JPEG):
        return Format.JPEG
    if data.startswith(_PNG):
        return Format.PNG
    if len(data) >= 12 and data.startswith(b"RIFF") and data[8:12] == b"WEBP":
        return Format.WEBP
    return None


@dataclass(frozen=True)
class ImageInfo:
    """What an attachment needs to know about an image."""

    format: Format
    width: int
    height: int
    blur_hash: str


BLUR_HASH_SOURCE_SIDE = 64
"""Longest side of the copy the blur hash is computed from. A blur hash keeps only a few low
frequencies, so a small copy gives the same result far faster."""
COMPONENTS_X = 4
COMPONENTS_Y = 3
"""Blur hash components along x and y. Matches what the official clients send."""


def inspect(data: bytes) -> ImageInfo:
    """Decode an image and compute its dimensions and blur hash.

    Raises:
        ImageError: The image is too large, not a supported format, or damaged.
    """
    if len(data) > MAX_IMAGE_BYTES:
        raise ImageError(ImageErrorKind.TOO_LARGE)
    image_format = sniff(data)
    if image_format is None:
        raise ImageError(ImageErrorKind.UNSUPPORTED_FORMAT)
    try:
        with Image.open(io.BytesIO(data), formats=[image_format.decoder]) as image:
            width, height = image.size
            image.thumbnail((BLUR_HASH_SOURCE_SIDE, BLUR_HASH_SOURCE_SIDE))
            small = image.convert("RGB")
    # Pillow reports damaged files with several unrelated exception types.
    except Exception as err:
        raise ImageError(ImageErrorKind.DECODE, str(err)) from err
    return ImageInfo(
        format=image_format,
        width=width,
        height=height,
        blur_hash=blur_hash(small.tobytes(), small.width, small.height, COMPONENTS_X, COMPONENTS_Y),
    )


def filename_for(url: str, image_format: Format) -> str:
    """File name for an attachment: the last path segment of the URL, or ``image.<ext>``."""
    path = url.split("?", 1)[0].split("#", 1)[0]
    _, separator, rest = path.partition("://")
    if separator:
        path = rest
    _, slash, tail = path.partition("/")
    name = tail.rsplit("/", 1)[-1] if slash else ""
    return name or f"image.{image_format.extension}"


# ---------------------------------------------------------------------------
# Blur hash (https://blurha.sh). The Rust and TypeScript SDKs implement the same algorithm and
# share the test vectors in the test suite.
# ---------------------------------------------------------------------------

_BASE83 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~"


def _base83(value: int, digits: int) -> str:
    return "".join(_BASE83[(value // 83**i) % 83] for i in range(digits - 1, -1, -1))


def _srgb_to_linear(value: int) -> float:
    v = value / 255.0
    if v <= 0.04045:
        return v / 12.92
    return float(((v + 0.055) / 1.055) ** 2.4)


_LINEAR = [_srgb_to_linear(value) for value in range(256)]


def _linear_to_srgb(value: float) -> int:
    v = min(max(value, 0.0), 1.0)
    if v <= 0.0031308:
        return int(v * 12.92 * 255.0 + 0.5)
    return int((1.055 * v ** (1.0 / 2.4) - 0.055) * 255.0 + 0.5)


def _quantise(value: float, maximum: float) -> int:
    scaled = math.copysign(abs(value / maximum) ** 0.5, value)
    return int(min(max(math.floor(scaled * 9.0 + 9.5), 0), 18))


def blur_hash(rgb: bytes, width: int, height: int, components_x: int, components_y: int) -> str:
    """Encode tightly packed 8-bit RGB pixels as a blur hash."""
    linear = [_LINEAR[value] for value in rgb]
    cos_x = [[math.cos(math.pi * i * x / width) for x in range(width)] for i in range(components_x)]
    cos_y = [
        [math.cos(math.pi * j * y / height) for y in range(height)] for j in range(components_y)
    ]

    factors: list[tuple[float, float, float]] = []
    for j in range(components_y):
        for i in range(components_x):
            normalisation = 1.0 if i == 0 and j == 0 else 2.0
            basis_x = cos_x[i]
            red = green = blue = 0.0
            for y in range(height):
                basis_y = cos_y[j][y]
                at = y * width * 3
                for x in range(width):
                    basis = basis_x[x] * basis_y
                    red += basis * linear[at]
                    green += basis * linear[at + 1]
                    blue += basis * linear[at + 2]
                    at += 3
            scale = normalisation / (width * height)
            factors.append((red * scale, green * scale, blue * scale))

    dc, ac = factors[0], factors[1:]
    parts = [_base83((components_x - 1) + (components_y - 1) * 9, 1)]

    if ac:
        actual = max(abs(value) for factor in ac for value in factor)
        quantised = int(min(max(math.floor(actual * 166.0 - 0.5), 0), 82))
        parts.append(_base83(quantised, 1))
        maximum = (quantised + 1) / 166.0
    else:
        parts.append(_base83(0, 1))
        maximum = 1.0

    dc_value = (
        (_linear_to_srgb(dc[0]) << 16) + (_linear_to_srgb(dc[1]) << 8) + _linear_to_srgb(dc[2])
    )
    parts.append(_base83(dc_value, 4))

    for factor in ac:
        value = (
            _quantise(factor[0], maximum) * 19 * 19
            + _quantise(factor[1], maximum) * 19
            + _quantise(factor[2], maximum)
        )
        parts.append(_base83(value, 2))
    return "".join(parts)
