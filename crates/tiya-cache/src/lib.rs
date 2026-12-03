//! Two-tier (byte-budgeted RAM LRU + persistent disk) thumbnail and image cache for Tiya Photos.

use image::{imageops::FilterType, ImageBuffer, Rgba};
use lru::LruCache;
use parking_lot::Mutex;
use std::io::Cursor;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiya_core::{Dimensions, ImageFormat, TiyaError, TiyaResult};

/// Cached full-resolution decoded image entry.
#[derive(Debug, Clone)]
pub struct CachedDecodedImage {
    pub dimensions: Dimensions,
    pub format: ImageFormat,
    pub rgba8: Arc<Vec<u8>>,
}

/// Byte-budgeted in-memory LRU cache for decoded images and thumbnails.
pub struct MemoryImageCache {
    inner: Mutex<CacheInner>,
    max_bytes: usize,
}

struct CacheInner {
    entries: LruCache<PathBuf, CachedDecodedImage>,
    current_bytes: usize,
}

impl MemoryImageCache {
    pub fn new(max_bytes: usize, max_items: usize) -> Self {
        let cap = NonZeroUsize::new(max_items.max(1)).expect("non-zero capacity");
        Self {
            inner: Mutex::new(CacheInner {
                entries: LruCache::new(cap),
                current_bytes: 0,
            }),
            max_bytes,
        }
    }

    pub fn insert(&self, key: PathBuf, data: Vec<u8>) {
        self.insert_decoded(key, Dimensions::new(0, 0), ImageFormat::Png, Arc::new(data));
    }

    pub fn insert_decoded(
        &self,
        key: PathBuf,
        dimensions: Dimensions,
        format: ImageFormat,
        rgba8: Arc<Vec<u8>>,
    ) {
        let size = rgba8.len();
        if size > self.max_bytes {
            return;
        }
        let mut inner = self.inner.lock();
        if let Some(prev) = inner.entries.pop(&key) {
            inner.current_bytes = inner.current_bytes.saturating_sub(prev.rgba8.len());
        }
        while inner.current_bytes + size > self.max_bytes {
            if let Some((_, evicted)) = inner.entries.pop_lru() {
                inner.current_bytes = inner.current_bytes.saturating_sub(evicted.rgba8.len());
            } else {
                break;
            }
        }
        inner.current_bytes += size;
        inner.entries.put(
            key,
            CachedDecodedImage {
                dimensions,
                format,
                rgba8,
            },
        );
    }

    pub fn get(&self, key: &Path) -> Option<Vec<u8>> {
        let mut inner = self.inner.lock();
        inner.entries.get(key).map(|e| e.rgba8.as_ref().clone())
    }

    pub fn get_decoded(&self, key: &Path) -> Option<CachedDecodedImage> {
        let mut inner = self.inner.lock();
        inner.entries.get(key).cloned()
    }

    pub fn current_bytes(&self) -> usize {
        self.inner.lock().current_bytes
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock();
        inner.entries.clear();
        inner.current_bytes = 0;
    }
}

/// Decoded RGBA8 thumbnail ready for GPU/UI display.
#[derive(Debug, Clone)]
pub struct ThumbnailData {
    pub dimensions: Dimensions,
    pub rgba8: Vec<u8>,
}

/// Persistent on-disk thumbnail cache keyed by BLAKE3(path + mtime + size).
#[derive(Debug, Clone)]
pub struct DiskThumbnailCache {
    root_dir: PathBuf,
}

impl DiskThumbnailCache {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn cache_key(path: &Path, modified_unix_secs: i64, max_dim: u32) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(path.to_string_lossy().as_bytes());
        hasher.update(&modified_unix_secs.to_le_bytes());
        hasher.update(&max_dim.to_le_bytes());
        hasher.finalize().to_hex().to_string()
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        let shard = &key[..2];
        self.root_dir.join(shard).join(format!("{key}.png"))
    }

    /// Load a cached thumbnail from disk if present and valid.
    pub fn load(&self, path: &Path, modified_unix_secs: i64, max_dim: u32) -> Option<ThumbnailData> {
        let key = Self::cache_key(path, modified_unix_secs, max_dim);
        let cache_file = self.entry_path(&key);
        let bytes = std::fs::read(cache_file).ok()?;
        let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        Some(ThumbnailData {
            dimensions: Dimensions::new(w, h),
            rgba8: rgba.into_raw(),
        })
    }

    /// Persist a generated thumbnail to disk as PNG.
    pub fn store(
        &self,
        path: &Path,
        modified_unix_secs: i64,
        max_dim: u32,
        thumb: &ThumbnailData,
    ) -> TiyaResult<()> {
        let key = Self::cache_key(path, modified_unix_secs, max_dim);
        let cache_file = self.entry_path(&key);
        if let Some(parent) = cache_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let img = ImageBuffer::<Rgba<u8>, _>::from_raw(
            thumb.dimensions.width,
            thumb.dimensions.height,
            thumb.rgba8.as_slice(),
        )
        .ok_or_else(|| TiyaError::Decode("Invalid thumbnail buffer".into()))?;

        let mut encoded = Vec::new();
        img.write_to(&mut Cursor::new(&mut encoded), image::ImageFormat::Png)
            .map_err(|e| TiyaError::Decode(e.to_string()))?;
        std::fs::write(cache_file, encoded)?;
        Ok(())
    }

    /// Compute total disk bytes used by the thumbnail cache.
    pub fn total_bytes(&self) -> u64 {
        fn dir_size(p: &Path) -> u64 {
            let Ok(entries) = std::fs::read_dir(p) else {
                return 0;
            };
            entries
                .filter_map(|e| e.ok())
                .map(|e| {
                    let path = e.path();
                    if path.is_dir() {
                        dir_size(&path)
                    } else {
                        e.metadata().map(|m| m.len()).unwrap_or(0)
                    }
                })
                .sum()
        }
        dir_size(&self.root_dir)
    }

    /// Clear all cached thumbnails from disk.
    pub fn clear(&self) -> TiyaResult<()> {
        if self.root_dir.exists() {
            std::fs::remove_dir_all(&self.root_dir)?;
        }
        Ok(())
    }
}

/// Generate a thumbnail from `source_path`, using `disk_cache` if available.
pub fn get_or_generate_thumbnail(
    source_path: &Path,
    modified_unix_secs: i64,
    max_dim: u32,
    disk_cache: Option<&DiskThumbnailCache>,
) -> TiyaResult<ThumbnailData> {
    if let Some(cache) = disk_cache {
        if let Some(hit) = cache.load(source_path, modified_unix_secs, max_dim) {
            return Ok(hit);
        }
    }

    let decoded = tiya_image::decode_thumbnail(source_path, max_dim)?;
    let src_w = decoded.dimensions.width.max(1);
    let src_h = decoded.dimensions.height.max(1);
    let thumb = if src_w <= max_dim.max(32) && src_h <= max_dim.max(32) {
        ThumbnailData {
            dimensions: Dimensions::new(src_w, src_h),
            rgba8: decoded.rgba8,
        }
    } else {
        let img = ImageBuffer::<Rgba<u8>, _>::from_raw(src_w, src_h, decoded.rgba8)
            .ok_or_else(|| TiyaError::Decode("Invalid decoded RGBA buffer".into()))?;

        let dyn_img = image::DynamicImage::ImageRgba8(img);
        let resized = dyn_img.resize(max_dim.max(32), max_dim.max(32), FilterType::Triangle);
        let rgba = resized.to_rgba8();
        let (tw, th) = rgba.dimensions();

        ThumbnailData {
            dimensions: Dimensions::new(tw, th),
            rgba8: rgba.into_raw(),
        }
    };

    if let Some(cache) = disk_cache {
        let _ = cache.store(source_path, modified_unix_secs, max_dim, &thumb);
    }

    Ok(thumb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_cache_enforces_byte_budget() {
        let cache = MemoryImageCache::new(10, 16);
        cache.insert(PathBuf::from("a.jpg"), vec![1, 2, 3, 4, 5, 6]);
        cache.insert(PathBuf::from("b.jpg"), vec![7, 8, 9, 10, 11, 12]);
        assert!(cache.current_bytes() <= 10);
        assert!(cache.get(Path::new("a.jpg")).is_none());
        assert!(cache.get(Path::new("b.jpg")).is_some());
    }

    #[test]
    fn disk_cache_roundtrip_and_thumbnail_generation() {
        let tmp_dir = std::env::temp_dir().join("tiya_photos_cache_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("mkdir");

        let img_path = tmp_dir.join("sample.png");
        let img = ImageBuffer::from_fn(400, 200, |x, y| {
            Rgba([(x % 255) as u8, (y % 255) as u8, 128, 255])
        });
        img.save(&img_path).expect("save sample");

        let disk_cache = DiskThumbnailCache::new(tmp_dir.join("thumbs"));
        let thumb = get_or_generate_thumbnail(&img_path, 12345, 160, Some(&disk_cache))
            .expect("generate thumb");
        assert!(thumb.dimensions.width <= 160);
        assert!(thumb.dimensions.height <= 160);
        assert!(disk_cache.total_bytes() > 0);

        // Second call should hit disk cache cleanly
        let hit = disk_cache.load(&img_path, 12345, 160).expect("disk hit");
        assert_eq!(hit.dimensions, thumb.dimensions);

        disk_cache.clear().expect("clear");
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
