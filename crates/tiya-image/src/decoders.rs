//! Modular format decoders for Tiya Photos.

use crate::{AnimationFrame, DecodedImage};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::AnimationDecoder;
use std::io::Cursor;
use tiya_core::{Dimensions, ImageFormat, TiyaError, TiyaResult};

fn exif_orientation_from_bytes(bytes: &[u8]) -> u32 {
    let Ok(exif_data) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return 1;
    };
    exif_data
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(1)
}

#[cfg(windows)]
fn exif_orientation_from_path(path: &std::path::Path) -> u32 {
    let Ok(file) = std::fs::File::open(path) else {
        return 1;
    };
    let mut reader = std::io::BufReader::new(file);
    let Ok(exif_data) = exif::Reader::new().read_from_container(&mut reader) else {
        return 1;
    };
    exif_data
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(1)
}

#[cfg(windows)]
fn apply_exif_orientation_decoded(decoded: DecodedImage, orientation: u32) -> DecodedImage {
    if orientation <= 1 || orientation > 8 {
        return decoded;
    }
    let Some(buf) = image::RgbaImage::from_raw(
        decoded.dimensions.width,
        decoded.dimensions.height,
        decoded.rgba8.clone(),
    ) else {
        return decoded;
    };
    let rotated = apply_exif_orientation(image::DynamicImage::ImageRgba8(buf), orientation).to_rgba8();
    let (w, h) = rotated.dimensions();
    DecodedImage {
        dimensions: Dimensions::new(w, h),
        rgba8: rotated.into_raw(),
        format: decoded.format,
        frames: decoded.frames,
    }
}

fn apply_exif_orientation(dyn_img: image::DynamicImage, orientation: u32) -> image::DynamicImage {
    match orientation {
        2 => dyn_img.fliph(),
        3 => dyn_img.rotate180(),
        4 => dyn_img.flipv(),
        5 => dyn_img.rotate90().fliph(),
        6 => dyn_img.rotate90(),
        7 => dyn_img.rotate270().fliph(),
        8 => dyn_img.rotate270(),
        _ => dyn_img,
    }
}

fn extract_icc_profile(bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    match format {
        ImageFormat::Jpeg => {
            let mut dec = image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes)).ok()?;
            dec.icc_profile().ok().flatten()
        }
        ImageFormat::Png => {
            let mut dec = image::codecs::png::PngDecoder::new(Cursor::new(bytes)).ok()?;
            dec.icc_profile().ok().flatten()
        }
        ImageFormat::WebP => {
            let mut dec = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
            dec.icc_profile().ok().flatten()
        }
        ImageFormat::Tiff => {
            let mut dec = image::codecs::tiff::TiffDecoder::new(Cursor::new(bytes)).ok()?;
            dec.icc_profile().ok().flatten()
        }
        _ => None,
    }
}

fn apply_icc_to_srgb(rgba: &mut [u8], icc_bytes: &[u8]) {
    let Some(in_profile) = qcms::Profile::new_from_slice(icc_bytes, false) else {
        return;
    };
    let out_profile = qcms::Profile::new_sRGB();
    let Some(transform) = qcms::Transform::new(
        &in_profile,
        &out_profile,
        qcms::DataType::RGBA8,
        qcms::Intent::Perceptual,
    ) else {
        return;
    };
    transform.apply(rgba);
}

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

    let dyn_img = match image::load_from_memory_with_format(bytes, img_fmt) {
        Ok(img) => img,
        Err(first_err) => match image::load_from_memory(bytes) {
            Ok(img) => img,
            Err(_) => {
                #[cfg(windows)]
                if let Ok(wic) = decode_wic(bytes, format) {
                    return Ok(wic);
                }
                return Err(TiyaError::Decode(first_err.to_string()));
            }
        },
    };
    let orientation = exif_orientation_from_bytes(bytes);
    let dyn_img = apply_exif_orientation(dyn_img, orientation);
    let rgba = dyn_img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut raw = rgba.into_raw();
    if let Some(icc) = extract_icc_profile(bytes, format) {
        apply_icc_to_srgb(&mut raw, &icc);
    }

    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: raw,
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

/// Extract an embedded JPEG thumbnail from a PSD's Image Resources section (8BIM 1036) in ~1ms.
pub fn decode_psd_preview_path(path: &std::path::Path) -> Option<DecodedImage> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 512 * 1024];
    let n = file.read(&mut buf).ok()?;
    let data = &buf[..n];
    if data.len() < 34 || &data[0..4] != b"8BPS" {
        return None;
    }
    let mut pos = 26usize;
    let color_len = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
    pos = pos.checked_add(4 + color_len)?;
    let res_len = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
    pos += 4;
    let res_end = pos.saturating_add(res_len).min(data.len());

    while pos + 12 <= res_end {
        if &data[pos..pos + 4] != b"8BIM" {
            break;
        }
        let id = u16::from_be_bytes([data[pos + 4], data[pos + 5]]);
        pos += 6;
        let name_len = *data.get(pos)? as usize;
        let name_total = (1 + name_len + 1) & !1;
        pos = pos.checked_add(name_total)?;
        let size = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        if pos + size > res_end {
            break;
        }
        if id == 1036 && size > 28 {
            let jpeg_bytes = &data[pos + 28..pos + size];
            if let Ok(img) = image::load_from_memory_with_format(jpeg_bytes, image::ImageFormat::Jpeg) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                return Some(DecodedImage {
                    dimensions: Dimensions::new(w, h),
                    rgba8: rgba.into_raw(),
                    format: ImageFormat::Psd,
                    frames: Vec::new(),
                });
            }
        }
        pos = pos.checked_add((size + 1) & !1)?;
    }
    None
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

fn is_rgba_blank(rgba: &[u8]) -> bool {
    let px_count = rgba.len() / 4;
    if px_count == 0 {
        return true;
    }
    let step = (px_count / 64).max(1);
    for i in (0..px_count).step_by(step) {
        let off = i * 4;
        if rgba[off] > 2 || rgba[off + 1] > 2 || rgba[off + 2] > 2 {
            return false;
        }
    }
    true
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

    let orientation = exif_orientation_from_bytes(bytes);

    // 1. Try embedded full-size or preview image first (fast path for Sony ARW & RAW browsing)
    if let Ok(Some(preview)) = decoder.full_image(&raw_source, &params) {
        let preview = apply_exif_orientation(preview, orientation);
        let rgba = preview.to_rgba8();
        let (width, height) = rgba.dimensions();
        let raw = rgba.into_raw();
        if !is_rgba_blank(&raw) {
            return Ok(DecodedImage {
                dimensions: Dimensions::new(width, height),
                rgba8: raw,
                format,
                frames: Vec::new(),
            });
        }
    }
    if let Ok(Some(preview)) = decoder.preview_image(&raw_source, &params) {
        let preview = apply_exif_orientation(preview, orientation);
        let rgba = preview.to_rgba8();
        let (width, height) = rgba.dimensions();
        let raw = rgba.into_raw();
        if !is_rgba_blank(&raw) {
            return Ok(DecodedImage {
                dimensions: Dimensions::new(width, height),
                rgba8: raw,
                format,
                frames: Vec::new(),
            });
        }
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
    let dyn_img = apply_exif_orientation(dyn_img, orientation);
    let rgba = dyn_img.to_rgba8();
    let (width, height) = rgba.dimensions();

    Ok(DecodedImage {
        dimensions: Dimensions::new(width, height),
        rgba8: rgba.into_raw(),
        format,
        frames: Vec::new(),
    })
}

/// Fast embedded JPEG preview extraction from a Camera RAW file on disk (~5ms).
/// Prefers an embedded preview >= 1000px (avoiding tiny 160x120 thumbnails) and applies EXIF orientation.
pub fn decode_raw_preview_path(path: &std::path::Path, format: ImageFormat) -> Option<DecodedImage> {
    use rawler::decoders::RawDecodeParams;
    use rawler::rawsource::RawSource;

    let raw_source = RawSource::new(path).ok()?;
    let decoder = rawler::get_decoder(&raw_source).ok()?;
    let params = RawDecodeParams::default();

    let small_or_med = decoder.preview_image(&raw_source, &params).ok().flatten();
    let best = match small_or_med {
        Some(img) if img.width().max(img.height()) >= 1000 => Some(img),
        fallback => decoder
            .full_image(&raw_source, &params)
            .ok()
            .flatten()
            .or(fallback),
    }?;

    #[cfg(windows)]
    let oriented = apply_exif_orientation(best, exif_orientation_from_path(path));
    #[cfg(not(windows))]
    let oriented = best;

    let rgba = oriented.to_rgba8();
    let (w, h) = rgba.dimensions();
    let raw = rgba.into_raw();
    if is_rgba_blank(&raw) {
        return None;
    }
    Some(DecodedImage {
        dimensions: Dimensions::new(w, h),
        rgba8: raw,
        format,
        frames: Vec::new(),
    })
}


/// Decode HEIC / HEIF / AVIF (or fallback raster) using Windows Imaging Component (WIC).
#[cfg(windows)]
fn with_wic_factory<T>(
    f: impl FnOnce(&windows::Win32::Graphics::Imaging::IWICImagingFactory) -> TiyaResult<T>,
) -> TiyaResult<T> {
    use std::cell::RefCell;
    use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    thread_local! {
        static WIC_FACTORY: RefCell<Option<IWICImagingFactory>> = const { RefCell::new(None) };
    }

    WIC_FACTORY.with(|cell| {
        let mut opt = cell.borrow_mut();
        if opt.is_none() {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let factory: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| TiyaError::Decode(format!("WIC factory error: {e}")))?;
                *opt = Some(factory);
            }
        }
        f(opt.as_ref().expect("WIC factory initialized"))
    })
}

#[cfg(windows)]
unsafe fn wic_source_to_decoded(
    factory: &windows::Win32::Graphics::Imaging::IWICImagingFactory,
    source: &windows::Win32::Graphics::Imaging::IWICBitmapSource,
    format: ImageFormat,
) -> TiyaResult<DecodedImage> {
    use windows::Win32::Graphics::Imaging::{
        GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
    };

    let mut width = 0u32;
    let mut height = 0u32;
    unsafe {
        source
            .GetSize(&mut width, &mut height)
            .map_err(|e| TiyaError::Decode(format!("WIC GetSize error: {e}")))?;

        let converter = factory
            .CreateFormatConverter()
            .map_err(|e| TiyaError::Decode(format!("WIC converter error: {e}")))?;
        converter
            .Initialize(
                source,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .map_err(|e| TiyaError::Decode(format!("WIC convert init error: {e}")))?;

        let stride = width
            .checked_mul(4)
            .ok_or_else(|| TiyaError::Decode("Image dimensions overflow".into()))?;
        let buf_len = (stride as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| TiyaError::Decode("Image buffer size overflow".into()))?;
        let mut rgba8 = vec![0u8; buf_len];

        converter
            .CopyPixels(std::ptr::null(), stride, &mut rgba8)
            .map_err(|e| TiyaError::Decode(format!("WIC CopyPixels error: {e}")))?;

        Ok(DecodedImage {
            dimensions: Dimensions::new(width, height),
            rgba8,
            format,
            frames: Vec::new(),
        })
    }
}

#[cfg(windows)]
unsafe fn open_wic_decoder_from_path(
    factory: &windows::Win32::Graphics::Imaging::IWICImagingFactory,
    path: &std::path::Path,
    format: ImageFormat,
) -> TiyaResult<windows::Win32::Graphics::Imaging::IWICBitmapDecoder> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::WICDecodeMetadataCacheOnDemand;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| {
                TiyaError::Decode(format!(
                    "WIC decoder unavailable for {} (install Windows HEIF/AV1 extension if missing): {e}",
                    format.display_name()
                ))
            })
    }
}

#[cfg(windows)]
unsafe fn scale_wic_source(
    factory: &windows::Win32::Graphics::Imaging::IWICImagingFactory,
    source: &windows::Win32::Graphics::Imaging::IWICBitmapSource,
    max_dim: u32,
) -> TiyaResult<windows::Win32::Graphics::Imaging::IWICBitmapSource> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Imaging::{
        IWICBitmapSource, WICBitmapInterpolationModeLinear,
    };

    let mut width = 0u32;
    let mut height = 0u32;
    unsafe {
        source
            .GetSize(&mut width, &mut height)
            .map_err(|e| TiyaError::Decode(format!("WIC GetSize error: {e}")))?;

        let max_dim = max_dim.max(32);
        if width <= max_dim && height <= max_dim {
            return Ok(source.clone());
        }

        let (tw, th) = if width >= height {
            let h = ((height as f64 / width.max(1) as f64) * max_dim as f64)
                .round()
                .max(1.0) as u32;
            (max_dim, h)
        } else {
            let w = ((width as f64 / height.max(1) as f64) * max_dim as f64)
                .round()
                .max(1.0) as u32;
            (w, max_dim)
        };

        let scaler = factory
            .CreateBitmapScaler()
            .map_err(|e| TiyaError::Decode(format!("WIC scaler error: {e}")))?;
        scaler
            .Initialize(source, tw, th, WICBitmapInterpolationModeLinear)
            .map_err(|e| TiyaError::Decode(format!("WIC scaler init error: {e}")))?;
        scaler
            .cast::<IWICBitmapSource>()
            .map_err(|e| TiyaError::Decode(format!("WIC scaler cast error: {e}")))
    }
}

#[cfg(windows)]
pub fn decode_wic(bytes: &[u8], format: ImageFormat) -> TiyaResult<DecodedImage> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Imaging::{IWICBitmapSource, WICDecodeMetadataCacheOnDemand};

    with_wic_factory(|factory| unsafe {
        let stream = factory
            .CreateStream()
            .map_err(|e| TiyaError::Decode(format!("WIC stream error: {e}")))?;
        stream
            .InitializeFromMemory(bytes)
            .map_err(|e| TiyaError::Decode(format!("WIC memory stream error: {e}")))?;

        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|e| {
                TiyaError::Decode(format!(
                    "WIC decoder unavailable for {} (install Windows HEIF/AV1 extension if missing): {e}",
                    format.display_name()
                ))
            })?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| TiyaError::Decode(format!("WIC GetFrame error: {e}")))?;
        let source: IWICBitmapSource = frame
            .cast()
            .map_err(|e| TiyaError::Decode(format!("WIC source cast error: {e}")))?;
        wic_source_to_decoded(factory, &source, format)
    })
}

/// Decode HEIC / HEIF / AVIF directly from a file path via WIC without reading into a temp Vec first.
#[cfg(windows)]
pub fn decode_wic_path(path: &std::path::Path, format: ImageFormat) -> TiyaResult<DecodedImage> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Imaging::IWICBitmapSource;

    with_wic_factory(|factory| unsafe {
        let decoder = open_wic_decoder_from_path(factory, path, format)?;
        let frame = decoder
            .GetFrame(0)
            .map_err(|e| TiyaError::Decode(format!("WIC GetFrame error: {e}")))?;
        let source: IWICBitmapSource = frame
            .cast()
            .map_err(|e| TiyaError::Decode(format!("WIC source cast error: {e}")))?;
        wic_source_to_decoded(factory, &source, format)
    })
}

/// Extract an embedded HEIC/AVIF thumbnail or scale the frame directly inside WIC.
#[cfg(windows)]
pub fn decode_wic_thumbnail_path(
    path: &std::path::Path,
    format: ImageFormat,
    max_dim: u32,
) -> TiyaResult<DecodedImage> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Imaging::IWICBitmapSource;

    with_wic_factory(|factory| unsafe {
        let decoder = open_wic_decoder_from_path(factory, path, format)?;
        let frame = decoder
            .GetFrame(0)
            .map_err(|e| TiyaError::Decode(format!("WIC GetFrame error: {e}")))?;

        let source: IWICBitmapSource = if max_dim <= 320 {
            if let Ok(thumb) = frame.GetThumbnail().or_else(|_| decoder.GetThumbnail()) {
                let mut tw = 0u32;
                let mut th = 0u32;
                if thumb.GetSize(&mut tw, &mut th).is_ok() && tw >= 64 && th >= 64 {
                    thumb
                } else {
                    frame
                        .cast()
                        .map_err(|e| TiyaError::Decode(format!("WIC source cast error: {e}")))?
                }
            } else {
                frame
                    .cast()
                    .map_err(|e| TiyaError::Decode(format!("WIC source cast error: {e}")))?
            }
        } else {
            frame
                .cast()
                .map_err(|e| TiyaError::Decode(format!("WIC source cast error: {e}")))?
        };

        let scaled = scale_wic_source(factory, &source, max_dim)?;
        let decoded = wic_source_to_decoded(factory, &scaled, format)?;
        if matches!(format, ImageFormat::Jpeg | ImageFormat::Tiff) {
            Ok(apply_exif_orientation_decoded(
                decoded,
                exif_orientation_from_path(path),
            ))
        } else {
            Ok(decoded)
        }
    })
}

/// Extract only the embedded HEIC/AVIF/JPEG thumbnail for instant viewer preview (~2-5ms).
#[cfg(windows)]
pub fn decode_wic_preview_path(
    path: &std::path::Path,
    format: ImageFormat,
) -> Option<DecodedImage> {
    with_wic_factory(|factory| unsafe {
        let decoder = open_wic_decoder_from_path(factory, path, format)?;
        let frame = decoder
            .GetFrame(0)
            .map_err(|e| TiyaError::Decode(format!("WIC GetFrame error: {e}")))?;
        let thumb = frame
            .GetThumbnail()
            .or_else(|_| decoder.GetThumbnail())
            .map_err(|e| TiyaError::Decode(format!("No WIC thumbnail: {e}")))?;
        let mut tw = 0u32;
        let mut th = 0u32;
        thumb
            .GetSize(&mut tw, &mut th)
            .map_err(|e| TiyaError::Decode(format!("WIC thumb size error: {e}")))?;
        if tw == 0 || th == 0 {
            return Err(TiyaError::Decode("Empty WIC thumbnail".into()));
        }
        let decoded = wic_source_to_decoded(factory, &thumb, format)?;
        if matches!(format, ImageFormat::Jpeg | ImageFormat::Tiff) {
            Ok(apply_exif_orientation_decoded(
                decoded,
                exif_orientation_from_path(path),
            ))
        } else {
            Ok(decoded)
        }
    })
    .ok()
}

#[cfg(not(windows))]
pub fn decode_wic(_bytes: &[u8], format: ImageFormat) -> TiyaResult<DecodedImage> {
    Err(TiyaError::UnsupportedFormat(format!(
        "{} requires Windows WIC codec",
        format.display_name()
    )))
}

#[cfg(not(windows))]
pub fn decode_wic_path(_path: &std::path::Path, format: ImageFormat) -> TiyaResult<DecodedImage> {
    Err(TiyaError::UnsupportedFormat(format!(
        "{} requires Windows WIC codec",
        format.display_name()
    )))
}

#[cfg(not(windows))]
pub fn decode_wic_thumbnail_path(
    _path: &std::path::Path,
    format: ImageFormat,
    _max_dim: u32,
) -> TiyaResult<DecodedImage> {
    Err(TiyaError::UnsupportedFormat(format!(
        "{} requires Windows WIC codec",
        format.display_name()
    )))
}

#[cfg(not(windows))]
pub fn decode_wic_preview_path(
    _path: &std::path::Path,
    _format: ImageFormat,
) -> Option<DecodedImage> {
    None
}
