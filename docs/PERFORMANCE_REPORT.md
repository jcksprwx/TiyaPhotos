# Phase 10: Tiya Photos Performance Benchmark Report

**Build Profile:** `--release` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `stable-x86_64-pc-windows-msvc`)  
**Benchmark Suite:** [performance_bench.rs](file:///d:/zzz/PROJECT/TiyaPhotos/tests/performance_bench.rs)

## Measured Results

| Benchmark | Workload | Measured Time / Metric |
| :--- | :--- | :--- |
| **Gallery Filter + Zero-Alloc Sort + Windowing (1,000)** | 1,000 `GalleryItem`s | **223.1 µs** |
| **Gallery Filter + Zero-Alloc Sort + Windowing (10,000)** | 10,000 `GalleryItem`s | **1.63 ms** |
| **Gallery Filter + Zero-Alloc Sort + Windowing (50,000)** | 50,000 `GalleryItem`s | **11.20 ms** |
| **SQLite Transactional Batch Upsert (10,000)** | 10,000 photo records | **410.00 ms** |
| **SQLite Library Query (10,000)** | `list_all_photos()` | **31.45 ms** |
| **Large TIFF Decode** | 2000 × 1500 RGBA8 TIFF | **11.40 ms** |
| **24 MP Parallel Editor Pipeline** | 6000 × 4000 (96 MB) Rayon tone/color | **114.88 ms** |
| **LRU RAM Cache Byte Budget** | 10 × 16 MB inserts into 64 MB budget | **64 MB** (strictly bounded) |

## Optimizations Applied
- Replaced per-comparison `to_ascii_lowercase()` String allocations in `tiya-gallery::filter_and_sort` with zero-allocation `cmp_ascii_ignore_case`.
- Bounded `MemoryImageCache` by exact byte budget rather than item count to prevent OOM on large 24–50 MP RAW/TIFF buffers.
- Virtualized gallery grid renders and schedules thumbnails only for `visible_range` + 2-row overscan.
