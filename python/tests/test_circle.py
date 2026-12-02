"""Image upload, attachments built from images, circle topics, and posts."""

from __future__ import annotations

import io
import json
from collections.abc import AsyncIterator, Awaitable, Callable
from typing import Any

import httpx
import pytest
from PIL import Image

from teamgaga_bot import (
    Attachment,
    BuildError,
    Client,
    CreatedPost,
    ImageError,
    ImageErrorKind,
    ServiceError,
    ServiceErrorKind,
    Topic,
    UploadedImage,
)
from teamgaga_bot._imaging import Format, blur_hash, filename_for, sniff

from .conftest import FakeServer, fail, ok

pytestmark = pytest.mark.anyio

Call = Callable[[Client], Awaitable[Any]]

CIRCLE = 5
TOO_BIG = 5 * 1024 * 1024 + 1
K = ServiceErrorKind
E = ImageErrorKind


def picture(image_format: str, width: int, height: int) -> bytes:
    """A small gradient image in the given format."""
    image = Image.new("RGB", (width, height))
    image.putdata(
        [((x * 40) % 256, (y * 60) % 256, 128) for y in range(height) for x in range(width)]
    )
    out = io.BytesIO()
    image.save(out, format=image_format)
    return out.getvalue()


def png() -> bytes:
    return picture("PNG", 6, 4)


def cover() -> Attachment:
    return Attachment(
        "c.png",
        "https://cdn/c.png",
        3,
        content_type="image/png",
        width=6,
        height=4,
        blur_hash="L00000fQfQfQ",
    )


# ---------------------------------------------------------------------------
# Blur hash, format sniffing, and file names
# ---------------------------------------------------------------------------


def pattern(width: int, height: int) -> bytes:
    """The pixel pattern behind the blur hash test vectors shared with the other SDKs."""
    rgb = bytearray()
    for y in range(height):
        for x in range(width):
            rgb.append(x * 255 // max(width - 1, 1))
            rgb.append(y * 255 // max(height - 1, 1))
            rgb.append((x * 31 + y * 17) % 256)
    return bytes(rgb)


@pytest.mark.parametrize(
    ("width", "height", "expected"),
    [
        (8, 6, "LyI5e_31fKxvz4NEfUnQeUf6fTf4"),
        (32, 32, "L$HetV2swwX8l}WCjue:gIfifPfi"),
        (64, 20, "L$HVF=2Y$4SgqSWVjtaygIfifPfi"),
    ],
)
def test_blur_hash_matches_the_shared_vectors(width: int, height: int, expected: str) -> None:
    assert blur_hash(pattern(width, height), width, height, 4, 3) == expected


def test_blur_hash_of_solid_colors() -> None:
    assert blur_hash(bytes([255, 0, 0]) * 4, 2, 2, 4, 3) == "L~TI:j|cfQ|c|c|cfQ|cfQfQfQfQ"
    # The widely published blur hash of a black image; anchors the implementation to the spec.
    assert blur_hash(bytes(12), 2, 2, 4, 3) == "L00000fQfQfQfQfQfQfQfQfQfQfQ"


def test_sniffs_by_file_header_only() -> None:
    assert sniff(b"\xff\xd8\xff\xe0") is Format.JPEG
    assert sniff(b"\x89PNG\r\n\x1a\n") is Format.PNG
    assert sniff(b"RIFF\0\0\0\0WEBPVP8 ") is Format.WEBP
    assert sniff(b"RIFF\0\0\0\0WAVEfmt ") is None
    assert sniff(b"GIF89a") is None
    assert sniff(b"") is None


def test_filename_comes_from_the_url_path() -> None:
    assert filename_for("https://cdn.x/a/b/pic.webp?x=1#y", Format.PNG) == "pic.webp"
    assert filename_for("https://cdn.x/", Format.PNG) == "image.png"
    assert filename_for("https://cdn.x", Format.PNG) == "image.png"
    assert filename_for("https://cdn.x/a/", Format.JPEG) == "image.jpg"


# ---------------------------------------------------------------------------
# upload_image
# ---------------------------------------------------------------------------


async def test_upload_image_sends_a_multipart_file(server: FakeServer) -> None:
    server.respond = lambda _req: ok(
        {
            "url": "https://s3/images/a.png",
            "path": "images/a.png",
            "cloudfront_url": "https://cdn/images/a.png",
            "md5": "abc",
        }
    )
    image = png()
    async with server.client() as client:
        uploaded = await client.upload_image(image=image)
    assert uploaded == UploadedImage(
        url="https://s3/images/a.png",
        cloudfront_url="https://cdn/images/a.png",
        path="images/a.png",
        md5="abc",
    )
    assert uploaded.best_url == "https://cdn/images/a.png"

    request = server.last
    assert request.method == "POST"
    assert request.url.path == "/api/bot/v1/upload/images"
    assert request.headers["content-type"].startswith("multipart/form-data; boundary=")
    assert request.headers["authorization"] == "Bot test-token"
    body = request.content
    assert b'Content-Disposition: form-data; name="file"; filename="image.png"' in body
    assert b"Content-Type: image/png" in body
    assert image in body


async def test_upload_image_uses_the_given_filename_and_falls_back_to_the_origin_url(
    server: FakeServer,
) -> None:
    server.respond = lambda _req: ok({"url": "https://s3/a.jpg", "path": "a.jpg", "md5": "m"})
    async with server.client() as client:
        uploaded = await client.upload_image(image=picture("JPEG", 4, 4), filename="cat.jpg")
    assert uploaded.cloudfront_url is None
    assert uploaded.best_url == "https://s3/a.jpg"
    assert UploadedImage(url="https://s3/a.jpg", cloudfront_url="").best_url == "https://s3/a.jpg"

    body = server.last.content
    assert b'filename="cat.jpg"' in body
    assert b"Content-Type: image/jpeg" in body


async def test_upload_image_sniffs_webp(server: FakeServer) -> None:
    server.respond = lambda _req: ok({"url": "https://s3/a.webp"})
    async with server.client() as client:
        await client.upload_image(image=picture("WEBP", 4, 4))
    body = server.last.content
    assert b'filename="image.webp"' in body
    assert b"Content-Type: image/webp" in body


@pytest.mark.parametrize(
    "image",
    [b"", b"GIF89a....", png().ljust(TOO_BIG, b"\0"), "not bytes"],
    ids=["empty", "gif", "too large", "not bytes"],
)
async def test_upload_image_validates_locally(server: FakeServer, image: bytes) -> None:
    async with server.client() as client:
        with pytest.raises(BuildError) as info:
            await client.upload_image(image=image)
    assert info.value.field == "image"
    assert server.requests == []


# ---------------------------------------------------------------------------
# Attachments built from images
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    ("image_format", "content_type", "name"),
    [
        ("PNG", "image/png", "image.png"),
        ("JPEG", "image/jpeg", "image.jpg"),
        ("WEBP", "image/webp", "image.webp"),
    ],
)
def test_attachment_from_image_bytes_fills_in_the_metadata(
    image_format: str, content_type: str, name: str
) -> None:
    data = picture(image_format, 40, 30)
    attachment = Attachment.from_image_bytes("https://cdn.test", data)
    assert attachment.filename == name
    assert attachment.url == "https://cdn.test"
    assert attachment.size == len(data)
    assert attachment.content_type == content_type
    assert (attachment.width, attachment.height) == (40, 30)
    # 4x3 components: a size flag, a maximum, 4 characters of DC, and 11 AC pairs.
    assert attachment.blur_hash is not None
    assert len(attachment.blur_hash) == 28
    assert attachment.blur_hash.startswith("L")


def test_attachment_from_image_bytes_shrinks_large_images_for_the_blur_hash() -> None:
    attachment = Attachment.from_image_bytes("https://cdn.test/big.png", picture("PNG", 300, 200))
    assert (attachment.width, attachment.height) == (300, 200)
    assert attachment.blur_hash is not None
    assert len(attachment.blur_hash) == 28


def test_attachment_from_image_bytes_takes_the_filename_from_the_url() -> None:
    attachment = Attachment.from_image_bytes("https://cdn.test/attachments/x-1.png?v=2", png())
    assert attachment.filename == "x-1.png"


def test_attachment_from_image_bytes_rejects_bad_input() -> None:
    with pytest.raises(ImageError) as info:
        Attachment.from_image_bytes("https://x/a.gif", b"GIF89a")
    assert info.value.kind is E.UNSUPPORTED_FORMAT

    with pytest.raises(ImageError) as info:
        Attachment.from_image_bytes("https://x/a.png", png()[:20])
    assert info.value.kind is E.DECODE
    assert info.value.__cause__ is not None

    with pytest.raises(ImageError) as info:
        Attachment.from_image_bytes("https://x/a.png", png().ljust(TOO_BIG, b"\0"))
    assert info.value.kind is E.TOO_LARGE


def test_attachment_serializes_the_blur_hash_and_parses_it_back() -> None:
    attachment = Attachment.from_image_bytes("https://cdn.test/a.png", png())
    value = attachment.to_json()
    assert value["blur_hash"] == attachment.blur_hash
    assert value["content_type"] == "image/png"
    assert Attachment.from_json(value) == attachment

    # Attachments without a blur hash still parse, and the field is left out when unset.
    plain = Attachment("a.txt", "https://x/a.txt", 1)
    assert "blur_hash" not in plain.to_json()
    assert Attachment.from_json(plain.to_json()) == plain


async def test_attachment_from_url_downloads_without_the_bot_token(server: FakeServer) -> None:
    image = picture("WEBP", 12, 8)
    server.respond = lambda _req: httpx.Response(200, content=image)
    url = "https://files.test/files/pic.webp"
    async with server.client() as client:
        attachment = await client.attachment_from_url(url)
    assert attachment.url == url
    assert attachment.filename == "pic.webp"
    assert attachment.size == len(image)
    assert attachment.content_type == "image/webp"
    assert (attachment.width, attachment.height) == (12, 8)
    assert attachment.blur_hash is not None

    request = server.last
    assert request.method == "GET"
    assert str(request.url) == url
    assert "authorization" not in request.headers
    assert request.headers["user-agent"].startswith("teamgaga-bot-python/")


async def test_attachment_from_url_rejects_bad_urls(server: FakeServer) -> None:
    async with server.client() as client:
        for url in ("ftp://x/a.png", "file:///etc/passwd", "not a url", "http://", ""):
            with pytest.raises(ImageError) as info:
                await client.attachment_from_url(url)
            assert info.value.kind is E.INVALID_URL, url
    assert server.requests == []


async def _endless() -> AsyncIterator[bytes]:
    while True:
        yield bytes(64 * 1024)


async def test_attachment_from_url_rejects_bad_responses(server: FakeServer) -> None:
    def respond(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/missing":
            return httpx.Response(404)
        if request.url.path == "/page":
            return httpx.Response(200, text="<html>")
        if request.url.path == "/huge":
            return httpx.Response(200, content=bytes(TOO_BIG))
        if request.url.path == "/stream":
            # No Content-Length: the limit is enforced while reading.
            return httpx.Response(200, content=_endless())
        if request.url.path == "/slow":
            raise httpx.ReadTimeout("slow", request=request)
        raise httpx.ConnectError("refused", request=request)

    server.respond = respond
    async with server.client() as client:

        async def kind_of(path: str) -> ImageError:
            with pytest.raises(ImageError) as info:
                await client.attachment_from_url(f"https://files.test{path}")
            return info.value

        missing = await kind_of("/missing")
        assert (missing.kind, missing.status) == (E.HTTP, 404)
        assert (await kind_of("/page")).kind is E.UNSUPPORTED_FORMAT
        assert (await kind_of("/huge")).kind is E.TOO_LARGE
        assert (await kind_of("/stream")).kind is E.TOO_LARGE
        assert (await kind_of("/slow")).kind is E.TIMEOUT
        network = await kind_of("/down")
        assert network.kind is E.NETWORK
        assert isinstance(network.__cause__, httpx.ConnectError)
    assert all("authorization" not in request.headers for request in server.requests)


# ---------------------------------------------------------------------------
# list_topics
# ---------------------------------------------------------------------------


async def test_list_topics(server: FakeServer) -> None:
    server.respond = lambda _req: ok(
        [
            {
                "topic_id": "11",
                "name": "news",
                "post_number": 3,
                "post_pv_number": 40,
                "post_like_number": 5,
                "position": 1,
            }
        ]
    )
    async with server.client() as client:
        topics = await client.list_topics(circle_id=CIRCLE)
    assert topics == [
        Topic(
            topic_id=11,  # type: ignore[arg-type]
            name="news",
            post_number=3,
            post_pv_number=40,
            post_like_number=5,
            position=1,
        )
    ]
    request = server.last
    assert request.method == "GET"
    assert request.url.path == "/api/bot/v1/circle/topic/5"
    assert dict(request.url.params) == {}
    assert request.content == b""


async def test_list_topics_paging_and_empty_data(server: FakeServer) -> None:
    server.respond = lambda _req: ok(None)
    async with server.client() as client:
        topics = await client.list_topics(circle_id=CIRCLE, page=2, limit=20, topic_id=11)
    assert topics == []
    assert dict(server.last.url.params) == {"page": "2", "size": "20", "topic_id": "11"}


# ---------------------------------------------------------------------------
# create_post
# ---------------------------------------------------------------------------


async def test_create_post_minimal(server: FakeServer) -> None:
    server.respond = lambda _req: ok(
        {"post_id": "77", "community_id": "9", "channel_id": "5", "topic_id": None}
    )
    async with server.client() as client:
        post = await client.create_post(
            circle_id=CIRCLE, title="hello", content="world", cover=cover()
        )
    assert post == CreatedPost(post_id=77, community_id=9, channel_id=5, topic_id=None)  # type: ignore[arg-type]
    request = server.last
    assert request.method == "POST"
    assert request.url.path == "/api/bot/v1/circle/post/5"
    assert server.last_json() == {
        "title": "hello",
        "content": "world",
        "cover": '{"filename":"c.png","url":"https://cdn/c.png","size":3,'
        '"content_type":"image/png","width":6,"height":4,"blur_hash":"L00000fQfQfQ"}',
    }


async def test_create_post_full(server: FakeServer) -> None:
    server.respond = lambda _req: ok(
        {"post_id": "77", "community_id": "9", "channel_id": "5", "topic_id": "11"}
    )
    second = Attachment("b.jpg", "https://cdn/b.jpg", 9)
    async with server.client() as client:
        post = await client.create_post(
            circle_id=CIRCLE,
            title="hello",
            content="world",
            cover=cover(),
            topic_id=11,
            mentions=[7, 8],
            mention_roles=[3],
            attachments=[cover(), second],
        )
    assert post.topic_id == 11

    body = server.last_json()
    assert body["topic_id"] == "11"
    assert body["mentions"] == ["7", "8"]
    assert body["mention_roles"] == ["3"]
    # The cover and the attachments are JSON text, not nested JSON.
    assert Attachment.from_json(json.loads(body["cover"])) == cover()
    attachments = [Attachment.from_json(item) for item in json.loads(body["attachments"])]
    assert attachments == [cover(), second]
    assert "post_type" not in body
    assert "has_video" not in body


INVALID_POSTS: list[tuple[str, Call, str]] = [
    (
        "no cover",
        lambda c: c.create_post(circle_id=CIRCLE, title="t", content="c", cover=None),  # type: ignore[arg-type]
        "cover",
    ),
    (
        "bad circle id",
        lambda c: c.create_post(circle_id="abc", title="t", content="c", cover=cover()),  # type: ignore[arg-type]
        "circle_id",
    ),
    (
        "blank title",
        lambda c: c.create_post(circle_id=CIRCLE, title="   ", content="c", cover=cover()),
        "title",
    ),
    (
        "no title",
        lambda c: c.create_post(circle_id=CIRCLE, title=None, content="c", cover=cover()),  # type: ignore[arg-type]
        "title",
    ),
    (
        "no content",
        lambda c: c.create_post(circle_id=CIRCLE, title="t", content=None, cover=cover()),  # type: ignore[arg-type]
        "content",
    ),
    (
        "bad mention",
        lambda c: c.create_post(
            circle_id=CIRCLE,
            title="t",
            content="c",
            cover=cover(),
            mentions=["x"],  # type: ignore[list-item]
        ),
        "mentions",
    ),
    ("bad list_topics circle id", lambda c: c.list_topics(circle_id=-1), "circle_id"),
]


@pytest.mark.parametrize(
    ("call", "field"),
    [case[1:] for case in INVALID_POSTS],
    ids=[case[0] for case in INVALID_POSTS],
)
async def test_circle_apis_validate_locally(server: FakeServer, call: Call, field: str) -> None:
    async with server.client() as client:
        with pytest.raises(BuildError) as info:
            await call(client)
    assert info.value.field == field
    assert server.requests == []


async def test_required_arguments_are_enforced_by_python(server: FakeServer) -> None:
    async with server.client() as client:
        with pytest.raises(TypeError):
            await client.create_post(circle_id=CIRCLE, title="t", content="c")  # type: ignore[call-arg]
        with pytest.raises(TypeError):
            await client.upload_image()  # type: ignore[call-arg]
        with pytest.raises(TypeError):
            await client.list_topics()  # type: ignore[call-arg]
    assert server.requests == []


# ---------------------------------------------------------------------------
# Service codes
# ---------------------------------------------------------------------------


def _upload(c: Client) -> Awaitable[Any]:
    return c.upload_image(image=png())


def _topics(c: Client) -> Awaitable[Any]:
    return c.list_topics(circle_id=CIRCLE)


def _post(c: Client) -> Awaitable[Any]:
    return c.create_post(circle_id=CIRCLE, title="t", content="c", cover=cover())


SERVICE_ERRORS: list[tuple[str, Call, int, ServiceErrorKind | None]] = [
    ("upload_image", _upload, 1003, K.INVALID_IMAGE),
    ("upload_image", _upload, 1011, K.IMAGE_REJECTED),
    ("upload_image", _upload, 1012, K.DAILY_LIMIT_EXCEEDED),
    ("upload_image", _upload, 1009, None),
    ("list_topics", _topics, 1002, K.CIRCLE_NOT_FOUND),
    ("list_topics", _topics, 1200, K.PERMISSION_DENIED),
    ("list_topics", _topics, 1011, None),
    ("create_post", _post, 1002, K.CIRCLE_NOT_FOUND),
    ("create_post", _post, 1011, K.CONTENT_REJECTED),
    ("create_post", _post, 1200, K.PERMISSION_DENIED),
    ("create_post", _post, 1012, None),
]


@pytest.mark.parametrize(
    ("operation", "call", "code", "kind"),
    SERVICE_ERRORS,
    ids=[f"{op}-{code}" for op, _, code, _ in SERVICE_ERRORS],
)
async def test_service_error(
    server: FakeServer, operation: str, call: Call, code: int, kind: ServiceErrorKind | None
) -> None:
    server.respond = lambda _req: fail(code)
    async with server.client() as client:
        with pytest.raises(ServiceError) as info:
            await call(client)
    err = info.value
    assert (err.operation, err.code, err.kind) == (operation, code, kind)
    assert err.message == f"error {code}"
