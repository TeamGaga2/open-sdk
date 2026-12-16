/**
 * Push connection: frame parsing, receiving, reconnecting, handshake failures, and idle
 * detection. A local WebSocket server stands in for the platform.
 */
import { once } from "node:events";
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo, Socket } from "node:net";
import { inspect } from "node:util";
import {
  Client,
  PushError,
  PushErrorKind,
  type PushEvent,
  PushFilter,
  type PushStream,
} from "@teamgaga/open-sdk";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type WebSocket, WebSocketServer } from "ws";
import {
  handshakeError,
  internals,
  MAX_RECONNECT_DELAY_MS,
  parseFrame,
  reconnectDelayMs,
} from "../src/push.js";

const TOKEN = "push-token";
const silent = { warn: () => {} };

const FRAME = JSON.stringify({
  im: [{ message_id: "2", channel_id: "1", user_id: "7", channel_type: 0, content: "hi" }],
  event: [
    { action: "Reaction", channel_id: "1", message_id: "2", user_id: "7", data: { name: "👍" } },
  ],
});

const bytes = (text: string) => new TextEncoder().encode(text);

afterEach(() => {
  vi.restoreAllMocks();
});

// ---------------------------------------------------------------------------
// Frame parsing
// ---------------------------------------------------------------------------

describe("frames", () => {
  it("parses messages and events in one frame", () => {
    const events = parseFrame(
      JSON.stringify({
        im: [
          {
            community_id: "9",
            channel_id: "1",
            user_id: "94821959711330304",
            author: { avatar: "a.png", bot: false, nickname: "yuxuan", username: "yuxuan9506" },
            message_id: "2",
            channel_type: 0,
            flags: "0",
            content: "/guide",
            nonce: "5",
            attachments:
              '[{"filename":"a.png","url":"https://x/a.png","size":3,"blur_hash":"L00000fQfQfQ"},{"filename":"b.txt","url":"https://x/b.txt","size":1}]',
          },
        ],
        event: [
          {
            action: "Join",
            community_id: "9",
            user_id: "5",
            data: { event_id: "x", join_method: "direct" },
            created_at: "100",
          },
          { action: "Unknown", data: { k: 1 } },
          { action: "Reaction", data: { name: "👍" }, channel_id: "1" },
          { action: "InteractionCreate", community_id: "", data: { data: {} } },
        ],
      }),
    );
    expect(events).toHaveLength(5);
    const [message, join, unknown, reaction, interaction] = events;
    if (message?.type !== "message") throw new Error(`not a message: ${inspect(message)}`);
    expect(message.communityId).toBe("9");
    expect(message.userId).toBe("94821959711330304");
    expect(message.nonce).toBe(5n);
    expect(message.author?.nickname).toBe("yuxuan");
    expect(message.attachments()[0]?.filename).toBe("a.png");
    expect(message.attachments().map((a) => a.blurHash)).toEqual(["L00000fQfQfQ", undefined]);
    expect(join).toMatchObject({ type: "memberJoin", createdAt: 100, communityId: "9" });
    expect((join as { data: { join_method: string } }).data.join_method).toBe("direct");
    expect(unknown).toEqual({
      type: "unknown",
      action: "Unknown",
      rawJson: '{"action":"Unknown","data":{"k":1}}',
    });
    expect(reaction?.type).toBe("reaction");
    expect(interaction).toMatchObject({ type: "interactionCreate", communityId: undefined });
  });

  it("does not let a bad item poison the frame", () => {
    const events = parseFrame(
      '{"im":[{"oops":1},{"message_id":"2","channel_id":"1","user_id":"3","channel_type":0}]}',
    );
    expect(events[0]).toMatchObject({ type: "unknown", action: "im", rawJson: '{"oops":1}' });
    const message = events[1];
    if (message?.type !== "message") throw new Error("not a message");
    expect(message.attachments()).toEqual([]);
    for (const text of ["not json", "[]", '{"im":{}}']) {
      expect(parseFrame(text)).toEqual([{ type: "unknown", action: "frame", rawJson: text }]);
    }
    expect(parseFrame('{"im":null,"event":null}')).toEqual([]);
  });

  it("keeps large integers exact in unknown items", () => {
    const [item] = parseFrame('{"event":[{"action":"New","n":18446744073709551615}]}');
    expect(item).toEqual({
      type: "unknown",
      action: "New",
      rawJson: '{"action":"New","n":18446744073709551615}',
    });
  });

  it("maps handshake failures", () => {
    expect(handshakeError(401, bytes("")).kind).toBe(PushErrorKind.Unauthorized);
    expect(handshakeError(403, bytes('{"status":false,"code":1002}')).kind).toBe(
      PushErrorKind.AppDisabled,
    );
    expect(handshakeError(200, bytes('{"status":false,"code":1002,"message":""}')).kind).toBe(
      PushErrorKind.PushDisabled,
    );
    const limit = handshakeError(200, bytes('{"status":false,"code":4301}'));
    expect(limit.kind).toBe(PushErrorKind.ConnectionLimit);
    expect(limit.fatal).toBe(false);
    expect(handshakeError(405, bytes("Request method must be `CONNECT`")).fatal).toBe(true);
    expect(handshakeError(502, bytes("bad gateway")).fatal).toBe(false);
    expect(handshakeError(408, bytes("")).fatal).toBe(false);
  });

  it("grows and caps the reconnect delay", () => {
    const first = reconnectDelayMs(1);
    expect(first).toBeGreaterThanOrEqual(1_000);
    expect(first).toBeLessThan(2_000);
    const third = reconnectDelayMs(3);
    expect(third).toBeGreaterThanOrEqual(4_000);
    expect(third).toBeLessThanOrEqual(5_000);
    expect(reconnectDelayMs(20)).toBe(MAX_RECONNECT_DELAY_MS);
  });

  it("builds the push URL without the token", () => {
    const client = new Client({ token: TOKEN, baseUrl: "https://open.teamgaga.com/api" });
    const stream = client.push({ filter: PushFilter.Events, batchLimit: 10_000 });
    expect(stream.url).toBe("wss://open.teamgaga.com/api/bot/ws?filter=event&limit=500");
    expect(String(stream)).toBe(
      'PushStream(url="wss://open.teamgaga.com/api/bot/ws?filter=event&limit=500")',
    );
    expect(inspect(stream)).not.toContain(TOKEN);
    expect(client.push().url).toBe("wss://open.teamgaga.com/api/bot/ws");
  });
});

// ---------------------------------------------------------------------------
// Against a local server
// ---------------------------------------------------------------------------

type Handler = (ws: WebSocket, request: IncomingMessage) => void | Promise<void>;
/** Answer the upgrade with a raw HTTP response, simulating a rejected handshake. */
type Reject = { reject: [status: string, body: string] };

interface TestServer {
  client: Client;
  port: number;
  requests: IncomingMessage[];
  close(): Promise<void>;
}

/** Serve one handler per incoming connection, in order. Returns a client pointed at it. */
async function wsServer(...handlers: (Handler | Reject)[]): Promise<TestServer> {
  const http = createServer();
  const wss = new WebSocketServer({ noServer: true });
  const requests: IncomingMessage[] = [];
  const sockets = new Set<Socket>();
  http.on("connection", (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
  });
  http.on("upgrade", (request: IncomingMessage, socket: Socket, head: Buffer) => {
    requests.push(request);
    const handler = handlers.shift() ?? hold;
    if (typeof handler !== "function") {
      const [status, body] = handler.reject;
      socket.end(
        `HTTP/1.1 ${status}\r\ncontent-type: application/json\r\n` +
          `content-length: ${Buffer.byteLength(body)}\r\nconnection: close\r\n\r\n${body}`,
      );
      return;
    }
    wss.handleUpgrade(request, socket, head, (ws) => void handler(ws, request));
  });
  http.listen(0, "127.0.0.1");
  await once(http, "listening");
  const { port } = http.address() as AddressInfo;
  return {
    client: new Client({ token: TOKEN, baseUrl: `http://127.0.0.1:${port}/api`, logger: silent }),
    port,
    requests,
    async close() {
      for (const ws of wss.clients) ws.terminate();
      for (const socket of sockets) socket.destroy();
      await new Promise((resolve) => http.close(resolve));
    },
  };
}

function hold(_ws: WebSocket): void {}

async function next(iterator: AsyncIterator<PushEvent>): Promise<PushEvent> {
  const result = await iterator.next();
  if (result.done) throw new Error("the stream ended");
  return result.value;
}

function fastReconnect(): void {
  vi.spyOn(internals, "reconnectDelayMs").mockReturnValue(50);
}

let server: TestServer | undefined;
let stream: PushStream | undefined;

afterEach(async () => {
  await stream?.close();
  await server?.close();
  stream = undefined;
  server = undefined;
});

describe("push connection", () => {
  it("receives messages and events and answers the heartbeat", async () => {
    let answered!: Promise<boolean>;
    server = await wsServer((ws) => {
      answered = new Promise((resolve) => {
        ws.once("pong", () => resolve(true));
        setTimeout(() => resolve(false), 5_000);
      });
      ws.ping();
      ws.send(FRAME);
    });
    stream = server.client.push({ filter: PushFilter.Messages, batchLimit: 100 });
    await stream.connect();
    const events = stream[Symbol.asyncIterator]();
    const message = await next(events);
    expect(message).toMatchObject({ type: "message", channelId: "1", content: "hi" });
    expect((await next(events)).type).toBe("reaction");
    expect(await answered).toBe(true);
    const request = server.requests[0];
    expect(request?.url).toBe("/api/bot/ws?filter=im&limit=100");
    expect(request?.headers.authorization).toBe(`Bot ${TOKEN}`);
    expect(request?.headers["user-agent"]).toMatch(/^open-sdk-typescript\//);
  });

  it("reconnects after the server closes", async () => {
    server = await wsServer(
      (ws) => {
        // Push one frame, then close (a stand-in for a takeover or a gateway drop).
        ws.send(FRAME);
        ws.close();
      },
      (ws) => ws.send(FRAME),
    );
    vi.spyOn(internals, "reconnectDelayMs").mockImplementation((attempt) =>
      attempt === 1 ? 1_000 : 50,
    );
    stream = server.client.push();
    await stream.connect();
    const events = stream[Symbol.asyncIterator]();
    expect((await next(events)).type).toBe("message");
    expect((await next(events)).type).toBe("reaction");
    expect(await next(events)).toEqual({
      type: "reconnecting",
      attempt: 1,
      delayMs: 1_000,
      reason: "connection closed by server",
    });
    expect(await next(events)).toEqual({ type: "reconnected" });
    expect((await next(events)).type).toBe("message");
    expect(server.requests).toHaveLength(2);
  });

  it("detects an idle connection", async () => {
    fastReconnect();
    // Say nothing after the connection is up: a half-open connection.
    server = await wsServer(hold, hold);
    stream = server.client.push({ idleTimeoutMs: 300 });
    await stream.connect();
    const notice = await next(stream[Symbol.asyncIterator]());
    expect(notice).toMatchObject({
      type: "reconnecting",
      reason: new PushError(PushErrorKind.IdleTimeout).message,
    });
  });

  it("treats heartbeat pings as a live connection", async () => {
    server = await wsServer(async (ws) => {
      for (let i = 0; i < 10; i++) {
        await new Promise((resolve) => setTimeout(resolve, 100));
        ws.ping();
      }
      ws.send(FRAME);
    });
    stream = server.client.push({ idleTimeoutMs: 300 });
    await stream.connect();
    // A full second of pings and no data must not look idle.
    expect((await next(stream[Symbol.asyncIterator]())).type).toBe("message");
  });

  it.each([
    ["200 OK", '{"status":false,"code":1002,"message":"","data":null}', "push_disabled"],
    ["200 OK", '{"status":false,"code":4301,"message":"","data":null}', "connection_limit"],
    ["401 Unauthorized", '{"status":false,"code":1103}', "unauthorized"],
    ["403 Forbidden", '{"status":false,"code":1002}', "app_disabled"],
    ["405 Method Not Allowed", "Request method must be `CONNECT`", "handshake"],
  ])("maps a rejected handshake (%s %s)", async (status, body, kind) => {
    server = await wsServer({ reject: [status, body] });
    const err = await server.client
      .push()
      .connect()
      .catch((e: unknown) => e);
    expect(err).toBeInstanceOf(PushError);
    expect((err as PushError).kind).toBe(kind);
    if (kind === "handshake") {
      expect((err as PushError).status).toBe(405);
      expect((err as PushError).body).toBe(body);
    }
  });

  it("reports a failed first connect as a network error", async () => {
    server = await wsServer();
    const { port, client } = server;
    await server.close();
    server = undefined;
    const err = (await client
      .push()
      .connect()
      .catch((e: unknown) => e)) as PushError;
    expect(err).toBeInstanceOf(PushError);
    expect(err.kind).toBe(PushErrorKind.Network);
    expect(err.fatal).toBe(false);
    expect(err.message).toContain("ECONNREFUSED");
    expect(port).toBeGreaterThan(0);
  });

  it("ends the stream on a fatal error during reconnect", async () => {
    fastReconnect();
    // The token is reset while connected: the next handshake is rejected.
    server = await wsServer((ws) => ws.close(), { reject: ["401 Unauthorized", "{}"] });
    stream = server.client.push();
    await stream.connect();
    const events = stream[Symbol.asyncIterator]();
    expect((await next(events)).type).toBe("reconnecting");
    const err = await events.next().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(PushError);
    expect((err as PushError).kind).toBe(PushErrorKind.Unauthorized);
    expect(await events.next()).toEqual({ done: true, value: undefined });
  });

  it("close() ends iteration and closes the connection", async () => {
    let closed!: Promise<unknown>;
    server = await wsServer((ws) => {
      closed = once(ws, "close");
    });
    stream = server.client.push();
    await stream.connect();
    const events = stream[Symbol.asyncIterator]();
    const pending = events.next();
    await stream.close();
    expect(await pending).toEqual({ done: true, value: undefined });
    await closed;
  });

  it("breaking out of the loop closes the connection", async () => {
    let closed!: Promise<unknown>;
    server = await wsServer((ws) => {
      closed = once(ws, "close");
      ws.send(FRAME);
    });
    stream = server.client.push();
    await stream.connect();
    for await (const event of stream) {
      expect(event.type).toBe("message");
      break;
    }
    expect(stream.closed).toBe(true);
    await closed;
  });

  it("closing while waiting to reconnect ends iteration", async () => {
    server = await wsServer((ws) => ws.close());
    vi.spyOn(internals, "reconnectDelayMs").mockReturnValue(60_000);
    stream = server.client.push();
    await stream.connect();
    const events = stream[Symbol.asyncIterator]();
    expect((await next(events)).type).toBe("reconnecting");
    const pending = events.next();
    await stream.close();
    expect(await pending).toEqual({ done: true, value: undefined });
  });

  it("must connect before iterating, and iterates only once", async () => {
    const client = new Client({ token: TOKEN });
    const fresh = client.push();
    await expect(fresh[Symbol.asyncIterator]().next()).rejects.toThrow(/connect/);
    expect(() => fresh[Symbol.asyncIterator]()).toThrow(/once/);
  });

  it("applies back-pressure but keeps every frame in order", async () => {
    const count = 200;
    server = await wsServer((ws) => {
      for (let i = 0; i < count; i++) {
        ws.send(
          JSON.stringify({
            im: [{ message_id: String(i + 1), channel_id: "1", user_id: "7", channel_type: 0 }],
          }),
        );
      }
    });
    stream = server.client.push();
    await stream.connect();
    const seen: string[] = [];
    for await (const event of stream) {
      if (event.type === "message") seen.push(event.messageId);
      if (seen.length === 1) await new Promise((resolve) => setTimeout(resolve, 100));
      if (seen.length === count) break;
    }
    expect(seen).toEqual(Array.from({ length: count }, (_, i) => String(i + 1)));
  });
});
