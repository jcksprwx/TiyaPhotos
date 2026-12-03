# Tiya Photos — Development Roadmap

| Phase | Title | Status | Notes |
| :---: | :--- | :--- | :--- |
| **1** | Audit FlyPhotos architecture and licensing | **Done** | Verified GPL-3.0 / restricted binary / trademark terms; defined clean-room Rust workspace architecture. |
| **2** | Establish Rust workspace and dependencies | **Done** | Created 9-crate Rust workspace + `TiyaPhotos` binary, pinned `stable-x86_64-pc-windows-msvc`, verified `cargo test --workspace` (11/11 passed). |
| **3** | Create original Tiya Photos branding and UI shell | **Done** | Original SVG logo/icon, Fluent-inspired Indigo/Violet Dark/Light/System themes, 8-section shell & interactive Settings (`cargo test --workspace` 13/13 passed). |
| **4** | Build image decoder and viewer engine | **Done** | Modular `tiya-image` decoders (JPEG, PNG, BMP, GIF/Anim, TIFF, WebP/Anim, SVG, ICO, PSD, DDS + corrupt handling), `tiya-viewer` canvas, cursor zoom, pan, rotate, flip, slideshow, filmstrip, shortcuts (`cargo test --workspace` 19/19 passed). |
| **5** | Implement gallery and thumbnail system | **Done** | Virtualized grid (`visible_range`), `DiskThumbnailCache` + `MemoryImageCache`, lazy background thumbnailer, recursive folder scan, multi-select, sort/filter/search (`cargo test --workspace` 23/23 passed). |
| **6** | Implement EXIF and camera RAW support | **Done** | `tiya-metadata` EXIF/GPS extraction, collapsible Photo Info panel (`I`), `rawler` 0.8 RAW preview + full RAW decode for Sony ARW, CR2, CR3, NEF, RAF, DNG (`cargo test --workspace` 24/24 passed). |
| **7** | Implement photo library and SQLite | **Done** | SQLite + SQLx migrations (`0002_library.sql`), integrity check, batch indexing, favorites, albums, recents, trash, settings persistence, `notify` watcher, BLAKE3 duplicate detection (`cargo test --workspace` 25/25 passed). |
| **8** | Implement editing engine | **Done** | `tiya-editor` Rayon-parallel nondestructive pipeline (Exposure, Brightness, Contrast, Saturation, Highlights, Shadows, Temp, Tint, Sharpen, Noise Reduction, Crop, Rotate, Flip), Undo/Redo, Before/After, Export JPEG/PNG/WebP/TIFF/BMP (`cargo test --workspace` 26/26 passed). |
| **9** | Implement Windows integration | **Done** | `tiya-windows` HKCU Open With, Default Apps, Explorer context menu, 18 image file associations, `EnumDisplayMonitors`, Windows system theme detection, Drag & Drop (`cargo test --workspace` 28/28 passed). |
| **10** | Performance testing and optimization | **Done** | Zero-alloc ASCII sort; release benchmarks: 50k gallery in 11.2ms, 10k SQLite query in 31.4ms, 24MP parallel edit in 114.9ms (`performance_bench` 3/3 + `cargo test --workspace` 31/31 passed). |
| **11** | Installer and GitHub automation | **Done** | Generated `tiya-icon.ico`, embedded Windows icon & version info via `build.rs`, built stripped release `TiyaPhotos.exe`, created Inno Setup (`TiyaPhotos-Setup-x64.exe`) + Uninstaller + Start Menu shortcuts, and GitHub Actions CI & Release workflows (x64 + ARM64). |
