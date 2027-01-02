use serde_json::json;
use three_rs::loaders::TgaLoader;
use three_rs::testing::three_js_dir;
use three_rs::textures::{MinFilter, TextureFilter};

use crate::check;
use crate::describe::array;

#[test]
fn tga_matches_three() {
    check("tga", |bytes, _, _| {
        let image = TgaLoader::new().parse(bytes)?;
        Ok(json!({
            "width": image.width,
            "height": image.height,
            "data": array(&image.data),
        }))
    });
}

/// `DataTextureLoader` applies what `TGALoader.parse()` asks for.
#[test]
fn a_loaded_tga_is_flipped_and_mipmapped() {
    let file = three_js_dir().join("examples/textures/crate_color8.tga");
    let texture = TgaLoader::new().load(file).unwrap();
    let texture = texture.borrow();
    assert!(texture.flip_y && texture.generate_mipmaps);
    assert_eq!(texture.min_filter, MinFilter::LinearMipmapLinear);
    assert_eq!(texture.mag_filter, TextureFilter::Linear);
}

/// three reads on past a short header, and fills 17 GB for a huge one.
#[test]
fn a_tga_header_has_to_be_whole_and_possible() {
    let mut header = [0; 18];
    header[2] = 2;
    header[12..16].fill(0xff);
    header[16] = 24;
    assert!(TgaLoader::new().parse(&header).is_err());
    assert!(TgaLoader::new().parse(&header[..17]).is_err());
}
