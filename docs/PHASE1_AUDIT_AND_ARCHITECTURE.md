# Phase 1: FlyPhotos Audit, Licensing Verification & Tiya Photos Rust Architecture

**Project:** Tiya Photos  
**Publisher:** Tiya Software  
**Tagline:** *Your photos. Your memories. Your world.*  
**Date:** 2026-12-03  
**Phase Status:** Phase 1 — Audit & Architecture Design

---

## 1. Licensing Audit of Reference Project (`riyasy/FlyPhotos`)

Inspected directly from `https://github.com/riyasy/FlyPhotos/blob/main/LICENSE` and repository metadata:

| Aspect | Finding | Impact on Tiya Photos |
| :--- | :--- | :--- |
| **Source Code License** | **GNU General Public License v3.0 (GPL-3.0)**, Copyright (C) 2023–2026 RYF Tools | Tiya Photos is a **clean-room, independent Rust implementation**. Zero source code, XAML, C#, or C++ from FlyPhotos will be copied or translated line-by-line. |
| **Binary Distribution** | Section 2 restricts redistribution of FlyPhotos binaries and store publishing without written permission. | Not applicable to Tiya Photos, as all binaries (`TiyaPhotos.exe`, installers) are compiled exclusively from original Tiya Software code. |
| **Trademarks & Branding** | Section 3 protects the "FlyPhotos" name and logo. | Tiya Photos uses 100% original branding, logos, icons, color palette (Indigo/Violet), and UI/UX. |
| **Third-Party Components** | FlyPhotos dynamically links LGPL and MIT libraries (e.g., `libheif`, DirectXTex). | Tiya Photos will audit every Rust crate and native codec dependency (`cargo-deny` / license check) to ensure clean, compatible licensing (MIT / Apache-2.0 / BSD / Zlib, or dynamically linked LGPL where unavoidable). |

---

## 2. Functional Audit of FlyPhotos (Reference Capabilities vs. Tiya Photos Scope)

### 2.1 FlyPhotos Architecture Summary
- **Stack:** C# (.NET Native AOT), WinUI 3, WinRT, Win2D, plus native C++ shims (`FlyNativeLib`, `FlyNativeLibDds`, `FlyNativeLibHeif`, `FlyContextMenuHelper`) and a Rust bridge (`fly_rust_bridge` for RAW decoding).
- **Strengths Identified:**
  1. **Instant Startup & Fly-Through Navigation:** Holding `←`/`→` glides through folders without loading spinners via aggressive preloading and bounded background decode workers.
  2. **Multi-Tier Caching:** In-memory + SQLite-backed disk cache for thumbnails and previews.
  3. **Broad Format Coverage:** Standard formats + PSD, HEIC/HEIF, AVIF, SVG, GIF, APNG, animated WebP, DDS, multi-page TIFF, multi-frame ICO, and Camera RAW (configurable embedded JPEG preview vs. full RAW decode).
  4. **Viewer Ergonomics:** Cursor-centered zoom, drag-to-pan, rotation, checkerboard/transparent/solid/backdrop customization, thumbnail filmstrip, EXIF panel, multi-monitor window state memory.
  5. **Windows Integration:** Explorer context menu, Open With, default viewer registration, customizable keyboard/mouse bindings.

### 2.2 Where Tiya Photos Goes Beyond FlyPhotos
Tiya Photos is **not** just a single-image viewer; it is a full **Photo Viewer, Gallery, Organizer, and Nondestructive Editor** built natively in Rust:
- **Unified Workspace:** Home, Photos, Folders, Albums, Favorites, Recently Viewed, Trash, and Settings.
- **Virtualized Library & SQLite (SQLx):** Scales to 50,000+ images with background folder scanning, `notify` filesystem watching, full-text/metadata search, sorting, filtering, multi-select, and duplicate detection.
- **Nondestructive Photo Editor:** Real-time GPU-accelerated adjustments (Exposure, Brightness, Contrast, Saturation, Highlights, Shadows, White Balance, Temperature, Tint, Sharpening, Noise Reduction, Crop, Rotate, Flip) with Undo/Redo, Before/After split, and safe Export/Save Copy.
- **Pure Rust + GPU Pipeline:** `iced` + `wgpu` + `winit` + `tokio`, eliminating .NET/WinUI3/XAML overhead while keeping Windows-specific APIs isolated in `tiya-windows`.

---

## 3. Tiya Photos Rust Workspace Architecture

### 3.1 Directory Layout

```text
tiya-photos/
├── Cargo.toml                  # Workspace manifest, shared dependencies, release profile
├── Cargo.lock
├── assets/
│   ├── icons/                  # App icon (.ico), UI vector icons
│   ├── logos/                  # Tiya Photos brand marks (light/dark)
│   └── fonts/                  # Bundled modern UI & monospace fonts
├── migrations/                 # SQLx SQLite migrations (0001_init.sql, ...)
├── crates/
│   ├── tiya-core/              # Domain models, errors, cancellation tokens, config, events
│   ├── tiya-image/             # Modular image decoder/encoder registry & pixel buffers
│   ├── tiya-metadata/          # EXIF, XMP, IPTC, GPS, and camera RAW tag extraction
│   ├── tiya-cache/             # Two-tier LRU memory cache + disk thumbnail/preview cache
│   ├── tiya-database/          # SQLite + SQLx pool, migrations, repositories, recovery
│   ├── tiya-gallery/           # Virtualized grid state, sorting, filtering, search, dedup
│   ├── tiya-viewer/            # Viewport math (zoom/pan/rotate/flip), preloader, wgpu renderer
│   ├── tiya-editor/            # Nondestructive edit stack, shader/CPU pipeline, export
│   └── tiya-windows/           # Windows 10/11 APIs (windows-rs): file associations, picker, D&D, multi-monitor
├── src/
│   ├── main.rs                 # Entry point, CLI/launch args ("Open With" path), Tokio + Iced boot
│   ├── app.rs                  # Top-level Iced Application, subscriptions, async task routing
│   ├── state/                  # Application state slices (navigation, viewer, gallery, editor)
│   ├── messages/               # Typed Iced Message enums
│   ├── views/                  # Page views (Home, Photos, Folders, Albums, Favorites, Recent, Trash, Settings, Viewer, Editor)
│   ├── components/             # Reusable Fluent-inspired widgets (filmstrip, EXIF drawer, modal, toast)
│   ├── services/               # Background workers (scanner, watcher, preloader, thumbnailer)
│   ├── settings/               # Persistent user preferences & validation
│   ├── shortcuts/              # Rebindable keyboard & mouse action mapper
│   └── theme/                  # Tiya Photos Light/Dark themes, Indigo/Violet accents, typography
├── tests/                      # End-to-end integration tests & performance benchmarks
└── docs/                       # Architecture, roadmap, and phase completion reports
```

### 3.2 Dependency & Crate Responsibility Matrix

| Crate | Core Responsibility | Key Dependencies |
| :--- | :--- | :--- |
| `tiya-core` | Shared types (`PhotoId`, `ImageDimensions`, `PixelFormat`, `ColorSpace`), `TiyaError`, `CancellationToken` | `thiserror`, `serde`, `tokio-util`, `uuid`, `chrono` |
| `tiya-image` | Unified `ImageDecoder` trait, format probing (magic bytes + ext), animated frame iterators, Sony ARW / RAW preview + full decode, safe corrupt-file handling | `image`, `kamadak-exif` / `rexif`, `resvg`, `rawler`, `libwebp-sys` / `webp`, `psd`, `ddsfile`, `ico`, `tiff`, `gif`, `zune-jpeg` |
| `tiya-metadata` | Structured EXIF/camera/GPS extraction, orientation normalization | `kamadak-exif`, `tiya-core` |
| `tiya-cache` | Thread-safe bounded LRU RAM cache (byte-budgeted) + disk thumbnail cache (WebP/PNG/raw blocks) | `lru`, `parking_lot`, `blake3`, `tokio` |
| `tiya-database` | SQLite via `sqlx`, WAL mode, automatic migrations, integrity check & recovery, CRUD for folders, photos, albums, favorites, recents, presets, settings | `sqlx` (sqlite, runtime-tokio), `tiya-core` |
| `tiya-gallery` | Virtualized viewport windowing, sort/filter/search query builders, multi-select, duplicate detection (size + partial/full BLAKE3 hash) | `tiya-core`, `tiya-database`, `rayon` |
| `tiya-viewer` | Sub-pixel zoom/pan/rotate/flip transform math, cursor-anchored zoom, sticky zoom stops, slide-show state, adjacent-image preloader, `wgpu` tiled texture upload | `wgpu`, `glam`, `tiya-core`, `tiya-image`, `tiya-cache` |
| `tiya-editor` | Nondestructive `EditState` & `EditHistory` (undo/redo), color/tone pipeline (linear-light float32), crop/straighten, export pipeline | `tiya-core`, `tiya-image`, `rayon` |
| `tiya-windows` | `IFileOpenDialog`, Explorer context menu / "Open With" / Default Apps registry, Drag & Drop, monitor enumeration, fullscreen & taskbar integration | `windows` (`windows-rs`), `rfd` (fallback/helper) |
| `tiya-photos` (bin) | Iced UI shell, Fluent-inspired dark/light theme, async message bus (no blocking I/O or decode on UI thread) | `iced` (wgpu, tokio, image, svg, advanced), `tokio`, `notify`, `tracing` |

### 3.3 Threading & Performance Model
1. **UI Thread (Iced + winit + wgpu):** Strictly 60–120 FPS rendering and state transitions. Never performs disk I/O, SQLite queries, or image decoding.
2. **Async I/O Pool (Tokio):** Folder scanning, `notify` filesystem events, SQLx queries, disk cache reads/writes.
3. **Bounded Decode/Compute Pool (Rayon / dedicated semaphore-capped Tokio blocking pool):**
   - High-priority lane: Current viewer image + immediate next/previous preload (with `CancellationToken` on rapid arrow-key fly-through).
   - Background lane: Gallery thumbnail generation (throttled to `num_cpus / 2` to keep UI silky).
4. **Memory Budget:**
   - RAM cache strictly capped by byte budget (configurable, e.g., 512 MB–2 GB) rather than item count, preventing OOM on large 50 MP RAW or 16-bit TIFF files.
   - Images exceeding GPU max texture dimension (e.g., >8192/16384 px) are sliced into GPU tiles in `tiya-viewer`.

---

## 4. Branding & Visual Identity Specification

- **Name:** Tiya Photos
- **Publisher:** Tiya Software
- **Tagline:** *Your photos. Your memories. Your world.*
- **Color System:**
  - **Primary Accent:** Indigo (`#6366F1` / `#4F46E5`)
  - **Secondary Accent:** Violet (`#8B5CF6` / `#7C3AED`)
  - **Dark Surface Palette:** Deep Slate/Obsidian (`#0B0D14` base, `#131622` elevated card, `#1C2033` hover/active)
  - **Light Surface Palette:** Crisp Alabaster (`#F8FAFC` base, `#FFFFFF` card, `#EEF2FF` subtle indigo tint)
- **Visual Language:** Fluent-inspired clean geometry, 1px subtle hairlines, generous spacing, smooth state transitions, collapsible inspector panels, and zero-clutter photo canvas.
