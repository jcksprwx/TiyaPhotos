//! Nondestructive photo editing state, undo/redo stack, parallel pixel pipeline, and export for Tiya Photos.

use image::{ImageBuffer, Rgba};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tiya_core::{Dimensions, TiyaError, TiyaResult};

/// Normalized crop rectangle in `[0.0, 1.0]` coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for CropRect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }
}

/// Normalized nondestructive adjustments for a photo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EditAdjustments {
    pub exposure: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub temperature: f32,
    pub tint: f32,
    pub sharpening: f32,
    pub noise_reduction: f32,
    pub rotation_quarters: i32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub crop: CropRect,
}

impl Default for EditAdjustments {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            temperature: 0.0,
            tint: 0.0,
            sharpening: 0.0,
            noise_reduction: 0.0,
            rotation_quarters: 0,
            flip_horizontal: false,
            flip_vertical: false,
            crop: CropRect::default(),
        }
    }
}

/// Undo/redo history stack for nondestructive editing.
#[derive(Debug, Clone, Default)]
pub struct EditHistory {
    undo_stack: Vec<EditAdjustments>,
    redo_stack: Vec<EditAdjustments>,
    current: EditAdjustments,
}

impl EditHistory {
    pub fn current(&self) -> &EditAdjustments {
        &self.current
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn apply(&mut self, next: EditAdjustments) {
        if next != self.current {
            self.undo_stack.push(self.current);
            self.current = next;
            self.redo_stack.clear();
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.current);
            self.current = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.current);
            self.current = next;
            true
        } else {
            false
        }
    }

    pub fn reset(&mut self) {
        self.apply(EditAdjustments::default());
    }
}

/// Fast geometry-only transform (90-degree rotations and flips) for viewer display.
pub fn transform_rgba(
    src_rgba: &[u8],
    src_dims: Dimensions,
    rotation_quarters: i32,
    flip_horizontal: bool,
    flip_vertical: bool,
) -> (Dimensions, Vec<u8>) {
    let rq = rotation_quarters.rem_euclid(4);
    if rq == 0 && !flip_horizontal && !flip_vertical {
        return (src_dims, src_rgba.to_vec());
    }
    let w = src_dims.width.max(1);
    let h = src_dims.height.max(1);
    let Some(buf) = ImageBuffer::<Rgba<u8>, _>::from_raw(w, h, src_rgba.to_vec()) else {
        return (src_dims, src_rgba.to_vec());
    };
    let mut dyn_img = image::DynamicImage::ImageRgba8(buf);
    if flip_horizontal {
        dyn_img = dyn_img.fliph();
    }
    if flip_vertical {
        dyn_img = dyn_img.flipv();
    }
    match rq {
        1 => dyn_img = dyn_img.rotate90(),
        2 => dyn_img = dyn_img.rotate180(),
        3 => dyn_img = dyn_img.rotate270(),
        _ => {}
    }
    let out = dyn_img.to_rgba8();
    let (ow, oh) = out.dimensions();
    (Dimensions::new(ow, oh), out.into_raw())
}

/// Downscale a full-resolution RGBA8 image to a fast interactive editor preview buffer.
pub fn make_editor_preview(
    src_rgba: &[u8],
    src_dims: Dimensions,
    max_dim: u32,
) -> (Dimensions, Vec<u8>) {
    let w = src_dims.width.max(1);
    let h = src_dims.height.max(1);
    let max_dim = max_dim.max(256);
    if w <= max_dim && h <= max_dim {
        return (src_dims, src_rgba.to_vec());
    }
    let Some(buf) = ImageBuffer::<Rgba<u8>, _>::from_raw(w, h, src_rgba.to_vec()) else {
        return (src_dims, src_rgba.to_vec());
    };
    let resized = image::DynamicImage::ImageRgba8(buf).resize(
        max_dim,
        max_dim,
        image::imageops::FilterType::Triangle,
    );
    let rgba = resized.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    (Dimensions::new(rw, rh), rgba.into_raw())
}

/// Apply nondestructive adjustments in parallel using Rayon, returning `(Dimensions, rgba8)`.
pub fn apply_adjustments(
    src_rgba: &[u8],
    src_dims: Dimensions,
    adj: &EditAdjustments,
) -> (Dimensions, Vec<u8>) {
    let w = src_dims.width.max(1);
    let h = src_dims.height.max(1);
    if src_rgba.len() < (w * h * 4) as usize {
        return (src_dims, src_rgba.to_vec());
    }

    let exposure_mul = 2.0_f32.powf(adj.exposure);
    let contrast_mul = 1.0 + adj.contrast * 0.8;
    let sat_mul = 1.0 + adj.saturation;

    let mut out = vec![0u8; (w * h * 4) as usize];
    out.par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(idx, dst)| {
            let i = idx * 4;
            let mut r = src_rgba[i] as f32 / 255.0;
            let mut g = src_rgba[i + 1] as f32 / 255.0;
            let mut b = src_rgba[i + 2] as f32 / 255.0;
            let a = src_rgba[i + 3];

            // Exposure & Brightness
            r = r * exposure_mul + adj.brightness * 0.35;
            g = g * exposure_mul + adj.brightness * 0.35;
            b = b * exposure_mul + adj.brightness * 0.35;

            // White Balance (Temperature & Tint)
            r += adj.temperature * 0.12;
            b -= adj.temperature * 0.12;
            g += adj.tint * 0.08;

            // Highlights & Shadows
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            if lum > 0.5 && adj.highlights != 0.0 {
                let w_hi = (lum - 0.5) * 2.0;
                let shift = adj.highlights * 0.25 * w_hi;
                r += shift;
                g += shift;
                b += shift;
            }
            if lum < 0.5 && adj.shadows != 0.0 {
                let w_sh = (0.5 - lum) * 2.0;
                let shift = adj.shadows * 0.25 * w_sh;
                r += shift;
                g += shift;
                b += shift;
            }

            // Contrast
            r = (r - 0.5) * contrast_mul + 0.5;
            g = (g - 0.5) * contrast_mul + 0.5;
            b = (b - 0.5) * contrast_mul + 0.5;

            // Saturation
            let lum2 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            r = lum2 + (r - lum2) * sat_mul;
            g = lum2 + (g - lum2) * sat_mul;
            b = lum2 + (b - lum2) * sat_mul;

            dst[0] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            dst[1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            dst[2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            dst[3] = a;
        });

    // Optional 3x3 noise reduction (spatial smooth blend) & sharpening (unsharp mask)
    if adj.noise_reduction > 0.01 || adj.sharpening > 0.01 {
        let copy = out.clone();
        let wi = w as isize;
        let hi = h as isize;
        for y in 1..(hi - 1) {
            for x in 1..(wi - 1) {
                let center_idx = ((y * wi + x) * 4) as usize;
                for c in 0..3 {
                    let mut sum = 0u32;
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let ni = (((y + dy) * wi + (x + dx)) * 4) as usize;
                            sum += copy[ni + c] as u32;
                        }
                    }
                    let blur = sum as f32 / 9.0;
                    let orig = copy[center_idx + c] as f32;
                    let mut val = orig;
                    if adj.noise_reduction > 0.01 {
                        val = val * (1.0 - adj.noise_reduction * 0.6)
                            + blur * (adj.noise_reduction * 0.6);
                    }
                    if adj.sharpening > 0.01 {
                        val += (orig - blur) * (adj.sharpening * 1.2);
                    }
                    out[center_idx + c] = val.clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    // Apply crop, flip, and 90-degree rotations via image::DynamicImage
    let Some(buf) = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(w, h, out) else {
        return (src_dims, src_rgba.to_vec());
    };
    let mut dyn_img = image::DynamicImage::ImageRgba8(buf);

    let cx = (adj.crop.x.clamp(0.0, 0.95) * w as f32).round() as u32;
    let cy = (adj.crop.y.clamp(0.0, 0.95) * h as f32).round() as u32;
    let cw = (adj.crop.width.clamp(0.05, 1.0) * w as f32)
        .round()
        .max(1.0) as u32;
    let ch = (adj.crop.height.clamp(0.05, 1.0) * h as f32)
        .round()
        .max(1.0) as u32;
    if cx > 0 || cy > 0 || cw < w || ch < h {
        dyn_img = dyn_img.crop_imm(cx, cy, cw.min(w - cx), ch.min(h - cy));
    }

    if adj.flip_horizontal {
        dyn_img = dyn_img.fliph();
    }
    if adj.flip_vertical {
        dyn_img = dyn_img.flipv();
    }
    match adj.rotation_quarters.rem_euclid(4) {
        1 => dyn_img = dyn_img.rotate90(),
        2 => dyn_img = dyn_img.rotate180(),
        3 => dyn_img = dyn_img.rotate270(),
        _ => {}
    }

    let final_rgba = dyn_img.to_rgba8();
    let (fw, fh) = final_rgba.dimensions();
    (Dimensions::new(fw, fh), final_rgba.into_raw())
}

/// Export an edited RGBA8 buffer to JPEG, PNG, WebP, TIFF, or BMP based on output path extension.
pub fn export_rgba_to_path(
    rgba: &[u8],
    dims: Dimensions,
    output_path: &Path,
) -> TiyaResult<()> {
    let buf = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(dims.width, dims.height, rgba.to_vec())
        .ok_or_else(|| TiyaError::Decode("Invalid RGBA buffer for export".into()))?;
    let dyn_img = image::DynamicImage::ImageRgba8(buf);

    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    match ext.as_str() {
        "jpg" | "jpeg" => dyn_img
            .to_rgb8()
            .save_with_format(output_path, image::ImageFormat::Jpeg)
            .map_err(|e| TiyaError::Decode(e.to_string())),
        "webp" => dyn_img
            .save_with_format(output_path, image::ImageFormat::WebP)
            .map_err(|e| TiyaError::Decode(e.to_string())),
        "tif" | "tiff" => dyn_img
            .save_with_format(output_path, image::ImageFormat::Tiff)
            .map_err(|e| TiyaError::Decode(e.to_string())),
        "bmp" => dyn_img
            .save_with_format(output_path, image::ImageFormat::Bmp)
            .map_err(|e| TiyaError::Decode(e.to_string())),
        _ => dyn_img
            .save_with_format(output_path, image::ImageFormat::Png)
            .map_err(|e| TiyaError::Decode(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_history_undo_redo_works() {
        let mut history = EditHistory::default();
        history.apply(EditAdjustments {
            exposure: 0.5,
            ..Default::default()
        });
        assert_eq!(history.current().exposure, 0.5);
        assert!(history.undo());
        assert_eq!(history.current().exposure, 0.0);
        assert!(history.redo());
        assert_eq!(history.current().exposure, 0.5);
    }

    #[test]
    fn apply_adjustments_and_export_roundtrip() {
        let rgba = vec![100u8, 120, 140, 255].repeat(16);
        let adj = EditAdjustments {
            exposure: 0.5,
            rotation_quarters: 1,
            ..Default::default()
        };
        let (out_dims, out_rgba) = apply_adjustments(&rgba, Dimensions::new(4, 4), &adj);
        assert_eq!(out_dims, Dimensions::new(4, 4));
        assert!(out_rgba[0] > 100);

        let out_file = std::env::temp_dir().join("tiya_editor_export_test.jpg");
        export_rgba_to_path(&out_rgba, out_dims, &out_file).expect("export jpg");
        assert!(out_file.exists());
        let _ = std::fs::remove_file(out_file);
    }
}
