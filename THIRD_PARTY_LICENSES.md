# Third-Party Licenses & Clean-Room Notice

**Tiya Photos** is an independent, clean-room Rust application written from scratch by **Rituraj (Tiya Software)**.
It contains zero source code, assets, or binaries from any third-party photo viewer.

## Key Open-Source Dependencies

| Component | Purpose | License |
| :--- | :--- | :--- |
| `iced`, `wgpu`, `winit` | Native GPU-accelerated GUI & windowing | MIT / Apache-2.0 |
| `tokio`, `rayon`, `parking_lot` | Async runtime & parallel compute | MIT / Apache-2.0 |
| `sqlx` | Async SQLite persistence & migrations | MIT / Apache-2.0 |
| `image`, `resvg`, `tiny-skia`, `psd`, `image_dds` | Standard, vector, PSD & DDS image decoding | MIT / Apache-2.0 / MPL-2.0 |
| `kamadak-exif` | EXIF & GPS metadata parsing | BSD-2-Clause |
| `rawler` | Camera RAW decoding (ARW, CR2, CR3, NEF, RAF, DNG) | LGPL-2.1 |
| `reqwest`, `serde`, `blake3`, `notify` | GitHub auto-updater, hashing, filesystem watch | MIT / Apache-2.0 |
| `windows` (`windows-rs`) | Native Windows 10/11 APIs | MIT / Apache-2.0 |
