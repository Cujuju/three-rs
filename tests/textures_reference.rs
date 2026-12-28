//! Texture constructor defaults, `clone()` and the WGSL for a layer of an array
//! texture, against three.js' own classes run under node
//! (`tools/textures_reference.mjs`).

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::{data_array_texture, int, uv};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{DataArrayTexture, MinFilter, TextureFilter, Wrapping};
use three_rs::{ColorSpace, MeshBasicNodeMaterial, Texture};

/// What the script prints, or `None` on a machine without three.js or node.
fn reference() -> Option<Value> {
    let three = three_rs::testing::three_js_dir();
    let required = std::env::var_os("CI").is_some();
    if !three.join("src/textures/CanvasTexture.js").is_file() {
        assert!(!required, "missing three.js at {}", three.display());
        eprintln!("skipped texture oracle: set THREE_JS_DIR");
        return None;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/textures_reference.mjs");
    let output = match Command::new("node").arg(script).arg(three).output() {
        Ok(output) => output,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !required => {
            eprintln!("skipped texture oracle: install Node");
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

fn wrapping(value: Wrapping) -> &'static str {
    match value {
        Wrapping::ClampToEdge => "ClampToEdgeWrapping",
        Wrapping::Repeat => "RepeatWrapping",
        Wrapping::MirroredRepeat => "MirroredRepeatWrapping",
    }
}

fn mag_filter(value: TextureFilter) -> &'static str {
    match value {
        TextureFilter::Nearest => "NearestFilter",
        TextureFilter::Linear => "LinearFilter",
    }
}

/// `constants.js` exports the older `MipMap` spelling first.
fn min_filter(value: MinFilter) -> &'static str {
    match value {
        MinFilter::Nearest => "NearestFilter",
        MinFilter::NearestMipmapNearest => "NearestMipMapNearestFilter",
        MinFilter::NearestMipmapLinear => "NearestMipMapLinearFilter",
        MinFilter::Linear => "LinearFilter",
        MinFilter::LinearMipmapNearest => "LinearMipMapNearestFilter",
        MinFilter::LinearMipmapLinear => "LinearMipMapLinearFilter",
    }
}

fn color_space(value: ColorSpace) -> &'static str {
    match value {
        ColorSpace::NoColorSpace => "",
        ColorSpace::Srgb => "srgb",
        ColorSpace::LinearSrgb => "srgb-linear",
        other => panic!("no three.js name for {other:?}"),
    }
}

fn describe(texture: &Texture) -> Value {
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba8Unorm);
    let inner = texture.borrow();
    json!({
        "size": [inner.width, inner.height],
        "wrapS": wrapping(inner.wrap_s),
        "wrapT": wrapping(inner.wrap_t),
        "magFilter": mag_filter(inner.mag_filter),
        "minFilter": min_filter(inner.min_filter),
        "anisotropy": inner.anisotropy,
        "format": "RGBAFormat",
        "type": "UnsignedByteType",
        "colorSpace": color_space(inner.color_space),
        "generateMipmaps": inner.generate_mipmaps,
        "flipY": inner.flip_y,
        "premultiplyAlpha": inner.premultiply_alpha,
        "channel": inner.channel,
        "matrix": inner.matrix.elements.map(|v| v as i64),
    })
}

/// Checks every field a [`DataArrayTexture`] has.
fn check_array(texture: &DataArrayTexture, expected: &Value) {
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba8Unorm);
    let inner = texture.borrow();
    assert_eq!(json!([inner.width, inner.height]), expected["size"]);
    assert_eq!(wrapping(inner.wrap_s), expected["wrapS"]);
    assert_eq!(wrapping(inner.wrap_t), expected["wrapT"]);
    assert_eq!(mag_filter(inner.mag_filter), expected["magFilter"]);
    assert_eq!(min_filter(inner.min_filter), expected["minFilter"]);
    assert_eq!(inner.anisotropy, expected["anisotropy"]);
    assert_eq!(inner.generate_mipmaps, expected["generateMipmaps"]);
    assert_eq!(inner.flip_y, expected["flipY"]);
}

fn array() -> DataArrayTexture {
    DataArrayTexture::with_format(
        vec![0; 4 * 2 * 3 * 4],
        4,
        2,
        3,
        wgpu::TextureFormat::Rgba8Unorm,
    )
}

#[test]
fn defaults_and_clones_match_three_js() {
    let Some(reference) = reference() else {
        return;
    };
    let defaults = &reference["defaults"];

    // `CanvasTexture`: `new Texture( canvas )` with `needsUpdate` set.
    let canvas = Texture::new(4, 2, Some(vec![0; 4 * 2 * 4]));
    assert_eq!(describe(&canvas), defaults["CanvasTexture"]);

    assert_eq!(
        describe(&Texture::framebuffer(4, 2)),
        defaults["FramebufferTexture"]
    );

    check_array(&array(), &defaults["DataArrayTexture"]);

    // The same settings as the script's, one queued layer included.
    let map = array();
    map.add_layer_update(1);
    map.set_wrapping(Wrapping::Repeat, Wrapping::ClampToEdge);
    map.set_mag_filter(TextureFilter::Linear);
    let clone = map.clone_texture();
    check_array(&clone, &reference["arrayClone"]);
    assert_eq!(
        clone.layer_updates().len(),
        reference["arrayClone"]["layerUpdates"]
    );

    // `renderer_external_device` draws the clone this is about.
    assert_eq!(reference["externalCloneKeepsSource"], true);
}

/// The fragment shader of `texture( map, uv() ).depth( 1 )`.
fn fragment(map: &DataArrayTexture) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(data_array_texture(map, uv(), int(1)));
    let flow = setup(&material, &SetupContext::default(), None);
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// The declared name of the array texture.
fn texture_name(wgsl: &str) -> &str {
    let (before, _) = wgsl.split_once(" : texture_2d_array<f32>").unwrap();
    before.rsplit(' ').next().unwrap()
}

/// The name on the left of the assignment whose right side starts with `value`.
fn assigned<'a>(wgsl: &'a str, value: &str) -> &'a str {
    let line = wgsl
        .lines()
        .find(|line| line.contains(&format!("= {value}")))
        .unwrap_or_else(|| panic!("no {value} in\n{wgsl}"));
    line.split('=').next().unwrap().trim()
}

#[test]
fn array_layer_wgsl_matches_three_js() {
    let Some(reference) = reference() else {
        return;
    };
    let snippet = |key: &str, map: &str| {
        reference["wgsl"][key]
            .as_str()
            .unwrap()
            .replace("MAP", map)
            .replace("UV", "nodeVarying0")
            .replace("LAYER", "1")
    };

    let map = array();
    let wgsl = fragment(&map);
    let name = texture_name(&wgsl);
    let dims = assigned(&wgsl, &format!("textureDimensions( {name}, u32( 0 ) )"));
    let expected = snippet("nearest", name)
        .replace("DIMS", dims)
        .replace("WRAP", "tsl_coord_clampS_clampT_2d");
    assert!(wgsl.contains(&expected), "no {expected} in\n{wgsl}");
    assert!(!wgsl.contains("sampler;"), "nearest has no sampler\n{wgsl}");

    map.set_mag_filter(TextureFilter::Linear);
    let wgsl = fragment(&map);
    let expected = snippet("linear", texture_name(&wgsl));
    assert!(wgsl.contains(&expected), "no {expected} in\n{wgsl}");
}

#[test]
fn float_and_packed_taps_match_three_js() {
    use three_rs::nodes::tsl::texture_uv;
    use three_rs::nodes::Type;
    use wgpu::TextureFormat as F;

    let Some(reference) = reference() else { return };
    let map = Texture::data_r32float(1, 1, &[0.]);
    let layers = DataArrayTexture::with_format(vec![0; 16], 1, 1, 2, F::Rg32Float);
    layers.set_min_filter(MinFilter::Linear);
    layers.set_mag_filter(TextureFilter::Linear);
    let packed = |format| {
        let texture = Texture::new(1, 1, Some(vec![0; 4]));
        texture.set_format(format);
        texture_uv(&texture, uv())
    };
    for (key, tap, enabled) in [
        ("float", texture_uv(&map, uv()), false),
        ("floatLinear", texture_uv(&map, uv()), true),
        ("array", data_array_texture(&layers, uv(), int(1)), false),
        (
            "arrayLinear",
            data_array_texture(&layers, uv(), int(1)),
            true,
        ),
        ("rgb9e5", packed(F::Rgb9e5Ufloat), false),
        ("rg11b10", packed(F::Rg11b10Ufloat), false),
    ] {
        let vendor = &reference["taps"][key];
        let ty = match tap.ty() {
            Type::F32 => "float",
            Type::Vec2 => "vec2",
            Type::Vec3 => "vec3",
            other => panic!("{key}: {other:?}"),
        };
        assert_eq!(vendor["nodeType"], ty);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(tap.to(Type::Vec4));
        let flow = setup(&material, &SetupContext::default(), None);
        let wgsl = NodeBuilder::new()
            .with_float32_filterable(enabled)
            .build(&flow)
            .fragment_wgsl;
        let name = wgsl
            .split_once(" : texture_2d")
            .unwrap()
            .0
            .rsplit(' ')
            .next()
            .unwrap();
        let mut expected = vendor["wgsl"]
            .as_str()
            .unwrap()
            .replace("MAP", name)
            .replace("UV", "nodeVarying0")
            .replace("LAYER", "1");
        if expected.contains("DIMS") {
            let dims = assigned(&wgsl, &format!("textureDimensions( {name}, u32( 0 ) )"));
            expected = expected
                .replace("DIMS", dims)
                .replace("WRAP", "tsl_coord_clampS_clampT_2d");
        }
        assert!(wgsl.contains(&expected), "{key}: no {expected} in\n{wgsl}");
        assert_eq!(wgsl.contains(" : sampler;"), expected.contains("_sampler"));
    }
}
