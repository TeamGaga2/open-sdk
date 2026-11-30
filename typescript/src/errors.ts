/**
 * Error types.
 *
 * Every Bot API method rejects with a subclass of {@link SdkError} on failure:
 *
 * - The shared subclasses cover failures every API can hit: an invalid parameter
 *   ({@link BuildError}), authentication failure, a disabled app, rate limiting, timeout, a
 *   network error, or a response that cannot be parsed.
 * - {@link ServiceError} is a service error specific to one Bot API. Its `kind` names the
 *   failure reasons known to occur for that API. Service codes the SDK does not recognize have
 *   `kind` `null` and keep the original `code` and `message`.
 *
 * The SDK never retries a request. {@link SdkError.retryable} tells you whether a retry might
 * succeed.
 *
 * @module
 */

const BODY_LIMIT = 1024;

/** Truncate a response body to 1 KiB of UTF-8 for use in error messages. */
export function truncateBody(body: Uint8Array | string): string {
  const raw = typeof body === "string" ? new TextEncoder().encode(body) : body;
  const decoder = new TextDecoder("utf-8");
  if (raw.length <= BODY_LIMIT) return decoder.decode(raw);
  let end = BODY_LIMIT;
  // Back off to a character boundary so no partial character is shown.
  while (end > 0 && ((raw[end] ?? 0) & 0xc0) === 0x80) end--;
  return `${decoder.decode(raw.subarray(0, end))}…`;
}

/** Base class of every error raised by a Bot API call. */
export class SdkError extends Error {
  override name = "SdkError";

  /**
   * Whether a retry might succeed: rate limiting, timeout, network errors, and 5xx.
   *
   * The SDK itself never retries. Write APIs have no idempotency protection, so retrying after
   * a timeout can run the operation twice. The caller decides whether to retry.
   */
  get retryable(): boolean {
    return false;
  }
}

/** The request was rejected before it was sent: a parameter is missing or invalid. No network request was made. */
export class BuildError extends SdkError {
  override name = "BuildError";
  /** The parameter name. */
  readonly field: string;
  /** Why it was rejected. */
  readonly reason: string;

  constructor(field: string, reason: string) {
    super(`invalid field \`${field}\`: ${reason}`);
    this.field = field;
    this.reason = reason;
  }
}

/** The Bot Token is invalid. Retrying will not help; check the token. */
export class UnauthorizedError extends SdkError {
  override name = "UnauthorizedError";
  constructor() {
    super("bot token was rejected");
  }
}

/** The app behind this bot has been disabled. */
export class AppDisabledError extends SdkError {
  override name = "AppDisabledError";
  constructor() {
    super("the app behind this bot is disabled");
  }
}

/** The request was rate limited. Retry later. */
export class RateLimitedError extends SdkError {
  override name = "RateLimitedError";
  constructor() {
    super("rate limited");
  }
  override get retryable(): boolean {
    return true;
  }
}

/** The request timed out. After a write times out, it may already have run on the server. */
export class RequestTimeoutError extends SdkError {
  override name = "RequestTimeoutError";
  constructor() {
    super("request timed out");
  }
  override get retryable(): boolean {
    return true;
  }
}

/** A network error, such as a failed or dropped connection. The underlying error is `cause`. */
export class NetworkError extends SdkError {
  override name = "NetworkError";
  constructor(detail: string, options?: { cause?: unknown }) {
    super(`network error: ${detail}`, options);
  }
  override get retryable(): boolean {
    return true;
  }
}

/** The response could not be parsed. */
export class DecodeError extends SdkError {
  override name = "DecodeError";
  /** What was wrong with the response. */
  readonly reason: string;
  /** The raw response body, truncated to 1 KiB. */
  readonly body: string;

  constructor(reason: string, body = "") {
    super(`failed to decode response: ${reason}`);
    this.reason = reason;
    this.body = body;
  }
}

/** The server returned an unexpected HTTP status, and the body is not in the standard format. */
export class HttpStatusError extends SdkError {
  override name = "HttpStatusError";
  /** The HTTP status code. */
  readonly status: number;
  /** The raw response body, truncated to 1 KiB. */
  readonly body: string;

  constructor(status: number, body: string) {
    super(`unexpected http status ${status}`);
    this.status = status;
    this.body = body;
  }
  override get retryable(): boolean {
    return this.status >= 500;
  }
}

/** A named service-error reason. Each API documents which kinds it can return. */
export const ServiceErrorKind = {
  /** The channel or message does not exist, or the message was retracted or deleted. */
  NotFound: "not_found",
  /** The channel does not exist. */
  ChannelNotFound: "channel_not_found",
  /** The command does not exist. */
  CommandNotFound: "command_not_found",
  /** The message does not exist, was deleted, or already has reactions. */
  MessageNotFound: "message_not_found",
  /** The bot lacks a permission, is not in the community, or does not own the given bot ID. */
  PermissionDenied: "permission_denied",
  /** The command definition is invalid. */
  InvalidCommand: "invalid_command",
  /** The user card contents are invalid. */
  InvalidCard: "invalid_card",
  /** The parameters are invalid. */
  InvalidRequest: "invalid_request",
  /** Member search failed, or the page is out of range. */
  SearchUnavailable: "search_unavailable",
  /** The bot has been banned. */
  BotBanned: "bot_banned",
  /** Unknown channel type. */
  UnknownChannelType: "unknown_channel_type",
  /** The other user in this direct message has deleted their account. */
  UserLogoff: "user_logoff",
  /** Too many requests for this message. */
  TooFrequent: "too_frequent",
  /** The community has disabled direct messages. */
  DirectMessageDisabled: "direct_message_disabled",
  /** One side of the direct message has blocked the other. */
  Blocked: "blocked",
  /** The two sides of the direct message share no community. */
  NoSharedCommunity: "no_shared_community",
  /**
   * The server reported success but returned no message ID, so the message was not sent.
   *
   * Produced by the SDK, so {@link ServiceError.code} is `null`.
   */
  NotDelivered: "not_delivered",
} as const;

/** A named service-error reason. */
export type ServiceErrorKind = (typeof ServiceErrorKind)[keyof typeof ServiceErrorKind];

/** A service error specific to one Bot API. */
export class ServiceError extends SdkError {
  override name = "ServiceError";
  /** The method that failed, for example `"getMessage"`. */
  readonly operation: string;
  /** The named reason, or `null` for a service code the SDK has not named yet. */
  readonly kind: ServiceErrorKind | null;
  /** The service code returned by the server. `null` for errors the SDK produced locally. */
  readonly code: number | null;
  /** The message returned by the server. */
  readonly serverMessage: string;

  constructor(
    operation: string,
    kind: ServiceErrorKind | null,
    code: number | null,
    message: string,
  ) {
    super(
      kind === null
        ? `${operation}: unhandled service error (code ${code}): ${message}`
        : `${operation}: ${kind} (code ${code}): ${message}`,
    );
    this.operation = operation;
    this.kind = kind;
    this.code = code;
    this.serverMessage = message;
  }
}
