use tiya_core::{Dimensions, ImageFormat};

#[test]
fn workspace_crates_integrate_cleanly() {
    let fmt = ImageFormat::from_extension("arw").expect("ARW format");
    assert!(fmt.is_raw());
    let dims = Dimensions::new(6000, 4000);
    assert!((dims.aspect_ratio() - 1.5).abs() < 0.001);
}
