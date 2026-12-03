use image::{ImageBuffer, Rgba};
use std::path::PathBuf;
use std::time::Instant;
use tiya_cache::MemoryImageCache;
use tiya_core::{Dimensions, ImageFormat};
use tiya_database::Database;
use tiya_editor::{apply_adjustments, EditAdjustments};
use tiya_gallery::{filter_and_sort, visible_range, GalleryFilter, GalleryItem, SortBy, SortOrder};
use tiya_image::decode_bytes;

fn make_gallery_items(count: usize) -> Vec<GalleryItem> {
    (0..count)
        .map(|i| GalleryItem {
            path: PathBuf::from(format!("C:\\Photos\\Batch\\IMG_{i:06}.ARW")),
            file_name: format!("IMG_{i:06}.ARW"),
            format: ImageFormat::SonyArw,
            file_size: 24_000_000 + (i as u64 % 5000),
            dimensions: Some(Dimensions::new(6000, 4000)),
            modified_unix_secs: 1_700_000_000 + i as i64,
            is_favorite: i % 7 == 0,
            is_trashed: false,
        })
        .collect()
}

#[test]
fn benchmark_gallery_1k_10k_50k() {
    for count in [1_000usize, 10_000, 50_000] {
        let items = make_gallery_items(count);
        let t0 = Instant::now();
        let indices = filter_and_sort(
            &items,
            &GalleryFilter::ActiveLibrary,
            "IMG_00",
            SortBy::Name,
            SortOrder::Ascending,
        );
        let vis = visible_range(1200.0, 800.0, 220.0, 5, indices.len(), 2);
        let elapsed = t0.elapsed();
        println!(
            "[BENCH] Gallery {count} items -> filtered {} items, visible {:?} in {:?}",
            indices.len(),
            vis,
            elapsed
        );
        assert!(!indices.is_empty());
    }
}

#[tokio::test]
async fn benchmark_sqlite_batch_10k() {
    let db = Database::connect_in_memory().await.expect("db");
    let items = make_gallery_items(10_000);
    let t0 = Instant::now();
    db.upsert_photos_batch(&items).await.expect("upsert 10k");
    let upsert_time = t0.elapsed();

    let t1 = Instant::now();
    let loaded = db.list_all_photos().await.expect("list 10k");
    let query_time = t1.elapsed();

    println!(
        "[BENCH] SQLite 10,000 photos: upsert={upsert_time:?}, query={query_time:?}"
    );
    assert_eq!(loaded.len(), 10_000);
}

#[test]
fn benchmark_large_tiff_and_24mp_editor() {
    // 1. Large 2000x1500 TIFF encode + decode
    let big_img = ImageBuffer::from_fn(2000, 1500, |x, y| {
        Rgba([(x % 255) as u8, (y % 255) as u8, 128, 255])
    });
    let mut tiff_bytes = Vec::new();
    image::DynamicImage::ImageRgba8(big_img)
        .write_to(&mut std::io::Cursor::new(&mut tiff_bytes), image::ImageFormat::Tiff)
        .expect("encode tiff");

    let t0 = Instant::now();
    let decoded = decode_bytes(&tiff_bytes, None).expect("decode large tiff");
    let decode_time = t0.elapsed();
    assert_eq!(decoded.dimensions, Dimensions::new(2000, 1500));

    // 2. 24 MP (6000x4000) parallel editor adjustment
    let dims_24mp = Dimensions::new(6000, 4000);
    let buf_24mp = vec![120u8; 6000 * 4000 * 4];
    let adj = EditAdjustments {
        exposure: 0.4,
        contrast: 0.25,
        saturation: 0.15,
        highlights: -0.2,
        shadows: 0.3,
        ..Default::default()
    };

    let t1 = Instant::now();
    let (out_dims, out_buf) = apply_adjustments(&buf_24mp, dims_24mp, &adj);
    let edit_time = t1.elapsed();
    assert_eq!(out_dims, dims_24mp);
    assert_eq!(out_buf.len(), buf_24mp.len());

    // 3. Memory-aware LRU cache byte budget (never exceeds 64 MB)
    let cache = MemoryImageCache::new(64 * 1024 * 1024, 100);
    for i in 0..10 {
        cache.insert(PathBuf::from(format!("big_{i}.raw")), vec![1u8; 16 * 1024 * 1024]);
    }
    assert!(cache.current_bytes() <= 64 * 1024 * 1024);

    println!(
        "[BENCH] Large TIFF (2000x1500) decode={decode_time:?}, 24MP parallel edit={edit_time:?}, cache_bytes={}MB",
        cache.current_bytes() / (1024 * 1024)
    );
}
