//! Background async services (image decoding, preloading, folder scanning, thumbnailing, auto-update).

pub mod updater;

use directories::ProjectDirs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tiya_cache::{get_or_generate_thumbnail, DiskThumbnailCache, MemoryImageCache, ThumbnailData};
use tiya_core::{CancellationToken, Dimensions, ImageFormat, TiyaError, TiyaResult};
use tiya_gallery::GalleryItem;
use tiya_image::{decode_path, probe_format, AnimationFrame};
use tiya_metadata::{extract_from_path, PhotoMetadata};
use walkdir::WalkDir;

/// Lightweight decoded payload sent from background workers to the UI thread.
#[derive(Debug, Clone)]
pub struct LoadedPhoto {
    pub path: PathBuf,
    pub dimensions: Dimensions,
    pub format: ImageFormat,
    pub rgba8: Arc<Vec<u8>>,
    pub display_dimensions: Dimensions,
    pub display_rgba8: Option<Vec<u8>>,
    pub frames: Vec<AnimationFrame>,
    pub metadata: PhotoMetadata,
}

fn downscale_for_display(rgba8: &[u8], dims: Dimensions, max_dim: u32) -> Option<(Dimensions, Vec<u8>)> {
    let w = dims.width.max(1);
    let h = dims.height.max(1);
    if w <= max_dim && h <= max_dim {
        return None;
    }
    Some(tiya_editor::make_editor_preview(rgba8, dims, max_dim))
}

/// Thumbnail payload returned to the gallery UI.
#[derive(Debug, Clone)]
pub struct LoadedThumbnail {
    pub path: PathBuf,
    pub thumb: ThumbnailData,
}

/// Resolve the default persistent thumbnail cache directory for Tiya Photos.
pub fn default_disk_cache_dir() -> PathBuf {
    ProjectDirs::from("com", "Tiya Software", "Tiya Photos")
        .map(|d| d.cache_dir().join("thumbnails"))
        .unwrap_or_else(|| std::env::temp_dir().join("tiya-photos-cache").join("thumbnails"))
}

/// Resolve the default SQLite library database path for Tiya Photos.
pub fn default_database_path() -> PathBuf {
    ProjectDirs::from("com", "Tiya Software", "Tiya Photos")
        .map(|d| d.data_local_dir().join("tiya_library.db"))
        .unwrap_or_else(|| std::env::temp_dir().join("tiya-photos-db").join("tiya_library.db"))
}

/// Start a `notify` filesystem watcher on `folder` that invokes `on_change` on create/modify/remove.
pub fn start_folder_watcher(
    folder: &Path,
    on_change: impl Fn() + Send + 'static,
) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let mut watcher =
        notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
            if let Ok(ev) = res {
                if matches!(
                    ev.kind,
                    notify::EventKind::Create(_)
                        | notify::EventKind::Modify(_)
                        | notify::EventKind::Remove(_)
                ) {
                    on_change();
                }
            }
        })
        .ok()?;
    watcher.watch(folder, RecursiveMode::Recursive).ok()?;
    Some(watcher)
}

/// Discover supported image siblings in the same directory as `target`.
pub fn discover_folder_images(target: &Path) -> Vec<PathBuf> {
    let dir = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(Path::new("."))
    };

    let mut items: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file() && probe_format(p).is_some_and(tiya_image::is_format_supported))
            .collect(),
        Err(_) => Vec::new(),
    };

    items.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .cmp(&b.file_name().unwrap_or_default().to_ascii_lowercase())
    });

    if items.is_empty() && target.is_file() {
        items.push(target.to_path_buf());
    }
    items
}

/// Recursively scan a folder on a background thread without blocking the UI.
pub async fn scan_folder_async(root: PathBuf) -> Vec<GalleryItem> {
    tokio::task::spawn_blocking(move || {
        let mut results = Vec::new();
        for entry in WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(format) = probe_format(path).filter(|f| tiya_image::is_format_supported(*f))
            else {
                continue;
            };
            let meta = entry.metadata().ok();
            let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_unix_secs = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image")
                .to_string();

            results.push(GalleryItem {
                path: path.to_path_buf(),
                file_name,
                format,
                file_size,
                dimensions: None,
                modified_unix_secs,
                is_favorite: false,
                is_trashed: false,
            });
        }
        results
    })
    .await
    .unwrap_or_default()
}

/// Generate or load a thumbnail asynchronously using the persistent disk cache.
pub async fn load_thumbnail_async(
    path: PathBuf,
    modified_unix_secs: i64,
    max_dim: u32,
    disk_cache: Arc<DiskThumbnailCache>,
) -> Option<LoadedThumbnail> {
    tokio::task::spawn_blocking(move || {
        get_or_generate_thumbnail(&path, modified_unix_secs, max_dim, Some(&disk_cache))
            .ok()
            .map(|thumb| LoadedThumbnail { path, thumb })
    })
    .await
    .ok()
    .flatten()
}

/// Decode a crisp display-sized preview (1440px) asynchronously using native WIC/embedded fast paths.
pub async fn decode_preview_async(
    path: PathBuf,
    cancel: CancellationToken,
) -> Option<(PathBuf, Dimensions, Vec<u8>)> {
    if cancel.is_cancelled() {
        return None;
    }
    tokio::task::spawn_blocking(move || {
        if cancel.is_cancelled() {
            return None;
        }
        let preview = tiya_image::decode_display_preview(&path, 1440)?;
        if cancel.is_cancelled() {
            return None;
        }
        Some((path, preview.dimensions, preview.rgba8))
    })
    .await
    .ok()
    .flatten()
}

/// Preload a single neighbor into a 1440px display RGBA buffer for instant GPU handle caching.
pub async fn preload_display_async(
    path: PathBuf,
    cancel: CancellationToken,
) -> Option<(PathBuf, Dimensions, Vec<u8>)> {
    if cancel.is_cancelled() {
        return None;
    }
    tokio::task::spawn_blocking(move || {
        if cancel.is_cancelled() || tiya_image::classify_preview(&path) == tiya_image::PreviewTier::Skip {
            return None;
        }
        if let Some(preview) = tiya_image::decode_display_preview(&path, 1440) {
            if !cancel.is_cancelled() {
                return Some((path, preview.dimensions, preview.rgba8));
            }
            return None;
        }
        let decoded = decode_path(&path).ok()?;
        if cancel.is_cancelled() || !decoded.frames.is_empty() {
            return None;
        }
        let (dims, rgba) = match downscale_for_display(&decoded.rgba8, decoded.dimensions, 1440) {
            Some((d, b)) => (d, b),
            None => (decoded.dimensions, decoded.rgba8),
        };
        Some((path, dims, rgba))
    })
    .await
    .ok()
    .flatten()
}

/// Decode an image asynchronously on a blocking worker, respecting `cancel` and `cache`.
pub async fn decode_photo_async(
    path: PathBuf,
    cache: Arc<MemoryImageCache>,
    cancel: CancellationToken,
) -> TiyaResult<LoadedPhoto> {
    if cancel.is_cancelled() {
        return Err(TiyaError::Cancelled);
    }

    let result = tokio::task::spawn_blocking(move || -> TiyaResult<LoadedPhoto> {
        if cancel.is_cancelled() {
            return Err(TiyaError::Cancelled);
        }

        if let Some(cached) = cache.get_decoded(&path) {
            let disp = downscale_for_display(&cached.rgba8, cached.dimensions, 1440);
            let (display_dimensions, display_rgba8) = match disp {
                Some((d, b)) => (d, Some(b)),
                None => (cached.dimensions, None),
            };
            let metadata = extract_from_path(&path, Some(cached.format), Some(cached.dimensions));
            return Ok(LoadedPhoto {
                path,
                dimensions: cached.dimensions,
                format: cached.format,
                rgba8: cached.rgba8,
                display_dimensions,
                display_rgba8,
                frames: Vec::new(),
                metadata,
            });
        }

        let decoded = decode_path(&path)?;
        if cancel.is_cancelled() {
            return Err(TiyaError::Cancelled);
        }

        let disp = if decoded.frames.is_empty() {
            downscale_for_display(&decoded.rgba8, decoded.dimensions, 1440)
        } else {
            None
        };
        let (display_dimensions, display_rgba8) = match disp {
            Some((d, b)) => (d, Some(b)),
            None => (decoded.dimensions, None),
        };

        let rgba8 = Arc::new(decoded.rgba8);
        if decoded.frames.is_empty() {
            cache.insert_decoded(
                path.clone(),
                decoded.dimensions,
                decoded.format,
                Arc::clone(&rgba8),
            );
        }
        let metadata = extract_from_path(&path, Some(decoded.format), Some(decoded.dimensions));

        Ok(LoadedPhoto {
            path,
            dimensions: decoded.dimensions,
            format: decoded.format,
            rgba8,
            display_dimensions,
            display_rgba8,
            frames: decoded.frames,
            metadata,
        })
    })
    .await
    .map_err(|e| TiyaError::Decode(e.to_string()))??;

    Ok(result)
}

/// Preload adjacent images into `MemoryImageCache` sequentially, cancellable on rapid navigation.
pub async fn preload_paths_async(
    paths: Vec<PathBuf>,
    cache: Arc<MemoryImageCache>,
    cancel: CancellationToken,
) {
    for path in paths {
        if cancel.is_cancelled() {
            break;
        }
        if cache.get_decoded(&path).is_some() {
            continue;
        }
        let c = Arc::clone(&cache);
        let tok = cancel.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if tok.is_cancelled() {
                return;
            }
            if let Ok(decoded) = decode_path(&path) {
                if !tok.is_cancelled() && decoded.frames.is_empty() {
                    c.insert_decoded(
                        path,
                        decoded.dimensions,
                        decoded.format,
                        Arc::new(decoded.rgba8),
                    );
                }
            }
        })
        .await;
    }
}
