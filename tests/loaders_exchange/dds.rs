use three_rs::loaders::DdsLoader;
use three_rs::math::ColorSpace;
use three_rs::testing::three_js_dir;

use crate::check;
use crate::compressed::compressed;

#[test]
fn dds_matches_three() {
    check("dds", |bytes, options, _| {
        let load_mipmaps = options["baseOnly"] != true;
        Ok(compressed(&DdsLoader::new().parse(bytes, load_mipmaps)?))
    });
}

#[test]
fn a_loaded_dds_keeps_its_levels_and_takes_a_color_space() {
    let file = three_js_dir().join("examples/textures/compressed/disturb_dxt1_mip.dds");
    let texture = DdsLoader::new().load(file).unwrap();
    assert_eq!(texture.borrow().format, wgpu::TextureFormat::Bc1RgbaUnorm);
    assert!(texture.borrow().mipmaps.len() > 1 && !texture.borrow().flip_y);
    texture.set_color_space(ColorSpace::Srgb);
    assert_eq!(
        texture.borrow().format,
        wgpu::TextureFormat::Bc1RgbaUnormSrgb
    );
}
