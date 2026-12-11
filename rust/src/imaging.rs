//! Image inspection for attachments: format sniffing, dimensions, and blur hash.

use ::image::{DynamicImage, ImageFormat};

use crate::error::ImageError;

/// Largest image the platform accepts, and the largest the SDK will download or decode.
pub(crate) const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// The image formats the platform accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Jpeg,
    Png,
    Webp,
}

impl Format {
    pub(crate) fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    fn decoder(self) -> ImageFormat {
        match self {
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Png => ImageFormat::Png,
            Self::Webp => ImageFormat::WebP,
        }
    }
}

/// Identify the format from the file header, the same way the server does.
/// The file name and any declared content type are ignored.
pub(crate) fn sniff(bytes: &[u8]) -> Option<Format> {
    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    const JPEG: [u8; 3] = [0xFF, 0xD8, 0xFF];
    if bytes.starts_with(&JPEG) {
        Some(Format::Jpeg)
    } else if bytes.starts_with(&PNG) {
        Some(Format::Png)
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some(Format::Webp)
    } else {
        None
    }
}

/// What an attachment needs to know about an image.
#[derive(Debug)]
pub(crate) struct ImageInfo {
    pub(crate) format: Format,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) blur_hash: String,
}

/// Longest side of the copy the blur hash is computed from. A blur hash keeps only a few
/// low frequencies, so a small copy gives the same result far faster.
const BLUR_HASH_SOURCE_SIDE: u32 = 64;
/// Blur hash components along x and y. Matches what the official clients send.
const COMPONENTS_X: usize = 4;
const COMPONENTS_Y: usize = 3;

/// Decode an image and compute its dimensions and blur hash.
pub(crate) fn inspect(bytes: &[u8]) -> Result<ImageInfo, ImageError> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let format = sniff(bytes).ok_or(ImageError::UnsupportedFormat)?;
    let decoded: DynamicImage = ::image::load_from_memory_with_format(bytes, format.decoder())
        .map_err(|err| ImageError::Decode(Box::new(err)))?;
    let (width, height) = (decoded.width(), decoded.height());
    let small = decoded
        .thumbnail(BLUR_HASH_SOURCE_SIDE, BLUR_HASH_SOURCE_SIDE)
        .to_rgb8();
    let blur_hash = blur_hash(
        small.as_raw(),
        small.width() as usize,
        small.height() as usize,
        COMPONENTS_X,
        COMPONENTS_Y,
    );
    Ok(ImageInfo {
        format,
        width,
        height,
        blur_hash,
    })
}

/// File name for an attachment: the last path segment of the URL, or `image.<ext>`.
pub(crate) fn filename_for(url: &str, format: Format) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    match path.split_once('/').map(|(_, p)| p.rsplit('/').next()) {
        Some(Some(name)) if !name.is_empty() => name.to_string(),
        _ => format!("image.{}", format.extension()),
    }
}

// ---------------------------------------------------------------------------
// Blur hash (https://blurha.sh). The Python and TypeScript SDKs implement the same
// algorithm and share the test vectors below.
// ---------------------------------------------------------------------------

const BASE83: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

fn push_base83(out: &mut String, value: u32, digits: u32) {
    for i in (0..digits).rev() {
        let digit = (value / 83u32.pow(i)) % 83;
        out.push(BASE83[digit as usize] as char);
    }
}

fn srgb_to_linear(value: u8) -> f64 {
    let v = f64::from(value) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f64) -> u32 {
    let v = value.clamp(0.0, 1.0);
    let scaled = if v <= 0.003_130_8 {
        v * 12.92 * 255.0 + 0.5
    } else {
        (1.055 * v.powf(1.0 / 2.4) - 0.055) * 255.0 + 0.5
    };
    scaled as u32
}

fn sign_pow(value: f64, exp: f64) -> f64 {
    value.abs().powf(exp).copysign(value)
}

/// Encode tightly packed 8-bit RGB pixels as a blur hash.
pub(crate) fn blur_hash(
    rgb: &[u8],
    width: usize,
    height: usize,
    components_x: usize,
    components_y: usize,
) -> String {
    use std::f64::consts::PI;

    let linear: Vec<f64> = rgb.iter().map(|&v| srgb_to_linear(v)).collect();
    let mut factors: Vec<[f64; 3]> = Vec::with_capacity(components_x * components_y);
    for j in 0..components_y {
        for i in 0..components_x {
            let normalisation = if i == 0 && j == 0 { 1.0 } else { 2.0 };
            let mut sum = [0.0f64; 3];
            for y in 0..height {
                let basis_y = (PI * j as f64 * y as f64 / height as f64).cos();
                for x in 0..width {
                    let basis = (PI * i as f64 * x as f64 / width as f64).cos() * basis_y;
                    let at = (y * width + x) * 3;
                    sum[0] += basis * linear[at];
                    sum[1] += basis * linear[at + 1];
                    sum[2] += basis * linear[at + 2];
                }
            }
            let scale = normalisation / (width * height) as f64;
            factors.push([sum[0] * scale, sum[1] * scale, sum[2] * scale]);
        }
    }

    let (dc, ac) = (factors[0], &factors[1..]);
    let mut hash = String::with_capacity(4 + 2 * factors.len());
    push_base83(
        &mut hash,
        ((components_x - 1) + (components_y - 1) * 9) as u32,
        1,
    );

    let maximum = if ac.is_empty() {
        push_base83(&mut hash, 0, 1);
        1.0
    } else {
        let actual = ac
            .iter()
            .flatten()
            .fold(0.0f64, |max, value| max.max(value.abs()));
        let quantised = (actual * 166.0 - 0.5).floor().clamp(0.0, 82.0) as u32;
        push_base83(&mut hash, quantised, 1);
        f64::from(quantised + 1) / 166.0
    };

    let dc_value =
        (linear_to_srgb(dc[0]) << 16) + (linear_to_srgb(dc[1]) << 8) + linear_to_srgb(dc[2]);
    push_base83(&mut hash, dc_value, 4);

    for factor in ac {
        let quantise = |value: f64| {
            (sign_pow(value / maximum, 0.5) * 9.0 + 9.5)
                .floor()
                .clamp(0.0, 18.0) as u32
        };
        let value = quantise(factor[0]) * 19 * 19 + quantise(factor[1]) * 19 + quantise(factor[2]);
        push_base83(&mut hash, value, 2);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pixel pattern behind the shared blur hash test vectors.
    fn pattern(width: usize, height: usize) -> Vec<u8> {
        let mut rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                rgb.push(((x * 255) / (width - 1).max(1)) as u8);
                rgb.push(((y * 255) / (height - 1).max(1)) as u8);
                rgb.push(((x * 31 + y * 17) % 256) as u8);
            }
        }
        rgb
    }

    #[test]
    fn blur_hash_matches_the_shared_vectors() {
        for (width, height, expected) in VECTORS {
            let hash = blur_hash(&pattern(width, height), width, height, 4, 3);
            assert_eq!(hash, expected, "{width}x{height}");
        }
        assert_eq!(blur_hash(&[255, 0, 0].repeat(4), 2, 2, 4, 3), SOLID_RED);
        assert_eq!(blur_hash(&[0, 0, 0].repeat(4), 2, 2, 4, 3), SOLID_BLACK);
    }

    const VECTORS: [(usize, usize, &str); 3] = [
        (8, 6, "LyI5e_31fKxvz4NEfUnQeUf6fTf4"),
        (32, 32, "L$HetV2swwX8l}WCjue:gIfifPfi"),
        (64, 20, "L$HVF=2Y$4SgqSWVjtaygIfifPfi"),
    ];
    const SOLID_RED: &str = "L~TI:j|cfQ|c|c|cfQ|cfQfQfQfQ";
    /// The widely published blur hash of a black image; anchors the implementation to the spec.
    const SOLID_BLACK: &str = "L00000fQfQfQfQfQfQfQfQfQfQfQ";

    #[test]
    fn sniffs_by_file_header_only() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Format::Jpeg));
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            Some(Format::Png)
        );
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(Format::Webp));
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVEfmt "), None);
        assert_eq!(sniff(b"GIF89a"), None);
        assert_eq!(sniff(&[]), None);
    }

    #[test]
    fn filename_comes_from_the_url_path() {
        let f = Format::Png;
        assert_eq!(
            filename_for("https://cdn.x/a/b/pic.webp?x=1#y", f),
            "pic.webp"
        );
        assert_eq!(filename_for("https://cdn.x/", f), "image.png");
        assert_eq!(filename_for("https://cdn.x", f), "image.png");
        assert_eq!(filename_for("https://cdn.x/a/", Format::Jpeg), "image.jpg");
    }
}
