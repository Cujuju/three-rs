use serde_json::{json, Value};
use three_rs::loaders::TiffLoader;
use three_rs::testing::three_js_dir;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::Error;

use crate::check;
use crate::describe::array;

fn parse(bytes: &[u8]) -> Result<Value, Error> {
    let image = TiffLoader::new().parse(bytes)?;
    Ok(json!({
        "width": image.width,
        "height": image.height,
        "data": array(&image.data),
    }))
}

#[test]
fn tiff_matches_three() {
    check("tiff", |bytes, _, _| parse(bytes));
}

#[test]
fn tiff_jpeg_matches_three() {
    check("tiff_jpeg", |bytes, _, _| parse(bytes));
}

fn file(name: &str) -> Vec<u8> {
    let files = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/exchange/files/tiff");
    std::fs::read(format!("{files}/{name}.tif")).unwrap()
}

/// `DataTextureLoader` applies what `TIFFLoader.parse()` asks for.
#[test]
fn a_loaded_tiff_is_flipped_and_not_mipmapped() {
    let file = three_js_dir().join("examples/textures/tiff/crate_lzw.tif");
    let texture = TiffLoader::new().load(file).unwrap();
    let texture = texture.borrow();
    assert!(texture.flip_y && !texture.generate_mipmaps);
    assert_eq!(texture.min_filter, MinFilter::LinearMipmapLinear);
    assert_eq!(texture.mag_filter, TextureFilter::Linear);
}

#[test]
fn a_damaged_tiff_is_an_error() {
    /// The value field of the directory entry of a tag, little-endian.
    fn value_at(bytes: &[u8], tag: u16) -> usize {
        let directory = u32::from_le_bytes(*bytes[4..].first_chunk().unwrap()) as usize;
        let entries = bytes[directory + 2..].chunks(12);
        let index = entries.take_while(|e| e[..2] != tag.to_le_bytes()).count();
        directory + 2 + index * 12 + 8
    }
    const WIDTH: u16 = 256;
    const BITS_PER_SAMPLE: u16 = 258;
    let edited = |name: &str, tag: u16, value: u16| {
        let mut bytes = file(name);
        let at = value_at(&bytes, tag);
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
        TiffLoader::new().parse(&bytes)
    };
    assert!(edited("grey8", BITS_PER_SAMPLE, 0).is_err());
    // A texel less a row than the compressed data holds.
    let longer = edited("deflate_rgb16", WIDTH, 44).unwrap_err().to_string();
    assert!(longer.contains("longer than expected"), "{longer}");
    for length in [0, 7, 100] {
        assert!(TiffLoader::new().parse(&file("lzw")[..length]).is_err());
    }
}
