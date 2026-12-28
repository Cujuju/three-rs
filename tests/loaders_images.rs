//! The DDS, KTX, PVR, TGA, IES, EXR and TIFF loaders against three.js' own.
//!
//! No GPU: they are all CPU work. `tests/image_loaders/gen.mjs` runs three's
//! parsers under node over the files in its examples, and over the small ones
//! in `tests/image_loaders/files` for the variants those lack, and records a
//! hash of every texel in `oracle.json`. The few TIFF files three misreads are
//! held to Pillow's reading instead.
//!
//! Regenerate with `node tests/image_loaders/gen.mjs` after a vendor bump.

use std::path::{Path, PathBuf};

use serde_json::Value;
use three_rs::loaders::{
    CompressedTexData, CompressedTextureLoader, DataTextureLoader, DdsLoader, EngineFormat,
    ExrData, ExrLoader, IesLoader, KtxLoader, PvrLoader, TgaLoader, TiffLoader,
};
use three_rs::testing::three_js_dir;
use three_rs::textures::{MinFilter, Mipmap, TextureFilter, Wrapping};
use three_rs::{ColorSpace, Error, TextureType};

fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/image_loaders")
}

fn cases(loader: &str) -> Vec<Value> {
    let oracle = std::fs::read_to_string(directory().join("oracle.json"));
    let oracle: Value = serde_json::from_str(&oracle.expect("the oracle is in the tree"))
        .expect("the oracle is JSON");
    oracle[loader].as_array().expect("a list of cases").clone()
}

fn path(file: &str) -> PathBuf {
    if file.starts_with("examples/") {
        three_js_dir().join(file)
    } else {
        directory().join("files").join(file)
    }
}

fn name(case: &Value) -> &str {
    case["file"].as_str().expect("a file name")
}

fn read(case: &Value) -> Vec<u8> {
    std::fs::read(path(name(case))).expect("the file is in the tree")
}

fn number(value: &Value) -> u32 {
    value.as_u64().expect("a number") as u32
}

/// FNV-1a-32, as `gen.mjs` computes it.
fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash: u32, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

/// The start of the data and its hash, so a failure shows some of both.
fn digest<T: Copy + Into<f64>>(data: &[T], bytes: &[u8], first: &Value) -> (Vec<f64>, u32) {
    let count = first.as_array().map_or(0, Vec::len);
    let start = data.iter().take(count).map(|value| (*value).into());
    (start.collect(), hash(bytes))
}

fn expected(case: &Value, key: &str) -> (Vec<f64>, u32) {
    let first = case["first"].as_array().into_iter().flatten();
    let first = first.map(|value| value.as_f64().expect("a number"));
    (first.collect(), number(&case[key]))
}

/// With one NaN for all, as `gen.mjs` has it.
fn halves(data: &[u16]) -> Vec<u8> {
    let bits = |half: &u16| match half & 0x7fff {
        0x7c01.. => 0x7e00,
        _ => *half,
    };
    data.iter().flat_map(|h| bits(h).to_le_bytes()).collect()
}

/// The same for floats.
fn floats(data: &[f32]) -> Vec<u8> {
    let bits = |float: &f32| {
        if float.is_nan() {
            0x7fc0_0000
        } else {
            float.to_bits()
        }
    };
    data.iter().flat_map(|f| bits(f).to_le_bytes()).collect()
}

fn parse_compressed(file: &str, bytes: &[u8]) -> Result<CompressedTexData, Error> {
    match file.rsplit('.').next() {
        Some("dds") => DdsLoader::new().parse(bytes, true),
        Some("ktx") => KtxLoader::new().parse(bytes, true),
        _ => PvrLoader::new().parse(bytes, true),
    }
}

/// `DDSLoader`, `KTXLoader` and `PVRLoader`: every level of every face.
#[test]
fn compressed_textures_match_three() {
    for case in cases("compressed") {
        let file = name(&case);
        let parsed = parse_compressed(file, &read(&case)).expect(file);
        let size = (parsed.width, parsed.height, parsed.mipmap_count);
        let [width, height, count] = ["width", "height", "mipmapCount"].map(|k| number(&case[k]));
        assert_eq!(size, (width, height, count), "{file}: size");
        assert_eq!(parsed.is_cubemap, case["isCubemap"], "{file}: cube");
        let format = EngineFormat::from_constant(number(&case["format"]));
        assert_eq!(Some(parsed.format), format, "{file}: format");

        let levels: Vec<[u32; 4]> = parsed
            .mipmaps
            .iter()
            .map(|m| [m.width, m.height, m.data.len() as u32, hash(&m.data)])
            .collect();
        let mipmaps = case["mipmaps"].as_array().expect("a list of levels");
        assert_eq!(levels.len(), mipmaps.len(), "{file}: levels");
        for (index, (level, expected)) in levels.iter().zip(mipmaps).enumerate() {
            let mut expected = [0, 1, 2, 3].map(|i| number(&expected[i]));
            // Upstream halves a PVR level's size past one texel, to zero.
            expected[0] = expected[0].max(1);
            expected[1] = expected[1].max(1);
            let level = [level[0].max(1), level[1].max(1), level[2], level[3]];
            assert_eq!(level, expected, "{file}: level {index}");
        }
    }
}

/// `CompressedTextureLoader`: files become textures of the right kind, PVRTC
/// ones an error, as WebGPU has no such format.
#[test]
fn compressed_textures_convert() {
    for case in cases("compressed") {
        let file = name(&case);
        let parsed = parse_compressed(file, &read(&case)).expect(file);
        let is_pvrtc = file.ends_with(".pvr") || file.contains("PVR");
        let is_cube = parsed.is_cubemap;
        let mipmaps = parsed.mipmap_count as usize;
        let texture = parsed.clone().into_texture();
        let cube = parsed.into_cube_texture();
        if is_pvrtc {
            assert!(texture.is_err() && cube.is_err(), "{file}: PVRTC");
            continue;
        }
        assert_eq!(cube.is_ok(), is_cube, "{file}: {:?}", cube.err());
        assert_eq!(texture.is_ok(), !is_cube, "{file}: {:?}", texture.err());
        if let Ok(texture) = texture {
            let texture = texture.borrow();
            assert_eq!(texture.mipmaps.len(), mipmaps, "{file}: levels");
            assert_eq!(
                texture.min_filter == MinFilter::Linear,
                mipmaps == 1,
                "{file}: minFilter"
            );
            assert!(!texture.flip_y, "{file}: flipY");
        }
    }
}

/// `load()` and `load_cubemap()` refuse each other's files, and six files of a
/// face each make a cube map.
#[test]
fn compressed_textures_load() {
    let loader = DdsLoader::new();
    let cube = path("cube_dxt1_mip.dds");
    let texture = loader.load_cubemap(&cube).unwrap();
    texture.set_color_space(ColorSpace::DisplayP3);
    assert_eq!(texture.gpu_format(), wgpu::TextureFormat::Bc1RgbaUnormSrgb);
    for linear in [ColorSpace::LinearDisplayP3, ColorSpace::LinearRec2020] {
        texture.set_color_space(linear);
        assert_eq!(texture.gpu_format(), wgpu::TextureFormat::Bc1RgbaUnorm);
    }
    assert!(loader.load(&cube).is_err());
    let flat = path("examples/textures/compressed/disturb_dxt1_mip.dds");
    assert!(loader.load(&flat).is_ok());
    assert!(loader.load_cubemap(&flat).is_err());
    assert!(loader.load_faces([&flat; 6]).is_ok());
    let other = path("examples/textures/compressed/explosion_dxt5_mip.dds");
    assert!(loader
        .load_faces([&flat, &flat, &flat, &flat, &flat, &other])
        .is_err());
}

#[test]
fn tga_matches_three() {
    for case in cases("tga") {
        let file = name(&case);
        let parsed = TgaLoader::new().parse(&read(&case)).expect(file);
        let size = [parsed.width, parsed.height];
        assert_eq!(
            size,
            ["width", "height"].map(|k| number(&case[k])),
            "{file}"
        );
        assert_eq!(hash(&parsed.data), number(&case["hash"]), "{file}: texels");
    }
}

#[test]
fn ies_matches_three() {
    for case in cases("ies") {
        let file = name(&case);
        let text = String::from_utf8_lossy(&read(&case)).into_owned();
        for (key, texture_type, format) in [
            (
                "half",
                TextureType::HalfFloat,
                wgpu::TextureFormat::R16Float,
            ),
            ("float", TextureType::Float, wgpu::TextureFormat::R32Float),
            (
                "byte",
                TextureType::UnsignedByte,
                wgpu::TextureFormat::R8Unorm,
            ),
        ] {
            let mut loader = IesLoader::new();
            loader.set_type(texture_type).expect("a legal type");
            let texture = loader.parse(&text).expect(file);
            let texture = texture.borrow();
            let size = [texture.width, texture.height];
            assert_eq!(
                size,
                ["width", "height"].map(|k| number(&case[k])),
                "{file}"
            );
            let data = texture.data.as_deref().expect("texels");
            assert_eq!(hash(data), number(&case[key]), "{file}: {key}");
            assert_eq!(texture.format, format, "{file}: {key}");
            assert_eq!(texture.min_filter, MinFilter::Linear);
            assert_eq!(texture.mag_filter, TextureFilter::Linear);
            assert_eq!(texture.wrap_t, Wrapping::Repeat);
        }
    }
}

#[test]
fn two_channel_exr_uses_the_requested_float_format() {
    let bytes = std::fs::read(path("zip.exr")).unwrap();
    let mut loader = ExrLoader::new();
    loader.set_output_format(EngineFormat::Rg).unwrap();
    for (kind, expected) in [
        (TextureType::HalfFloat, wgpu::TextureFormat::Rg16Float),
        (TextureType::Float, wgpu::TextureFormat::Rg32Float),
    ] {
        loader.set_data_type(kind).unwrap();
        let texture = loader.create_data_texture(&bytes).unwrap();
        let image = texture.borrow();
        assert_eq!(image.format, expected);
        assert_eq!(image.color_space, ColorSpace::LinearSrgb);
        assert!(!image.generate_mipmaps && !image.flip_y);
    }
}

#[test]
fn exr_matches_three() {
    for case in cases("exr") {
        let file = name(&case);
        let what = format!("{file} part {} as {}", case["part"], case["outputFormat"]);
        let format = |key: &str| EngineFormat::from_constant(number(&case[key])).expect("a format");
        for (key, texture_type) in [
            ("half", TextureType::HalfFloat),
            ("float", TextureType::Float),
        ] {
            let mut loader = ExrLoader::new();
            loader.set_data_type(texture_type).expect("a legal type");
            loader
                .set_output_format(format("outputFormat"))
                .expect("a legal format");
            loader.set_part(number(&case["part"]) as usize);
            let parsed = loader.parse(&read(&case)).expect(&what);

            let size = [parsed.width, parsed.height];
            assert_eq!(
                size,
                ["width", "height"].map(|k| number(&case[k])),
                "{what}"
            );
            assert_eq!(parsed.format, format("format"), "{what}: format");
            let names: Vec<&str> = parsed
                .header
                .attributes
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            let attributes = case["attributes"].as_array().expect("a list of names");
            assert_eq!(&names, attributes, "{what}: header");
            match &parsed.data {
                ExrData::HalfFloat(data) => assert_eq!(
                    digest(data, &halves(data), &case["first"]),
                    expected(&case, key),
                    "{what}: {key}"
                ),
                ExrData::Float(data) => {
                    assert_eq!(hash(&floats(data)), number(&case[key]), "{what}: {key}")
                }
            }
        }
    }
}

#[test]
fn tiff_matches_three() {
    for case in cases("tiff") {
        let file = name(&case);
        let parsed = TiffLoader::new().parse(&read(&case)).expect(file);
        let size = [parsed.width, parsed.height];
        assert_eq!(
            size,
            ["width", "height"].map(|k| number(&case[k])),
            "{file}"
        );
        assert_eq!(
            digest(&parsed.data, &parsed.data, &case["first"]),
            expected(&case, "hash"),
            "{file}: texels"
        );
    }
}

/// `load()` sets what each loader's `texData` asks for.
#[test]
fn loaded_textures_are_set_up_as_threes() {
    let tiff = TiffLoader::new().load(path("lzw.tif")).expect("a TIFF");
    let tga = TgaLoader::new().load(path("rgb24.tga")).expect("a TGA");
    for (texture, generate_mipmaps) in [(tiff, false), (tga, true)] {
        let texture = texture.borrow();
        assert!(texture.flip_y);
        assert_eq!(texture.generate_mipmaps, generate_mipmaps);
        assert_eq!(texture.min_filter, MinFilter::LinearMipmapLinear);
        assert_eq!(texture.mag_filter, TextureFilter::Linear);
    }
    let exr = ExrLoader::new().load(path("zip.exr")).expect("an EXR");
    let exr = exr.borrow();
    assert!(!exr.flip_y && !exr.generate_mipmaps);
    assert_eq!(exr.format, wgpu::TextureFormat::Rgba16Float);
    assert_eq!(exr.min_filter, MinFilter::Linear);
}

fn parse_any(file: &str, bytes: &[u8]) -> bool {
    match file.rsplit('.').next().expect("an extension") {
        "tga" => TgaLoader::new().parse(bytes).is_ok(),
        "ies" => IesLoader::new()
            .parse(&String::from_utf8_lossy(bytes))
            .is_ok(),
        "exr" => ExrLoader::new().parse(bytes).is_ok(),
        "tif" => TiffLoader::new().parse(bytes).is_ok(),
        _ => parse_compressed(file, bytes).is_ok(),
    }
}

/// Cut short or with bytes changed, a file is read or refused, never a panic.
#[test]
fn damaged_files_do_not_panic() {
    const CUTS: usize = 24;
    const CHANGES: usize = 48;
    let mut state = 1u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(48271);
        state as usize % below
    };
    let files = std::fs::read_dir(directory().join("files")).expect("the files are in the tree");
    for file in files {
        let entry = file.expect("an entry");
        let path = entry.path();
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.starts_with('.') || file.ends_with(".json") || file.ends_with(".jpg") {
            continue;
        }
        let bytes = std::fs::read(&path).expect("a file");
        assert!(parse_any(&file, &bytes), "{file}: undamaged");
        assert!(!parse_any(&file, &[]), "{file}: empty");
        for _ in 0..CUTS {
            parse_any(&file, &bytes[..random(bytes.len())]);
        }
        for change in 0..CHANGES {
            let mut bytes = bytes.clone();
            // Half of the changes are to the header.
            let end = if change % 2 == 0 { 400 } else { usize::MAX };
            let at = random(bytes.len().min(end));
            bytes[at] = random(256) as u8;
            parse_any(&file, &bytes);
        }
    }
}

/// Headers that ask for what the file does not have are refused.
#[test]
fn impossible_headers_are_refused() {
    let refused = |file: &str, changes: &[(usize, &[u8])], length: Option<usize>| {
        let mut bytes = std::fs::read(path(file)).expect("a file");
        for (at, value) in changes {
            bytes[*at..at + value.len()].copy_from_slice(value);
        }
        bytes.truncate(length.unwrap_or(usize::MAX));
        assert!(!parse_any(file, &bytes), "{file}: {changes:?}");
    };
    const HUGE: &[u8] = &[0xff, 0xff];
    refused("rgb24.tga", &[(12, HUGE), (14, HUGE)], None);
    // The window's far corner.
    refused("tiles.exr", &[(159, HUGE), (163, HUGE)], None);
    // No bits per sample.
    refused("grey8.tif", &[(1708, &[0])], None);
    // Nothing after the strip's offset.
    refused("pillow_grey4.tif", &[], Some(122));
    // The size of the key and value data.
    refused("cube_bc1.ktx", &[(60, &[0xff; 4])], None);

    let ies = std::fs::read_to_string(path("round.ies")).expect("a file");
    assert!(ies.contains("989.0"));
    assert!(!parse_any(
        "round.ies",
        ies.replace("989.0", "garbage").as_bytes()
    ));
}

/// Sizes and level counts WebGPU has no texture for are errors, not a panic in
/// the renderer.
#[test]
fn impossible_compressed_textures_are_refused() {
    let level = |size: u32| Mipmap {
        data: vec![0; (size.div_ceil(4) * size.div_ceil(4) * 8) as usize],
        width: size,
        height: size,
    };
    let texture = |sizes: &[u32]| CompressedTexData {
        mipmaps: sizes.iter().map(|size| level(*size)).collect(),
        width: sizes[0],
        height: sizes[0],
        format: EngineFormat::RgbS3tcDxt1,
        mipmap_count: sizes.len() as u32,
        is_cubemap: false,
    };
    assert!(texture(&[4, 2, 1]).into_texture().is_ok());
    for count in [0, 2] {
        let mut invalid = texture(&[4]);
        invalid.mipmap_count = count;
        assert!(invalid.into_texture().is_err());
    }
    assert!(texture(&[4, 2, 1, 1]).into_texture().is_err());
    assert!(texture(&[6]).into_texture().is_err());
    let huge = CompressedTexData {
        mipmaps: vec![Mipmap {
            data: Vec::new(),
            width: 1 << 31,
            height: 1 << 31,
        }],
        width: 1 << 31,
        height: 1 << 31,
        format: EngineFormat::Rgba,
        mipmap_count: 1,
        is_cubemap: false,
    };
    assert!(huge.into_texture().is_err());
}

/// A few bytes a channel must not turn into gigabytes for a block of them.
#[test]
fn an_exr_block_of_countless_channels_is_refused() {
    const LIST_SIZE_AT: usize = 24;
    const X_MAX_AT: usize = 141;
    const EXTRA_CHANNELS: usize = 1021;
    // A name, `HALF`, `pLinear` and a sampling of one each way.
    const CHANNEL: &[u8] = b"Z\0\x01\0\0\0\0\0\0\0\x01\0\0\0\x01\0\0\0";

    let mut bytes = std::fs::read(path("b44.exr")).expect("a file");
    bytes[X_MAX_AT..X_MAX_AT + 4].copy_from_slice(&65535u32.to_le_bytes());
    let size = u32::from_le_bytes(bytes[LIST_SIZE_AT..LIST_SIZE_AT + 4].try_into().unwrap());
    let extra = CHANNEL.repeat(EXTRA_CHANNELS);
    let list_end = LIST_SIZE_AT + 4 + size as usize - 1;
    let size = size + extra.len() as u32;
    bytes[LIST_SIZE_AT..LIST_SIZE_AT + 4].copy_from_slice(&size.to_le_bytes());
    bytes.splice(list_end..list_end, extra);

    let error = ExrLoader::new().parse(&bytes).expect_err("a 4 GiB block");
    assert!(
        error.to_string().contains("a block is too large"),
        "{error}"
    );
}

/// Compressed data may not grow past what the header's sizes need. Each file
/// is made to need less than its data holds.
#[test]
fn data_longer_than_its_texels_is_refused() {
    let patched = |file: &str, before: &[u8], skip: usize, value: &[u8]| {
        let mut bytes = std::fs::read(path(file)).expect("a file");
        let found = bytes.windows(before.len()).position(|w| w == before);
        let at = found.expect("the attribute") + before.len() + skip;
        bytes[at..at + value.len()].copy_from_slice(value);
        bytes
    };
    let refused = |file: &str, result: Result<(), Error>| {
        let error = result.expect_err(file).to_string();
        assert!(error.contains("than expected"), "{file}: {error}");
    };

    // Past the attribute's size, `xMin` and `yMin`.
    const X_MAX_SKIP: usize = 12;
    // A column less than they have.
    const NARROWER: &[u8] = &[35, 0, 0, 0];
    for file in ["rle", "zip", "pxr24", "zips_float", "deep", "deep_rle"] {
        let file = format!("{file}.exr");
        let bytes = patched(&file, b"dataWindow\0box2i\0", X_MAX_SKIP, NARROWER);
        refused(&file, ExrLoader::new().parse(&bytes).map(drop));
    }
    // A deep channel of floats read as one of halves.
    const HALF: &[u8] = &[1];
    let bytes = patched("deep.exr", b"\0Z\0", 0, HALF);
    refused("deep.exr", ExrLoader::new().parse(&bytes).map(drop));
    // The width's tag, type and count.
    const WIDTH: &[u8] = &[0, 1, 3, 0, 1, 0, 0, 0];
    let bytes = patched("deflate_rgb16.tif", WIDTH, 0, &[44, 0]);
    refused(
        "deflate_rgb16.tif",
        TiffLoader::new().parse(&bytes).map(drop),
    );
}
