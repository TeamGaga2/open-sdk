/**
 * Helpers that read loosely typed JSON from the server into strict values.
 *
 * Every helper throws {@link ParseError} on a value it cannot accept. The HTTP core turns that
 * into a `DecodeError`; the push connection turns it into an `unknown` event.
 *
 * @internal
 * @module
 */

export const U64_MAX = (1n << 64n) - 1n;

/** A response value has the wrong shape. */
export class ParseError extends Error {
  override name = "ParseError";
}

export type JsonObject = Readonly<Record<string, unknown>>;

function show(value: unknown): string {
  if (typeof value === "string") return JSON.stringify(value);
  if (typeof value === "bigint") return value.toString();
  try {
    return JSON.stringify(value) ?? String(value);
  } catch {
    return String(value);
  }
}

export function isObject(value: unknown): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function asObject(value: unknown, what: string): JsonObject {
  if (!isObject(value)) throw new ParseError(`${what} is not an object`);
  return value;
}

export function asArray(value: unknown, what: string): unknown[] {
  if (!Array.isArray(value)) throw new ParseError(`${what} is not an array`);
  return value;
}

function toBigInt(value: unknown): bigint | undefined {
  if (typeof value === "bigint") return value;
  if (typeof value === "number" && Number.isInteger(value)) return BigInt(value);
  if (typeof value === "string" && /^-?\d+$/.test(value)) return BigInt(value);
  return undefined;
}

/** An unsigned 64-bit ID, sent as a string or a number. Returned as a decimal string. */
export function idValue<T extends string = string>(value: unknown): T {
  const number =
    typeof value === "string" ? (/^\d+$/.test(value) ? BigInt(value) : undefined) : toBigInt(value);
  if (number === undefined) throw new ParseError(`expected an id, got ${show(value)}`);
  if (number < 0n || number > U64_MAX) throw new ParseError(`id ${show(value)} is out of range`);
  return number.toString() as T;
}

/** An optional ID. An empty string counts as absent. */
export function optIdValue<T extends string = string>(value: unknown): T | undefined {
  if (value === undefined || value === null || value === "") return undefined;
  return idValue<T>(value);
}

/** An integer sent as a JSON number. */
export function intValue(value: unknown): number {
  if (typeof value === "number" && Number.isInteger(value)) return value;
  if (typeof value === "bigint") return Number(value);
  throw new ParseError(`expected an integer, got ${show(value)}`);
}

/** A signed integer sent as a number or a string. An empty string counts as absent. */
export function flexIntValue(value: unknown): bigint | undefined {
  if (value === undefined || value === null || value === "") return undefined;
  const number = toBigInt(value);
  if (number === undefined) throw new ParseError(`expected an integer, got ${show(value)}`);
  return number;
}

/**
 * A permission bit mask sent as a number or a string.
 *
 * Permission values are stored as i64 on the server. When the high bit is set the number is
 * negative; it is converted bitwise to an unsigned value.
 */
export function permissionsValue(value: unknown): bigint {
  let number = flexIntValue(value);
  if (number === undefined) throw new ParseError("permissions is empty");
  if (number < 0n) number = BigInt.asUintN(64, number);
  if (number > U64_MAX) throw new ParseError(`permissions ${show(value)} is out of range`);
  return number;
}

export function strValue(value: unknown): string {
  if (typeof value !== "string") throw new ParseError(`expected a string, got ${show(value)}`);
  return value;
}

export function boolValue(value: unknown): boolean {
  if (typeof value !== "boolean") throw new ParseError(`expected a boolean, got ${show(value)}`);
  return value;
}

/** A boolean sent as `true`/`false` or as a number. */
export function flagValue(value: unknown): boolean {
  if (typeof value === "boolean") return value;
  return intValue(value) !== 0;
}

export function floatValue(value: unknown): number {
  if (typeof value === "number") return value;
  if (typeof value === "bigint") return Number(value);
  throw new ParseError(`expected a number, got ${show(value)}`);
}

function field<T>(key: string, value: unknown, convert: (value: unknown) => T): T {
  try {
    return convert(value);
  } catch (err) {
    if (err instanceof ParseError) throw new ParseError(`field \`${key}\`: ${err.message}`);
    throw err;
  }
}

/** A field that must be present and not null. */
export function required<T>(data: JsonObject, key: string, convert: (value: unknown) => T): T {
  const value = data[key];
  if (value === undefined || value === null) throw new ParseError(`missing field \`${key}\``);
  return field(key, value, convert);
}

/** A field that may be missing or null. */
export function optional<T>(
  data: JsonObject,
  key: string,
  convert: (value: unknown) => T,
): T | undefined {
  const value = data[key];
  if (value === undefined || value === null) return undefined;
  return field(key, value, convert);
}

/** A field that falls back to a default when missing or null. */
export function withDefault<T>(
  data: JsonObject,
  key: string,
  convert: (value: unknown) => T,
  fallback: T,
): T {
  return optional(data, key, convert) ?? fallback;
}

/** An optional ID field. An empty string counts as absent. */
export function optionalId<T extends string>(data: JsonObject, key: string): T | undefined {
  return field(key, data[key], (value) => optIdValue<T>(value));
}
