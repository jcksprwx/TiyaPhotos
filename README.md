<div align="center">

<img src="assets/logos/tiya-logo.png" width="136" alt="Tiya Photos Logo" />

# Tiya Photos

**Your photos. Your memories. Your world.**

A blazing-fast, 100% pure Rust photo viewer, 50,000+ photo gallery, and nondestructive editor for Windows 10 &amp; 11 — zero Electron, zero WebView, zero cloud bloat.

<p>
  <a href="https://github.com/jcksprwx/TiyaPhotos/releases/latest">
    <img src="https://img.shields.io/github/v/release/jcksprwx/TiyaPhotos?style=for-the-badge&color=6366f1&label=Release" alt="Latest Release" />
  </a>
  <a href="https://tiyaphotos.pages.dev/">
    <img src="https://img.shields.io/badge/Website-tiyaphotos.pages.dev-38bdf8?style=for-the-badge&logo=cloudflarepages&logoColor=white" alt="Website" />
  </a>
  <img src="https://img.shields.io/badge/Rust-100%25%20Pure%20Native-f97316?style=for-the-badge&logo=rust&logoColor=white" alt="100% Pure Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%26%2011%20(x64%20%7C%20ARM64)-0ea5e9?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 & 11" />
  <a href="LICENSE-MIT">
    <img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-8b5cf6?style=for-the-badge" alt="License" />
  </a>
</p>

<p>
  <a href="#-highlights">Highlights</a> •
  <a href="#-supported-formats">Formats</a> •
  <a href="#-tiya-photos-vs-windows-photos">Comparison</a> •
  <a href="#-measured-benchmarks">Benchmarks</a> •
  <a href="#%EF%B8%8F-keyboard-shortcuts">Shortcuts</a> •
  <a href="#%EF%B8%8F-architecture">Architecture</a> •
  <a href="#-build--test">Build</a>
</p>

</div>

---

## ✨ Highlights

| | Feature | What Makes It Different |
| :--- | :--- | :--- |
| 🚀 | **Picasa-Style Instant Viewer** | Borderless frosted dark-blur overlay sized cleanly above the Windows taskbar, fitting photos directly to the window from frame 0. Smooth zoom/fade on open &amp; close, cross-slide dissolve on Next / Previous navigation, and a glassmorphic pill toolbar with crisp SVG icons &amp; hover detail tooltips. |
| ⚡ | **Instant HEIC / HEIF &amp; RAW** | Extracts embedded HEIC/AVIF thumbnails via Windows WIC in milliseconds while decoding full resolution in the background, paired with concurrent neighbor preloading and zero-copy `Arc` RAM cache hits. |
| 🗂️ | **50,000+ Photo Virtualized Grid** | Renders and thumbnails only visible tiles using a strictly byte-budgeted LRU RAM cache (128 MB–8 GB), BLAKE3-sharded disk thumbnails, zero-allocation ASCII sorting, and SQLite WAL indexing. |
| 🎨 | **Nondestructive Studio Editor** | Fast `1400px` interactive slider preview + Rayon-parallel full-resolution export for Exposure, Brightness, Contrast, Saturation, Highlights, Shadows, Temperature, Tint, Sharpening, Denoise, Crop, Rotate &amp; Flip — with Undo/Redo and Before/After toggle. |
| 🔒 | **100% Local &amp; Private** | No cloud uploads, no background bloat, no telemetry. Includes BLAKE3 exact duplicate detection, EXIF/GPS inspector, Windows `HKCU` file associations, and one-click GitHub Releases auto-update. |

---

## 🖼️ Supported Formats

> **18+ formats out of the box** — fast embedded previews for instant browsing with full sensor RAW &amp; WIC decoding.

| Category | Formats |
| :--- | :--- |
| **Apple &amp; Next-Gen** | `HEIC` / `HEIF`, `AVIF` *(Windows WIC with instant embedded preview &amp; native scaler)* |
| **Camera RAW (`rawler`)** | `Sony ARW`, `Canon CR2`, `Canon CR3`, `Nikon NEF`, `Fujifilm RAF`, `Adobe DNG` |
| **Pro &amp; Vector** | `Adobe PSD`, `DirectDraw DDS`, `Vector SVG` (`resvg` + `tiny-skia`) |
| **Standard &amp; Animated** | `JPEG` / `JPG`, `PNG`, `TIFF`, `BMP`, `ICO` *(multi-frame)*, `GIF` *(animated)*, `WebP` *(animated)* |

---

## ⚔️ Tiya Photos vs. Windows Photos

| Capability | **Tiya Photos (Pure Rust)** | **Windows 11 Photos / Legacy** |
| :--- | :--- | :--- |
| **Runtime &amp; Footprint** | `iced` + `wgpu` + `tokio` + `sqlx` (~21.4 MB single `.exe`) | Heavy WinUI / XAML package + background services |
| **Memory Behavior** | Byte-budgeted LRU RAM cache + virtualized grid | RAM spikes when scrolling large folders |
| **HEIC &amp; Camera RAW** | Built-in ARW, CR2, CR3, NEF, RAF, DNG + fast HEIC/AVIF WIC preview | Separate extensions required; slower folder switching |
| **Pro &amp; Vector** | Native `PSD`, `DDS`, `SVG`, Animated `WebP` &amp; `GIF` | No native `PSD` or `DDS` |
| **50,000+ Library** | **11.20 ms** zero-alloc sort + SQLite WAL index | Slow enumeration &amp; OneDrive clutter |
| **Duplicate Finder** | Built-in size-grouped **BLAKE3** cryptographic dedup | Not included |
| **Privacy** | 100% offline local database, zero telemetry | Cloud &amp; OS telemetry |

---

## 📊 Measured Benchmarks

Measured in `--release` (`opt-level = 3`, ThinLTO, `x86_64-pc-windows-msvc`) via [`tests/performance_bench.rs`](tests/performance_bench.rs):

| Workload | Measured Result |
| :--- | :--- |
| **1,000 Photos** — Filter + Zero-Alloc Sort + Window | `223.1 µs` |
| **10,000 Photos** — Filter + Zero-Alloc Sort + Window | `1.63 ms` |
| **50,000 Photos** — Filter + Zero-Alloc Sort + Window | `11.20 ms` |
| **SQLite 10,000 Photos** — Transactional Batch Upsert | `410.00 ms` |
| **SQLite 10,000 Photos** — Full Library Query | `31.45 ms` |
| **Large TIFF Decode** — 2000 × 1500 RGBA8 | `11.40 ms` |
| **24 MP Parallel Editor** — 6000 × 4000 Tone &amp; Color Pass | `114.88 ms` |
| **Memory-Aware LRU Cache** — 160 MB into 64 MB Cap | `64 MB` *(strictly bounded)* |

---

## ⌨️ Keyboard Shortcuts

| Key | Action | Key | Action |
| :--- | :--- | :--- | :--- |
| `←` / `→` | Previous / Next photo *(smooth slide)* | `F` | Fit to window |
| `Home` / `End` | First / Last photo | `A` | Actual size (`1:1`) |
| `L` / `R` | Rotate Left / Right | `H` / `V` | Flip Horizontal / Vertical |
| `I` | Toggle EXIF &amp; GPS Inspector | `Space` | Toggle Slideshow |
| `F11` | Toggle Fullscreen | `Esc` | Exit Viewer *(smooth zoom-out)* |

---

## 🏗️ Architecture

<details>
<summary><strong>Explore the 9-crate Rust workspace layout</strong></summary>

```text
tiya-photos/
├── crates/
│   ├── tiya-core/       # Domain models, ImageFormat, TiyaError, CancellationToken
│   ├── tiya-image/      # Modular decoders (WIC HEIC/AVIF, RAW, SVG, PSD, DDS, raster)
│   ├── tiya-metadata/   # EXIF, camera, lens & GPS extraction
│   ├── tiya-cache/      # Byte-budgeted Arc RAM LRU + BLAKE3 disk thumbnail cache
│   ├── tiya-database/   # SQLite + SQLx pool, migrations, repositories, integrity check
│   ├── tiya-gallery/    # Virtualized grid windowing, zero-alloc sort, dedup, selection
│   ├── tiya-viewer/     # Viewport math, ease-out curves, fit-to-window & preload session
│   ├── tiya-editor/     # Rayon-parallel nondestructive pipeline, Undo/Redo, export
│   └── tiya-windows/    # Windows 10/11 HKCU registry, monitors, work-area & blur backdrop
├── src/                 # Iced UI shell, views, components, async services, auto-updater
├── migrations/          # SQLite schema migrations
├── installer/           # Inno Setup scripts (x64 & ARM64 installers)
├── website/             # Cloudflare Pages landing site (tiyaphotos.pages.dev)
├── tests/               # Integration tests & release performance benchmarks
└── .github/workflows/   # CI & automated x64/ARM64 GitHub Release publishing
```

</details>

---

## 🛠️ Build &amp; Test

Requires Rust (`stable-x86_64-pc-windows-msvc`):

```powershell
# Run all unit, integration, and benchmark tests
cargo test --workspace

# Build optimized Windows release binary
cargo build --release --bin TiyaPhotos
```

---

## 📄 Licensing

Dual-licensed under your choice of **[MIT License](LICENSE-MIT)** or **[Apache License, Version 2.0](LICENSE-APACHE)**.  
See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for open-source dependency notices.

<p align="center">
  Made with ❤️ in Rust by <strong>Rituraj</strong> (<em>Tiya Software</em>)
</p>
