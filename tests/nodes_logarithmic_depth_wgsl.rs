//! `NodeMaterial.setupDepth()` with a logarithmic depth buffer, against the
//! WGSL three.js r188 compiled for `webgpu_camera_logarithmicdepthbuffer`.
//!
//! `tests/fixtures/webgpu_camera_logarithmicdepthbuffer/` holds the second
//! renderer's modules as `tools/dump-webgpu.mjs` wrote them: the labels'
//! `MeshPhongMaterial`, under a perspective camera, and the output quad, under
//! an orthographic one. The stages are compared by what they compute
//! ([`values::computation`]), since the port's lighting model orders its
//! statements in its own way.

#[path = "wgsl/values.rs"]
mod values;

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{output_fragment_node, setup, SetupContext};
use three_rs::nodes::builder::with_logarithmic_depth_buffer;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Color, MeshBasicNodeMaterial, Texture, ToneMapping};
use values::{assert_same, computation};

const SCENE: [&str; 2] = [
    include_str!("fixtures/webgpu_camera_logarithmicdepthbuffer/m04_vertex_vertex.wgsl"),
    include_str!("fixtures/webgpu_camera_logarithmicdepthbuffer/m05_fragment_fragment.wgsl"),
];
const OUTPUT: [&str; 2] = [
    include_str!(
        "fixtures/webgpu_camera_logarithmicdepthbuffer/m06_vertex_vertex_outputColorTransform.wgsl"
    ),
    include_str!(
        "fixtures/webgpu_camera_logarithmicdepthbuffer/m07_fragment_fragment_outputColorTransform.wgsl"
    ),
];

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext, on: bool) -> NodeProgram {
    with_logarithmic_depth_buffer(on, || {
        NodeBuilder::new().build(&setup(material, context, None))
    })
}

#[track_caller]
fn assert_stages(program: &NodeProgram, [vertex, fragment]: [&str; 2]) {
    // Three names the projected position after the sub-build it is made in; the
    // port leaves the prefix off, as `tests/nodes_water_wgsl.rs` notes.
    let vertex = vertex.replace("VERTEX_v_modelViewProjection", "v_modelViewProjection");
    let varyings = ["varyings.v_positionView", "varyings.builtinClipSpace"];
    assert_same(
        &computation(&program.vertex_wgsl, &varyings, &[]),
        &computation(&vertex, &varyings, &[]),
    );
    for outputs in [&["output.depth"][..], &["output.depth", "output.color"]] {
        assert_same(
            &computation(&program.fragment_wgsl, outputs, &[]),
            &computation(fragment, outputs, &[]),
        );
    }
}

/// `struct OutputStruct` and the statement that writes the depth.
fn depth_text(wgsl: &str) -> [&str; 2] {
    let output = wgsl.find("struct OutputStruct").unwrap();
    let end = output + wgsl[output..].find("};").unwrap();
    let depth = wgsl.lines().find(|l| l.contains("output.depth =")).unwrap();
    [&wgsl[output..end], depth.trim()]
}

fn phong() -> (MeshBasicNodeMaterial, SetupContext) {
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.specular = Color::from_hex(0x050505);
    material.shininess = 50.0;
    let light = |index, kind| LightDesc {
        color_node: None,
        index,
        projection: None,
        kind,
        ies_map: None,
        shadow_map: None,
        probe_grid: None,
    };
    let context = SetupContext {
        lights: vec![
            light(0, LightKind::Ambient),
            light(1, LightKind::Directional),
        ],
        ..SetupContext::default()
    };
    (material, context)
}

/// The output quad: `renderOutput()` of the frame buffer under the
/// orthographic camera of three's `QuadMesh`.
fn output() -> (MeshBasicNodeMaterial, SetupContext) {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(output_fragment_node(
        &Texture::new(1, 1, None),
        ToneMapping::None,
    ));
    let context = SetupContext {
        orthographic: true,
        ..SetupContext::default()
    };
    (material, context)
}

#[test]
fn the_labels_write_logarithmic_depth() {
    let (material, context) = phong();
    let program = build(&material, &context, true);
    assert_stages(&program, SCENE);
    assert_eq!(depth_text(&program.fragment_wgsl), depth_text(SCENE[1]));
}

#[test]
fn an_orthographic_camera_writes_linear_depth() {
    let (material, context) = output();
    let program = build(&material, &context, true);
    assert_stages(&program, OUTPUT);
    assert_eq!(depth_text(&program.fragment_wgsl), depth_text(OUTPUT[1]));
}

/// `if ( this.depthWrite === true || this.depthTest === true )`, and nothing
/// at all without the parameter.
#[test]
fn only_a_material_that_uses_depth_writes_it() {
    let (mut material, context) = phong();
    let writes = |material: &MeshBasicNodeMaterial, on| {
        build(material, &context, on)
            .fragment_wgsl
            .contains("frag_depth")
    };
    assert!(!writes(&material, false));
    material.depth_test = false;
    assert!(writes(&material, true));
    material.depth_write = false;
    assert!(!writes(&material, true));
}
