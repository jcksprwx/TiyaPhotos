//! Magic-byte and extension-based image format probing.

use std::path::Path;
use tiya_core::ImageFormat;

/// Probe format from magic bytes first, falling back to file extension.
pub fn probe_bytes_and_path(bytes: &[u8], path: Option<&Path>) -> Option<ImageFormat> {
    if let Some(fmt) = probe_magic_bytes(bytes) {
        return Some(fmt);
    }
    path.and_then(|p| {
        p.extension()
            .and_then(|e| e.to_str())
            .and_then(ImageFormat::from_extension)
    })
}

/// Identify common image containers by their leading magic bytes.
pub fn probe_magic_bytes(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.len() >= 8 && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(ImageFormat::Png);
    }
    if bytes.len() >= 2 && &bytes[0..2] == b"BM" {
        return Some(ImageFormat::Bmp);
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Some(ImageFormat::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageFormat::WebP);
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"8BPS" {
        return Some(ImageFormat::Psd);
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"DDS " {
        return Some(ImageFormat::Dds);
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x00, 0x00, 0x01, 0x00] {
        return Some(ImageFormat::Ico);
    }
    if bytes.len() >= 4
        && (bytes[0..4] == [0x49, 0x49, 0x2A, 0x00] || bytes[0..4] == [0x4D, 0x4D, 0x00, 0x2A])
    {
        return Some(ImageFormat::Tiff);
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" {
            return Some(ImageFormat::Avif);
        }
        if brand == b"heic" || brand == b"heix" || brand == b"mif1" || brand == b"msf1" {
            return Some(ImageFormat::Heic);
        }
    }
    let trimmed = bytes
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(64)
        .collect::<Vec<u8>>();
    if let Ok(s) = std::str::from_utf8(&trimmed) {
        if s.starts_with("<svg") || s.starts_with("<?xml") {
            return Some(ImageFormat::Svg);
        }
    }
    None
}
