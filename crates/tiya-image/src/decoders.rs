//! Modular format decoders for Tiya Photos.

use crate::{AnimationFrame, DecodedImage};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::AnimationDecoder;
use std::io::Cursor;
use tiya_core::{Dimensions, ImageFormat, TiyaError, TiyaResult};

/// Decode a standard raster image using the `image` crate (JPEG, PNG, BMP, TIFF, ICO, static GIF/WebP).
pub fn decode_standard_raster(bytes: &[u8], format: ImageFormat) -> TiyaResult<DecodedImage> {
    let img_fmt = match format {
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Bmp => image::ImageFormat::Bmp,
        ImageFormat::Gif => image::ImageFormat::Gif,
        ImageFormat::Tiff => image::ImageFormat::Tiff,
        ImageFormat::WebP => image::ImageFormat::WebP,
        ImageFormat::Ico => image::ImageFormat::Ico,
        other => {
            return Err(TiyaError::UnsupportedFormat(format!(
                "{} is not handled by standard raster decoder",
                other.display_name()
            )))
        }
    };

    let dyn_img = image::load_from_memory_with_format(bytes, img_fmt)
        .map_err(|e| TiyaError::Decode(e.to_string()))?;
    let rgba = dyn_img.to_rgba8();
    let (width, height) = rgba.dimensions();

    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: rgba.into_raw(),
        format,
        frames: Vec::new(),
    })
}

/// Decode animated GIF or animated WebP into individual RGBA8 frames + delays.
pub fn decode_animated(bytes: &[u8], format: ImageFormat) -> TiyaResult<DecodedImage> {
    let frames_iter: Vec<image::Frame> = match format {
        ImageFormat::Gif => {
            let decoder =
                GifDecoder::new(Cursor::new(bytes)).map_err(|e| TiyaError::Decode(e.to_string()))?;
            decoder
                .into_frames()
                .collect_frames()
                .map_err(|e| TiyaError::Decode(e.to_string()))?
        }
        ImageFormat::WebP => {
            let decoder = WebPDecoder::new(Cursor::new(bytes))
                .map_err(|e| TiyaError::Decode(e.to_string()))?;
            if !decoder.has_animation() {
                return decode_standard_raster(bytes, ImageFormat::WebP);
            }
            decoder
                .into_frames()
                .collect_frames()
                .map_err(|e| TiyaError::Decode(e.to_string()))?
        }
        _ => return decode_standard_raster(bytes, format),
    };

    if frames_iter.is_empty() {
        return Err(TiyaError::Decode("Animated image contains 0 frames".into()));
    }

    let first = &frames_iter[0];
    let (width, height) = first.buffer().dimensions();
    let first_rgba = first.buffer().as_raw().clone();

    let anim_frames = if frames_iter.len() > 1 {
        frames_iter
            .into_iter()
            .map(|f| {
                let (num, den) = f.delay().numer_denom_ms();
                let delay_ms = if den == 0 { 100 } else { (num / den).max(16) };
                let (fw, fh) = f.buffer().dimensions();
                AnimationFrame {
                    dimensions: Dimensions::new(fw, fh),
                    rgba8: f.into_buffer().into_raw(),
                    delay_ms,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: first_rgba,
        format,
        frames: anim_frames,
    })
}

/// Rasterize an SVG document to RGBA8 using `resvg` + `tiny-skia`, capped at `max_side`.
pub fn decode_svg(bytes: &[u8], max_side: u32) -> TiyaResult<DecodedImage> {
    let opt = resvg::usvg::Options::default();
    let tree =
        resvg::usvg::Tree::from_data(bytes, &opt).map_err(|e| TiyaError::Decode(e.to_string()))?;

    let svg_size = tree.size();
    let src_w = svg_size.width().max(1.0);
    let src_h = svg_size.height().max(1.0);
    let scale = (max_side as f32 / src_w.max(src_h)).min(4.0).max(1.0);
    let target_w = ((src_w * scale).round() as u32).clamp(1, max_side.max(1));
    let target_h = ((src_h * scale).round() as u32).clamp(1, max_side.max(1));

    let mut pixmap = tiny_skia::Pixmap::new(target_w, target_h)
        .ok_or_else(|| TiyaError::Decode("Failed to allocate SVG pixmap".into()))?;
    let transform = tiny_skia::Transform::from_scale(
        target_w as f32 / src_w,
        target_h as f32 / src_h,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia stores premultiplied RGBA; convert to straight RGBA8 for uniform pipeline.
    let mut rgba8 = pixmap.take();
    for px in rgba8.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
        }
    }

    Ok(DecodedImage {
        dimensions: Dimensions::new(target_w, target_h),
        rgba8,
        format: ImageFormat::Svg,
        frames: Vec::new(),
    })
}

/// Decode Adobe Photoshop PSD composite image to RGBA8.
pub fn decode_psd(bytes: &[u8]) -> TiyaResult<DecodedImage> {
    let psd = psd::Psd::from_bytes(bytes).map_err(|e| TiyaError::Decode(format!("{e:?}")))?;
    let width = psd.width();
    let height = psd.height();
    let rgba8 = psd.rgba();
    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8,
        format: ImageFormat::Psd,
        frames: Vec::new(),
    })
}

/// Decode DirectDraw Surface (DDS) texture to RGBA8.
pub fn decode_dds(bytes: &[u8]) -> TiyaResult<DecodedImage> {
    let dds = image_dds::ddsfile::Dds::read(&mut Cursor::new(bytes))
        .map_err(|e| TiyaError::Decode(e.to_string()))?;
    let rgba = image_dds::image_from_dds(&dds, 0)
        .map_err(|e| TiyaError::Decode(e.to_string()))?;
    let (width, height) = rgba.dimensions();
    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: rgba.into_raw(),
        format: ImageFormat::Dds,
        frames: Vec::new(),
    })
}

/// Decode Camera RAW (Sony ARW, Canon CR2/CR3, Nikon NEF, Fujifilm RAF, Adobe DNG).
/// Prioritizes embedded full/preview JPEG for instant display, falling back to full RAW development.
pub fn decode_raw(bytes: &[u8], format: ImageFormat) -> TiyaResult<DecodedImage> {
    use rawler::decoders::RawDecodeParams;
    use rawler::imgop::develop::RawDevelop;
    use rawler::rawsource::RawSource;

    let raw_source = RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&raw_source)
        .map_err(|e| TiyaError::Decode(format!("RAW decoder init failed: {e}")))?;

    let params = RawDecodeParams::default();

    // 1. Try embedded full-size or preview image first (fast path for Sony ARW & RAW browsing)
    if let Ok(Some(preview)) = decoder.full_image(&raw_source, &params) {
        let rgba = preview.to_rgba8();
        let (width, height) = rgba.dimensions();
        return Ok(DecodedImage {
            dimensions: Dimensions::new(width, height),
            rgba8: rgba.into_raw(),
            format,
            frames: Vec::new(),
        });
    }
    if let Ok(Some(preview)) = decoder.preview_image(&raw_source, &params) {
        let rgba = preview.to_rgba8();
        let (width, height) = rgba.dimensions();
        return Ok(DecodedImage {
            dimensions: Dimensions::new(width, height),
            rgba8: rgba.into_raw(),
            format,
            frames: Vec::new(),
        });
    }

    // 2. Fall back to full sensor RAW decode + development
    let raw_image = decoder
        .raw_image(&raw_source, &params, false)
        .map_err(|e| TiyaError::Decode(format!("RAW sensor decode failed: {e}")))?;
    let developer = RawDevelop::default();
    let developed = developer
        .develop_intermediate(&raw_image)
        .map_err(|e| TiyaError::Decode(format!("RAW develop failed: {e}")))?;
    let dyn_img = developed
        .to_dynamic_image()
        .ok_or_else(|| TiyaError::Decode("RAW development produced empty image".into()))?;
    let rgba = dyn_img.to_rgba8();
    let (width, height) = rgba.dimensions();

    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: rgba.into_raw(),
        format,
        frames: Vec::new(),
    })
}
