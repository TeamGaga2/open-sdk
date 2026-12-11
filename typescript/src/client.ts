/**
 * The client: the HTTP call core and one method per Bot API.
 *
 * @module
 */

import { Config, type ConfigOptions } from "./config.js";
import {
  AppDisabledError,
  BuildError,
  DecodeError,
  HttpStatusError,
  ImageError,
  ImageErrorKind,
  NetworkError,
  RateLimitedError,
  RequestTimeoutError,
  ServiceError,
  ServiceErrorKind,
  truncateBody,
  UnauthorizedError,
} from "./errors.js";
import type { ChannelId, IdLike, MessageId, UserId } from "./ids.js";
import { attachmentFromImageBytes, MAX_IMAGE_BYTES, sniff } from "./imaging.js";
import { parseJson, stringifyJson } from "./json.js";
import {
  type Attachment,
  attachmentToJson,
  type BatchSendResult,
  type Bot,
  type Channel,
  type ChannelMessage,
  type Command,
  type Community,
  type CreatedChannel,
  type CreatedPost,
  commandToJson,
  type InviteCodeStatus,
  parseBot,
  parseChannel,
  parseChannelMessage,
  parseCommunity,
  parseCreatedPost,
  parseInviteCodeStatus,
  parseRole,
  parseTopic,
  parseUploadedImage,
  parseUser,
  type Role,
  type SentMessage,
  type Topic,
  type UploadedImage,
  type User,
  type UserCard,
  userCardToJson,
  validateCommand,
} from "./models.js";
import {
  asArray,
  asObject,
  idValue,
  intValue,
  isObject,
  ParseError,
  required,
  U64_MAX,
} from "./parse.js";
import { type PushOptions, PushStream } from "./push.js";
import { VERSION } from "./version.js";

/** User-Agent sent on every request. The gateway WAF returns 403 for requests with no UA. */
export const USER_AGENT = `teamgaga-bot-typescript/${VERSION}`;

/** Maximum body length of a normal message or an edit, in characters. */
export const MAX_CONTENT_CHARS = 5_000;
/** Maximum length of Markdown source, in characters. */
export const MAX_MARKDOWN_CHARS = 6_000;
/** The most channels one batch send handles. Anything beyond that is counted as a failure. */
export const MAX_BATCH_CHANNELS = 10;
/** The most message slots that can be set in one call. */
export const MAX_MESSAGE_SLOTS = 3;
/** The most commands one bot can install. */
export const MAX_COMMANDS = 25;
/** Maximum page size for a role member list. */
export const MAX_ROLE_MEMBERS_PAGE = 50;

const CHANNEL_NAME_MAX = 100;
const CHANNEL_LINK_MAX = 1024;
/** Upper bound on a mute: 10 years. The server stores now + duration as i32. */
const MAX_MUTE_SECS = 10 * 365 * 24 * 3600;
const I64_MIN = -(1n << 63n);
const I64_MAX = (1n << 63n) - 1n;

const CODE_TOKEN_ERROR = 1103;
const CODE_APP_DISABLED = 4003;

type ErrorTable = Readonly<Record<number, ServiceErrorKind>>;
const K = ServiceErrorKind;
const NO_ERRORS: ErrorTable = {};

/** A `fetch`-compatible function. */
export type FetchLike = (input: string, init: RequestInit) => Promise<Response>;

/** Options for {@link Client}. */
export interface ClientOptions extends ConfigOptions {
  /**
   * A custom `fetch`, for example to route through a proxy or to mock the server in tests.
   * Defaults to the global `fetch`.
   */
  fetch?: FetchLike | undefined;
}

// ---------------------------------------------------------------------------
// Argument helpers
// ---------------------------------------------------------------------------

/** Validate an ID argument and return it in the string form the server expects. */
function id(value: unknown, field: string): string {
  let number: bigint;
  if (typeof value === "bigint") {
    number = value;
  } else if (typeof value === "number") {
    if (!Number.isInteger(value)) throw new BuildError(field, "must be an integer id");
    if (!Number.isSafeInteger(value)) {
      throw new BuildError(
        field,
        "is beyond the safe integer range; pass it as a string or bigint",
      );
    }
    number = BigInt(value);
  } else if (typeof value === "string" && /^\d+$/.test(value)) {
    number = BigInt(value);
  } else {
    throw new BuildError(field, "must be an integer id");
  }
  if (number < 0n || number > U64_MAX) throw new BuildError(field, "is out of range");
  return number.toString();
}

function optId(value: unknown, field: string): string | undefined {
  return value === undefined || value === null ? undefined : id(value, field);
}

function ids(values: unknown, field: string): string[] {
  if (typeof values === "string" || values === null || typeof values !== "object") {
    throw new BuildError(field, "must be a list of ids");
  }
  if (!(Symbol.iterator in values)) throw new BuildError(field, "must be a list of ids");
  return Array.from(values as Iterable<unknown>, (value) => id(value, field));
}

/** Length in Unicode code points, the way the server counts characters. */
function charCount(text: string): number {
  let count = 0;
  for (const _ of text) count++;
  return count;
}

function checkLength(field: string, text: unknown, limit: number): asserts text is string {
  if (typeof text !== "string") throw new BuildError(field, "must be a string");
  const length = charCount(text);
  if (length > limit) {
    throw new BuildError(field, `${length} characters exceeds the limit of ${limit}`);
  }
}

function checkLink(link: unknown): string {
  if (typeof link !== "string") throw new BuildError("link", "must be a string");
  const trimmed = link.trim();
  const length = charCount(trimmed);
  if (length < 1 || length > CHANNEL_LINK_MAX) {
    throw new BuildError("link", "must be 1-1024 characters");
  }
  if (!trimmed.startsWith("https://") && !trimmed.startsWith("teamgaga://")) {
    throw new BuildError("link", "must start with https:// or teamgaga://");
  }
  return trimmed;
}

/**
 * Slot format: an alphanumeric prefix, `_`, and a number. The prefix is limited to ASCII letters
 * and digits so special characters are not sent.
 */
function validSlot(slot: unknown): boolean {
  if (typeof slot !== "string") return false;
  const match = /^([A-Za-z0-9]+)_(\d+)$/.exec(slot);
  return match !== null && BigInt(match[2] as string) <= 2n ** 31n - 1n;
}

function validInviteCode(code: unknown): code is string {
  return typeof code === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(code);
}

function nonceValue(nonce: unknown): string {
  let number: bigint;
  if (typeof nonce === "bigint") number = nonce;
  else if (typeof nonce === "number" && Number.isSafeInteger(nonce)) number = BigInt(nonce);
  else if (typeof nonce === "string" && /^-?\d+$/.test(nonce)) number = BigInt(nonce);
  else throw new BuildError("nonce", "must be an integer");
  if (number < I64_MIN || number > I64_MAX) throw new BuildError("nonce", "is out of range");
  return number.toString();
}

function requireData(data: unknown): unknown {
  if (data === undefined || data === null) {
    throw new ParseError("response is missing the `data` field");
  }
  return data;
}

function listOf<T>(convert: (value: unknown) => T): (data: unknown) => T[] {
  return (data) => (data === undefined || data === null ? [] : asArray(data, "data").map(convert));
}

const ignore = (_data: unknown): void => undefined;

interface MessageFields {
  content: string;
  attachments?: readonly Attachment[] | undefined;
  ephemeralTo?: Iterable<IdLike> | undefined;
  allowUserReactions?: boolean | undefined;
  reactions?: readonly string[] | undefined;
  messageType?: number | undefined;
}

/** Body fields shared by a normal message and a batch message. */
function messageBody(fields: MessageFields): Record<string, unknown> {
  checkLength("content", fields.content, MAX_CONTENT_CHARS);
  const body: Record<string, unknown> = { content: fields.content };
  if (fields.attachments && fields.attachments.length > 0) {
    body.attachments = fields.attachments.map(attachmentToJson);
  }
  addEphemeral(body, fields.ephemeralTo);
  if (fields.allowUserReactions !== undefined) {
    body.disable_reactions = !fields.allowUserReactions;
  }
  if (fields.reactions && fields.reactions.length > 0) {
    body.reactions = fields.reactions.map((name) => ({ name }));
  }
  if (fields.messageType !== undefined) {
    if (!Number.isInteger(fields.messageType)) {
      throw new BuildError("messageType", "must be an integer");
    }
    body.type = fields.messageType;
  }
  return body;
}

function addEphemeral(body: Record<string, unknown>, ephemeralTo: unknown): void {
  if (ephemeralTo === undefined) return;
  const users = ids(ephemeralTo, "ephemeralTo");
  if (users.length === 0) throw new BuildError("ephemeralTo", "needs at least one user");
  body.ephemeral = true;
  body.user_ids = users;
}

// ---------------------------------------------------------------------------
// Argument types
// ---------------------------------------------------------------------------

/** Arguments of {@link Client.sendMessage}. */
export interface SendMessageArgs {
  /** Destination channel. */
  channelId: IdLike;
  /**
   * Body, at most {@link MAX_CONTENT_CHARS} characters. Rich text and card messages are a JSON
   * string.
   */
  content: string;
  /** Attachments. */
  attachments?: readonly Attachment[] | undefined;
  /** Send it as an ephemeral message that only these users can see. */
  ephemeralTo?: Iterable<IdLike> | undefined;
  /**
   * Whether users may add new reactions to this message. **If unset, the server forbids users
   * from adding reactions.** Pass `true` explicitly when they should be able to.
   */
  allowUserReactions?: boolean | undefined;
  /** Reactions the bot adds after sending. A failed reaction does not fail the send. */
  reactions?: readonly string[] | undefined;
  /** Message type. Defaults to text. See {@link MessageType}. */
  messageType?: number | undefined;
  /** Quote this message. */
  quote?: IdLike | undefined;
  /** A client-defined nonce: a signed 64-bit integer. */
  nonce?: bigint | number | string | undefined;
}

/** Arguments of {@link Client.sendMarkdownMessage}. */
export interface SendMarkdownMessageArgs {
  /** Destination channel. */
  channelId: IdLike;
  /** Markdown source, at most {@link MAX_MARKDOWN_CHARS} characters. */
  content: string;
  /** Title. */
  title?: string | undefined;
  /** Send it as an ephemeral message that only these users can see. */
  ephemeralTo?: Iterable<IdLike> | undefined;
  /** Quote this message. */
  quote?: IdLike | undefined;
  /** A client-defined nonce: a signed 64-bit integer. */
  nonce?: bigint | number | string | undefined;
}

/** Arguments of {@link Client.batchSendMessage}. */
export interface BatchSendMessageArgs
  extends Omit<SendMessageArgs, "channelId" | "quote" | "nonce"> {
  /** Destination channels. */
  channelIds: Iterable<IdLike>;
}

/** Arguments of {@link Client.createPost}. */
export interface CreatePostArgs {
  /** The circle. A circle ID is the ID of a circle channel. */
  circleId: IdLike;
  /** Title. Must not be blank. */
  title: string;
  /** Body. */
  content: string;
  /**
   * Cover image. The cover is not added to the attachments; to show the same image inside the
   * post, also pass it in `attachments`.
   */
  cover: Attachment;
  /** File the post under a topic. See {@link Client.listTopics}. */
  topicId?: IdLike | undefined;
  /** Users to mention. */
  mentions?: Iterable<IdLike> | undefined;
  /** Roles to mention. */
  mentionRoles?: Iterable<IdLike> | undefined;
  /** Attachments. */
  attachments?: readonly Attachment[] | undefined;
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

interface CallOptions<T> {
  parse: (data: unknown) => T;
  query?: Record<string, string | number | undefined> | undefined;
  body?: unknown;
  /** A multipart form, sent instead of a JSON body. */
  form?: FormData | undefined;
  errors?: ErrorTable | undefined;
}

/**
 * TeamGaGa Bot client.
 *
 * **Reuse one `Client` for the whole program.** It is stateless apart from its configuration,
 * and requests share Node's global HTTP connection pool, so it is safe to call from many places
 * at once.
 *
 * Every method returns a promise and takes a single object of named arguments:
 *
 * ```ts
 * const client = new Client({ token: "your-bot-token" });
 * const me = await client.getMe();
 * await client.sendMessage({ channelId: "123", content: `hello from ${me.name}` });
 * ```
 *
 * @throws {ConfigError} The token is empty, or the service URL is not http(s).
 */
export class Client {
  /** The current configuration. */
  readonly config: Config;
  readonly #fetch: FetchLike;

  /**
   * @param options A Bot Token (with or without the `Bot ` prefix), or full options.
   */
  constructor(options: string | ClientOptions) {
    const opts: ClientOptions = typeof options === "string" ? { token: options } : options;
    this.config = new Config(opts);
    this.#fetch = opts.fetch ?? ((input, init) => fetch(input, init));
  }

  /** Create a client from a full configuration. */
  static fromConfig(config: Config, options: { fetch?: FetchLike | undefined } = {}): Client {
    return new Client({
      token: config.token,
      baseUrl: config.baseUrl,
      timeoutMs: config.timeoutMs,
      connectTimeoutMs: config.connectTimeoutMs,
      logger: config.logger,
      fetch: options.fetch,
    });
  }

  /** Create a client from environment variables. See {@link Config.fromEnv}. */
  static fromEnv(options: Omit<ClientOptions, "token" | "baseUrl"> = {}): Client {
    const config = Config.fromEnv(options);
    return Client.fromConfig(config, { fetch: options.fetch });
  }

  toString(): string {
    return `Client(baseUrl=${JSON.stringify(this.config.baseUrl)})`;
  }

  [Symbol.for("nodejs.util.inspect.custom")](): string {
    return this.toString();
  }

  // -- HTTP core ------------------------------------------------------------

  /** Send a Bot API request and parse the `data` field of the envelope. `path` is the part after `/bot`. */
  async #call<T>(
    operation: string,
    method: string,
    path: string,
    options: CallOptions<T>,
  ): Promise<T> {
    const url = new URL(`${this.config.baseUrl}/bot${path}`);
    for (const [key, value] of Object.entries(options.query ?? {})) {
      if (value !== undefined) url.searchParams.set(key, String(value));
    }
    const headers: Record<string, string> = {
      Authorization: this.config.token.authorization(),
      "User-Agent": USER_AGENT,
      Accept: "application/json",
    };
    const init: RequestInit = {
      method,
      headers,
      signal: AbortSignal.timeout(this.config.timeoutMs),
    };
    if (options.body !== undefined) {
      headers["Content-Type"] = "application/json";
      init.body = stringifyJson(options.body);
    } else if (options.form !== undefined) {
      // No Content-Type here: fetch writes the multipart one, with its boundary.
      init.body = options.form;
    }
    this.config.logger.debug?.(`teamgaga request ${method} ${path}`);

    let status: number;
    let content: Uint8Array;
    try {
      const response = await this.#fetch(url.toString(), init);
      status = response.status;
      content = new Uint8Array(await response.arrayBuffer());
    } catch (err) {
      throw transportError(err);
    }
    return parseResponse(operation, status, content, options.parse, options.errors ?? NO_ERRORS);
  }

  // -- Bot and users --------------------------------------------------------

  /** Look up the bot's own profile. `GET /bot/v1/me` */
  getMe(): Promise<Bot> {
    return this.#call("getMe", "GET", "/v1/me", { parse: (d) => parseBot(requireData(d)) });
  }

  /**
   * Look up a user's basic profile. `GET /bot/v1/users/{user_id}`
   *
   * Including a community also returns the community nickname, roles, and join time. When the
   * user does not exist, the server returns service code 1009 (shared with a main-service
   * timeout), which lands in `ServiceError` with `kind` `null`.
   */
  async getUser(args: { userId: IdLike; communityId?: IdLike | undefined }): Promise<User> {
    const uid = id(args.userId, "userId");
    const cid = optId(args.communityId, "communityId");
    return this.#call("getUser", "GET", `/v1/users/${uid}`, {
      parse: (d) => parseUser(requireData(d)),
      query: { community_id: cid },
    });
  }

  /**
   * Set a user card. `POST /bot/v1/users/{user_id}/cards`
   *
   * Each user can have at most 5 cards in each community.
   *
   * Service error kinds: `invalid_card`, `permission_denied` (the bot or the user is not in the
   * community, or the user already has 5 cards).
   */
  async setUserCard(args: {
    /** The user. */
    userId: IdLike;
    /** The community. */
    communityId: IdLike;
    /** The card contents. */
    card: UserCard;
    /** This user's ID on the third-party platform. */
    providerUserId?: string | undefined;
  }): Promise<void> {
    const uid = id(args.userId, "userId");
    const body: Record<string, unknown> = {
      community_id: id(args.communityId, "communityId"),
      data: userCardToJson(args.card),
    };
    if (args.providerUserId !== undefined) body.provider_user_id = args.providerUserId;
    return this.#call("setUserCard", "POST", `/v1/users/${uid}/cards`, {
      parse: ignore,
      body,
      errors: { 1003: K.InvalidCard, 1200: K.PermissionDenied },
    });
  }

  /**
   * Delete a user card. `DELETE /bot/v1/users/{user_id}/cards`
   *
   * Service error kinds: `invalid_request`, `permission_denied` (the bot or the user is not in
   * the community).
   */
  async deleteUserCard(args: { userId: IdLike; communityId: IdLike }): Promise<void> {
    const uid = id(args.userId, "userId");
    return this.#call("deleteUserCard", "DELETE", `/v1/users/${uid}/cards`, {
      parse: ignore,
      query: { community_id: id(args.communityId, "communityId") },
      errors: { 1003: K.InvalidRequest, 1200: K.PermissionDenied },
    });
  }

  // -- Communities and members ----------------------------------------------

  /**
   * Look up basic community information. `GET /bot/v1/communities/{community_id}`
   *
   * When the community does not exist, the server returns a generic failure (service code 0),
   * which lands in `ServiceError` with `kind` `null`.
   */
  async getCommunity(args: { communityId: IdLike }): Promise<Community> {
    const cid = id(args.communityId, "communityId");
    return this.#call("getCommunity", "GET", `/v1/communities/${cid}`, {
      parse: (d) => parseCommunity(requireData(d)),
    });
  }

  /**
   * Look up the community member count. `GET /bot/v1/communities/{community_id}/members/count`
   *
   * A community that does not exist returns 0, not an error.
   */
  async getMemberCount(args: { communityId: IdLike }): Promise<number> {
    const cid = id(args.communityId, "communityId");
    return this.#call("getMemberCount", "GET", `/v1/communities/${cid}/members/count`, {
      parse: (d) => (d === undefined || d === null ? 0 : Math.max(intValue(d), 0)),
    });
  }

  /**
   * Look up the community owner's user ID. `GET /bot/v1/communities/{community_id}/owner`
   *
   * When the community does not exist, the server returns service code 1004 (treated as a
   * database error), which lands in `ServiceError` with `kind` `null`.
   */
  async getCommunityOwner(args: { communityId: IdLike }): Promise<UserId> {
    const cid = id(args.communityId, "communityId");
    return this.#call("getCommunityOwner", "GET", `/v1/communities/${cid}/owner`, {
      parse: (d) => idValue<UserId>(requireData(d)),
    });
  }

  /**
   * Community member list, one page at a time. `GET /bot/v1/communities/{community_id}/members`
   *
   * Page by number, starting at 1. **A page shorter than the page size is the last page.** Order
   * is unstable. If members join or leave while you page, results can repeat or skip people.
   *
   * Service error kinds: `search_unavailable` (member search failed, or the page is out of
   * range).
   */
  async listMembers(args: {
    /** The community. */
    communityId: IdLike;
    /** Page number, starting at 1. Defaults to 1. */
    page?: number | undefined;
    /** Page size. Defaults to 20. */
    limit?: number | undefined;
    /** Search members by keyword. */
    keyword?: string | undefined;
  }): Promise<User[]> {
    const cid = id(args.communityId, "communityId");
    if (args.page !== undefined && !(Number.isInteger(args.page) && args.page >= 1)) {
      throw new BuildError("page", "pages start at 1");
    }
    if (args.limit !== undefined && !Number.isInteger(args.limit)) {
      throw new BuildError("limit", "must be an integer");
    }
    return this.#call("listMembers", "GET", `/v1/communities/${cid}/members`, {
      parse: listOf(parseUser),
      query: { limit: args.limit, after: args.page, keyword: args.keyword },
      errors: { 1010: K.SearchUnavailable },
    });
  }

  /**
   * List a community's roles. `GET /bot/v1/communities/{community_id}/roles`
   *
   * A community that does not exist returns only the default roles.
   */
  async listRoles(args: { communityId: IdLike }): Promise<Role[]> {
    const cid = id(args.communityId, "communityId");
    return this.#call("listRoles", "GET", `/v1/communities/${cid}/roles`, {
      parse: listOf(parseRole),
    });
  }

  /**
   * Members of a role, one page at a time.
   * `GET /bot/v1/communities/{community_id}/roles/{role_id}/members`
   *
   * Page by cursor: pass the last member ID of the previous page as `after`. **Stop only on an
   * empty page.** The server filters some users, so a short page does not mean you are done. A
   * page holds at most {@link MAX_ROLE_MEMBERS_PAGE} entries. With a keyword search, paging
   * parameters are ignored and the first 20 matches are returned.
   */
  async listRoleMembers(args: {
    /** The community. */
    communityId: IdLike;
    /** The role. */
    roleId: IdLike;
    /** Cursor: the last member ID of the previous page. Omit it for the first page. */
    after?: IdLike | undefined;
    /** Page size. Defaults to 20, at most {@link MAX_ROLE_MEMBERS_PAGE}. */
    limit?: number | undefined;
    /** Search by keyword. */
    keyword?: string | undefined;
  }): Promise<User[]> {
    const cid = id(args.communityId, "communityId");
    const rid = id(args.roleId, "roleId");
    if (args.limit !== undefined) {
      if (!Number.isInteger(args.limit)) throw new BuildError("limit", "must be an integer");
      if (args.limit > MAX_ROLE_MEMBERS_PAGE) {
        throw new BuildError("limit", `at most ${MAX_ROLE_MEMBERS_PAGE}`);
      }
    }
    return this.#call("listRoleMembers", "GET", `/v1/communities/${cid}/roles/${rid}/members`, {
      parse: listOf(parseUser),
      query: { limit: args.limit, after: optId(args.after, "after"), keyword: args.keyword },
    });
  }

  /**
   * Change a member's roles. One call can add and remove at the same time.
   * `PATCH /bot/v1/communities/{community_id}/roles`
   *
   * The bot needs the Manage Roles permission.
   *
   * Service error kinds: `permission_denied` (the bot lacks the Manage Roles permission, or is
   * not in the community).
   */
  async updateMemberRoles(args: {
    /** The community. */
    communityId: IdLike;
    /** The member. */
    memberId: IdLike;
    /** Roles to add. */
    add?: Iterable<IdLike> | undefined;
    /** Roles to remove. */
    remove?: Iterable<IdLike> | undefined;
  }): Promise<void> {
    const cid = id(args.communityId, "communityId");
    const addIds = ids(args.add ?? [], "add");
    const removeIds = ids(args.remove ?? [], "remove");
    if (addIds.length === 0 && removeIds.length === 0) {
      throw new BuildError("add", "add or remove at least one role");
    }
    const body: Record<string, unknown> = { member_id: id(args.memberId, "memberId") };
    if (addIds.length > 0) body.add_role_ids = addIds;
    if (removeIds.length > 0) body.del_role_ids = removeIds;
    return this.#call("updateMemberRoles", "PATCH", `/v1/communities/${cid}/roles`, {
      parse: ignore,
      body,
      errors: { 1200: K.PermissionDenied },
    });
  }

  /** Unban a member. `DELETE /bot/v1/communities/{community_id}/ban` */
  async unbanMember(args: { communityId: IdLike; userId: IdLike }): Promise<void> {
    const cid = id(args.communityId, "communityId");
    return this.#call("unbanMember", "DELETE", `/v1/communities/${cid}/ban`, {
      parse: ignore,
      query: { user_id: id(args.userId, "userId") },
    });
  }

  /**
   * Mute a member. `POST /bot/v1/communities/{community_id}/members/{user_id}/mute`
   *
   * Service error kinds: `permission_denied` (the bot lacks the mute-members permission, or is
   * not in the community).
   */
  async muteMember(args: {
    /** The community. */
    communityId: IdLike;
    /** The member to mute. */
    userId: IdLike;
    /** How long to mute, in seconds. Precision is one second; between 1 second and 10 years. */
    durationSecs: number;
    /** Mute in one channel only. Omit it to mute across the whole community. */
    channelId?: IdLike | undefined;
  }): Promise<void> {
    const cid = id(args.communityId, "communityId");
    const uid = id(args.userId, "userId");
    if (typeof args.durationSecs !== "number" || Number.isNaN(args.durationSecs)) {
      throw new BuildError("durationSecs", "must be a number of seconds");
    }
    const seconds = Math.trunc(args.durationSecs);
    if (!(seconds > 0 && seconds <= MAX_MUTE_SECS)) {
      throw new BuildError("durationSecs", "must be between 1 second and 10 years");
    }
    const body: Record<string, unknown> = { mute_time: seconds };
    const chid = optId(args.channelId, "channelId");
    if (chid !== undefined) body.channel_id = chid;
    return this.#call("muteMember", "POST", `/v1/communities/${cid}/members/${uid}/mute`, {
      parse: ignore,
      body,
      errors: { 1200: K.PermissionDenied },
    });
  }

  /**
   * Remove a mute. `DELETE /bot/v1/communities/{community_id}/members/{user_id}/mute`
   *
   * Service error kinds: `permission_denied`.
   */
  async unmuteMember(args: { communityId: IdLike; userId: IdLike }): Promise<void> {
    const cid = id(args.communityId, "communityId");
    const uid = id(args.userId, "userId");
    return this.#call("unmuteMember", "DELETE", `/v1/communities/${cid}/members/${uid}/mute`, {
      parse: ignore,
      errors: { 1200: K.PermissionDenied },
    });
  }

  /**
   * Look up an invite code's state. `GET /bot/v1/invite-codes/{code}`
   *
   * The code may only contain letters, digits, `-`, and `_`, at most 64 characters.
   */
  async getInviteCodeStatus(args: { code: string }): Promise<InviteCodeStatus> {
    if (!validInviteCode(args.code)) {
      throw new BuildError("code", "only letters, digits, `-` and `_`, at most 64");
    }
    return this.#call("getInviteCodeStatus", "GET", `/v1/invite-codes/${args.code}`, {
      parse: (d) => parseInviteCodeStatus(requireData(d)),
    });
  }

  // -- Channels -------------------------------------------------------------

  /**
   * List a community's channels. `GET /bot/v1/communities/{community_id}/channels`
   *
   * A community that does not exist returns an empty list, not an error.
   */
  async listChannels(args: { communityId: IdLike }): Promise<Channel[]> {
    const cid = id(args.communityId, "communityId");
    return this.#call("listChannels", "GET", `/v1/communities/${cid}/channels`, {
      parse: listOf(parseChannel),
    });
  }

  /**
   * Create a link channel. `POST /bot/v1/communities/{community_id}/channels`
   *
   * Only link channels can be created. The bot needs the Manage Channels permission.
   *
   * Service error kinds: `permission_denied`.
   */
  async createLinkChannel(args: {
    /** The community. */
    communityId: IdLike;
    /** Channel name, 1-100 characters. */
    name: string;
    /** Destination link, 1-1024 characters. Only `https://` or `teamgaga://`. */
    link: string;
    /** Which category to place it under. It must belong to this community. */
    parentId?: IdLike | undefined;
  }): Promise<CreatedChannel> {
    const cid = id(args.communityId, "communityId");
    const name = typeof args.name === "string" ? args.name.trim() : undefined;
    if (name === undefined || charCount(name) < 1 || charCount(name) > CHANNEL_NAME_MAX) {
      throw new BuildError("name", "must be 1-100 characters");
    }
    const body: Record<string, unknown> = { name, link: checkLink(args.link) };
    const parent = optId(args.parentId, "parentId");
    if (parent !== undefined) body.parent_id = parent;
    return this.#call("createLinkChannel", "POST", `/v1/communities/${cid}/channels`, {
      parse: (data) => {
        const d = asObject(requireData(data), "data");
        return { channelId: required(d, "channel_id", idValue<ChannelId>) };
      },
      body,
      errors: { 1200: K.PermissionDenied },
    });
  }

  /**
   * Update the destination link of a link channel.
   * `PATCH /bot/v1/communities/{community_id}/channels/{channel_id}`
   *
   * Only the link of a link channel can be changed. The bot needs the Manage Channels
   * permission.
   *
   * Service error kinds: `channel_not_found`, `permission_denied`.
   */
  async updateLinkChannel(args: {
    communityId: IdLike;
    channelId: IdLike;
    link: string;
  }): Promise<void> {
    const cid = id(args.communityId, "communityId");
    const chid = id(args.channelId, "channelId");
    return this.#call("updateLinkChannel", "PATCH", `/v1/communities/${cid}/channels/${chid}`, {
      parse: ignore,
      body: { link: checkLink(args.link) },
      errors: { 1002: K.ChannelNotFound, 1200: K.PermissionDenied },
    });
  }

  // -- Messages -------------------------------------------------------------

  /**
   * Send a message. `POST /bot/v1/messages`
   *
   * Service error kinds: `not_delivered` (the server reported success but returned no message
   * ID, so the message was not sent).
   */
  async sendMessage(args: SendMessageArgs): Promise<SentMessage> {
    const chid = id(args.channelId, "channelId");
    const body = messageBody(args);
    body.channel_id = chid;
    const quote = optId(args.quote, "quote");
    if (quote !== undefined) body.quote_id = quote;
    if (args.nonce !== undefined) body.nonce = nonceValue(args.nonce);
    return this.#call("sendMessage", "POST", "/v1/messages", {
      parse: (d) => sentMessage("sendMessage", d),
      body,
    });
  }

  /**
   * Send a Markdown message. `POST /bot/v1/md_messages`
   *
   * The dialect matches Discord: bold is only `**text**`, and `__text__` is underline. A single
   * newline is a line break. A channel reference is written `<#channel_id>`. Mentions of users
   * and roles are not supported yet.
   *
   * Service error kinds: `not_delivered`.
   */
  async sendMarkdownMessage(args: SendMarkdownMessageArgs): Promise<SentMessage> {
    const chid = id(args.channelId, "channelId");
    checkLength("content", args.content, MAX_MARKDOWN_CHARS);
    const body: Record<string, unknown> = { channel_id: chid, content: args.content };
    if (args.title !== undefined) body.title = args.title;
    addEphemeral(body, args.ephemeralTo);
    const quote = optId(args.quote, "quote");
    if (quote !== undefined) body.quote_id = quote;
    if (args.nonce !== undefined) body.nonce = nonceValue(args.nonce);
    return this.#call("sendMarkdownMessage", "POST", "/v1/md_messages", {
      parse: (d) => sentMessage("sendMarkdownMessage", d),
      body,
    });
  }

  /**
   * Send the same message to several channels. `POST /bot/v1/messages/batch`
   *
   * This API does not raise a service error. Channels that fail to send are listed in
   * {@link BatchSendResult.failedChannelIds}. One call handles at most
   * {@link MAX_BATCH_CHANNELS} channels; the rest are counted as failures immediately.
   *
   * The other arguments are the same as {@link Client.sendMessage}.
   */
  async batchSendMessage(args: BatchSendMessageArgs): Promise<BatchSendResult> {
    const channels = ids(args.channelIds, "channelIds");
    if (channels.length === 0) throw new BuildError("channelIds", "needs at least one channel");
    const item = messageBody(args);
    item.channel_ids = channels;
    return this.#call("batchSendMessage", "POST", "/v1/messages/batch", {
      parse: (d) => ({ failedChannelIds: listOf((v) => idValue<ChannelId>(v))(d) }),
      body: { items: [item] },
    });
  }

  /**
   * Look up a channel message by ID. A retracted or deleted message is treated as missing.
   * `GET /bot/v1/channels/{channel_id}/messages/{message_id}`
   *
   * Service error kinds: `not_found`, `permission_denied` (the bot may not view this channel),
   * `bot_banned`, `unknown_channel_type`, `user_logoff` (the other user in this direct message
   * has deleted their account).
   */
  async getMessage(args: { channelId: IdLike; messageId: IdLike }): Promise<ChannelMessage> {
    const chid = id(args.channelId, "channelId");
    const mid = id(args.messageId, "messageId");
    return this.#call("getMessage", "GET", `/v1/channels/${chid}/messages/${mid}`, {
      parse: (d) => parseChannelMessage(requireData(d)),
      errors: {
        1002: K.NotFound,
        1200: K.PermissionDenied,
        1212: K.BotBanned,
        2402: K.UnknownChannelType,
        1119: K.UserLogoff,
      },
    });
  }

  /** Edit a message. `PATCH /bot/v1/messages/{message_id}` */
  async editMessage(args: {
    /** The channel it is in. */
    channelId: IdLike;
    /** Message ID. */
    messageId: IdLike;
    /** The new body, at most {@link MAX_CONTENT_CHARS} characters. */
    content: string;
    /** When given, these replace the original message's attachments. */
    attachments?: readonly Attachment[] | undefined;
  }): Promise<void> {
    const chid = id(args.channelId, "channelId");
    const mid = id(args.messageId, "messageId");
    checkLength("content", args.content, MAX_CONTENT_CHARS);
    const body: Record<string, unknown> = { channel_id: chid, content: args.content };
    if (args.attachments !== undefined) body.attachments = args.attachments.map(attachmentToJson);
    return this.#call("editMessage", "PATCH", `/v1/messages/${mid}`, { parse: ignore, body });
  }

  /** Retract a message. `DELETE /bot/v1/channels/{channel_id}/messages/{message_id}` */
  async retractMessage(args: { channelId: IdLike; messageId: IdLike }): Promise<void> {
    const chid = id(args.channelId, "channelId");
    const mid = id(args.messageId, "messageId");
    return this.#call("retractMessage", "DELETE", `/v1/channels/${chid}/messages/${mid}`, {
      parse: ignore,
    });
  }

  /**
   * Add or remove a reaction on a message.
   * `PATCH /bot/v1/channels/{channel_id}/messages/{message_id}/reaction`
   */
  async setReaction(args: {
    /** The channel it is in. */
    channelId: IdLike;
    /** Message ID. */
    messageId: IdLike;
    /** Reaction name. */
    name: string;
    /** `true` adds the reaction (the default). `false` removes it. */
    enabled?: boolean | undefined;
  }): Promise<void> {
    const chid = id(args.channelId, "channelId");
    const mid = id(args.messageId, "messageId");
    if (typeof args.name !== "string") throw new BuildError("name", "must be a string");
    return this.#call("setReaction", "PATCH", `/v1/channels/${chid}/messages/${mid}/reaction`, {
      parse: ignore,
      body: { name: args.name, enable: args.enabled ?? true },
    });
  }

  /**
   * Set message slots: click the cells on a card message on behalf of a member.
   * `POST /bot/v1/messages/keys`
   *
   * There are two kinds of slot: counters `count_N` (a vote or a signup count) and placeholders
   * `user_N` (a seat that records one member). After they are set, every client refreshes the
   * display.
   *
   * - **It fails when the message already has reactions** (`message_not_found`). Once a user
   *   reacts, later slot updates fail too, so a card message should not ship with preset
   *   reactions and should not allow user reactions.
   * - A slot the member has already clicked is ignored. Setting it again returns success.
   *
   * Service error kinds: `channel_not_found`, `permission_denied`, `message_not_found`,
   * `too_frequent`, `direct_message_disabled`, `blocked`, `no_shared_community`.
   */
  async setMessageSlots(args: {
    /** The channel it is in. */
    channelId: IdLike;
    /** Card message ID. */
    messageId: IdLike;
    /** Which member to click for. */
    memberId: IdLike;
    /**
     * Slots such as `count_1` or `user_2`, at most {@link MAX_MESSAGE_SLOTS}. A slot is an
     * alphanumeric prefix, an underscore, and a number.
     */
    slots: readonly string[];
  }): Promise<void> {
    const chid = id(args.channelId, "channelId");
    const mid = id(args.messageId, "messageId");
    const uid = id(args.memberId, "memberId");
    if (!Array.isArray(args.slots)) throw new BuildError("slots", "must be an array of slots");
    const slots = [...args.slots];
    if (slots.length === 0) throw new BuildError("slots", "needs at least one slot");
    if (slots.length > MAX_MESSAGE_SLOTS) {
      throw new BuildError("slots", `at most ${MAX_MESSAGE_SLOTS} slots`);
    }
    for (const slot of slots) {
      if (!validSlot(slot)) {
        throw new BuildError("slots", `\`${slot}\` is not like \`count_1\` or \`user_1\``);
      }
    }
    return this.#call("setMessageSlots", "POST", "/v1/messages/keys", {
      parse: ignore,
      body: { keys: slots, member_id: uid, message_id: mid, channel_id: chid },
      errors: {
        1002: K.ChannelNotFound,
        1200: K.PermissionDenied,
        2403: K.MessageNotFound,
        1012: K.TooFrequent,
        2404: K.DirectMessageDisabled,
        2405: K.Blocked,
        2406: K.NoSharedCommunity,
      },
    });
  }

  // -- Slash commands -------------------------------------------------------

  /**
   * Install commands, as a **full replace**: the set you pass replaces every command the bot
   * currently has. `PUT /bot/v1/apps/{bot_id}/commands`
   *
   * A command with {@link Command.commandId} keeps the existing command; one without it is new.
   * At most {@link MAX_COMMANDS} commands, checked locally. An empty list clears every command on
   * the bot.
   *
   * Service error kinds: `invalid_command`, `permission_denied` (`botId` is not the bot that
   * owns the current token).
   */
  async installCommands(args: {
    /** ID of the current bot. See {@link Client.getMe}. */
    botId: IdLike;
    /** The full command set. */
    commands: readonly Command[];
  }): Promise<void> {
    const bid = id(args.botId, "botId");
    if (!Array.isArray(args.commands)) throw new BuildError("commands", "must be an array");
    if (args.commands.length > MAX_COMMANDS) {
      throw new BuildError("commands", `at most ${MAX_COMMANDS} commands`);
    }
    const body = args.commands.map((command) => {
      const problem = validateCommand(command);
      if (problem !== undefined) throw new BuildError("commands", problem);
      return commandToJson(command, optId(command.commandId, "commandId"));
    });
    return this.#call("installCommands", "PUT", `/v1/apps/${bid}/commands`, {
      parse: ignore,
      body,
      errors: { 1003: K.InvalidCommand, 1200: K.PermissionDenied },
    });
  }

  /**
   * Update an existing command. `PATCH /bot/v1/apps/{bot_id}/commands`
   *
   * Service error kinds: `command_not_found`, `invalid_command`, `permission_denied`.
   */
  async updateCommand(args: {
    /** ID of the current bot. See {@link Client.getMe}. */
    botId: IdLike;
    /** The command to update. */
    commandId: IdLike;
    /** The new command definition. */
    command: Command;
  }): Promise<void> {
    const bid = id(args.botId, "botId");
    const commandId = id(args.commandId, "commandId");
    const problem = validateCommand(args.command);
    if (problem !== undefined) throw new BuildError("command", problem);
    return this.#call("updateCommand", "PATCH", `/v1/apps/${bid}/commands`, {
      parse: ignore,
      body: commandToJson(args.command, commandId),
      errors: { 1002: K.CommandNotFound, 1003: K.InvalidCommand, 1200: K.PermissionDenied },
    });
  }

  /**
   * Delete a command. `DELETE /bot/v1/apps/{bot_id}/commands/{command_id}`
   *
   * Service error kinds: `command_not_found`, `permission_denied`.
   */
  async deleteCommand(args: { botId: IdLike; commandId: IdLike }): Promise<void> {
    const bid = id(args.botId, "botId");
    const cmd = id(args.commandId, "commandId");
    return this.#call("deleteCommand", "DELETE", `/v1/apps/${bid}/commands/${cmd}`, {
      parse: ignore,
      errors: { 1002: K.CommandNotFound, 1200: K.PermissionDenied },
    });
  }

  // -- Images ---------------------------------------------------------------

  /**
   * Upload an image. `POST /bot/v1/upload/images`
   *
   * Only JPEG, PNG, and WebP are accepted, up to 5 MB. The platform reviews every image and
   * rejects the ones that break its content rules. Each bot may upload a limited number of
   * images per day (10 by default).
   *
   * The result holds only the URL. To post the image, turn it into an attachment with
   * {@link attachmentFromImageBytes}.
   *
   * Service error kinds: `invalid_image`, `image_rejected`, `daily_limit_exceeded`.
   */
  async uploadImage(args: {
    /** The image bytes. JPEG, PNG, or WebP, up to 5 MB. */
    image: Uint8Array;
    /**
     * File name sent with the upload. Defaults to `image.<ext>`. The server names the stored
     * file itself, so this does not affect the URL.
     */
    filename?: string | undefined;
  }): Promise<UploadedImage> {
    const image = args.image;
    if (!(image instanceof Uint8Array)) throw new BuildError("image", "must be a Uint8Array");
    if (image.length > MAX_IMAGE_BYTES) throw new BuildError("image", "must be at most 5 MB");
    const format = sniff(image);
    if (format === undefined) {
      throw new BuildError("image", "must be a JPEG, PNG, or WebP image");
    }
    if (args.filename !== undefined && typeof args.filename !== "string") {
      throw new BuildError("filename", "must be a string");
    }
    const form = new FormData();
    form.set(
      "file",
      new Blob([image as Uint8Array<ArrayBuffer>], { type: format.contentType }),
      args.filename ?? `image.${format.extension}`,
    );
    return this.#call("uploadImage", "POST", "/v1/upload/images", {
      parse: (d) => parseUploadedImage(requireData(d)),
      form,
      errors: { 1003: K.InvalidImage, 1011: K.ImageRejected, 1012: K.DailyLimitExceeded },
    });
  }

  /**
   * Download an image and build an attachment for it.
   *
   * The size, MIME type, dimensions, and blur hash are computed from the downloaded bytes. Only
   * `http` and `https` URLs are accepted, the image must be JPEG, PNG, or WebP, and the download
   * stops past 5 MB. The whole download shares the client's request timeout. The Bot Token is
   * not sent to the host.
   *
   * The SDK requests whatever URL you pass. Do not pass a URL supplied by an untrusted user
   * without checking where it points.
   *
   * If you already hold the bytes, use {@link attachmentFromImageBytes} instead and skip the
   * download.
   *
   * @throws {ImageError} `kind` says why.
   */
  async attachmentFromUrl(url: string): Promise<Attachment> {
    const bytes = await this.#downloadImage(url);
    return attachmentFromImageBytes(url, bytes);
  }

  /**
   * Download an image from any `http` or `https` URL, without the Bot Token. Stops as soon as
   * the body exceeds the 5 MB limit.
   */
  async #downloadImage(url: string): Promise<Uint8Array> {
    if (typeof url !== "string") throw new ImageError(ImageErrorKind.InvalidUrl, "not a string");
    let parsed: URL;
    try {
      parsed = new URL(url);
    } catch (err) {
      throw new ImageError(ImageErrorKind.InvalidUrl, (err as Error).message);
    }
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      throw new ImageError(ImageErrorKind.InvalidUrl, "only http and https are supported");
    }

    const abort = new AbortController();
    const timer = setTimeout(
      () => abort.abort(new DOMException("timed out", "TimeoutError")),
      this.config.timeoutMs,
    );
    try {
      // No Authorization header: the Bot Token must never reach a third-party host.
      const response = await this.#fetch(parsed.toString(), {
        method: "GET",
        headers: { "User-Agent": USER_AGENT },
        signal: abort.signal,
      });
      if (!response.ok) throw new ImageError(ImageErrorKind.Http, "", { status: response.status });
      if (Number(response.headers.get("content-length") ?? 0) > MAX_IMAGE_BYTES) {
        throw new ImageError(ImageErrorKind.TooLarge);
      }
      if (response.body === null) return new Uint8Array(await response.arrayBuffer());
      const chunks: Uint8Array[] = [];
      let total = 0;
      for await (const chunk of response.body as unknown as AsyncIterable<Uint8Array>) {
        total += chunk.length;
        if (total > MAX_IMAGE_BYTES) throw new ImageError(ImageErrorKind.TooLarge);
        chunks.push(chunk);
      }
      return Buffer.concat(chunks, total);
    } catch (err) {
      if (err instanceof ImageError) throw err;
      const mapped = transportError(err);
      if (mapped instanceof RequestTimeoutError) throw new ImageError(ImageErrorKind.Timeout);
      throw new ImageError(ImageErrorKind.Network, mapped.message.replace(/^network error: /, ""), {
        cause: err,
      });
    } finally {
      clearTimeout(timer);
      // Stops a download that was abandoned part-way; a no-op once the body has been read.
      abort.abort();
    }
  }

  // -- Circles --------------------------------------------------------------

  /**
   * List the topics of a circle. `GET /bot/v1/circle/topic/{circle_id}`
   *
   * The bot needs permission to view the circle.
   *
   * Service error kinds: `circle_not_found` (the channel does not exist or is not a circle),
   * `permission_denied` (the bot cannot view the circle, or is not in the community).
   */
  async listTopics(args: {
    /** The circle. A circle ID is the ID of a circle channel. */
    circleId: IdLike;
    /** Page number, starting at 1. */
    page?: number | undefined;
    /** Entries per page. */
    limit?: number | undefined;
    /** Return only this topic. */
    topicId?: IdLike | undefined;
  }): Promise<Topic[]> {
    const cid = id(args.circleId, "circleId");
    if (args.page !== undefined && !(Number.isInteger(args.page) && args.page >= 1)) {
      throw new BuildError("page", "pages start at 1");
    }
    if (args.limit !== undefined && !Number.isInteger(args.limit)) {
      throw new BuildError("limit", "must be an integer");
    }
    return this.#call("listTopics", "GET", `/v1/circle/topic/${cid}`, {
      parse: listOf(parseTopic),
      query: { page: args.page, size: args.limit, topic_id: optId(args.topicId, "topicId") },
      errors: { 1002: K.CircleNotFound, 1200: K.PermissionDenied },
    });
  }

  /**
   * Publish a post in a circle. `POST /bot/v1/circle/post/{circle_id}`
   *
   * A post needs a title, a body, and a cover image. The bot needs permission to post in the
   * circle.
   *
   * Service error kinds: `circle_not_found` (the channel does not exist or is not a circle),
   * `content_rejected` (the title or body did not pass content review), `permission_denied`
   * (the bot lacks permission to post in the circle, or is not in the community).
   */
  async createPost(args: CreatePostArgs): Promise<CreatedPost> {
    const cid = id(args.circleId, "circleId");
    if (typeof args.title !== "string") throw new BuildError("title", "must be a string");
    if (args.title.trim() === "") throw new BuildError("title", "must not be blank");
    if (typeof args.content !== "string") throw new BuildError("content", "must be a string");
    if (!isObject(args.cover)) throw new BuildError("cover", "is required");
    if (args.attachments !== undefined && !Array.isArray(args.attachments)) {
      throw new BuildError("attachments", "must be an array");
    }
    // The cover and the attachments travel as JSON text inside the JSON body.
    const body: Record<string, unknown> = {
      title: args.title,
      content: args.content,
      cover: stringifyJson(attachmentToJson(args.cover)),
    };
    const topic = optId(args.topicId, "topicId");
    if (topic !== undefined) body.topic_id = topic;
    const mentions = ids(args.mentions ?? [], "mentions");
    if (mentions.length > 0) body.mentions = mentions;
    const mentionRoles = ids(args.mentionRoles ?? [], "mentionRoles");
    if (mentionRoles.length > 0) body.mention_roles = mentionRoles;
    if (args.attachments !== undefined && args.attachments.length > 0) {
      body.attachments = stringifyJson(args.attachments.map(attachmentToJson));
    }
    return this.#call("createPost", "POST", `/v1/circle/post/${cid}`, {
      parse: (d) => parseCreatedPost(requireData(d)),
      body,
      errors: { 1002: K.CircleNotFound, 1011: K.ContentRejected, 1200: K.PermissionDenied },
    });
  }

  // -- Push -----------------------------------------------------------------

  /**
   * Create a push connection. Open it with {@link PushStream.connect}, then iterate it with
   * `for await`.
   */
  push(options: PushOptions = {}): PushStream {
    return new PushStream(this.config, options, USER_AGENT);
  }
}

// ---------------------------------------------------------------------------
// Response parsing
// ---------------------------------------------------------------------------

function transportError(err: unknown): Error {
  if (err instanceof Error && (err.name === "TimeoutError" || err.name === "AbortError")) {
    return new RequestTimeoutError();
  }
  // fetch reports network failures as `TypeError: fetch failed` with the real reason in `cause`.
  const cause = err instanceof Error && err.cause instanceof Error ? err.cause : err;
  const detail =
    cause instanceof Error
      ? [cause.name !== "Error" ? cause.name : "", cause.message].filter(Boolean).join(": ") ||
        String(cause)
      : String(cause);
  const code = (cause as { code?: unknown } | null)?.code;
  if (code === "UND_ERR_CONNECT_TIMEOUT" || code === "UND_ERR_HEADERS_TIMEOUT") {
    return new RequestTimeoutError();
  }
  return new NetworkError(typeof code === "string" ? `${code} ${detail}` : detail, { cause: err });
}

function sentMessage(operation: string, data: unknown): SentMessage {
  const d = asObject(requireData(data), "data");
  const messageId = required(d, "message_id", idValue<MessageId>);
  // When the main service returns an empty result, tgg-open still reports success with
  // message_id 0, and the message was not sent.
  if (messageId === "0") {
    throw new ServiceError(
      operation,
      ServiceErrorKind.NotDelivered,
      null,
      "the server reported success but returned no message id",
    );
  }
  return { messageId };
}

/** @internal */
export function parseResponse<T>(
  operation: string,
  status: number,
  content: Uint8Array,
  parse: (data: unknown) => T,
  errors: ErrorTable,
): T {
  // These three statuses are decided from the status code, ignoring the body:
  // - 429: the rate-limit middleware returns plain text, with no envelope.
  // - 401: authentication failed.
  // - 403: a disabled app returns 403 + 1002 NotFound, not AppDisabled.
  if (status === 429) throw new RateLimitedError();
  if (status === 401) throw new UnauthorizedError();
  if (status === 403) throw new AppDisabledError();

  const success = status >= 200 && status < 300;
  let envelope: Record<string, unknown>;
  try {
    const value = parseJson(new TextDecoder("utf-8").decode(content));
    if (!isObject(value) || typeof value.status !== "boolean") {
      throw new SyntaxError("not a response envelope");
    }
    envelope = value;
  } catch (err) {
    if (success) throw new DecodeError((err as Error).message, truncateBody(content));
    throw new HttpStatusError(status, truncateBody(content));
  }

  if (envelope.status) {
    try {
      return parse(envelope.data);
    } catch (err) {
      if (err instanceof ParseError) throw new DecodeError(err.message, truncateBody(content));
      throw err;
    }
  }

  const code = envelope.code ?? 0;
  if (typeof code !== "number" || !Number.isInteger(code)) {
    throw new DecodeError("`code` is not an integer", truncateBody(content));
  }
  const message = typeof envelope.message === "string" ? envelope.message : "";
  if (code === CODE_TOKEN_ERROR) throw new UnauthorizedError();
  if (code === CODE_APP_DISABLED) throw new AppDisabledError();
  throw new ServiceError(operation, errors[code] ?? null, code, message);
}
