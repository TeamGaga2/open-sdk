/**
 * Push connection: the platform pushes messages and events to the bot over a long-lived
 * connection.
 *
 * The SDK handles the handshake, heartbeat replies, and automatic reconnects. You only read
 * events in order:
 *
 * ```ts
 * const stream = client.push();
 * await stream.connect();
 * for await (const event of stream) {
 *   switch (event.type) {
 *     case "message":
 *       console.log(event.content);
 *       break;
 *     case "reconnecting":
 *       console.log(`disconnected (${event.reason}), reconnect #${event.attempt}`);
 *       break;
 *   }
 * }
 * ```
 *
 * Limits to know about:
 *
 * - **Content produced while you are offline is queued.** The platform keeps a queue of at most
 *   10000 items per bot. Content created while you are disconnected is delivered all at once
 *   after reconnect, so right after connecting you may receive a batch of old events.
 * - **At most once.** An item is deleted from the queue when it is taken out. There is no
 *   sequence number and no acknowledgement, so it is lost if the program crashes before it is
 *   handled.
 * - **One bot should keep only one push connection at a time.** A new connection takes over the
 *   old one, and the server then closes the old connection. Multiple instances of the same bot
 *   kick each other off.
 * - **Consume promptly.** Frames are read as you iterate. If you read too slowly, the server
 *   treats you as a slow client and disconnects. Do not `await` slow work inside the loop.
 *
 * @module
 */

import { setTimeout as sleep } from "node:timers/promises";
import WebSocket from "ws";
import type { Config } from "./config.js";
import { truncateBody } from "./errors.js";
import type { ChannelId, CommunityId, MessageId, UserId } from "./ids.js";
import { parseJson, stringifyJson } from "./json.js";
import { type Attachment, parseAttachment } from "./models.js";
import {
  asArray,
  asObject,
  boolValue,
  flexIntValue,
  idValue,
  intValue,
  isObject,
  type JsonObject,
  optional,
  optionalId,
  ParseError,
  required,
  strValue,
} from "./parse.js";

/** Milliseconds with no data before the connection is treated as dead. The server sends a heartbeat every 30 seconds. */
export const DEFAULT_IDLE_TIMEOUT_MS = 90_000;
/** Upper bound on the reconnect delay, in milliseconds. */
export const MAX_RECONNECT_DELAY_MS = 60_000;
/** Upper bound on the number of items fetched in one pull. */
export const MAX_BATCH_LIMIT = 500;

// Service codes seen during the handshake.
const CODE_NOT_FOUND = 1002;
const CODE_TOKEN_ERROR = 1103;
const CODE_APP_DISABLED = 4003;
const CODE_WS_LIMIT = 4301;

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

/** Profile of the message sender. */
export interface Author {
  /** Community nickname. */
  readonly nickname?: string | undefined;
  /** Username. */
  readonly username?: string | undefined;
  /** Avatar. */
  readonly avatar?: string | undefined;
  /** Whether this is a bot. */
  readonly bot?: boolean | undefined;
}

/**
 * A message a user sent in a channel.
 *
 * In a community channel, only messages that mention the bot are pushed by default. To receive
 * every message, set `privacy_mode` to 1 in the developer console (the server's meaning is the
 * opposite of the field name). Messages the bot sends itself are not pushed.
 */
export interface PushMessage {
  readonly type: "message";
  /** Message ID. */
  readonly messageId: MessageId;
  /** The channel it is in. */
  readonly channelId: ChannelId;
  /** Channel type. Compare with {@link ChannelType}. */
  readonly channelType: number;
  /** The sender. */
  readonly userId: UserId;
  /** The community it is in. `undefined` for a direct message. */
  readonly communityId?: CommunityId | undefined;
  /** The sender's profile. */
  readonly author?: Author | undefined;
  /** The body. */
  readonly content?: string | undefined;
  /** The nonce supplied by the sender. */
  readonly nonce?: bigint | undefined;
  /** The raw JSON string of the attachments. Parse it with {@link PushMessage.attachments}. */
  readonly attachmentsJson?: string | undefined;
  /** When it was sent. */
  readonly createdAt?: string | undefined;
  /**
   * Parse the attachments. Returns an empty array when there are none.
   *
   * @throws {Error} The attachment JSON is malformed.
   */
  attachments(): Attachment[];
}

/** Fields shared by events, plus the payload they carry. */
export interface EventPayload {
  /** Community. */
  readonly communityId?: CommunityId | undefined;
  /** Channel. */
  readonly channelId?: ChannelId | undefined;
  /** The user who triggered the event. */
  readonly userId?: UserId | undefined;
  /** The related message. */
  readonly messageId?: MessageId | undefined;
  /** Event time (Unix seconds). */
  readonly createdAt?: number | undefined;
  /**
   * Data carried by the event. The shape depends on the event kind. Integers outside the safe
   * range arrive as `bigint`.
   */
  readonly data: unknown;
}

/**
 * A reaction. Pushed only when a user reacts to **a message the bot itself sent**.
 *
 * `data` contains `name` (the emoji name, such as `thumbs_up`) and `enable` (`true` to add,
 * `false` to remove).
 */
export interface ReactionEvent extends EventPayload {
  readonly type: "reaction";
}

/**
 * A member joined the community.
 *
 * `data` contains `event_id`, `joined_at`, and `join_method` (`invite_code` /
 * `exclusive_invite_code` / `direct` / `create` / `bot`). A join via invite code also includes
 * `inviter` and `code`.
 */
export interface MemberJoinEvent extends EventPayload {
  readonly type: "memberJoin";
}

/**
 * A member left the community (they left, or they were removed).
 *
 * `data` contains `event_id` and `left_at`. A removal also includes `executor`.
 */
export interface MemberLeaveEvent extends EventPayload {
  readonly type: "memberLeave";
}

/** A message was deleted. */
export interface MessageDeleteEvent extends EventPayload {
  readonly type: "messageDelete";
}

/**
 * A user ran a slash command.
 *
 * `data` contains `app_id`, `channel_id`, and the command payload `data` (`command_id`,
 * options, and so on). The server does not fill `community_id` today, so `communityId` is
 * always `undefined`.
 */
export interface InteractionCreateEvent extends EventPayload {
  readonly type: "interactionCreate";
}

/** A user callback. */
export interface CallbackEvent extends EventPayload {
  readonly type: "callback";
}

/**
 * Content the SDK does not recognize, handed to you as-is.
 *
 * The server currently rewrites event names it does not recognize to `"Unknown"`, so `action`
 * here often does not contain the original event name. The event data is only in `rawJson`.
 */
export interface UnknownEvent {
  readonly type: "unknown";
  /** The event name. An unparseable message uses `"im"`; an unparseable frame `"frame"`. */
  readonly action: string;
  /** The raw JSON. */
  readonly rawJson: string;
}

/**
 * The connection dropped and will reconnect for the `attempt`-th time after `delayMs`.
 *
 * Messages and events the platform produces while disconnected stay in the platform queue (at
 * most 10000 items) and are delivered after reconnect.
 */
export interface ReconnectingEvent {
  readonly type: "reconnecting";
  /** Which attempt this is, starting at 1. */
  readonly attempt: number;
  /** Milliseconds to wait before this reconnect. */
  readonly delayMs: number;
  /** Why the connection dropped, or why the previous reconnect failed. */
  readonly reason: string;
}

/** Reconnected successfully. */
export interface ReconnectedEvent {
  readonly type: "reconnected";
}

/**
 * One item from the push connection: a message, an event, or a connection-state change.
 *
 * New kinds may be added later. Keep a `default:` branch when you switch on `type`.
 */
export type PushEvent =
  | PushMessage
  | ReactionEvent
  | MemberJoinEvent
  | MemberLeaveEvent
  | MessageDeleteEvent
  | InteractionCreateEvent
  | CallbackEvent
  | UnknownEvent
  | ReconnectingEvent
  | ReconnectedEvent;

const EVENT_TYPES: Readonly<Record<string, EventPayloadType>> = {
  Reaction: "reaction",
  Join: "memberJoin",
  Leave: "memberLeave",
  DeleteMessage: "messageDelete",
  InteractionCreate: "interactionCreate",
  Callback: "callback",
};
type EventPayloadType =
  | "reaction"
  | "memberJoin"
  | "memberLeave"
  | "messageDelete"
  | "interactionCreate"
  | "callback";

function unknown(action: string, raw: unknown): UnknownEvent {
  return { type: "unknown", action, rawJson: stringifyJson(raw) };
}

function parseAttachmentsJson(raw: string | undefined): Attachment[] {
  const text = (raw ?? "").trim();
  if (text === "" || text === "null") return [];
  return asArray(parseJson(text), "attachments").map(parseAttachment);
}

function parseMessage(raw: unknown): PushMessage {
  const d = asObject(raw, "message");
  const authorRaw = d.author;
  let author: Author | undefined;
  if (authorRaw !== undefined && authorRaw !== null) {
    const a = asObject(authorRaw, "author");
    author = {
      nickname: optional(a, "nickname", strValue),
      username: optional(a, "username", strValue),
      avatar: optional(a, "avatar", strValue),
      bot: optional(a, "bot", boolValue),
    };
  }
  const attachmentsJson = optional(d, "attachments", strValue);
  return {
    type: "message",
    messageId: required(d, "message_id", idValue<MessageId>),
    channelId: required(d, "channel_id", idValue<ChannelId>),
    channelType: required(d, "channel_type", intValue),
    userId: required(d, "user_id", idValue<UserId>),
    communityId: optionalId<CommunityId>(d, "community_id"),
    author,
    content: optional(d, "content", strValue),
    nonce: optional(d, "nonce", flexIntValue),
    attachmentsJson,
    createdAt: optional(d, "created_at", strValue),
    attachments: () => parseAttachmentsJson(attachmentsJson),
  };
}

function parseEvent(raw: unknown): PushEvent {
  const action = isObject(raw) && typeof raw.action === "string" ? raw.action : "";
  const type = Object.hasOwn(EVENT_TYPES, action) ? EVENT_TYPES[action] : undefined;
  if (type === undefined || !isObject(raw)) return unknown(action, raw);
  try {
    const createdAt = optional(raw, "created_at", flexIntValue);
    return {
      type,
      communityId: optionalId<CommunityId>(raw, "community_id"),
      channelId: optionalId<ChannelId>(raw, "channel_id"),
      userId: optionalId<UserId>(raw, "user_id"),
      messageId: optionalId<MessageId>(raw, "message_id"),
      createdAt: createdAt === undefined ? undefined : Number(createdAt),
      data: raw.data,
    };
  } catch (err) {
    if (err instanceof ParseError) return unknown(action, raw);
    throw err;
  }
}

/**
 * Split one push frame into items.
 *
 * `im` holds messages and `event` holds events; both can appear together. A single item that
 * fails to parse becomes an `unknown` event and does not affect the others.
 */
export function parseFrame(text: string): PushEvent[] {
  let messages: unknown[];
  let events: unknown[];
  try {
    const frame = parseJson(text);
    if (!isObject(frame)) throw new ParseError("frame is not an object");
    const im = (frame as JsonObject).im ?? [];
    const ev = (frame as JsonObject).event ?? [];
    if (!Array.isArray(im) || !Array.isArray(ev))
      throw new ParseError("frame fields are not arrays");
    messages = im;
    events = ev;
  } catch {
    return [{ type: "unknown", action: "frame", rawJson: text }];
  }
  const items: PushEvent[] = [];
  for (const raw of messages) {
    try {
      items.push(parseMessage(raw));
    } catch (err) {
      if (!(err instanceof ParseError)) throw err;
      items.push(unknown("im", raw));
    }
  }
  for (const raw of events) items.push(parseEvent(raw));
  return items;
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/** Why a push connection failed. */
export const PushErrorKind = {
  /** The Bot Token is invalid. The SDK does not reconnect. */
  Unauthorized: "unauthorized",
  /** The app has been disabled. The SDK does not reconnect. */
  AppDisabled: "app_disabled",
  /** Push is not enabled in this environment. The SDK does not reconnect. */
  PushDisabled: "push_disabled",
  /** The server connection limit is full. The SDK waits and then reconnects. */
  ConnectionLimit: "connection_limit",
  /** Rate limited. The SDK waits and then reconnects. */
  RateLimited: "rate_limited",
  /** The handshake was rejected. 4xx (except 408 and 429) does not reconnect; the rest do. */
  Handshake: "handshake",
  /** The service URL could not be turned into a push URL. */
  InvalidUrl: "invalid_url",
  /** No data arrived within the idle timeout. The SDK reconnects. */
  IdleTimeout: "idle_timeout",
  /**
   * The server closed the connection, for example because a new connection for the same bot
   * took over. The SDK reconnects.
   */
  Closed: "closed",
  /** A network error. The SDK reconnects. */
  Network: "network",
} as const;
export type PushErrorKind = (typeof PushErrorKind)[keyof typeof PushErrorKind];

const PUSH_MESSAGES: Partial<Record<PushErrorKind, string>> = {
  unauthorized: "bot token was rejected",
  app_disabled: "the app behind this bot is disabled",
  push_disabled: "push is not enabled on this server",
  connection_limit: "the server has reached its connection limit",
  rate_limited: "rate limited",
  idle_timeout: "no data received within the idle timeout",
  closed: "connection closed by server",
};

/** An error from the push connection. */
export class PushError extends Error {
  override name = "PushError";
  /** Why it failed. */
  readonly kind: PushErrorKind;
  /** The HTTP status of a rejected handshake. */
  readonly status: number | undefined;
  /** The response body of a rejected handshake, truncated to 1 KiB. */
  readonly body: string;

  constructor(
    kind: PushErrorKind,
    detail = "",
    options: { status?: number | undefined; body?: string | undefined; cause?: unknown } = {},
  ) {
    let text: string;
    if (kind === PushErrorKind.Handshake)
      text = `handshake rejected with http status ${options.status}`;
    else if (kind === PushErrorKind.InvalidUrl) text = `invalid push url: ${detail}`;
    else if (kind === PushErrorKind.Network)
      text = detail ? `network error: ${detail}` : "network error";
    else text = PUSH_MESSAGES[kind] ?? kind;
    super(text, options.cause === undefined ? undefined : { cause: options.cause });
    this.kind = kind;
    this.status = options.status;
    this.body = options.body ?? "";
  }

  /** Whether this error is unrecoverable. Unrecoverable errors do not trigger a reconnect. */
  get fatal(): boolean {
    switch (this.kind) {
      case PushErrorKind.Unauthorized:
      case PushErrorKind.AppDisabled:
      case PushErrorKind.PushDisabled:
      case PushErrorKind.InvalidUrl:
        return true;
      case PushErrorKind.Handshake:
        return (
          this.status !== undefined &&
          this.status >= 400 &&
          this.status < 500 &&
          this.status !== 408 &&
          this.status !== 429
        );
      default:
        return false;
    }
  }
}

/**
 * On a failed handshake, the platform reports the reason as an HTTP status, or as HTTP 200 plus
 * a service envelope.
 *
 * @internal
 */
export function handshakeError(status: number, body: Uint8Array): PushError {
  if (status === 401) return new PushError(PushErrorKind.Unauthorized);
  if (status === 403) return new PushError(PushErrorKind.AppDisabled);
  if (status === 429) return new PushError(PushErrorKind.RateLimited);
  let code: unknown;
  try {
    const envelope = parseJson(new TextDecoder().decode(body));
    if (isObject(envelope)) code = envelope.code;
  } catch {
    // not an envelope
  }
  if (code === CODE_TOKEN_ERROR) return new PushError(PushErrorKind.Unauthorized);
  if (code === CODE_APP_DISABLED) return new PushError(PushErrorKind.AppDisabled);
  if (code === CODE_NOT_FOUND) return new PushError(PushErrorKind.PushDisabled);
  if (code === CODE_WS_LIMIT) return new PushError(PushErrorKind.ConnectionLimit);
  return new PushError(PushErrorKind.Handshake, "", { status, body: truncateBody(body) });
}

/**
 * Delay before reconnect attempt `attempt`: 1s, 2s, 4s, and so on, capped at 60s, plus up to
 * 25% jitter. In milliseconds.
 */
export function reconnectDelayMs(attempt: number): number {
  const base = Math.min(1000 * 2 ** Math.min(Math.max(attempt - 1, 0), 6), MAX_RECONNECT_DELAY_MS);
  return Math.min(base * (1 + Math.random() / 4), MAX_RECONNECT_DELAY_MS);
}

/** Seams the tests replace. @internal */
export const internals = { reconnectDelayMs };

// ---------------------------------------------------------------------------
// Connection
// ---------------------------------------------------------------------------

/** Which content to receive. */
export const PushFilter = {
  /** Messages and events (the default). */
  All: "all",
  /** Messages only. */
  Messages: "im",
  /** Events only. */
  Events: "event",
} as const;
export type PushFilter = (typeof PushFilter)[keyof typeof PushFilter];

/** Options for {@link Client.push}. */
export interface PushOptions {
  /** Which content to receive. Defaults to messages and events. */
  filter?: PushFilter | undefined;
  /**
   * How many items the server pulls at once, from 1 to {@link MAX_BATCH_LIMIT}. The server
   * decides if unset.
   */
  batchLimit?: number | undefined;
  /**
   * Milliseconds with no data before the connection is treated as dead and reconnected.
   * Defaults to {@link DEFAULT_IDLE_TIMEOUT_MS}.
   */
  idleTimeoutMs?: number | undefined;
}

interface Target {
  url: string;
  headers: Record<string, string>;
  openTimeoutMs: number;
  idleTimeoutMs: number;
}

/** Thrown inside the stream when the caller closes it. */
const CLOSED_BY_CALLER = Symbol("closed by caller");

function frameText(data: WebSocket.RawData): string {
  if (Array.isArray(data)) return Buffer.concat(data).toString("utf8");
  if (data instanceof ArrayBuffer) return Buffer.from(data).toString("utf8");
  return data.toString("utf8");
}

function describe(err: unknown): string {
  if (err instanceof Error) {
    const code = (err as { code?: unknown }).code;
    return (typeof code === "string" ? `${code} ` : "") + (err.message || err.name);
  }
  return String(err);
}

/** One open WebSocket, with a frame queue the stream reads from. */
class Connection {
  readonly #ws: WebSocket;
  readonly #queue: string[] = [];
  #failure: PushError | undefined;
  #wake: (() => void) | undefined;
  #paused = false;
  /** When the last frame of any kind arrived, heartbeat pings included. */
  #lastFrameAt = performance.now();

  constructor(ws: WebSocket) {
    this.#ws = ws;
    ws.on("message", (data) => {
      this.#lastFrameAt = performance.now();
      this.#queue.push(frameText(data));
      // Stop reading from the socket until the consumer catches up, so a slow consumer applies
      // back-pressure instead of buffering without bound.
      if (!this.#paused) {
        this.#paused = true;
        ws.pause();
      }
      this.#notify();
    });
    // The server's heartbeat is a ping. The idle timeout must count pings too, or a quiet but
    // healthy connection looks dead. `ws` answers pings with a pong on its own.
    ws.on("ping", () => {
      this.#lastFrameAt = performance.now();
    });
    ws.on("pong", () => {
      this.#lastFrameAt = performance.now();
    });
    ws.on("error", (err) => {
      this.#failure ??= new PushError(PushErrorKind.Network, describe(err), { cause: err });
      this.#notify();
    });
    ws.on("close", () => {
      this.#failure ??= new PushError(PushErrorKind.Closed);
      this.#notify();
    });
  }

  #notify(): void {
    const wake = this.#wake;
    this.#wake = undefined;
    wake?.();
  }

  /** Read the next data frame. Throws {@link PushError} when the connection is lost. */
  async recv(idleTimeoutMs: number, signal: AbortSignal): Promise<string> {
    for (;;) {
      if (signal.aborted) throw CLOSED_BY_CALLER;
      const next = this.#queue.shift();
      if (next !== undefined) return next;
      if (this.#failure) throw this.#failure;
      if (this.#paused) {
        this.#paused = false;
        // Time spent paused was the consumer's, not the server's.
        this.#lastFrameAt = performance.now();
        this.#ws.resume();
      }
      const remaining = this.#lastFrameAt + idleTimeoutMs - performance.now();
      if (remaining <= 0) throw new PushError(PushErrorKind.IdleTimeout);
      await new Promise<void>((resolve) => {
        const timer = setTimeout(done, remaining);
        const onAbort = () => done();
        signal.addEventListener("abort", onAbort, { once: true });
        this.#wake = done;
        function done() {
          clearTimeout(timer);
          signal.removeEventListener("abort", onAbort);
          resolve();
        }
      });
      // Loop: a frame or a ping may have arrived meanwhile; recheck the queue and the deadline.
    }
  }

  close(): void {
    const ws = this.#ws;
    if (ws.readyState === WebSocket.CLOSED) return;
    if (ws.readyState === WebSocket.OPEN) {
      // A paused socket would never read the server's close reply.
      if (this.#paused) ws.resume();
      ws.close(1000);
      // Do not wait forever for the server's close frame.
      setTimeout(() => ws.terminate(), 1000).unref();
    } else {
      ws.terminate();
    }
  }
}

function open(target: Target): Promise<Connection> {
  return new Promise((resolve, reject) => {
    let settled = false;
    const settle = (result: Connection | PushError) => {
      if (settled) return;
      settled = true;
      if (result instanceof PushError) reject(result);
      else resolve(result);
    };

    let ws: WebSocket;
    try {
      ws = new WebSocket(target.url, {
        headers: target.headers,
        handshakeTimeout: target.openTimeoutMs,
        perMessageDeflate: true,
        autoPong: true,
      });
    } catch (err) {
      settle(new PushError(PushErrorKind.InvalidUrl, describe(err)));
      return;
    }

    ws.on("error", (err) => {
      const timedOut = /handshake has timed out/i.test(err.message);
      settle(
        new PushError(PushErrorKind.Network, timedOut ? "handshake timed out" : describe(err), {
          cause: err,
        }),
      );
    });
    ws.once("unexpected-response", (_request, response) => {
      const chunks: Buffer[] = [];
      let size = 0;
      const finish = () => {
        settle(handshakeError(response.statusCode ?? 0, Buffer.concat(chunks)));
        ws.terminate();
      };
      response.on("data", (chunk: Buffer) => {
        // Keep a little more than the 1 KiB that ends up in the error.
        if (size < 4096) chunks.push(chunk);
        size += chunk.length;
      });
      response.once("end", finish);
      response.once("error", finish);
      response.once("aborted", finish);
    });
    ws.once("open", () => {
      // Register the listeners now, before any frame is emitted.
      const connection = new Connection(ws);
      if (settled) connection.close();
      else settle(connection);
    });
  });
}

/**
 * A push connection.
 *
 * Open it with {@link PushStream.connect}; a failure on the first connect throws
 * {@link PushError} right away. Then iterate it once with `for await`. Later disconnects are
 * reconnected automatically, and you are told with `reconnecting` / `reconnected` events around
 * each attempt. Only an unrecoverable case (invalid token, disabled app, or push not enabled on
 * the platform) throws {@link PushError} from the iteration and ends it.
 *
 * Call {@link PushStream.close} to stop: the iteration then ends. Leaving the `for await` loop
 * early (with `break`, `return`, or an exception) closes the connection too. The stream also
 * supports `await using`.
 *
 * Create it with {@link Client.push}.
 */
export class PushStream implements AsyncIterable<PushEvent> {
  /** The push URL, without credentials. */
  readonly url: string;
  readonly #target: Target;
  readonly #stop = new AbortController();
  readonly #logger: Config["logger"];
  #connection: Connection | undefined;
  #iterating = false;

  /** @internal Use {@link Client.push}. */
  constructor(config: Config, options: PushOptions, userAgent: string) {
    const base = config.baseUrl;
    const wsBase = base.startsWith("https://")
      ? `wss://${base.slice("https://".length)}`
      : `ws://${base.slice("http://".length)}`;
    const query: string[] = [];
    const filter = options.filter ?? PushFilter.All;
    if (filter !== PushFilter.All) query.push(`filter=${filter}`);
    if (options.batchLimit !== undefined) {
      const limit = Math.min(Math.max(Math.trunc(options.batchLimit), 1), MAX_BATCH_LIMIT);
      query.push(`limit=${limit}`);
    }
    this.url = `${wsBase}/bot/ws${query.length > 0 ? `?${query.join("&")}` : ""}`;
    this.#logger = config.logger;
    this.#target = {
      url: this.url,
      headers: { Authorization: config.token.authorization(), "User-Agent": userAgent },
      // The handshake adds one more TLS and upgrade round trip than a normal request, so leave
      // extra room.
      openTimeoutMs: config.connectTimeoutMs + config.timeoutMs,
      idleTimeoutMs: options.idleTimeoutMs ?? DEFAULT_IDLE_TIMEOUT_MS,
    };
  }

  /** Whether {@link PushStream.close} has been called. */
  get closed(): boolean {
    return this.#stop.signal.aborted;
  }

  /**
   * Open the connection.
   *
   * @throws {PushError} The first connect failed.
   */
  async connect(): Promise<void> {
    if (this.closed) throw new Error("this PushStream has been closed");
    if (this.#connection === undefined) {
      const connection = await open(this.#target);
      if (this.closed) connection.close();
      else this.#connection = connection;
    }
  }

  /** Close the connection. A running `for await` loop ends. */
  async close(): Promise<void> {
    this.#stop.abort();
    const connection = this.#connection;
    this.#connection = undefined;
    connection?.close();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  [Symbol.asyncIterator](): AsyncIterator<PushEvent> {
    if (this.#iterating) throw new Error("a PushStream can only be iterated once");
    this.#iterating = true;
    return this.#run();
  }

  toString(): string {
    return `PushStream(url=${JSON.stringify(this.url)})`;
  }

  [Symbol.for("nodejs.util.inspect.custom")](): string {
    return this.toString();
  }

  async *#run(): AsyncGenerator<PushEvent, void, undefined> {
    const signal = this.#stop.signal;
    if (signal.aborted) return;
    if (this.#connection === undefined) {
      throw new Error("call `await stream.connect()` before iterating a PushStream");
    }
    try {
      while (!signal.aborted) {
        const connection = this.#connection;
        if (connection === undefined) return;
        let cause: PushError;
        try {
          for (;;) {
            const text = await connection.recv(this.#target.idleTimeoutMs, signal);
            yield* parseFrame(text);
          }
        } catch (err) {
          if (err === CLOSED_BY_CALLER || signal.aborted) return;
          if (!(err instanceof PushError)) throw err;
          cause = err;
        }
        this.#logger.warn(`teamgaga push connection lost: ${cause.message}`);
        connection.close();
        this.#connection = undefined;

        for (let attempt = 1; ; attempt++) {
          const delayMs = internals.reconnectDelayMs(attempt);
          yield { type: "reconnecting", attempt, delayMs, reason: cause.message };
          try {
            await sleep(delayMs, undefined, { signal });
          } catch {
            return; // closed while waiting
          }
          try {
            const next = await open(this.#target);
            if (signal.aborted) {
              next.close();
              return;
            }
            this.#connection = next;
            break;
          } catch (err) {
            if (!(err instanceof PushError)) throw err;
            if (err.fatal) throw err;
            cause = err;
          }
        }
        yield { type: "reconnected" };
      }
    } finally {
      await this.close();
    }
  }
}
