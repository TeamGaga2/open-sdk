/**
 * Image inspection for attachments: format sniffing, dimensions, and blur hash.
 *
 * @module
 */

import sharp from "sharp";
import { ImageError, ImageErrorKind } from "./errors.js";
import type { Attachment } from "./models.js";

/** Largest image the platform accepts, and the largest the SDK will download or decode, in bytes. */
export const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

/** One of the image formats the platform accepts. */
export interface ImageFormat {
  readonly contentType: string;
  readonly extension: string;
}

const JPEG: ImageFormat = { contentType: "image/jpeg", extension: "jpg" };
const PNG: ImageFormat = { contentType: "image/png", extension: "png" };
const WEBP: ImageFormat = { contentType: "image/webp", extension: "webp" };

const PNG_HEADER = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const JPEG_HEADER = [0xff, 0xd8, 0xff];
const RIFF = [0x52, 0x49, 0x46, 0x46];
const WEBP_TAG = [0x57, 0x45, 0x42, 0x50];

function hasBytes(bytes: Uint8Array, offset: number, expected: readonly number[]): boolean {
  if (bytes.length < offset + expected.length) return false;
  return expected.every((value, i) => bytes[offset + i] === value);
}

/**
 * Identify the format from the file header, the same way the server does.
 * The file name and any declared content type are ignored.
 *
 * @internal
 */
export function sniff(bytes: Uint8Array): ImageFormat | undefined {
  if (hasBytes(bytes, 0, JPEG_HEADER)) return JPEG;
  if (hasBytes(bytes, 0, PNG_HEADER)) return PNG;
  if (hasBytes(bytes, 0, RIFF) && hasBytes(bytes, 8, WEBP_TAG)) return WEBP;
  return undefined;
}

/**
 * File name for an attachment: the last path segment of the URL, or `image.<ext>`.
 *
 * @internal
 */
export function filenameFor(url: string, format: ImageFormat): string {
  let path = url.split(/[?#]/, 1)[0] ?? "";
  const scheme = path.indexOf("://");
  if (scheme !== -1) path = path.slice(scheme + 3);
  const slash = path.indexOf("/");
  const name = slash === -1 ? "" : path.slice(path.lastIndexOf("/") + 1);
  return name !== "" ? name : `image.${format.extension}`;
}

/**
 * Longest side of the copy the blur hash is computed from. A blur hash keeps only a few low
 * frequencies, so a small copy gives the same result far faster.
 */
const BLUR_HASH_SOURCE_SIDE = 64;
/** Blur hash components along x and y. Matches what the official clients send. */
const COMPONENTS_X = 4;
const COMPONENTS_Y = 3;

interface ImageInfo {
  format: ImageFormat;
  width: number;
  height: number;
  blurHash: string;
}

/** Decode an image and compute its dimensions and blur hash. */
async function inspect(bytes: Uint8Array): Promise<ImageInfo> {
  if (bytes.length > MAX_IMAGE_BYTES) throw new ImageError(ImageErrorKind.TooLarge);
  const format = sniff(bytes);
  if (format === undefined) throw new ImageError(ImageErrorKind.UnsupportedFormat);
  try {
    const image = sharp(bytes);
    const { width, height } = await image.metadata();
    if (!width || !height) throw new Error("the image has no dimensions");
    const small = await image
      .resize(BLUR_HASH_SOURCE_SIDE, BLUR_HASH_SOURCE_SIDE, { fit: "inside" })
      .removeAlpha()
      .toColourspace("srgb")
      .raw()
      .toBuffer({ resolveWithObject: true });
    return {
      format,
      width,
      height,
      blurHash: blurHash(
        toRgb(small.data, small.info.channels),
        small.info.width,
        small.info.height,
        COMPONENTS_X,
        COMPONENTS_Y,
      ),
    };
  } catch (err) {
    const detail = err instanceof Error ? err.message : String(err);
    throw new ImageError(ImageErrorKind.Decode, detail, { cause: err });
  }
}

/** Tightly packed RGB from raw pixels with any channel count. */
function toRgb(data: Uint8Array, channels: number): Uint8Array {
  if (channels === 3) return data;
  const pixels = data.length / channels;
  const rgb = new Uint8Array(pixels * 3);
  for (let i = 0; i < pixels; i++) {
    const at = i * channels;
    const grey = data[at] ?? 0;
    rgb[i * 3] = grey;
    rgb[i * 3 + 1] = channels >= 3 ? (data[at + 1] ?? 0) : grey;
    rgb[i * 3 + 2] = channels >= 3 ? (data[at + 2] ?? 0) : grey;
  }
  return rgb;
}

/**
 * Build an attachment for an image whose bytes you already have, such as one you just uploaded
 * with {@link Client.uploadImage}.
 *
 * `url` is where the image is hosted. It is not downloaded. The size, MIME type, dimensions, and
 * blur hash are computed from `bytes`. The file name is the last path segment of `url`, or
 * `image.<ext>` when the URL has none.
 *
 * Only JPEG, PNG, and WebP are supported, up to 5 MB.
 *
 * @throws {ImageError} `too_large`, `unsupported_format`, or `decode`.
 */
export async function attachmentFromImageBytes(
  url: string,
  bytes: Uint8Array,
): Promise<Attachment> {
  const info = await inspect(bytes);
  return {
    filename: filenameFor(url, info.format),
    url,
    size: bytes.length,
    contentType: info.format.contentType,
    width: info.width,
    height: info.height,
    blurHash: info.blurHash,
  };
}

// ---------------------------------------------------------------------------
// Blur hash (https://blurha.sh). The Rust and Python SDKs implement the same algorithm and share
// the test vectors in test/imaging.test.ts.
// ---------------------------------------------------------------------------

const BASE83 =
  "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

function base83(value: number, digits: number): string {
  let out = "";
  for (let i = digits - 1; i >= 0; i--) {
    out += BASE83[Math.floor(value / 83 ** i) % 83];
  }
  return out;
}

function srgbToLinear(value: number): number {
  const v = value / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

function linearToSrgb(value: number): number {
  const v = Math.min(Math.max(value, 0), 1);
  const scaled =
    v <= 0.0031308 ? v * 12.92 * 255 + 0.5 : (1.055 * v ** (1 / 2.4) - 0.055) * 255 + 0.5;
  return Math.trunc(scaled);
}

function signPow(value: number, exp: number): number {
  return Math.sign(value) * Math.abs(value) ** exp;
}

function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}

/**
 * Encode tightly packed 8-bit RGB pixels as a blur hash.
 *
 * @internal
 */
export function blurHash(
  rgb: Uint8Array,
  width: number,
  height: number,
  componentsX: number,
  componentsY: number,
): string {
  const linear = Float64Array.from(rgb, srgbToLinear);
  const factors: [number, number, number][] = [];
  for (let j = 0; j < componentsY; j++) {
    for (let i = 0; i < componentsX; i++) {
      const normalisation = i === 0 && j === 0 ? 1 : 2;
      let [r, g, b] = [0, 0, 0];
      for (let y = 0; y < height; y++) {
        const basisY = Math.cos((Math.PI * j * y) / height);
        for (let x = 0; x < width; x++) {
          const basis = Math.cos((Math.PI * i * x) / width) * basisY;
          const at = (y * width + x) * 3;
          r += basis * (linear[at] as number);
          g += basis * (linear[at + 1] as number);
          b += basis * (linear[at + 2] as number);
        }
      }
      const scale = normalisation / (width * height);
      factors.push([r * scale, g * scale, b * scale]);
    }
  }

  const dc = factors[0] as [number, number, number];
  const ac = factors.slice(1);
  let hash = base83(componentsX - 1 + (componentsY - 1) * 9, 1);

  let maximum = 1;
  if (ac.length === 0) {
    hash += base83(0, 1);
  } else {
    const actual = ac.flat().reduce((max, value) => Math.max(max, Math.abs(value)), 0);
    const quantised = clamp(Math.floor(actual * 166 - 0.5), 0, 82);
    hash += base83(quantised, 1);
    maximum = (quantised + 1) / 166;
  }

  hash += base83(linearToSrgb(dc[0]) * 65536 + linearToSrgb(dc[1]) * 256 + linearToSrgb(dc[2]), 4);

  const quantise = (value: number) =>
    clamp(Math.floor(signPow(value / maximum, 0.5) * 9 + 9.5), 0, 18);
  for (const [r, g, b] of ac) {
    hash += base83(quantise(r) * 19 * 19 + quantise(g) * 19 + quantise(b), 2);
  }
  return hash;
}
