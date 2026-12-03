use std::path::Path;

fn main() {
    let svg_bytes = std::fs::read("assets/icons/tiya-icon.svg").expect("read tiya-icon.svg");
    let decoded = tiya_image::decoders::decode_svg(&svg_bytes, 256).expect("decode svg");
    let img = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
        decoded.dimensions.width,
        decoded.dimensions.height,
        decoded.rgba8,
    )
    .expect("rgba buffer");

    let out_path = Path::new("assets/icons/tiya-icon.ico");
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(out_path, image::ImageFormat::Ico)
        .expect("save tiya-icon.ico");
    println!("Generated {}", out_path.display());
}
