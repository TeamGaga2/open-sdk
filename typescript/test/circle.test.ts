/** Image upload, attachments built from images, circle topics, and posts. */
import { createServer, type IncomingHttpHeaders, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import {
  type Attachment,
  attachmentFromImageBytes,
  BuildError,
  Client,
  ImageError,
  ImageErrorKind,
  MAX_IMAGE_BYTES,
  ServiceError,
  ServiceErrorKind,
} from "@teamgaga/open-sdk";
import sharp from "sharp";
import { afterEach, describe, expect, it } from "vitest";
import { BASE_URL, FakeServer, fail, ok, TOKEN } from "./helpers.js";

const CIRCLE = 5;
const K = ServiceErrorKind;

/** A small gradient image in the given format. */
async function picture(
  format: "png" | "jpeg" | "webp",
  width: number,
  height: number,
): Promise<Uint8Array> {
  const raw = new Uint8Array(width * height * 3);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++)
      raw.set([(x * 40) % 256, (y * 60) % 256, 128], (y * width + x) * 3);
  }
  const buffer = await sharp(raw, { raw: { width, height, channels: 3 } })
    .toFormat(format)
    .toBuffer();
  return new Uint8Array(buffer);
}

const png = () => picture("png", 6, 4);

/** `image`, padded with zeros to one byte over the size limit. */
function oversized(image: Uint8Array): Uint8Array {
  const huge = new Uint8Array(MAX_IMAGE_BYTES + 1);
  huge.set(image);
  return huge;
}

const COVER: Attachment = {
  filename: "c.png",
  url: "https://cdn/c.png",
  size: 3,
  contentType: "image/png",
  width: 6,
  height: 4,
  blurHash: "L00000fQfQfQ",
};
const COVER_JSON =
  '{"filename":"c.png","url":"https://cdn/c.png","size":3,"content_type":"image/png","width":6,"height":4,"blur_hash":"L00000fQfQfQ"}';

async function rejection(promise: Promise<unknown>): Promise<unknown> {
  return promise.then(
    () => {
      throw new Error("expected a rejection");
    },
    (err: unknown) => err,
  );
}

async function imageErrorKind(promise: Promise<unknown>): Promise<ImageErrorKind> {
  const err = await rejection(promise);
  expect(err).toBeInstanceOf(ImageError);
  return (err as ImageError).kind;
}

async function buildErrorField(promise: Promise<unknown>): Promise<string> {
  const err = await rejection(promise);
  expect(err).toBeInstanceOf(BuildError);
  return (err as BuildError).field;
}

async function serviceErrorKind(promise: Promise<unknown>): Promise<ServiceErrorKind | null> {
  const err = await rejection(promise);
  expect(err).toBeInstanceOf(ServiceError);
  return (err as ServiceError).kind;
}

// ---------------------------------------------------------------------------
// uploadImage
// ---------------------------------------------------------------------------

interface Upload {
  method: string;
  path: string;
  contentType: string;
  body: Buffer;
}

/** A client whose requests are serialized the way `fetch` would send them. */
function uploadClient(data: unknown): { client: Client; uploads: Upload[] } {
  const uploads: Upload[] = [];
  const client = new Client({
    token: TOKEN,
    baseUrl: BASE_URL,
    fetch: async (input, init) => {
      const request = new Request(input, init);
      uploads.push({
        method: request.method,
        path: new URL(request.url).pathname,
        contentType: request.headers.get("content-type") ?? "",
        body: Buffer.from(await request.arrayBuffer()),
      });
      return ok(data);
    },
  });
  return { client, uploads };
}

describe("uploadImage", () => {
  it("sends a multipart file", async () => {
    const { client, uploads } = uploadClient({
      url: "https://s3/images/a.png",
      path: "images/a.png",
      cloudfront_url: "https://cdn/images/a.png",
      md5: "abc",
    });
    const image = await png();
    const uploaded = await client.uploadImage({ image });
    expect(uploaded).toEqual({
      url: "https://s3/images/a.png",
      cloudfrontUrl: "https://cdn/images/a.png",
      path: "images/a.png",
      md5: "abc",
      bestUrl: "https://cdn/images/a.png",
    });

    expect(uploads).toHaveLength(1);
    const upload = uploads[0] as Upload;
    expect(upload.method).toBe("POST");
    expect(upload.path).toBe("/api/bot/v1/upload/images");
    expect(upload.contentType).toMatch(/^multipart\/form-data; boundary=/);
    const text = upload.body.toString("latin1");
    expect(text).toContain('Content-Disposition: form-data; name="file"; filename="image.png"');
    expect(text).toContain("Content-Type: image/png");
    expect(upload.body.includes(Buffer.from(image))).toBe(true);
  });

  it("uses the given filename and falls back to the origin URL", async () => {
    const { client, uploads } = uploadClient({ url: "https://s3/a.jpg", path: "a.jpg", md5: "m" });
    const uploaded = await client.uploadImage({
      image: Buffer.from(await picture("jpeg", 4, 4)),
      filename: "cat.jpg",
    });
    expect(uploaded.cloudfrontUrl).toBeUndefined();
    expect(uploaded.bestUrl).toBe("https://s3/a.jpg");

    const text = (uploads[0] as Upload).body.toString("latin1");
    expect(text).toContain('filename="cat.jpg"');
    expect(text).toContain("Content-Type: image/jpeg");
  });

  it("ignores an empty CDN URL", async () => {
    const { client } = uploadClient({ url: "https://s3/a.png", cloudfront_url: "" });
    const uploaded = await client.uploadImage({ image: await png() });
    expect(uploaded.bestUrl).toBe("https://s3/a.png");
    expect([uploaded.path, uploaded.md5]).toEqual(["", ""]);
  });

  it("validates locally", async () => {
    const server = new FakeServer();
    const client = server.client();
    const missing = {} as { image: Uint8Array };
    expect(await buildErrorField(client.uploadImage(missing))).toBe("image");
    const gif = new TextEncoder().encode("GIF89a....");
    expect(await buildErrorField(client.uploadImage({ image: gif }))).toBe("image");
    const huge = oversized(await png());
    expect(await buildErrorField(client.uploadImage({ image: huge }))).toBe("image");
    expect(server.requests).toEqual([]);
  });

  it.each([
    [1003, K.InvalidImage],
    [1011, K.ImageRejected],
    [1012, K.DailyLimitExceeded],
    [1009, null],
  ] as const)("maps service code %d", async (code, kind) => {
    const server = new FakeServer();
    server.respond = () => fail(code);
    const err = (await rejection(
      server.client().uploadImage({ image: await png() }),
    )) as ServiceError;
    expect(err).toBeInstanceOf(ServiceError);
    expect([err.operation, err.code, err.kind]).toEqual(["uploadImage", code, kind]);
  });
});

// ---------------------------------------------------------------------------
// Attachments built from images
// ---------------------------------------------------------------------------

describe("attachmentFromImageBytes", () => {
  it.each([
    ["png", "image/png", "image.png"],
    ["jpeg", "image/jpeg", "image.jpg"],
    ["webp", "image/webp", "image.webp"],
  ] as const)("fills in the metadata of a %s image", async (format, contentType, name) => {
    const bytes = await picture(format, 40, 30);
    const attachment = await attachmentFromImageBytes("https://cdn.test", bytes);
    expect(attachment).toEqual({
      filename: name,
      url: "https://cdn.test",
      size: bytes.length,
      contentType,
      width: 40,
      height: 30,
      blurHash: expect.any(String),
    });
    // 4x3 components: a size flag, a maximum, 4 characters of DC, and 11 AC pairs.
    expect(attachment.blurHash).toMatch(/^L.{27}$/);
  });

  it("reports the size of the original image, not of the copy the hash is computed from", async () => {
    const attachment = await attachmentFromImageBytes(
      "https://x/a.png",
      await picture("png", 300, 200),
    );
    expect([attachment.width, attachment.height]).toEqual([300, 200]);
  });

  it("takes the filename from the URL", async () => {
    const attachment = await attachmentFromImageBytes(
      "https://cdn.test/attachments/x-1.png?v=2",
      await png(),
    );
    expect(attachment.filename).toBe("x-1.png");
  });

  it("rejects bad input", async () => {
    const gif = new TextEncoder().encode("GIF89a");
    expect(await imageErrorKind(attachmentFromImageBytes("https://x/a.gif", gif))).toBe(
      ImageErrorKind.UnsupportedFormat,
    );
    const truncated = (await png()).subarray(0, 20);
    const err = (await rejection(
      attachmentFromImageBytes("https://x/a.png", truncated),
    )) as ImageError;
    expect(err).toBeInstanceOf(ImageError);
    expect(err.kind).toBe(ImageErrorKind.Decode);
    expect(err.cause).toBeInstanceOf(Error);
    const huge = oversized(await png());
    expect(await imageErrorKind(attachmentFromImageBytes("https://x/a.png", huge))).toBe(
      ImageErrorKind.TooLarge,
    );
  });

  it("serializes the blur hash, and leaves it out when unset", async () => {
    const attachment = await attachmentFromImageBytes("https://cdn.test/a.png", await png());
    const server = new FakeServer();
    server.respond = () => ok({ message_id: "1" });
    const client = server.client();
    await client.sendMessage({ channelId: 1, content: "x", attachments: [attachment] });
    const sent = (server.lastJson() as { attachments: Record<string, unknown>[] }).attachments[0];
    expect(sent?.blur_hash).toBe(attachment.blurHash);
    expect(sent?.content_type).toBe("image/png");

    // Parsing it back is covered by the push message test in push.test.ts.
    const plain: Attachment = { filename: "a.txt", url: "https://x/a.txt", size: 1 };
    server.respond = () => ok({ message_id: "1" });
    await client.sendMessage({ channelId: 1, content: "x", attachments: [plain] });
    expect(server.lastJson()).toEqual({
      channel_id: "1",
      content: "x",
      attachments: [{ filename: "a.txt", url: "https://x/a.txt", size: 1 }],
    });
  });
});

// ---------------------------------------------------------------------------
// attachmentFromUrl: downloads go to a real local HTTP server through the global fetch.
// ---------------------------------------------------------------------------

type Handler = Parameters<typeof createServer>[1];

describe("attachmentFromUrl", () => {
  let server: Server | undefined;

  async function serve(handler: NonNullable<Handler>): Promise<string> {
    server = createServer(handler);
    await new Promise<void>((resolve) => server?.listen(0, "127.0.0.1", resolve));
    return `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  }

  afterEach(async () => {
    server?.closeAllConnections();
    await new Promise((resolve) => (server ? server.close(resolve) : resolve(undefined)));
    server = undefined;
  });

  const client = (timeoutMs = 10_000) => new Client({ token: TOKEN, baseUrl: BASE_URL, timeoutMs });

  it("downloads without the Bot Token", async () => {
    const image = await picture("webp", 12, 8);
    const seen: IncomingHttpHeaders[] = [];
    const origin = await serve((request, response) => {
      seen.push(request.headers);
      response.end(request.url === "/files/pic.webp" ? image : "");
    });

    const url = `${origin}/files/pic.webp`;
    const attachment = await client().attachmentFromUrl(url);
    expect(attachment).toEqual({
      filename: "pic.webp",
      url,
      size: image.length,
      contentType: "image/webp",
      width: 12,
      height: 8,
      blurHash: expect.any(String),
    });

    expect(seen).toHaveLength(1);
    expect(seen[0]).not.toHaveProperty("authorization");
    expect(JSON.stringify(seen[0])).not.toContain(TOKEN);
    expect(seen[0]?.["user-agent"]).toMatch(/^open-sdk-typescript\//);
  });

  it("rejects URLs that are not http or https without a request", async () => {
    const fake = new FakeServer();
    for (const url of ["ftp://x/a.png", "file:///etc/passwd", "not a url"]) {
      expect(await imageErrorKind(fake.client().attachmentFromUrl(url)), url).toBe(
        ImageErrorKind.InvalidUrl,
      );
    }
    expect(fake.requests).toEqual([]);
  });

  it("rejects bad responses", async () => {
    let sentChunks = 0;
    const origin = await serve((request, response) => {
      if (request.url === "/missing") {
        response.writeHead(404).end();
      } else if (request.url === "/page") {
        response.end("<html>");
      } else if (request.url === "/huge") {
        // Declares its length up front.
        response.end(new Uint8Array(MAX_IMAGE_BYTES + 1));
      } else {
        // Chunked, with no Content-Length, and never ends on its own.
        const chunk = new Uint8Array(1024 * 1024);
        const pump = () => {
          sentChunks++;
          if (!response.destroyed && sentChunks < 64) response.write(chunk, pump);
        };
        pump();
      }
    });

    const missing = (await rejection(
      client().attachmentFromUrl(`${origin}/missing`),
    )) as ImageError;
    expect(missing).toBeInstanceOf(ImageError);
    expect([missing.kind, missing.status]).toEqual([ImageErrorKind.Http, 404]);
    expect(await imageErrorKind(client().attachmentFromUrl(`${origin}/page`))).toBe(
      ImageErrorKind.UnsupportedFormat,
    );
    expect(await imageErrorKind(client().attachmentFromUrl(`${origin}/huge`))).toBe(
      ImageErrorKind.TooLarge,
    );
    expect(await imageErrorKind(client().attachmentFromUrl(`${origin}/endless`))).toBe(
      ImageErrorKind.TooLarge,
    );
    // The download was abandoned at the limit, not read to the end.
    expect(sentChunks).toBeLessThan(64);
  });

  it("times out and reports network errors", async () => {
    const origin = await serve(() => {
      // Never answers.
    });
    const timeout = (await rejection(
      client(100).attachmentFromUrl(`${origin}/slow`),
    )) as ImageError;
    expect(timeout).toBeInstanceOf(ImageError);
    expect(timeout.kind).toBe(ImageErrorKind.Timeout);
    expect(timeout.retryable).toBe(true);

    // The body stalls after the headers: the timeout covers the whole download.
    server?.closeAllConnections();
    await new Promise((resolve) => server?.close(resolve));
    const stalled = await serve((_request, response) => {
      response.write("x");
    });
    expect(await imageErrorKind(client(100).attachmentFromUrl(`${stalled}/stall`))).toBe(
      ImageErrorKind.Timeout,
    );

    const port = new URL(stalled).port;
    server?.closeAllConnections();
    await new Promise((resolve) => server?.close(resolve));
    server = undefined;
    const network = (await rejection(
      client().attachmentFromUrl(`http://127.0.0.1:${port}/a.png`),
    )) as ImageError;
    expect(network).toBeInstanceOf(ImageError);
    expect(network.kind).toBe(ImageErrorKind.Network);
    expect(network.cause).toBeDefined();
  });
});

// ---------------------------------------------------------------------------
// listTopics
// ---------------------------------------------------------------------------

describe("listTopics", () => {
  it("lists topics", async () => {
    const server = new FakeServer();
    server.respond = () =>
      ok([
        {
          topic_id: "11",
          name: "news",
          post_number: 3,
          post_pv_number: 40,
          post_like_number: 5,
          position: 1,
        },
      ]);
    const topics = await server.client().listTopics({ circleId: CIRCLE });
    expect(server.last.method).toBe("GET");
    expect(server.last.url.pathname).toBe("/api/bot/v1/circle/topic/5");
    expect(server.last.url.search).toBe("");
    expect(topics).toEqual([
      {
        topicId: "11",
        name: "news",
        postNumber: 3,
        postPvNumber: 40,
        postLikeNumber: 5,
        position: 1,
      },
    ]);
  });

  it("pages, and treats null data as no topics", async () => {
    const server = new FakeServer();
    server.respond = () => ok(null);
    const topics = await server
      .client()
      .listTopics({ circleId: CIRCLE, page: 2, limit: 20, topicId: "11" });
    expect(Object.fromEntries(server.last.url.searchParams)).toEqual({
      page: "2",
      size: "20",
      topic_id: "11",
    });
    expect(topics).toEqual([]);
  });

  it("keeps a topic ID beyond the safe integer range", async () => {
    const server = new FakeServer();
    server.respond = () =>
      new Response('{"status":true,"code":1000,"data":[{"topic_id":94821959711330305}]}');
    const topics = await server.client().listTopics({ circleId: CIRCLE });
    expect(topics[0]).toEqual({
      topicId: "94821959711330305",
      name: "",
      postNumber: 0,
      postPvNumber: 0,
      postLikeNumber: 0,
      position: 0,
    });
  });

  it("validates locally", async () => {
    const server = new FakeServer();
    const client = server.client();
    const missing = {} as { circleId: number };
    expect(await buildErrorField(client.listTopics(missing))).toBe("circleId");
    expect(await buildErrorField(client.listTopics({ circleId: CIRCLE, page: 0 }))).toBe("page");
    expect(await buildErrorField(client.listTopics({ circleId: CIRCLE, limit: 1.5 }))).toBe(
      "limit",
    );
    expect(server.requests).toEqual([]);
  });

  it.each([
    [1002, K.CircleNotFound],
    [1200, K.PermissionDenied],
    [1009, null],
  ] as const)("maps service code %d", async (code, kind) => {
    const server = new FakeServer();
    server.respond = () => fail(code);
    expect(await serviceErrorKind(server.client().listTopics({ circleId: CIRCLE }))).toBe(kind);
  });
});

// ---------------------------------------------------------------------------
// createPost
// ---------------------------------------------------------------------------

describe("createPost", () => {
  const BASE = { circleId: CIRCLE, title: "hello", content: "world", cover: COVER };

  it("sends the minimal post", async () => {
    const server = new FakeServer();
    server.respond = () =>
      ok({ post_id: "77", community_id: "9", channel_id: "5", topic_id: null });
    const post = await server.client().createPost(BASE);
    expect(server.last.method).toBe("POST");
    expect(server.last.url.pathname).toBe("/api/bot/v1/circle/post/5");
    expect(server.last.headers.get("content-type")).toBe("application/json");
    expect(server.lastJson()).toEqual({ title: "hello", content: "world", cover: COVER_JSON });
    expect(post).toEqual({ postId: "77", communityId: "9", channelId: "5", topicId: undefined });
  });

  it("sends the full post", async () => {
    const server = new FakeServer();
    server.respond = () =>
      ok({ post_id: "77", community_id: "9", channel_id: "5", topic_id: "11" });
    const second: Attachment = { filename: "b.jpg", url: "https://cdn/b.jpg", size: 9 };
    const post = await server.client().createPost({
      ...BASE,
      topicId: 11,
      mentions: [7, "94821959711330305"],
      mentionRoles: [3n],
      attachments: [COVER, second],
    });
    expect(post.topicId).toBe("11");

    const body = server.lastJson() as Record<string, unknown>;
    expect(body.topic_id).toBe("11");
    expect(body.mentions).toEqual(["7", "94821959711330305"]);
    expect(body.mention_roles).toEqual(["3"]);
    // The cover and the attachments are JSON text, not nested JSON.
    expect(body.cover).toBe(COVER_JSON);
    expect(body.attachments).toBe(
      `[${COVER_JSON},{"filename":"b.jpg","url":"https://cdn/b.jpg","size":9}]`,
    );
    expect(body).not.toHaveProperty("post_type");
    expect(body).not.toHaveProperty("has_video");
    expect(Object.keys(body).sort()).toEqual(
      ["attachments", "content", "cover", "mention_roles", "mentions", "title", "topic_id"].sort(),
    );
  });

  it("leaves out empty lists", async () => {
    const server = new FakeServer();
    server.respond = () => ok({ post_id: "77", community_id: "9", channel_id: "5" });
    await server.client().createPost({ ...BASE, mentions: [], mentionRoles: [], attachments: [] });
    expect(server.lastJson()).toEqual({ title: "hello", content: "world", cover: COVER_JSON });
  });

  it("validates locally", async () => {
    const server = new FakeServer();
    const client = server.client();
    type Args = Parameters<Client["createPost"]>[0];
    const without = (key: keyof Args): Args => {
      const args: Partial<Args> = { ...BASE };
      delete args[key];
      return args as Args;
    };
    expect(await buildErrorField(client.createPost(without("cover")))).toBe("cover");
    expect(await buildErrorField(client.createPost(without("circleId")))).toBe("circleId");
    expect(await buildErrorField(client.createPost(without("title")))).toBe("title");
    expect(await buildErrorField(client.createPost(without("content")))).toBe("content");
    expect(await buildErrorField(client.createPost({ ...BASE, title: "   " }))).toBe("title");
    expect(await buildErrorField(client.createPost({ ...BASE, topicId: "x" }))).toBe("topicId");
    expect(await buildErrorField(client.createPost({ ...BASE, mentions: ["x"] }))).toBe("mentions");
    expect(server.requests).toEqual([]);
  });

  it.each([
    [1002, K.CircleNotFound],
    [1011, K.ContentRejected],
    [1200, K.PermissionDenied],
    [1009, null],
  ] as const)("maps service code %d", async (code, kind) => {
    const server = new FakeServer();
    server.respond = () => fail(code);
    expect(await serviceErrorKind(server.client().createPost(BASE))).toBe(kind);
  });
});
