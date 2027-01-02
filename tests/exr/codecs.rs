//! The compressions, deep data, parts and output formats of `tests/exr/files`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use three_rs::loaders::{ExrFormat, ExrLoader, HdrData};
use three_rs::testing::three_js_dir;
use three_rs::{ColorSpace, Error, TextureType};

use super::{fnv1a64, oracle, u16s};

fn path(file: &str) -> PathBuf {
    if file.starts_with("examples/") {
        three_js_dir().join(file)
    } else {
        let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/exr/files");
        files.join(file)
    }
}

fn read(file: &str) -> Vec<u8> {
    std::fs::read(path(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

fn format(name: &Value) -> ExrFormat {
    match name.as_str() {
        Some("Rgba") => ExrFormat::Rgba,
        Some("Rg") => ExrFormat::Rg,
        Some("Red") => ExrFormat::Red,
        name => panic!("{name:?} is no output format"),
    }
}

/// With one NaN for all, as `gen.mjs` has it.
fn hash(data: &HdrData) -> String {
    match data {
        HdrData::HalfFloat(data) => fnv1a64(data.iter().flat_map(|half| {
            let nan = half & 0x7fff > 0x7c00;
            (if nan { 0x7e00 } else { *half }).to_le_bytes()
        })),
        HdrData::Float(data) => fnv1a64(data.iter().flat_map(|value| {
            let nan = value.is_nan();
            (if nan { 0x7fc0_0000 } else { value.to_bits() }).to_le_bytes()
        })),
    }
}

#[test]
fn every_compression_part_and_format_decodes_bit_for_bit() {
    let oracle = oracle();
    let cases = oracle["files"].as_array().unwrap();
    assert_eq!(cases.len(), 36);
    for case in cases {
        let file = case["file"].as_str().unwrap();
        let what = format!("{file} part {} as {}", case["part"], case["outputFormat"]);
        let bytes = read(file);
        for (key, texture_type) in [
            ("half", TextureType::HalfFloat),
            ("float", TextureType::Float),
        ] {
            let mut loader = ExrLoader::new();
            loader.set_data_type(texture_type).unwrap();
            loader.set_output_format(format(&case["outputFormat"]));
            loader.set_part(case["part"].as_u64().unwrap() as usize);
            let parsed = loader.parse(&bytes).expect(&what);

            assert_eq!(u64::from(parsed.width), case["width"], "{what}");
            assert_eq!(u64::from(parsed.height), case["height"], "{what}");
            assert_eq!(parsed.format, format(&case["format"]), "{what}");
            let attributes = parsed.header.attributes.iter();
            let names: Vec<&str> = attributes.map(|(name, _)| name.as_str()).collect();
            assert_eq!(
                &names,
                case["attributes"].as_array().unwrap(),
                "{what}: header"
            );
            if let HdrData::HalfFloat(data) = &parsed.data {
                let first = u16s(&case["first"]);
                assert_eq!(data[..first.len()], first, "{what}: head");
            }
            assert_eq!(
                hash(&parsed.data),
                case[key].as_str().unwrap(),
                "{what}: {key}"
            );
        }
    }
}

#[test]
fn the_texture_has_the_output_formats_channels() {
    use wgpu::TextureFormat as Gpu;
    let bytes = read("zip.exr");
    for (format, half, float) in [
        (ExrFormat::Rgba, Gpu::Rgba16Float, Gpu::Rgba32Float),
        (ExrFormat::Rg, Gpu::Rg16Float, Gpu::Rg32Float),
        (ExrFormat::Red, Gpu::R16Float, Gpu::R32Float),
    ] {
        for (kind, expected) in [(TextureType::HalfFloat, half), (TextureType::Float, float)] {
            let mut loader = ExrLoader::new();
            loader.set_data_type(kind).unwrap();
            loader.set_output_format(format);
            let texture = loader.parse(&bytes).unwrap().into_texture();
            let image = texture.borrow();
            assert_eq!(image.format, expected);
            assert_eq!(image.color_space, ColorSpace::LinearSrgb);
            assert!(!image.generate_mipmaps && !image.flip_y);
        }
    }
}

/// Cut short or with bytes changed, a file is read or refused, never a panic.
#[test]
fn damaged_files_do_not_panic() {
    const CUTS: usize = 24;
    const CHANGES: usize = 48;
    /// Half of the changes are to the header.
    const HEADER_BYTES: usize = 400;
    let mut state = 1u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(48271);
        state as usize % below
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(path(""))
        .expect("the files are in the tree")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 22);
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        for _ in 0..CUTS {
            let cut = random(bytes.len());
            let _ = ExrLoader::new().parse(&bytes[..cut]);
        }
        for change in 0..CHANGES {
            let mut bytes = bytes.clone();
            let end = if change % 2 == 0 {
                HEADER_BYTES
            } else {
                usize::MAX
            };
            let at = random(bytes.len().min(end));
            bytes[at] = random(256) as u8;
            let _ = ExrLoader::new().parse(&bytes);
        }
    }
}

/// `bytes` of `file` with `value` put `skip` bytes after the first `before`.
fn patched(file: &str, before: &[u8], skip: usize, value: &[u8]) -> Vec<u8> {
    let mut bytes = read(file);
    let found = bytes.windows(before.len()).position(|w| w == before);
    let at = found.expect("the attribute") + before.len() + skip;
    bytes[at..at + value.len()].copy_from_slice(value);
    bytes
}

const WINDOW: &[u8] = b"dataWindow\0box2i\0";
/// Past the attribute's size, `xMin` and `yMin`.
const X_MAX_SKIP: usize = 12;

fn refused(what: &str, result: Result<impl Sized, Error>, reason: &str) {
    let error = result.err().expect(what).to_string();
    assert!(error.contains(reason), "{what}: {error}");
}

/// A window far larger than the file is refused before it is allocated.
#[test]
fn a_window_the_file_cannot_hold_is_refused() {
    let wide = 60_000i32.to_le_bytes();
    let bytes = patched("zip_stored.exr", WINDOW, X_MAX_SKIP, &wide);
    let parsed = ExrLoader::new().parse(&bytes);
    refused("zip_stored", parsed, "larger than the file can hold");
}

/// A few bytes a channel must not turn into gigabytes for a block of them.
#[test]
fn a_block_of_countless_channels_is_refused() {
    const LIST: &[u8] = b"channels\0chlist\0";
    const EXTRA_CHANNELS: usize = 1021;
    // A name, `HALF`, `pLinear` and a sampling of one each way.
    const CHANNEL: &[u8] = b"Z\0\x01\0\0\0\0\0\0\0\x01\0\0\0\x01\0\0\0";

    let mut bytes = patched("b44.exr", WINDOW, X_MAX_SKIP, &65535u32.to_le_bytes());
    let found = bytes.windows(LIST.len()).position(|w| w == LIST);
    let size_at = found.expect("the channels") + LIST.len();
    let size = u32::from_le_bytes(bytes[size_at..size_at + 4].try_into().unwrap());
    let extra = CHANNEL.repeat(EXTRA_CHANNELS);
    let list_end = size_at + 4 + size as usize - 1;
    let size = size + extra.len() as u32;
    bytes[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
    bytes.splice(list_end..list_end, extra);
    let parsed = ExrLoader::new().parse(&bytes);
    refused("a 4 GiB block", parsed, "a block is too large");
}

/// Compressed data may not grow past what the header's sizes need. Each file
/// is made to need less than its data holds.
#[test]
fn data_longer_than_its_texels_is_refused() {
    // A column less than they have.
    const NARROWER: &[u8] = &[35, 0, 0, 0];
    for file in ["rle", "zip", "pxr24", "zips_float", "deep", "deep_rle"] {
        let bytes = patched(&format!("{file}.exr"), WINDOW, X_MAX_SKIP, NARROWER);
        refused(file, ExrLoader::new().parse(&bytes), "than expected");
    }
    // A deep channel of floats read as one of halves.
    const HALF: &[u8] = &[1];
    let bytes = patched("deep.exr", b"\0Z\0", 0, HALF);
    refused("deep", ExrLoader::new().parse(&bytes), "than expected");
}
