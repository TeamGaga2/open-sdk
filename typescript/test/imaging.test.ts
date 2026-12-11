/** The blur hash algorithm, format sniffing, and attachment file names. */
import { describe, expect, it } from "vitest";
import { blurHash, filenameFor, sniff } from "../src/imaging.js";

/** The pixel pattern behind the blur hash test vectors shared with the Rust and Python SDKs. */
function pattern(width: number, height: number): Uint8Array {
  const rgb = new Uint8Array(width * height * 3);
  let at = 0;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      rgb[at++] = Math.floor((x * 255) / Math.max(width - 1, 1));
      rgb[at++] = Math.floor((y * 255) / Math.max(height - 1, 1));
      rgb[at++] = (x * 31 + y * 17) % 256;
    }
  }
  return rgb;
}

function solid(r: number, g: number, b: number): Uint8Array {
  return Uint8Array.from({ length: 12 }, (_, i) => [r, g, b][i % 3] as number);
}

const bytes = (text: string) => Uint8Array.from(text, (c) => c.charCodeAt(0));

describe("blurHash", () => {
  it.each([
    [8, 6, "LyI5e_31fKxvz4NEfUnQeUf6fTf4"],
    [32, 32, "L$HetV2swwX8l}WCjue:gIfifPfi"],
    [64, 20, "L$HVF=2Y$4SgqSWVjtaygIfifPfi"],
  ] as const)("matches the shared vector for %dx%d", (width, height, expected) => {
    expect(blurHash(pattern(width, height), width, height, 4, 3)).toBe(expected);
  });

  it("matches the shared vectors for solid colors", () => {
    expect(blurHash(solid(255, 0, 0), 2, 2, 4, 3)).toBe("L~TI:j|cfQ|c|c|cfQ|cfQfQfQfQ");
    // The widely published blur hash of a black image; anchors the implementation to the spec.
    expect(blurHash(solid(0, 0, 0), 2, 2, 4, 3)).toBe("L00000fQfQfQfQfQfQfQfQfQfQfQ");
  });
});

describe("sniff", () => {
  it("goes by the file header only", () => {
    expect(sniff(Uint8Array.of(0xff, 0xd8, 0xff, 0xe0))?.contentType).toBe("image/jpeg");
    expect(sniff(Uint8Array.of(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a))?.contentType).toBe(
      "image/png",
    );
    expect(sniff(bytes("RIFF\0\0\0\0WEBPVP8 "))?.contentType).toBe("image/webp");
    expect(sniff(bytes("RIFF\0\0\0\0WAVEfmt "))).toBeUndefined();
    expect(sniff(bytes("GIF89a"))).toBeUndefined();
    expect(sniff(new Uint8Array())).toBeUndefined();
  });
});

describe("filenameFor", () => {
  it("takes the last segment of the URL path", () => {
    const png = { contentType: "image/png", extension: "png" };
    const jpeg = { contentType: "image/jpeg", extension: "jpg" };
    expect(filenameFor("https://cdn.x/a/b/pic.webp?x=1#y", png)).toBe("pic.webp");
    expect(filenameFor("https://cdn.x/", png)).toBe("image.png");
    expect(filenameFor("https://cdn.x", png)).toBe("image.png");
    expect(filenameFor("https://cdn.x/a/", jpeg)).toBe("image.jpg");
  });
});
