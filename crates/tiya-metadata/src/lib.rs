//! EXIF, camera, lens, and GPS metadata extraction for Tiya Photos.

use exif::{In, Reader, Tag, Value};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;
use tiya_core::{Dimensions, ImageFormat};

/// Structured camera and EXIF metadata displayed in the Tiya Photos inspector panel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhotoMetadata {
    pub file_name: String,
    pub format: Option<ImageFormat>,
    pub dimensions: Option<Dimensions>,
    pub file_size_bytes: u64,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub iso: Option<u32>,
    pub aperture_f_number: Option<f32>,
    pub shutter_speed: Option<String>,
    pub focal_length_mm: Option<f32>,
    pub capture_date: Option<String>,
    pub gps_latitude: Option<f64>,
    pub gps_longitude: Option<f64>,
}

/// Extract EXIF & file metadata from a path and optional known dimensions/format.
pub fn extract_from_path(
    path: &Path,
    format: Option<ImageFormat>,
    dimensions: Option<Dimensions>,
) -> PhotoMetadata {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let file_size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    let mut meta = PhotoMetadata {
        file_name,
        format,
        dimensions,
        file_size_bytes,
        ..Default::default()
    };

    if let Ok(bytes) = std::fs::read(path) {
        populate_exif_from_bytes(&bytes, &mut meta);
    }
    meta
}

/// Populate EXIF fields on `meta` from raw image bytes (safe on missing/corrupt EXIF).
pub fn populate_exif_from_bytes(bytes: &[u8], meta: &mut PhotoMetadata) {
    let Ok(exif) = Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return;
    };

    meta.camera_make = get_ascii(&exif, Tag::Make);
    meta.camera_model = get_ascii(&exif, Tag::Model);
    meta.lens_model = get_ascii(&exif, Tag::LensModel);
    meta.capture_date = get_ascii(&exif, Tag::DateTimeOriginal)
        .or_else(|| get_ascii(&exif, Tag::DateTime));

    if let Some(f) = exif.get_field(Tag::PhotographicSensitivity, In::PRIMARY) {
        if let Some(v) = f.value.get_uint(0) {
            meta.iso = Some(v);
        }
    }

    if let Some(f) = exif.get_field(Tag::FNumber, In::PRIMARY) {
        if let Value::Rational(ref rats) = f.value {
            if let Some(r) = rats.first() {
                if r.denom != 0 {
                    meta.aperture_f_number = Some(r.num as f32 / r.denom as f32);
                }
            }
        }
    }

    if let Some(f) = exif.get_field(Tag::ExposureTime, In::PRIMARY) {
        if let Value::Rational(ref rats) = f.value {
            if let Some(r) = rats.first() {
                if r.denom != 0 {
                    if r.num < r.denom && r.num > 0 {
                        meta.shutter_speed = Some(format!("1/{} s", (r.denom / r.num).max(1)));
                    } else {
                        meta.shutter_speed = Some(format!("{:.2} s", r.num as f32 / r.denom as f32));
                    }
                }
            }
        }
    }

    if let Some(f) = exif.get_field(Tag::FocalLength, In::PRIMARY) {
        if let Value::Rational(ref rats) = f.value {
            if let Some(r) = rats.first() {
                if r.denom != 0 {
                    meta.focal_length_mm = Some(r.num as f32 / r.denom as f32);
                }
            }
        }
    }

    meta.gps_latitude = parse_gps_coord(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S');
    meta.gps_longitude = parse_gps_coord(&exif, Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W');
}

fn get_ascii(exif: &exif::Exif, tag: Tag) -> Option<String> {
    let field = exif.get_field(tag, In::PRIMARY)?;
    let s = field.display_value().to_string();
    let cleaned = s.trim().trim_matches('"').trim().to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn parse_gps_coord(
    exif: &exif::Exif,
    coord_tag: Tag,
    ref_tag: Tag,
    negative_ref: u8,
) -> Option<f64> {
    let field = exif.get_field(coord_tag, In::PRIMARY)?;
    let Value::Rational(ref rats) = field.value else {
        return None;
    };
    if rats.len() < 3 || rats[0].denom == 0 || rats[1].denom == 0 || rats[2].denom == 0 {
        return None;
    }
    let deg = rats[0].num as f64 / rats[0].denom as f64;
    let min = rats[1].num as f64 / rats[1].denom as f64;
    let sec = rats[2].num as f64 / rats[2].denom as f64;
    let mut decimal = deg + min / 60.0 + sec / 3600.0;

    if let Some(ref_field) = exif.get_field(ref_tag, In::PRIMARY) {
        if let Value::Ascii(ref vecs) = ref_field.value {
            if let Some(first) = vecs.first().and_then(|v| v.first()) {
                if first.to_ascii_uppercase() == negative_ref {
                    decimal = -decimal;
                }
            }
        }
    }

    Some(decimal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_metadata_is_empty() {
        let meta = PhotoMetadata::default();
        assert!(meta.camera_model.is_none());
        assert!(meta.gps_latitude.is_none());
    }

    #[test]
    fn corrupt_exif_bytes_do_not_panic() {
        let mut meta = PhotoMetadata::default();
        populate_exif_from_bytes(b"NOT_A_VALID_EXIF_CONTAINER", &mut meta);
        assert!(meta.camera_make.is_none());
    }
}
