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
  /** The server did not accept the file: it is not a JPEG, PNG, or WebP image, or it is larger than 5 MB. */
  InvalidImage: "invalid_image",
  /** The image did not pass content review and was not stored. */
  ImageRejected: "image_rejected",
  /** The bot has used up its image uploads for today. Try again tomorrow. */
  DailyLimitExceeded: "daily_limit_exceeded",
  /** The channel does not exist or is not a circle. */
  CircleNotFound: "circle_not_found",
  /** The title or body of a post did not pass content review. */
  ContentRejected: "content_rejected",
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

/** Why an image could not be turned into an attachment. */
export const ImageErrorKind = {
  /** The URL cannot be parsed, or its scheme is not `http` or `https`. */
  InvalidUrl: "invalid_url",
  /** The image is larger than 5 MB. */
  TooLarge: "too_large",
  /** The bytes are not a JPEG, PNG, or WebP image. */
  UnsupportedFormat: "unsupported_format",
  /** The image is damaged and cannot be decoded. The underlying error is `cause`. */
  Decode: "decode",
  /** The download timed out. */
  Timeout: "timeout",
  /** A network error while downloading. The underlying error is `cause`. */
  Network: "network",
  /** The server hosting the image returned a non-success HTTP status. See {@link ImageError.status}. */
  Http: "http",
} as const;

/** Why an image could not be turned into an attachment. */
export type ImageErrorKind = (typeof ImageErrorKind)[keyof typeof ImageErrorKind];

const IMAGE_MESSAGES: Record<ImageErrorKind, string> = {
  invalid_url: "invalid image url",
  too_large: "image is larger than 5 MB",
  unsupported_format: "only JPEG, PNG, and WebP images are supported",
  decode: "failed to decode image",
  timeout: "image download timed out",
  network: "network error while downloading image",
  http: "image download returned http status",
};

/**
 * An image could not be turned into an attachment.
 *
 * Raised by `attachmentFromImageBytes` and `Client.attachmentFromUrl`. `kind` says why.
 */
export class ImageError extends SdkError {
  override name = "ImageError";
  /** Why it failed. */
  readonly kind: ImageErrorKind;
  /** The HTTP status of a failed download. Set only when `kind` is `http`. */
  readonly status: number | undefined;

  constructor(
    kind: ImageErrorKind,
    detail = "",
    options: { status?: number | undefined; cause?: unknown } = {},
  ) {
    let text = IMAGE_MESSAGES[kind];
    if (kind === ImageErrorKind.Http) text = `${text} ${options.status}`;
    else if (detail !== "") text = `${text}: ${detail}`;
    super(text, options.cause === undefined ? undefined : { cause: options.cause });
    this.kind = kind;
    this.status = options.status;
  }

  /** A timeout, a network error, or a 5xx from the image host may succeed on a retry. */
  override get retryable(): boolean {
    if (this.kind === ImageErrorKind.Http) return (this.status ?? 0) >= 500;
    return this.kind === ImageErrorKind.Timeout || this.kind === ImageErrorKind.Network;
  }
}
