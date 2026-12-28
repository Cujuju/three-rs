//! `ColorGrading` and `LUTMath` against three.js' own.
//!
//! No GPU: it is all CPU work. `tests/color_grading/oracle.json` is written by
//! `tests/color_grading/gen.mjs`, which loads each preset into upstream's
//! extension in Chrome and records the table it makes and the `.cube` text of
//! it, as FNV-1a-64 over the bytes, plus a few texels; then every preset one
//! after another on one pipeline, which is what the page's selector does and
//! where the wheels that were dropped come back at zero; then each module on
//! its own.
//!
//! Regenerate with `node tests/color_grading/gen.mjs` after a vendor bump.

use serde_json::Value;
use three_rs::addons::inspector::color_grading::{
    export_cube_format, lut_preset, ColorGrading, GradingParams, Module, PipelineModule, Wheel,
    WheelMode, LUT_PRESETS,
};
use three_rs::ToneMapping;

fn oracle() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/color_grading/oracle.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("the oracle is in the tree"))
        .expect("the oracle is JSON")
}

/// FNV-1a-64 over bytes, as `gen.mjs` computes it.
fn fnv1a64(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn grading() -> ColorGrading {
    ColorGrading::with_renderer_settings(ToneMapping::AcesFilmic, 1.0)
}

fn check(what: &str, grading: &ColorGrading, size: u32, expected: &Value) {
    let order: Vec<&str> = grading.modules.iter().map(|m| m.id.as_str()).collect();
    let three: Vec<&str> = expected["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    assert_eq!(order, three, "{what}: the pipeline");

    let data = grading.generate_3d_lut_data(size);
    for probe in expected["probes"].as_array().unwrap() {
        let texel = probe["texel"].as_u64().unwrap() as usize;
        for channel in 0..3 {
            let three = f32::from_bits(probe["bits"][channel].as_u64().unwrap() as u32);
            assert_eq!(
                data[texel * 4 + channel],
                three,
                "{what}: texel {texel}, channel {channel}"
            );
        }
    }
    let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(fnv1a64(&bytes), expected["table"], "{what}: the table");
    let cube = export_cube_format(&data, size, "LUT 3D Generator");
    assert_eq!(
        fnv1a64(cube.as_bytes()),
        expected["cube"],
        "{what}: the .cube text"
    );
}

#[test]
fn presets_match_three() {
    let oracle = oracle();
    assert_eq!(oracle["presets"].as_object().unwrap().len(), 6);
    for name in LUT_PRESETS {
        let mut grading = grading();
        grading.load(&lut_preset(name).unwrap());
        check(name, &grading, 32, &oracle["presets"][name]);
    }
}

#[test]
fn switching_presets_matches_three() {
    let mut grading = grading();
    for (step, expected) in oracle()["sequence"].as_array().unwrap().iter().enumerate() {
        let name = expected["name"].as_str().unwrap();
        grading.load(&lut_preset(name).unwrap());
        check(&format!("step {step}, {name}"), &grading, 9, expected);
    }
}

#[test]
fn modules_match_three() {
    let wheel = |mode| Module::ColorWheel {
        mode,
        r: 0.31,
        g: -0.27,
        b: 0.05,
        y: -0.12,
    };
    let table: Vec<[f64; 3]> = (0..27)
        .map(|i| [i * 37 % 101, i * 53 % 101, i * 71 % 101].map(|v| f64::from(v) / 100.0))
        .collect();
    let cube = |rows: usize, weight| Module::ImportedCube {
        size: 3,
        data_lines: table[..rows].to_vec(),
        weight,
    };
    let cases = [
        (
            "whiteBalance",
            Module::WhiteBalance {
                temperature: -40.0,
                tint: 65.0,
            },
        ),
        ("exposure", Module::Exposure { exposure: -1.3 }),
        ("brightness", Module::Brightness { brightness: 0.22 }),
        ("hue", Module::Hue { hue_shift: 77.0 }),
        ("hueNegative", Module::Hue { hue_shift: -140.0 }),
        ("lift", wheel(WheelMode::Lift)),
        ("gammaBal", wheel(WheelMode::GammaBal)),
        ("gain", wheel(WheelMode::Gain)),
        ("offset", wheel(WheelMode::Offset)),
        (
            "contrast",
            Module::Contrast {
                contrast: 1.6,
                contrast_pivot: 0.35,
            },
        ),
        ("saturation", Module::Saturation { saturation: 1.7 }),
        ("vibrance", Module::Vibrance { vibrance: 0.8 }),
        ("vibranceNegative", Module::Vibrance { vibrance: -0.6 }),
        ("importedCube", cube(27, 0.7)),
        ("importedCubeShort", cube(11, 1.0)),
    ];
    let oracle = oracle();
    assert_eq!(oracle["modules"].as_object().unwrap().len(), cases.len());
    for (name, module) in cases {
        let mut grading = grading();
        // Upstream always has the two ends.
        grading
            .modules
            .retain(|entry| entry.id == "renderer" || entry.id == "output");
        let entry = PipelineModule {
            id: name.to_string(),
            enabled: true,
            module,
        };
        grading.modules.insert(1, entry);
        check(name, &grading, 9, &oracle["modules"][name]);

        // Off, it leaves the lattice as it is.
        grading.modules[1].enabled = false;
        let data = grading.generate_3d_lut_data(3);
        assert_eq!(data[4..8], [0.5, 0.0, 0.0, 1.0], "{name}, disabled");
    }
}

/// `Object.assign( module.params, params.gain )` without a `y`.
#[test]
fn a_wheel_keeps_its_ring() {
    let mut grading = grading();
    let Module::ColorWheel { y, .. } = &mut grading.module_mut("gain").unwrap().module else {
        panic!("gain is a wheel");
    };
    *y = 0.25;
    grading.load(&GradingParams {
        gain: Wheel::new(0.1, 0.2, 0.3),
        ..GradingParams::default()
    });
    check("kept", &grading, 9, &oracle()["kept"]);
}

/// Odd multiples of 1/128 are ties at six decimals, and JavaScript rounds them
/// up.
#[test]
fn cube_text_rounds_as_javascript() {
    let mut buffer = Vec::new();
    for i in 0..=128 {
        let x = f64::from(i) / 128.0;
        buffer.extend([
            x as f32,
            (f64::from(i) / 384.0) as f32,
            x.powi(8) as f32,
            1.0,
        ]);
    }
    let text = export_cube_format(&buffer, 5, "Ties");
    assert_eq!(text, oracle()["fixed"].as_str().unwrap());
}

/// The preset selector changes the tone mapping of nothing: the renderer's
/// module keeps what the renderer had.
#[test]
fn a_preset_keeps_the_renderer_settings() {
    let mut grading = ColorGrading::with_renderer_settings(ToneMapping::AcesFilmic, 1.5);
    grading.load(&lut_preset("High Contrast B&W").unwrap());
    assert_eq!(grading.renderer_settings(), (ToneMapping::AcesFilmic, 1.5));
}
