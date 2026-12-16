import { type AddressInfo, createServer } from "node:net";
import { inspect } from "node:util";
import {
  AppDisabledError,
  Client,
  Config,
  ConfigError,
  HttpStatusError,
  NetworkError,
  RequestTimeoutError,
  type SdkError,
  Token,
  UnauthorizedError,
  USER_AGENT,
} from "@teamgaga/open-sdk";
import { afterEach, describe, expect, it, vi } from "vitest";
import { FakeServer, fail, ok, TOKEN } from "./helpers.js";

/** A local port that nothing listens on. */
async function closedPort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe("Config", () => {
  it("applies defaults and normalizes values", () => {
    const config = new Config({ token: "  Bot abc ", baseUrl: "https://x.com/api///" });
    expect(config.baseUrl).toBe("https://x.com/api");
    expect(config.token.authorization()).toBe("Bot abc");
    expect(config.timeoutMs).toBe(30_000);
    expect(config.connectTimeoutMs).toBe(10_000);
    expect(new Config({ token: "t" }).baseUrl).toBe("https://open.teamgaga.com/api");
  });

  it("rejects bad input", () => {
    expect(() => new Config({ token: "  " })).toThrow(ConfigError);
    expect(() => new Config({ token: "t", baseUrl: "ftp://x/api" })).toThrow(ConfigError);
    expect(() => new Config({ token: "t", timeoutMs: 0 })).toThrow(ConfigError);
    expect(() => new Config({ token: "t", connectTimeoutMs: -1 })).toThrow(ConfigError);
  });

  it("warns when the service URL lacks the /api prefix", () => {
    const warn = vi.fn();
    new Config({ token: "t", baseUrl: "https://x.com", logger: { warn } });
    expect(warn).toHaveBeenCalledOnce();
    expect(warn.mock.calls[0]?.[0]).toContain("/api");
  });

  it("reads the environment", () => {
    vi.stubEnv("TGG_BOT_TOKEN", "env-token");
    vi.stubEnv("TGG_BASE_URL", " ");
    const config = Config.fromEnv({ timeoutMs: 5_000 });
    expect(config.token.equals(new Token("env-token"))).toBe(true);
    expect(config.baseUrl).toBe("https://open.teamgaga.com/api");
    expect(config.timeoutMs).toBe(5_000);

    vi.stubEnv("TGG_BASE_URL", "https://test.example.com/api");
    expect(Client.fromEnv().config.baseUrl).toBe("https://test.example.com/api");

    vi.stubEnv("TGG_BOT_TOKEN", undefined);
    expect(() => Config.fromEnv()).toThrow(ConfigError);
  });

  it("never shows the token", () => {
    const config = new Config({ token: "s3cret" });
    for (const text of [
      String(config.token),
      JSON.stringify({ token: config.token }),
      inspect(config.token),
      inspect(config),
      String(config),
      inspect(new Client({ token: "s3cret" })),
    ]) {
      expect(text).not.toContain("s3cret");
    }
    expect(inspect(config.token)).toBe("Token(***)");
  });
});

describe("HTTP core", () => {
  it("sends the Bot Token and a User-Agent", async () => {
    const server = new FakeServer();
    server.respond = () => ok({ bot_id: "1", name: "b", permissions: 0 });
    await server.client().getMe();
    expect(server.last.headers.get("authorization")).toBe(`Bot ${TOKEN}`);
    expect(server.last.headers.get("user-agent")).toBe(USER_AGENT);
    expect(USER_AGENT).toMatch(/^open-sdk-typescript\/\d+\.\d+\.\d+$/);
  });

  it("maps the token and app-disabled codes and statuses to shared errors", async () => {
    const server = new FakeServer();
    const client = server.client();
    const cases: [() => Response, new () => SdkError][] = [
      [() => fail(1103), UnauthorizedError],
      [() => fail(4003), AppDisabledError],
      [() => new Response("", { status: 401 }), UnauthorizedError],
      [() => Response.json({ status: false, code: 1002 }, { status: 403 }), AppDisabledError],
    ];
    for (const [respond, type] of cases) {
      server.respond = respond;
      const err = await client.listRoles({ communityId: 9 }).catch((e: unknown) => e);
      expect(err).toBeInstanceOf(type);
      expect((err as SdkError).retryable).toBe(false);
    }
  });

  it("keeps the body of an unexpected status", async () => {
    const server = new FakeServer();
    server.respond = () => new Response("x".repeat(2_000), { status: 502 });
    const err = await server
      .client()
      .getMe()
      .catch((e: unknown) => e);
    expect(err).toBeInstanceOf(HttpStatusError);
    const status = err as HttpStatusError;
    expect(status.status).toBe(502);
    expect(status.retryable).toBe(true);
    expect(status.body).toBe(`${"x".repeat(1024)}…`);

    server.respond = () => new Response("nope", { status: 404 });
    const notFound = (await server
      .client()
      .getMe()
      .catch((e: unknown) => e)) as HttpStatusError;
    expect(notFound.retryable).toBe(false);
    expect(notFound.body).toBe("nope");
  });

  it("reports a timeout as retryable", async () => {
    const client = new Client({
      token: TOKEN,
      baseUrl: "http://teamgaga.test/api",
      timeoutMs: 50,
      fetch: (_input, init) =>
        new Promise((_resolve, reject) => {
          init.signal?.addEventListener("abort", () => reject(init.signal?.reason));
        }),
    });
    const err = await client.getMe().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(RequestTimeoutError);
    expect((err as SdkError).retryable).toBe(true);
  });

  it("reports a refused connection as a network error", async () => {
    const port = await closedPort();
    const client = new Client({ token: TOKEN, baseUrl: `http://127.0.0.1:${port}/api` });
    const err = await client.getMe().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(NetworkError);
    expect((err as NetworkError).retryable).toBe(true);
    expect((err as NetworkError).message).toContain("ECONNREFUSED");
  });

  it("serves concurrent calls from one client", async () => {
    const server = new FakeServer();
    server.respond = () => ok(3);
    const client = server.client();
    const counts = await Promise.all(
      Array.from({ length: 20 }, (_, i) => client.getMemberCount({ communityId: i + 1 })),
    );
    expect(counts).toEqual(Array(20).fill(3));
    expect(server.requests).toHaveLength(20);
  });

  it("does not leak the token in error messages", async () => {
    const server = new FakeServer();
    server.respond = () => new Response("internal error", { status: 500 });
    const err = (await server
      .client()
      .getMe()
      .catch((e: unknown) => e)) as Error;
    expect(String(err)).not.toContain(TOKEN);
    expect(inspect(err)).not.toContain(TOKEN);
  });

  it("keeps 64-bit integers exact", async () => {
    const server = new FakeServer();
    server.respond = () =>
      new Response(
        '{"status":true,"code":1000,"data":{"bot_id":18446744073709551615,"name":"b","permissions":-9223372036854775808}}',
      );
    const me = await server.client().getMe();
    expect(me.botId).toBe("18446744073709551615");
    expect(me.permissions).toBe(1n << 63n);
  });
});
