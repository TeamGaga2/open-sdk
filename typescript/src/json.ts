/**
 * Lossless JSON.
 *
 * The platform may send IDs and permission masks as JSON numbers larger than 2^53. A plain
 * `JSON.parse` would silently round them. These helpers keep every integer outside the safe
 * range as a `bigint`, and write `bigint` values back out as plain JSON numbers.
 *
 * @module
 */

type ReviverContext = { source?: string };
type RawJson = (text: string) => unknown;

const INTEGER = /^-?\d+$/;
const rawJSON = (JSON as unknown as { rawJSON?: RawJson }).rawJSON;

/** `JSON.parse`, but integers outside the safe range become `bigint`. */
export function parseJson(text: string): unknown {
  return JSON.parse(text, function revive(this: unknown, _key: string, value: unknown) {
    // biome-ignore lint/complexity/noArguments: the context argument is not in the TS lib types
    const context = arguments[2] as ReviverContext | undefined;
    if (
      typeof value === "number" &&
      !Number.isSafeInteger(value) &&
      context?.source !== undefined &&
      INTEGER.test(context.source)
    ) {
      return BigInt(context.source);
    }
    return value;
  });
}

/** `JSON.stringify` with no extra whitespace that writes a `bigint` as a JSON number. */
export function stringifyJson(value: unknown): string {
  return JSON.stringify(value, (_key, item: unknown) => {
    if (typeof item !== "bigint") return item;
    return rawJSON ? rawJSON(item.toString()) : item.toString();
  });
}
