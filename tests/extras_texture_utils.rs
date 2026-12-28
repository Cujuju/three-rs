//! `TextureUtils` against three.js' own, run under node
//! (`tools/texture_utils_reference.mjs`).

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use three_rs::extras::texture_utils::{contain, cover, fill, get_byte_length};
use three_rs::loaders::{EngineFormat, EngineType};
use three_rs::Texture;

const FORMATS: [EngineFormat; 47] = {
    use EngineFormat::*;
    [
        Alpha,
        Rgb,
        Rgba,
        Depth,
        DepthStencil,
        Red,
        RedInteger,
        Rg,
        RgInteger,
        RgbInteger,
        RgbaInteger,
        RgbS3tcDxt1,
        RgbaS3tcDxt1,
        RgbaS3tcDxt3,
        RgbaS3tcDxt5,
        RgbPvrtc4bppV1,
        RgbPvrtc2bppV1,
        RgbaPvrtc4bppV1,
        RgbaPvrtc2bppV1,
        RgbEtc1,
        RgbEtc2,
        RgbaEtc2Eac,
        R11Eac,
        SignedR11Eac,
        Rg11Eac,
        SignedRg11Eac,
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
        RgbaBptc,
        RgbBptcSigned,
        RgbBptcUnsigned,
        RedRgtc1,
        SignedRedRgtc1,
        RedGreenRgtc2,
        SignedRedGreenRgtc2,
    ]
};

const TYPES: [EngineType; 13] = {
    use EngineType::*;
    [
        UnsignedByte,
        Byte,
        Short,
        UnsignedShort,
        Int,
        UnsignedInt,
        Float,
        HalfFloat,
        UnsignedShort4444,
        UnsignedShort5551,
        UnsignedInt248,
        UnsignedInt101111,
        UnsignedInt5999,
    ]
};

/// What the script prints, or `None` on a machine without three.js or node.
fn reference() -> Option<Value> {
    let three = three_rs::testing::three_js_dir();
    let required = std::env::var_os("CI").is_some();
    if !three.join("src/extras/TextureUtils.js").is_file() {
        assert!(!required, "missing three.js at {}", three.display());
        eprintln!("skipped TextureUtils oracle: set THREE_JS_DIR");
        return None;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/texture_utils_reference.mjs");
    let output = match Command::new("node").arg(script).arg(three).output() {
        Ok(output) => output,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !required => {
            eprintln!("skipped TextureUtils oracle: install Node");
            return None;
        }
        Err(err) => panic!("cannot run the three.js oracle: {err}"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn texture_utils_match_three_js() {
    let Some(reference) = reference() else {
        return;
    };

    // Every constant three.js has, and no other, is a variant here.
    let sorted = |mut constants: Vec<u32>| {
        constants.sort_unstable();
        constants
    };
    let constants = |key: &str| sorted(serde_json::from_value(reference[key].clone()).unwrap());
    assert_eq!(
        sorted(FORMATS.map(|format| format as u32).to_vec()),
        constants("formats")
    );
    assert_eq!(
        sorted(TYPES.map(|texture_type| texture_type as u32).to_vec()),
        constants("types")
    );

    let lengths: Vec<(u32, u32, u32, u32, Option<String>)> =
        serde_json::from_value(reference["lengths"].clone()).unwrap();
    assert_eq!(lengths.len(), 6 * FORMATS.len() * TYPES.len());
    for (width, height, format, texture_type, expected) in lengths {
        let format = FORMATS.into_iter().find(|&f| f as u32 == format).unwrap();
        let texture_type = TYPES
            .into_iter()
            .find(|&t| t as u32 == texture_type)
            .unwrap();
        assert_eq!(
            get_byte_length(width, height, format, texture_type).ok(),
            expected.map(|bytes| bytes.parse().unwrap()),
            "{width}x{height} {format:?} {texture_type:?}"
        );
    }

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
