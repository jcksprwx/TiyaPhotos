<p align="center">
  <img src="assets/logos/tiya-logo.png" width="128" alt="Tiya Photos Logo" />
</p>

<h1 align="center">Tiya Photos</h1>

<p align="center">
  <strong>Your photos. Your memories. Your world.</strong><br/>
  A premium, ultra-fast native Rust Photo Viewer, Gallery, Organizer &amp; Nondestructive Editor for Windows 10 &amp; 11.<br/>
  Created by <strong>Rituraj</strong> (<em>Tiya Software</em>)
</p>

---

## Why Tiya Photos?

Most modern desktop photo apps are either sluggish Electron/WebView wrappers consuming hundreds of megabytes of RAM before opening a single photo, or bloated OS defaults tied to cloud accounts and telemetry.

**Tiya Photos is built 100% natively in Rust** — no Electron, no WebView2/Chromium, no .NET runtime, and no XAML/HTML UI. It compiles to a single stripped native Windows executable (`TiyaPhotos.exe`, ~21.4 MB) powered by **wgpu** GPU rendering, **Tokio** async I/O, **Rayon** parallel image processing, and **SQLite** local indexing.

### Why You Should Use Tiya Photos
1. **Picasa-Inspired Instant Viewer:** Borderless dark frosted-blur overlay that fills your monitor work area cleanly above the Windows taskbar, opens photos with a smooth 240ms quartic ease-out animation, and gives you a floating bottom pill toolbar + live thumbnail filmstrip.
2. **Ultra-Low Resource Consumption:** Strictly byte-budgeted LRU RAM cache (configurable 128 MB–8 GB) + persistent BLAKE3-sharded disk thumbnail cache. Never loads thousands of full-resolution images into RAM.
3. **Handles Massive Libraries (50,000+ Photos):** Virtualized gallery grid renders and thumbnails only what is visible on screen, with zero-allocation ASCII sorting and transactional SQLite indexing.
4. **Native Camera RAW, HEIC & Pro Formats:** Built-in support for **HEIC / HEIF**, **AVIF**, **Sony ARW**, **Canon CR2 & CR3**, **Nikon NEF**, **Fujifilm RAF**, **Adobe DNG**, **PSD**, **DDS**, **SVG**, **Animated GIF & WebP**, **TIFF**, **PNG**, **JPEG**, **BMP**, and **ICO**.
5. **100% Local & Private:** Your original photos are never copied into a database or uploaded to the cloud.
6. **Built-In Nondestructive Editor & Auto-Updater:** Edit Exposure, Highlights, Shadows, Temperature, Tint, Sharpening, Noise Reduction, Crop, Rotate, and Flip with Undo/Redo, Before/After comparison, and safe Save Copy export — plus one-click GitHub Releases auto-update.

---

## Tiya Photos vs. Windows Native Photo Viewer

| Feature / Metric | **Tiya Photos (Native Rust)** | **Windows 11 Photos / Legacy Viewer** |
| :--- | :--- | :--- |
| **Core Technology** | 100% Pure Rust (`iced` + `wgpu` + `winit` + `tokio` + `sqlx`) | Windows App SDK / WinUI / XAML / Web-linked components |
| **Binary Footprint** | Single ~21.4 MB stripped native `.exe` | Large system package + background services |
| **RAM Usage Strategy** | Byte-budgeted LRU RAM cache + virtualized grid (never loads full folder into RAM) | High baseline RAM; spikes when scrolling large folders |
| **Viewer Experience** | Borderless frosted dark-blur overlay, smooth 240ms open animation, floating bottom toolbar & filmstrip | Heavy window chrome or basic legacy frame; no integrated filmstrip |
| **Camera RAW Support** | Built-in **Sony ARW, CR2, CR3, NEF, RAF, DNG** (fast embedded preview + full RAW decode) | Requires separate Microsoft RAW Image Extension codec |
| **Pro & Vector Formats** | Built-in **PSD**, **DDS**, **SVG**, **Animated WebP**, **Multi-frame ICO/GIF** | No native PSD or DDS; limited vector/animated support |
| **50,000+ Photo Library** | Virtualized grid + zero-alloc sort (**11.20 ms** for 50k items) + SQLite WAL index | Slow folder enumeration; OneDrive clutter |
| **Nondestructive Editor** | Rayon-parallel pipeline (Exposure, Highlights, Shadows, WB, Sharpen, Denoise, Crop) + Undo/Redo | Basic adjustments; slower on large RAW/TIFF files |
| **Duplicate Detection** | Built-in size-grouped **BLAKE3** cryptographic duplicate finder | Not included |
| **Privacy & Telemetry** | 100% offline local SQLite; zero telemetry | OS/cloud telemetry & OneDrive prompts |
| **Updates** | Built-in GitHub Releases API check, auto-download & restart-to-install | Microsoft Store managed |

---

## Measured Release Performance

Benchmarked in `--release` mode (`opt-level = 3`, ThinLTO, `x86_64-pc-windows-msvc`) via [`tests/performance_bench.rs`](tests/performance_bench.rs):

| Workload | Measured Result |
| :--- | :--- |
| **1,000 Photos** (Filter + Zero-Alloc Sort + Windowing) | **223.1 µs** |
| **10,000 Photos** (Filter + Zero-Alloc Sort + Windowing) | **1.63 ms** |
| **50,000 Photos** (Filter + Zero-Alloc Sort + Windowing) | **11.20 ms** |
| **SQLite 10,000 Photos** (Transactional Batch Upsert) | **410.00 ms** |
| **SQLite 10,000 Photos** (Full Library Query) | **31.45 ms** |
| **Large TIFF Decode** (2000 × 1500 RGBA8) | **11.40 ms** |
| **24 MP Parallel Editor** (6000 × 4000 tone & color pass) | **114.88 ms** |
| **Memory-Aware LRU Cache** (160 MB inserted into 64 MB cap) | **64 MB** (strictly bounded) |

---

## Complete Feature Set

### Photo Viewer
- Borderless frosted dark-blur backdrop positioned cleanly above the Windows taskbar
- Smooth 240ms quartic ease-out open & navigation animation + instant cached preview
- Top-right quick close (`✕`) + compact floating bottom pill toolbar + live thumbnail filmstrip
- Cursor-centered mouse-wheel zoom, drag-to-pan, Fit (`F`), Actual Size 1:1 (`A`), Rotate (`L`/`R`), Flip (`H`/`V`), Slideshow (`Space`), Fullscreen (`F11`), and Adjacent Preloading
- Customizable viewer backgrounds (`Dark Blur`, `Obsidian`, `Checkerboard`, `Slate`, `Light Paper`)

### Image Format Support
- **Modern Apple & Next-Gen (Windows WIC):** HEIC / HEIF, AVIF (instant embedded preview + background full-res decode & neighbor preloading)
- **Standard & Web:** JPEG/JPG, PNG, BMP, GIF (static & animated), TIFF, WebP (static & animated), ICO
- **Vector & Design:** SVG (`resvg` + `tiny-skia`), Adobe PSD (`psd`), DirectDraw Surface DDS (`image_dds`)
- **Camera RAW (`rawler`):** Sony ARW, Canon CR2 & CR3, Nikon NEF, Fujifilm RAF, Adobe DNG (fast embedded preview + full sensor RAW development)
- Safe corrupt-file handling and honest capability reporting

### Gallery, Library & EXIF Inspector
- Navigation: **Home**, **Photos**, **Folders**, **Albums**, **Favorites**, **Recently Viewed**, **Trash**, **Settings**
- Recursive background folder scanning (`walkdir`) + live filesystem monitoring (`notify`)
- Persistent BLAKE3-sharded disk thumbnail cache + SQLite WAL database (`sqlx`) with migrations & integrity check
- Multi-select, Favorite/Trash batch actions, Albums, Duplicate Detection, Search & Sort (Date, Name, Size, Resolution)
- Collapsible EXIF & Camera Inspector (`I`): Filename, Format, Resolution, File Size, Camera Make/Model, Lens, ISO, Aperture, Shutter Speed, Focal Length, Capture Date, and GPS coordinates

### Nondestructive Photo Editor
- Exposure, Brightness, Contrast, Saturation, Highlights, Shadows, Temperature, Tint, Sharpening, Noise Reduction, Crop presets, Rotate & Flip
- Undo / Redo history stack, Before / After toggle, Reset, and safe **Save Copy / Export** (JPEG, PNG, WebP, TIFF, BMP)

### Windows 10/11 Integration & Auto-Update
- Per-user (`HKCU`) **Open With**, **Default Apps**, **18 Image File Associations**, and **Explorer Context Menu** registration in Settings
- Multi-monitor enumeration, Windows Dark/Light system theme detection, and Drag & Drop
- Built-in **GitHub Releases Auto-Updater** (`Settings → Software Updates & About`) with **Check for Updates** and one-click **Update & Restart**

---

## Workspace Architecture

```text
tiya-photos/
├── crates/
│   ├── tiya-core/       # Domain models, ImageFormat, TiyaError, CancellationToken
│   ├── tiya-image/      # Modular decoders (raster, animated, SVG, PSD, DDS, RAW)
│   ├── tiya-metadata/   # EXIF, camera, lens & GPS extraction
│   ├── tiya-cache/      # Byte-budgeted RAM LRU + BLAKE3 disk thumbnail cache
│   ├── tiya-database/   # SQLite + SQLx pool, migrations, repositories, integrity check
│   ├── tiya-gallery/    # Virtualized grid windowing, zero-alloc sort, dedup, selection
│   ├── tiya-viewer/     # Viewport math, ease-out curves, session & preload logic
│   ├── tiya-editor/     # Rayon-parallel nondestructive pipeline, Undo/Redo, export
│   └── tiya-windows/    # Windows 10/11 registry, monitors, work-area & blur backdrop
├── src/                 # Iced UI shell, views, components, services, updater, themes
├── migrations/          # SQLite schema migrations
├── installer/           # Inno Setup script (TiyaPhotos-Setup-x64.exe)
├── tests/               # Integration tests & release performance benchmarks
└── .github/workflows/   # CI & automated x64/ARM64 GitHub Release publishing
```

---

## Building & Testing

Requires Rust (`stable-x86_64-pc-windows-msvc`):

```powershell
# Run all unit, integration, and benchmark tests
cargo test --workspace

# Build optimized, stripped Windows release binary
cargo build --release --bin TiyaPhotos
```

---

## Licensing

Tiya Photos is dual-licensed under your choice of:
- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))

See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for open-source dependency notices.
