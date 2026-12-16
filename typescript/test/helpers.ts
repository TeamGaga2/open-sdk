import { Client, type ClientOptions } from "@teamgaga/open-sdk";

export const TOKEN = "test-token";
export const BASE_URL = "http://teamgaga.test/api";

export interface RecordedRequest {
  method: string;
  url: URL;
  headers: Headers;
  body: string;
}

/** A success envelope. */
export function ok(data: unknown): Response {
  return Response.json({ status: true, code: 1000, message: "Ok", data, request_id: "r" });
}

/** A failure envelope. */
export function fail(code: number): Response {
  return Response.json({
    status: false,
    code,
    message: `error ${code}`,
    data: null,
    request_id: "r",
  });
}

/** Stands in for the platform. Records every request and answers with `respond`. */
export class FakeServer {
  respond: (request: RecordedRequest) => Response | Promise<Response> = () => ok(null);
  readonly requests: RecordedRequest[] = [];

  client(options: Partial<ClientOptions> = {}): Client {
    return new Client({
      token: TOKEN,
      baseUrl: BASE_URL,
      ...options,
      fetch: async (input, init) => {
        const request: RecordedRequest = {
          method: init.method ?? "GET",
          url: new URL(input),
          headers: new Headers(init.headers),
          body: typeof init.body === "string" ? init.body : "",
        };
        this.requests.push(request);
        return this.respond(request);
      },
    });
  }

  get last(): RecordedRequest {
    const last = this.requests.at(-1);
    if (last === undefined) throw new Error("no request was sent");
    return last;
  }

  lastJson(): unknown {
    return JSON.parse(this.last.body);
  }
}
