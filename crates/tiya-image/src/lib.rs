//! Modular image decoder/encoder pipeline for Tiya Photos.

pub mod decoders;
pub mod probe;

use std::path::Path;
use tiya_core::{Dimensions, ImageFormat, TiyaError, TiyaResult};

/// Single frame of an animated image (GIF / Animated WebP).
#[derive(Debug, Clone)]
pub struct AnimationFrame {
    pub dimensions: Dimensions,
    pub rgba8: Vec<u8>,
    pub delay_ms: u32,
}

/// Decoded RGBA8 image buffer ready for GPU upload or editing.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub dimensions: Dimensions,
    pub rgba8: Vec<u8>,
    pub format: ImageFormat,
    pub frames: Vec<AnimationFrame>,
}

impl DecodedImage {
    pub fn byte_len(&self) -> usize {
        self.rgba8.len()
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }
}

/// Accurately reports which formats have active decoders in this build.
pub const fn is_format_supported(format: ImageFormat) -> bool {
    match format {
        ImageFormat::Jpeg
        | ImageFormat::Png
        | ImageFormat::Bmp
        | ImageFormat::Gif
        | ImageFormat::Tiff
        | ImageFormat::WebP
        | ImageFormat::Svg
        | ImageFormat::Ico
        | ImageFormat::Psd
        | ImageFormat::Dds
        | ImageFormat::SonyArw
        | ImageFormat::CanonCr2
        | ImageFormat::CanonCr3
        | ImageFormat::NikonNef
        | ImageFormat::FujifilmRaf
        | ImageFormat::AdobeDng => true,
        ImageFormat::Heic | ImageFormat::Avif => cfg!(windows),
    }
}

/// Probe image format from path extension.
pub fn probe_format(path: &Path) -> Option<ImageFormat> {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(ImageFormat::from_extension)
}

/// Decode an image file from disk using magic-byte probing and modular decoders.
pub fn decode_path(path: &Path) -> TiyaResult<DecodedImage> {
    if let Some(format) = probe_format(path).filter(|f| matches!(f, ImageFormat::Heic | ImageFormat::Avif)) {
        if is_format_supported(format) {
            return decoders::decode_wic_path(path, format);
        }
    }
    let bytes = std::fs::read(path)?;
    decode_bytes(&bytes, Some(path))
}

/// Decode a thumbnail-sized image from disk (uses WIC thumbnail/scaler for native raster formats).
pub fn decode_thumbnail(path: &Path, max_dim: u32) -> TiyaResult<DecodedImage> {
    if let Some(format) = probe_format(path).filter(|f| {
        matches!(
            f,
            ImageFormat::Jpeg
                | ImageFormat::Png
                | ImageFormat::Bmp
                | ImageFormat::Tiff
                | ImageFormat::Ico
                | ImageFormat::Heic
                | ImageFormat::Avif
        )
    }) {
        if is_format_supported(format) {
            if let Ok(img) = decoders::decode_wic_thumbnail_path(path, format, max_dim) {
                return Ok(img);
            }
        }
    }
    decode_path(path)
}

/// Extract an embedded fast preview (e.g., JPEG/HEIC/AVIF, PSD, or Camera RAW thumbnail) if available.
pub fn decode_embedded_preview(path: &Path) -> Option<DecodedImage> {
    let format = probe_format(path)?;
    if matches!(format, ImageFormat::Jpeg | ImageFormat::Heic | ImageFormat::Avif)
        && is_format_supported(format)
    {
        return decoders::decode_wic_preview_path(path, format);
    }
    if format == ImageFormat::Psd {
        return decoders::decode_psd_preview_path(path);
    }
    if format.is_raw() {
        return decoders::decode_raw_preview_path(path, format);
    }
    None
}

/// Cost tier for background preview/preload scheduling (inspired by FlyPhotos PreviewPolicy).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewTier {
    Light,
    Heavy,
    Skip,
}

/// Classify a file into Light / Heavy / Skip using cheap metadata + header dimension probes
/// so giant images (e.g. >100–300 MP) do not spike RAM/CPU during background preloading.
pub fn classify_preview(path: &Path) -> PreviewTier {
    let Some(format) = probe_format(path) else {
        return PreviewTier::Skip;
    };
    let file_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if file_len > 256 * 1024 * 1024 {
        return PreviewTier::Skip;
    }

    if format == ImageFormat::Dds {
        return if file_len <= 32 * 1024 * 1024 {
            PreviewTier::Light
        } else {
            PreviewTier::Heavy
        };
    }

    if format.is_raw() {
        return if file_len > 180 * 1024 * 1024 {
            PreviewTier::Skip
        } else {
            PreviewTier::Heavy
        };
    }

    if let Ok((w, h)) = image::image_dimensions(path) {
        if w > 65_535 || h > 65_535 {
            return PreviewTier::Skip;
        }
        let mp = (w as u64).saturating_mul(h as u64) / 1_000_000;
        return match format {
            ImageFormat::Jpeg => {
                if mp <= 40 {
                    PreviewTier::Light
                } else if mp <= 300 {
                    PreviewTier::Heavy
                } else {
                    PreviewTier::Skip
                }
            }
            ImageFormat::Heic | ImageFormat::Avif => {
                if mp <= 24 {
                    PreviewTier::Light
                } else if mp <= 100 {
                    PreviewTier::Heavy
                } else {
                    PreviewTier::Skip
                }
            }
            _ => {
                if mp <= 16 {
                    PreviewTier::Light
                } else if mp <= 100 {
                    PreviewTier::Heavy
                } else {
                    PreviewTier::Skip
                }
            }
        };
    }

    if file_len > 64 * 1024 * 1024 {
        PreviewTier::Heavy
    } else {
        PreviewTier::Light
    }
}

/// Fast display-sized preview decode (uses WIC hardware/SIMD scaler for native formats, or embedded PSD/RAW previews).
pub fn decode_display_preview(path: &Path, max_dim: u32) -> Option<DecodedImage> {
    let format = probe_format(path)?;
    if matches!(
        format,
        ImageFormat::Jpeg
            | ImageFormat::Png
            | ImageFormat::Bmp
            | ImageFormat::Tiff
            | ImageFormat::Ico
            | ImageFormat::Heic
            | ImageFormat::Avif
    ) && is_format_supported(format)
    {
        return decoders::decode_wic_thumbnail_path(path, format, max_dim).ok();
    }
    if format == ImageFormat::Psd {
        return decoders::decode_psd_preview_path(path);
    }
    if format.is_raw() {
        return decoders::decode_raw_preview_path(path, format);
    }
    None
}

/// Decode an image from in-memory bytes with optional path hint.
pub fn decode_bytes(bytes: &[u8], path_hint: Option<&Path>) -> TiyaResult<DecodedImage> {
    let format = probe::probe_bytes_and_path(bytes, path_hint).ok_or_else(|| {
        TiyaError::UnsupportedFormat(
            path_hint
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "unknown bytes".into()),
        )
    })?;

    if !is_format_supported(format) {
        return Err(TiyaError::UnsupportedFormat(format!(
            "{} decoder is not yet enabled in this build",
            format.display_name()
        )));
    }

    match format {
        ImageFormat::Gif | ImageFormat::WebP => decoders::decode_animated(bytes, format),
        ImageFormat::Svg => decoders::decode_svg(bytes, 2048),
        ImageFormat::Psd => decoders::decode_psd(bytes),
        ImageFormat::Dds => decoders::decode_dds(bytes),
        ImageFormat::Heic | ImageFormat::Avif => decoders::decode_wic(bytes, format),
        fmt if fmt.is_raw() => decoders::decode_raw(bytes, fmt),
        _ => decoders::decode_standard_raster(bytes, format),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use std::io::Cursor;

    fn sample_rgba() -> ImageBuffer<Rgba<u8>, Vec<u8>> {
        ImageBuffer::from_fn(8, 6, |x, y| {
            Rgba([(x * 30) as u8, (y * 40) as u8, 200, 255])
        })
    }

    #[test]
    fn probe_known_extensions() {
        assert_eq!(probe_format(Path::new("photo.ARW")), Some(ImageFormat::SonyArw));
        assert_eq!(probe_format(Path::new("logo.svg")), Some(ImageFormat::Svg));
        assert_eq!(probe_format(Path::new("readme.md")), None);
    }

    #[test]
    fn capability_reporting_is_honest() {
        assert!(is_format_supported(ImageFormat::Jpeg));
        assert!(is_format_supported(ImageFormat::Psd));
        assert!(is_format_supported(ImageFormat::Dds));
        assert!(is_format_supported(ImageFormat::Svg));
        assert!(is_format_supported(ImageFormat::SonyArw));
        assert!(is_format_supported(ImageFormat::CanonCr2));
        assert!(is_format_supported(ImageFormat::CanonCr3));
        assert!(is_format_supported(ImageFormat::NikonNef));
        assert!(is_format_supported(ImageFormat::FujifilmRaf));
        assert!(is_format_supported(ImageFormat::AdobeDng));
        assert_eq!(is_format_supported(ImageFormat::Heic), cfg!(windows));
        assert_eq!(is_format_supported(ImageFormat::Avif), cfg!(windows));
    }

    #[test]
    fn decode_standard_formats_roundtrip() {
        let img = image::DynamicImage::ImageRgba8(sample_rgba());
        for (fmt, img_fmt) in [
            (ImageFormat::Png, image::ImageFormat::Png),
            (ImageFormat::Bmp, image::ImageFormat::Bmp),
            (ImageFormat::Tiff, image::ImageFormat::Tiff),
            (ImageFormat::Ico, image::ImageFormat::Ico),
            (ImageFormat::WebP, image::ImageFormat::WebP),
            (ImageFormat::Gif, image::ImageFormat::Gif),
        ] {
            let mut buf = Vec::new();
            img.write_to(&mut Cursor::new(&mut buf), img_fmt)
                .expect("encode");
            let decoded = decode_bytes(&buf, None).expect("decode");
            assert_eq!(decoded.format, fmt);
            assert_eq!(decoded.dimensions, Dimensions::new(8, 6));
            assert_eq!(decoded.rgba8.len(), 8 * 6 * 4);
        }

        // JPEG (RGB8)
        let mut jpg_buf = Vec::new();
        image::DynamicImage::ImageRgb8(sample_rgba().into_raw().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>().pipe_rgb(8, 6))
            .write_to(&mut Cursor::new(&mut jpg_buf), image::ImageFormat::Jpeg)
            .expect("encode jpeg");
        let decoded_jpg = decode_bytes(&jpg_buf, None).expect("decode jpeg");
        assert_eq!(decoded_jpg.format, ImageFormat::Jpeg);
        assert_eq!(decoded_jpg.dimensions, Dimensions::new(8, 6));
    }

    trait IntoRgbImage {
        fn pipe_rgb(self, w: u32, h: u32) -> image::RgbImage;
    }
    impl IntoRgbImage for Vec<u8> {
        fn pipe_rgb(self, w: u32, h: u32) -> image::RgbImage {
            image::RgbImage::from_raw(w, h, self).expect("rgb")
        }
    }

    #[test]
    fn decode_svg_works() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#6366F1"/></svg>"##;
        let decoded = decode_bytes(svg, None).expect("decode svg");
        assert_eq!(decoded.format, ImageFormat::Svg);
        assert!(decoded.dimensions.width >= 16);
        assert_eq!(decoded.rgba8[0], 0x63);
        assert_eq!(decoded.rgba8[1], 0x66);
        assert_eq!(decoded.rgba8[2], 0xF1);
    }

    #[test]
    fn decode_dds_works() {
        let img = sample_rgba();
        let dds = image_dds::dds_from_image(
            &img,
            image_dds::ImageFormat::Rgba8Unorm,
            image_dds::Quality::Fast,
            image_dds::Mipmaps::Disabled,
        )
        .expect("dds encode");
        let mut buf = Vec::new();
        dds.write(&mut buf).expect("dds write");
        let decoded = decode_bytes(&buf, None).expect("decode dds");
        assert_eq!(decoded.format, ImageFormat::Dds);
        assert_eq!(decoded.dimensions, Dimensions::new(8, 6));
    }

    #[test]
    fn corrupt_images_fail_safely() {
        let corrupt_png = b"\x89PNG\r\n\x1a\nCORRUPT_DATA";
        assert!(decode_bytes(corrupt_png, None).is_err());

        let corrupt_psd = b"8BPS\x00\x01BAD";
        assert!(decode_bytes(corrupt_psd, None).is_err());

        let corrupt_svg = b"<svg><broken";
        assert!(decode_bytes(corrupt_svg, None).is_err());

        let corrupt_arw = b"II*\x00CORRUPT_ARW";
        assert!(decode_bytes(corrupt_arw, Some(Path::new("bad.arw"))).is_err());

        let corrupt_heic = b"\x00\x00\x00\x18ftypheicCORRUPT";
        assert!(decode_bytes(corrupt_heic, Some(Path::new("bad.heic"))).is_err());
    }
}
