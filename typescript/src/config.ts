/**
 * Client configuration.
 *
 * @module
 */

import { inspect } from "node:util";

/**
 * Default service URL: production.
 *
 * It must include the `/api` prefix. The gateway only forwards requests under that path.
 */
export const DEFAULT_BASE_URL = "https://open.teamgaga.com/api";
/** Default request timeout, in milliseconds. */
export const DEFAULT_TIMEOUT_MS = 30_000;
/** Default connect timeout, in milliseconds. */
export const DEFAULT_CONNECT_TIMEOUT_MS = 10_000;
/** Environment variable that holds the Bot Token. */
export const ENV_TOKEN = "TGG_BOT_TOKEN";
/** Environment variable that holds the service URL. */
export const ENV_BASE_URL = "TGG_BASE_URL";

/** Where the SDK writes its log lines. Compatible with `console` and most logging libraries. */
export interface Logger {
  warn(message: string): void;
  debug?(message: string): void;
}

/** The default logger: warnings go to `console.warn`, debug lines are dropped. */
export const defaultLogger: Logger = { warn: (message) => console.warn(message) };

/** The configuration is invalid: no Bot Token, or a service URL that is not http(s). */
export class ConfigError extends Error {
  override name = "ConfigError";
}

/** A Bot Token. Printing, inspecting, or serializing it hides the value, so the token never appears in logs. */
export class Token {
  readonly #value: string;

  constructor(token: string) {
    let value = token.trim();
    if (value.startsWith("Bot ")) value = value.slice("Bot ".length).trim();
    this.#value = value;
  }

  /** The value of the `Authorization` header. */
  authorization(): string {
    return `Bot ${this.#value}`;
  }

  /** Whether the token is empty. */
  get isEmpty(): boolean {
    return this.#value === "";
  }

  /** Whether two tokens hold the same value. */
  equals(other: Token): boolean {
    return other instanceof Token && other.#value === this.#value;
  }

  toString(): string {
    return "Token(***)";
  }

  toJSON(): string {
    return "Token(***)";
  }

  [inspect.custom](): string {
    return "Token(***)";
  }
}

/** Options for {@link Config}. */
export interface ConfigOptions {
  /** Bot Token. Required. The value may or may not include the `Bot ` prefix. */
  token: string | Token;
  /**
   * Service URL. Defaults to {@link DEFAULT_BASE_URL}. **It must include the `/api` prefix**,
   * for example `https://example.com/api`. Otherwise the gateway will not forward the request.
   */
  baseUrl?: string | undefined;
  /** Overall timeout for a single request, in milliseconds. Defaults to 30 seconds. */
  timeoutMs?: number | undefined;
  /**
   * Timeout for establishing a connection, in milliseconds. Defaults to 10 seconds. It bounds the
   * push connection's handshake together with `timeoutMs`; for HTTP requests, `timeoutMs`
   * already covers connecting.
   */
  connectTimeoutMs?: number | undefined;
  /** Where warnings go. Defaults to `console.warn`. */
  logger?: Logger | undefined;
}

/**
 * Client configuration.
 *
 * Build it directly, or read it from the environment with {@link Config.fromEnv}. Values are
 * validated and normalized on construction. A `Config` is immutable.
 *
 * @throws {ConfigError} The token is empty, or the service URL is not http(s).
 */
export class Config {
  /** The Bot Token. */
  readonly token: Token;
  /** The service URL, without a trailing slash. */
  readonly baseUrl: string;
  /** The request timeout, in milliseconds. */
  readonly timeoutMs: number;
  /** The connect timeout, in milliseconds. */
  readonly connectTimeoutMs: number;
  /** Where warnings go. */
  readonly logger: Logger;

  constructor(options: ConfigOptions) {
    const token =
      options.token instanceof Token
        ? options.token
        : typeof options.token === "string"
          ? new Token(options.token)
          : undefined;
    if (token === undefined) throw new ConfigError("bot token must be a string");
    if (token.isEmpty) {
      throw new ConfigError(`bot token is missing (set it explicitly or via \`${ENV_TOKEN}\`)`);
    }
    const url = (options.baseUrl ?? DEFAULT_BASE_URL).trim().replace(/\/+$/, "");
    if (!url.startsWith("https://") && !url.startsWith("http://")) {
      throw new ConfigError(`baseUrl must start with http:// or https://, got \`${url}\``);
    }
    const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
    const connectTimeoutMs = options.connectTimeoutMs ?? DEFAULT_CONNECT_TIMEOUT_MS;
    if (!(timeoutMs > 0) || !(connectTimeoutMs > 0)) {
      throw new ConfigError("timeouts must be positive");
    }
    this.token = token;
    this.baseUrl = url;
    this.timeoutMs = timeoutMs;
    this.connectTimeoutMs = connectTimeoutMs;
    this.logger = options.logger ?? defaultLogger;
    if (!url.endsWith("/api")) {
      this.logger.warn(
        `teamgaga-bot: baseUrl ${url} does not end with \`/api\`; ` +
          "the gateway only forwards requests under `/api`",
      );
    }
    Object.freeze(this);
  }

  /**
   * Read configuration from the environment. `TGG_BOT_TOKEN` is required.
   *
   * If `TGG_BASE_URL` is unset, the default production URL is used.
   */
  static fromEnv(options: Omit<ConfigOptions, "token" | "baseUrl"> = {}): Config {
    const token = process.env[ENV_TOKEN];
    if (token === undefined) {
      throw new ConfigError(`bot token is missing (set it explicitly or via \`${ENV_TOKEN}\`)`);
    }
    const baseUrl = process.env[ENV_BASE_URL]?.trim() || undefined;
    return new Config({ ...options, token, baseUrl });
  }

  toString(): string {
    return `Config(token=Token(***), baseUrl=${JSON.stringify(this.baseUrl)}, timeoutMs=${this.timeoutMs}, connectTimeoutMs=${this.connectTimeoutMs})`;
  }

  [inspect.custom](): string {
    return this.toString();
  }
}
