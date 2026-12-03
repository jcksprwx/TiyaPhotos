//! Core domain types, error definitions, and cancellation primitives for Tiya Photos.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;
pub use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Strongly typed unique identifier for a photo record in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PhotoId(pub Uuid);

impl PhotoId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for PhotoId {
    fn default() -> Self {
        Self::new()
    }
}

/// Pixel dimensions of an image or frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

impl Dimensions {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn aspect_ratio(self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }
}

/// Supported image formats across Tiya Photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Bmp,
    Gif,
    Tiff,
    WebP,
    Heic,
    Avif,
    Svg,
    Ico,
    Psd,
    Dds,
    SonyArw,
    CanonCr2,
    CanonCr3,
    NikonNef,
    FujifilmRaf,
    AdobeDng,
}

impl ImageFormat {
    /// Detect format from a file extension (case-insensitive).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "png" => Some(Self::Png),
            "bmp" => Some(Self::Bmp),
            "gif" => Some(Self::Gif),
            "tif" | "tiff" => Some(Self::Tiff),
            "webp" => Some(Self::WebP),
            "heic" | "heif" => Some(Self::Heic),
            "avif" => Some(Self::Avif),
            "svg" => Some(Self::Svg),
            "ico" => Some(Self::Ico),
            "psd" => Some(Self::Psd),
            "dds" => Some(Self::Dds),
            "arw" => Some(Self::SonyArw),
            "cr2" => Some(Self::CanonCr2),
            "cr3" => Some(Self::CanonCr3),
            "nef" => Some(Self::NikonNef),
            "raf" => Some(Self::FujifilmRaf),
            "dng" => Some(Self::AdobeDng),
            _ => None,
        }
    }

    pub const fn is_raw(self) -> bool {
        matches!(
            self,
            Self::SonyArw
                | Self::CanonCr2
                | Self::CanonCr3
                | Self::NikonNef
                | Self::FujifilmRaf
                | Self::AdobeDng
        )
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Bmp => "BMP",
            Self::Gif => "GIF",
            Self::Tiff => "TIFF",
            Self::WebP => "WebP",
            Self::Heic => "HEIC/HEIF",
            Self::Avif => "AVIF",
            Self::Svg => "SVG",
            Self::Ico => "ICO",
            Self::Psd => "PSD",
            Self::Dds => "DDS",
            Self::SonyArw => "Sony ARW",
            Self::CanonCr2 => "Canon CR2",
            Self::CanonCr3 => "Canon CR3",
            Self::NikonNef => "Nikon NEF",
            Self::FujifilmRaf => "Fujifilm RAF",
            Self::AdobeDng => "Adobe DNG",
        }
    }
}

/// Core photo entry representing an indexed file on disk (never copies originals).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoEntry {
    pub id: PhotoId,
    pub path: PathBuf,
    pub file_name: String,
    pub format: Option<ImageFormat>,
    pub file_size: u64,
    pub dimensions: Option<Dimensions>,
    pub modified_at: DateTime<Utc>,
    pub is_favorite: bool,
    pub is_trashed: bool,
}

/// Unified error type for Tiya Photos crates.
#[derive(Debug, Error)]
pub enum TiyaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported or unrecognized image format: {0}")]
    UnsupportedFormat(String),

    #[error("Image decode failed: {0}")]
    Decode(String),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Database error: {0}")]
    Database(String),

    #[error("Platform error: {0}")]
    Platform(String),
}

pub type TiyaResult<T> = Result<T, TiyaError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_detection_handles_case_and_raw() {
        assert_eq!(ImageFormat::from_extension("ARW"), Some(ImageFormat::SonyArw));
        assert_eq!(ImageFormat::from_extension(".jpeg"), Some(ImageFormat::Jpeg));
        assert!(ImageFormat::SonyArw.is_raw());
        assert!(!ImageFormat::Png.is_raw());
        assert_eq!(ImageFormat::from_extension("txt"), None);
    }

    #[test]
    fn dimensions_aspect_ratio() {
        let d = Dimensions::new(1920, 1080);
        assert!((d.aspect_ratio() - (16.0 / 9.0)).abs() < 0.001);
        assert_eq!(Dimensions::new(100, 0).aspect_ratio(), 1.0);
    }
}
