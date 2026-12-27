//! `ExrLoader` against three.js' own decoder.
//!
//! No GPU. `tests/exr/oracle.json` is written by `tests/exr/gen.mjs`, which
//! runs `EXRLoader.parse` from the vendor checkout under node over
//! `040full.exr`, the matcap `webgpu_materials_matcap` loads, and over ten
//! small files it writes itself for the codecs, channel layouts and tilings no
//! vendor file has. Each is decoded to half and to float and recorded as an
//! FNV-1a-64 over every byte.
//!
//! Regenerate with `node tests/exr/gen.mjs` after a vendor bump.

use three_rs::loaders::{ExrLoader, ExrTexData, HdrData};
use three_rs::testing::three_js_dir;
use three_rs::{TextureFilter, TextureType};

fn oracle() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/exr/oracle.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the oracle is in the tree"))
        .expect("the oracle is JSON")
}

fn textures() -> std::path::PathBuf {
    three_js_dir().join("examples/textures")
}

fn matcap() -> Vec<u8> {
    std::fs::read(textures().join("matcaps/040full.exr")).expect("the vendor tree has the matcap")
}

/// FNV-1a-64 over the little-endian bytes, as `gen.mjs` computes it.
fn fnv1a64(bytes: impl Iterator<Item = u8>) -> String {
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn hash(data: &HdrData) -> String {
    match data {
        HdrData::HalfFloat(data) => fnv1a64(data.iter().flat_map(|half| half.to_le_bytes())),
        HdrData::Float(data) => fnv1a64(data.iter().flat_map(|value| value.to_le_bytes())),
    }
}

fn parse(bytes: &[u8], texture_type: TextureType) -> ExrTexData {
    let mut loader = ExrLoader::new();
    loader.set_data_type(texture_type).unwrap();
    loader.parse(bytes).expect("a file three decodes")
}

fn halves(data: &ExrTexData) -> &[u16] {
    let HdrData::HalfFloat(data) = &data.data else {
        panic!("EXRLoader defaults to HalfFloatType");
    };
    data
}

fn u16s(value: &serde_json::Value) -> Vec<u16> {
    value
        .as_array()
        .expect("an array of halves")
        .iter()
        .map(|v| v.as_u64().expect("a half") as u16)
        .collect()
}

fn check(name: &str, bytes: &[u8], expected: &serde_json::Value) {
    for (texture_type, key) in [
        (TextureType::HalfFloat, "half"),
        (TextureType::Float, "float"),
    ] {
        let parsed = parse(bytes, texture_type);
        assert_eq!(parsed.width as u64, expected["width"].as_u64().unwrap());
        assert_eq!(parsed.height as u64, expected["height"].as_u64().unwrap());
        assert_eq!(
            hash(&parsed.data),
            expected[key].as_str().unwrap(),
            "{name} as {key}"
        );
    }
}

#[test]
fn the_matcap_decodes_bit_for_bit() {
    let expected = &oracle()["matcap"];
    let bytes = matcap();

    // The probes first: they name the texel that moved.
    let parsed = ExrLoader::new().parse(&bytes).unwrap();
    for probe in expected["probes"].as_array().unwrap() {
        let texel = probe["texel"].as_u64().unwrap() as usize;
        assert_eq!(
            halves(&parsed)[texel * 4..texel * 4 + 4],
            u16s(&probe["rgba"])[..],
            "texel {texel}"
        );
    }
    check("matcap", &bytes, expected);
}

/// The codecs, FLOAT channels, line orders, tilings and channel sets the
/// matcap does not have.
#[test]
fn the_made_files_decode_bit_for_bit() {
    let oracle = oracle();
    let made = oracle["made"].as_array().unwrap();
    assert_eq!(made.len(), 10);
    for expected in made {
        let name = expected["name"].as_str().unwrap();
        let hex = expected["file"].as_str().unwrap();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect();

        let parsed = ExrLoader::new().parse(&bytes).expect(name);
        let data = halves(&parsed);
        assert_eq!(data[..4], u16s(&expected["first"])[..], "{name} head");
        assert_eq!(
            data[data.len() - 4..],
            u16s(&expected["last"])[..],
            "{name} tail"
        );
        check(name, &bytes, expected);
    }
}

/// `load()` is `DataTextureLoader`'s: no flip, no mip chain, linear filters.
#[test]
fn load_makes_the_data_texture() {
    let texture = ExrLoader::new()
        .load(textures().join("matcaps/040full.exr"))
        .unwrap();
    assert_eq!(texture.size(), (512, 512));
    let inner = texture.borrow();
    assert!(!inner.flip_y);
    assert!(!inner.generate_mipmaps);
    assert_eq!(inner.mag_filter, TextureFilter::Linear);
    assert_eq!(inner.format, wgpu::TextureFormat::Rgba16Float);
}

#[test]
fn what_is_not_ported_or_not_an_exr_is_an_error() {
    let piz = std::fs::read(textures().join("piz_compressed.exr")).unwrap();
    let message = ExrLoader::new().parse(&piz).unwrap_err().to_string();
    assert!(message.starts_with("THREE.EXRLoader: "), "{message}");
    assert!(message.contains("PIZ"), "{message}");

    assert!(ExrLoader::new().parse(b"#?RADIANCE").is_err());
    assert!(ExrLoader::new().parse(&[]).is_err());

    // Cut anywhere, the file is an error and never a panic.
    let bytes = matcap();
    for cut in [3, 8, 40, 200, 400, 2000, bytes.len() / 2, bytes.len() - 1] {
        assert!(ExrLoader::new().parse(&bytes[..cut]).is_err(), "cut {cut}");
    }
}

#[test]
fn only_the_two_float_types_are_legal() {
    assert!(ExrLoader::new()
        .set_data_type(TextureType::UnsignedByte)
        .is_err());
}
