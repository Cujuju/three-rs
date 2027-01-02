//! `TextureUtils` against three.js' own, run under node by
//! `tools/texture_utils_reference.mjs`.

use std::process::Command;

use serde_json::Value;
use three_rs::extras::texture_utils::{contain, cover, fill, get_byte_length};
use three_rs::loaders::{EngineFormat, EngineType};
use three_rs::Texture;

const FORMATS: [EngineFormat; 40] = {
    use EngineFormat::*;
    [
        Rgb,
        Rgba,
        Red,
        Rg,
        RgbS3tcDxt1,
        RgbaS3tcDxt1,
        RgbaS3tcDxt3,
        RgbaS3tcDxt5,
        RgbPvrtc4bppV1,
        RgbPvrtc2bppV1,
        RgbaPvrtc4bppV1,
        RgbaPvrtc2bppV1,
        RgbEtc1,
        RedRgtc1,
        SignedRedRgtc1,
        RedGreenRgtc2,
        SignedRedGreenRgtc2,
        RgbaBptc,
        RgbBptcSigned,
        RgbBptcUnsigned,
        R11Eac,
        SignedR11Eac,
        Rg11Eac,
        SignedRg11Eac,
        RgbEtc2,
        RgbaEtc2Eac,
        RgbaAstc4x4,
        RgbaAstc5x4,
        RgbaAstc5x5,
        RgbaAstc6x5,
        RgbaAstc6x6,
        RgbaAstc8x5,
        RgbaAstc8x6,
        RgbaAstc8x8,
        RgbaAstc10x5,
        RgbaAstc10x6,
        RgbaAstc10x8,
        RgbaAstc10x10,
        RgbaAstc12x10,
        RgbaAstc12x12,
    ]
};

const TYPES: [EngineType; 6] = {
    use EngineType::*;
    [
        UnsignedByte,
        UnsignedShort,
        Float,
        HalfFloat,
        UnsignedInt101111,
        UnsignedInt5999,
    ]
};

const SIZES: usize = 6;

fn reference() -> Value {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tools/texture_utils_reference.mjs"
    );
    let output = Command::new("node")
        .arg(script)
        .arg(three_rs::testing::three_js_dir())
        .output()
        .expect("cannot run node");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn texture_utils_match_three_js() {
    let reference = reference();

    // three knows more formats and types than the port has names for.
    let lengths: Vec<(u32, u32, u32, u32, Option<String>)> =
        serde_json::from_value(reference["lengths"].clone()).unwrap();
    let mut checked = 0;
    for (width, height, format, texture_type, expected) in lengths {
        let format = FORMATS.into_iter().find(|&f| f as u32 == format);
        let texture_type = TYPES.into_iter().find(|&t| t as u32 == texture_type);
        let (Some(format), Some(texture_type)) = (format, texture_type) else {
            continue;
        };
        let expected: f64 = expected.expect("a length").parse().unwrap();
        assert_eq!(
            get_byte_length(width, height, format, texture_type),
            expected,
            "{width}x{height} {format:?} {texture_type:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, SIZES * FORMATS.len() * TYPES.len());

    let fits: Vec<(u32, u32, String, String, Vec<String>)> =
        serde_json::from_value(reference["fits"].clone()).unwrap();
    assert_eq!(fits.len(), 90);
    for (width, height, aspect, name, expected) in fits {
        let aspect: f64 = aspect.parse().unwrap();
        let expected: Vec<f64> = expected.iter().map(|v| v.parse().unwrap()).collect();
        let texture = Texture::new(width, height, None);
        texture.set_repeat(5.0, 6.0);
        texture.set_offset(7.0, 8.0);
        match name.as_str() {
            "contain" => contain(&texture, aspect),
            "cover" => cover(&texture, aspect),
            "fill" => fill(&texture),
            _ => panic!("unknown fit {name}"),
        };
        let inner = texture.borrow();
        let mut actual = vec![
            inner.repeat.x,
            inner.repeat.y,
            inner.offset.x,
            inner.offset.y,
        ];
        actual.extend(inner.matrix.elements);
        assert_eq!(actual, expected, "{name} {width}x{height} in {aspect}");
    }
}
