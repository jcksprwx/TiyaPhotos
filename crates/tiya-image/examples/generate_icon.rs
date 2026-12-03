use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{imageops::FilterType, GenericImageView, ImageBuffer, Rgba};
use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;

fn main() {
    let src_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/logos/tiya-logo.png".to_string());
    let src = image::open(&src_path).expect("open source logo");
    let (w, h) = src.dimensions();
    let mut rgba = src.to_rgba8();

    // 1. Flood-fill from the 4 corners to remove only the exterior black border
    let mut visited = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
    for (sx, sy) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        queue.push_back((sx, sy));
        visited[(sy * w + sx) as usize] = true;
    }

    while let Some((x, y)) = queue.pop_front() {
        let p = rgba.get_pixel(x, y);
        let max_c = p[0].max(p[1]).max(p[2]);
        if max_c <= 22 {
            rgba.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            let neighbors = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for (nx, ny) in neighbors {
                if nx < w && ny < h {
                    let idx = (ny * w + nx) as usize;
                    if !visited[idx] {
                        visited[idx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }

    // 2. Soften 1px anti-aliased edge adjacent to transparent pixels
    let snapshot = rgba.clone();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let p = snapshot.get_pixel(x, y);
            if p[3] == 0 {
                continue;
            }
            let mut transparent_neighbors = 0u8;
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if snapshot.get_pixel(nx, ny)[3] == 0 {
                    transparent_neighbors += 1;
                }
            }
            if transparent_neighbors > 0 {
                let max_c = p[0].max(p[1]).max(p[2]);
                if max_c < 45 {
                    let new_alpha = ((max_c as f32 / 45.0) * 200.0) as u8;
                    rgba.put_pixel(x, y, Rgba([p[0], p[1], p[2], new_alpha]));
                }
            }
        }
    }

    // 3. Tightly crop to non-transparent bounding box
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0;
    let mut max_y = 0;
    for y in 0..h {
        for x in 0..w {
            if rgba.get_pixel(x, y)[3] > 10 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let crop_w = (max_x - min_x + 1).max(1);
    let crop_h = (max_y - min_y + 1).max(1);
    let cropped = image::DynamicImage::ImageRgba8(rgba).crop_imm(min_x, min_y, crop_w, crop_h);

    // 4. Export 512x512 transparent PNG logo
    let logo_512 = cropped.resize_exact(512, 512, FilterType::Lanczos3);
    let logo_out = Path::new("assets/logos/tiya-logo.png");
    logo_512
        .save_with_format(logo_out, image::ImageFormat::Png)
        .expect("save tiya-logo.png");
    println!("Generated {}", logo_out.display());

    // 5. Export multi-size ICO (16, 24, 32, 48, 64, 256) for all Windows Explorer zoom levels
    let icon_out = Path::new("assets/icons/tiya-icon.ico");
    let mut frames = Vec::new();
    for size in [16u32, 24, 32, 48, 64, 256] {
        let resized = cropped.resize_exact(size, size, FilterType::Lanczos3);
        let buf: ImageBuffer<Rgba<u8>, Vec<u8>> = resized.to_rgba8();
        let frame = IcoFrame::as_png(
            buf.as_raw(),
            size,
            size,
            image::ExtendedColorType::Rgba8,
        )
        .expect("encode ico frame");
        frames.push(frame);
    }
    let file = File::create(icon_out).expect("create tiya-icon.ico");
    IcoEncoder::new(file)
        .encode_images(&frames)
        .expect("write multi-size ico");
    println!("Generated multi-size {}", icon_out.display());
}
