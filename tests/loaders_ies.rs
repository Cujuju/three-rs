//! `IesLoader` against three.js' own `IESLoader`, run live under node by
//! `tools/ies_reference.mjs` from the pinned checkout: every texel of every
//! profile in `examples/ies`, and of small ones written here for the branches
//! those files do not reach. A missing `node` or checkout fails the test.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use three_rs::loaders::IesLoader;
use three_rs::testing::three_js_dir;
use three_rs::textures::{MinFilter, TextureFilter, TextureType, Wrapping};
use three_rs::Error;

fn reference(files: &[PathBuf]) -> Vec<Value> {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/ies_reference.mjs");
    let output = Command::new("node")
        .arg(script)
        .arg(three_js_dir())
        .args(files)
        .output()
        .unwrap_or_else(|error| panic!("the IES gate needs node on PATH: {error}"));
    assert!(
        output.status.success(),
        "{script} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("the reference script prints JSON")
}

fn matches_three(files: &[PathBuf]) {
    let reference = reference(files);
    assert_eq!(reference.len(), files.len());
    for (file, three) in files.iter().zip(&reference) {
        for (name, texture_type, format) in [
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
            let label = format!("{} as {name}", file.display());
            let texture = IesLoader::new()
                .set_type(texture_type)
                .unwrap()
                .load(file)
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert_eq!(texture.format(), format, "{label}");
            let three = &three[name];
            let inner = texture.borrow();
            assert_eq!(three["width"], inner.width, "{label}");
            assert_eq!(three["height"], inner.height, "{label}");
            for flag in ["linear", "clampS", "repeatT", "red"] {
                assert_eq!(three[flag], true, "{label}: three's {flag}");
            }
            assert_eq!(inner.min_filter, MinFilter::Linear, "{label}");
            assert_eq!(inner.mag_filter, TextureFilter::Linear, "{label}");
            assert_eq!(inner.wrap_s, Wrapping::ClampToEdge, "{label}");
            assert_eq!(inner.wrap_t, Wrapping::Repeat, "{label}");
            let ours: String = inner
                .data
                .as_ref()
                .unwrap()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert!(three["bytes"] == ours, "{label}: the texels differ");
        }
    }
}

#[test]
fn the_pages_profiles_match_three() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(three_js_dir().join("examples/ies"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ies"))
        .collect();
    files.sort();
    assert!(files.len() >= 4, "examples/ies holds {files:?}");
    matches_three(&files);
}

/// A lamp of `vertical` by `horizontal` angles whose values are all
/// different, with a multiplier and both ballast factors that are not 1.
fn lamp(tilt: &str, vertical: &str, horizontal: &str) -> String {
    let count = |angles: &str| angles.split(' ').count();
    let (nv, nh) = (count(vertical), count(horizontal));
    let mut text = format!(
        "IESNA:LM-63-1995\n[TEST] none\n{tilt}\n1 -1 0.5 {nv} {nh} 1 2 0 0 0\n0.9 0.8 9\n{vertical}\n{horizontal}\n"
    );
    for h in 0..nh {
        let row: Vec<String> = (0..nv)
            .map(|v| (((h * 7 + v * 13) % 11) as f64 * 1.7 + 0.3).to_string())
            .collect();
        text.push_str(&row.join(","));
        text.push('\n');
    }
    text
}

#[test]
fn every_kind_of_range_matches_three() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ies");
    std::fs::create_dir_all(&dir).unwrap();
    let none = "TILT=NONE";
    let files: Vec<PathBuf> = [
        ("symmetric", none, "0 45 90", "0"),
        ("quarter", none, "0 30 180", "0 45 90"),
        ("half", none, "0 90 180", "0 60 180"),
        ("off_zero", none, "0 180", "-45 0 45"),
        ("missing_360", none, "0 10 180", "0 90 270"),
        ("full", none, "0 180", "0 90 180 270 360"),
        ("starts_late", none, "90 120 180", "0 90"),
        ("one_vertical", none, "0", "0 90"),
        ("repeated_angles", none, "0 90 90", "0 90 90"),
        (
            "tilt_include",
            "TILT=INCLUDE\n1\n3\n0 45 90\n1 0.9 0.8",
            "0 90",
            "0",
        ),
        ("tilt_file", "TILT=lamp.tlt", "0 90", "0"),
    ]
    .iter()
    .map(|(name, tilt, vertical, horizontal)| {
        let path = dir.join(format!("{name}.ies"));
        std::fs::write(&path, lamp(tilt, vertical, horizontal)).unwrap();
        path
    })
    .collect();
    matches_three(&files);
}

#[test]
fn a_broken_file_is_an_error() {
    let good = lamp("TILT=NONE", "0 180", "0");
    assert!(IesLoader::new().parse(&good).is_ok());
    for bad in [
        String::new(),
        good.replace("TILT", "TILD"),
        good.replace(" 2 1 1 2 ", " 3 1 1 2 "),
        good.replace(" 2 1 1 2 ", " 2.5 1 1 2 "),
        good.replace(" 2 1 1 2 ", " 0 1 1 2 "),
        good.replace(" 2 1 1 2 ", " 4000000 4000000 1 2 "),
        good.replace("0.9 0.8", "0.9 x"),
        good.replace("0.9 0.8", "0.9 NaN"),
    ] {
        assert!(
            matches!(IesLoader::new().parse(&bad), Err(Error::Ies { .. })),
            "{bad}"
        );
    }
    assert!(IesLoader::new().set_type(TextureType::UnsignedInt).is_err());
}
