# Image decoding is a required dependency

Building an attachment from an image needs its dimensions and blur hash, and a blur hash can only be computed by decoding the whole image. We ship the decoders as required dependencies in all three SDKs (Rust `image`, Python Pillow, TypeScript `sharp`) so that the attachment helpers work out of the box, accepting that bots which only send messages also pay for them in install size and build time.

## Considered Options

- **Optional dependency** (Rust feature, Python extra, TypeScript optional peer dependency): no cost for bots that never post images, but users must opt in, and docs and CI must cover both combinations. Rejected in favour of the simpler experience.
- **No blur hash**: read only the file header for dimensions, with no new dependency. Rejected because attachments would differ from the ones the official clients send, and images in a circle would load without a blurred placeholder.

## Consequences

- `sharp` ships platform-specific native binaries, so the TypeScript SDK runs on Node only and may fail to install on unusual platforms.
