//! `webgpu_custom_fog_scattering`'s materials and passes against the WGSL
//! three.js r188 compiled for the page.
//!
//! `tests/fixtures/webgpu_custom_fog_scattering/` holds the dump's files as
//! `tools/dump-webgpu.mjs webgpu_custom_fog_scattering` wrote them. The stages
//! are compared by what they compute ([`values::computation`]).

#[path = "wgsl/values.rs"]
mod values;
#[path = "../examples/webgpu_custom_fog_scattering.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog_scattering;

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{render_output, setup, SetupContext};
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram};
use three_rs::objects::SceneFog;
use three_rs::{
    pass, Color, FogExp2, MeshBasicNodeMaterial, PerspectiveCamera, Scene, ToneMapping,
};
use values::{assert_same, computation};
use webgpu_custom_fog_scattering::{scatter, tree_material};

const TREES: [&str; 2] = [
    include_str!("fixtures/webgpu_custom_fog_scattering/m02_vertex_vertex.wgsl"),
    include_str!("fixtures/webgpu_custom_fog_scattering/m03_fragment_fragment.wgsl"),
];
const GROUND: [&str; 2] = [
    include_str!("fixtures/webgpu_custom_fog_scattering/m04_vertex_vertex.wgsl"),
    include_str!("fixtures/webgpu_custom_fog_scattering/m05_fragment_fragment.wgsl"),
];
const BLUR: [&str; 2] = [
    include_str!(
        "fixtures/webgpu_custom_fog_scattering/m07_fragment_fragment_Gaussian_blur_horizontal.wgsl"
    ),
    include_str!(
        "fixtures/webgpu_custom_fog_scattering/m08_fragment_fragment_Gaussian_blur_vertical.wgsl"
    ),
];
const COMPOSITE: &str =
    include_str!("fixtures/webgpu_custom_fog_scattering/m09_fragment_fragment_RenderPipeline.wgsl");

fn assert_computes(ours: &str, three: &str, outputs: &[&str], opaque: &[&str]) {
    assert_same(
        &computation(ours, outputs, opaque),
        &computation(three, outputs, opaque),
    );
}

/// The page's scene, under its `FogExp2`.
fn build(material: &MeshBasicNodeMaterial, context: SetupContext) -> NodeProgram {
    let fog = SceneFog::from(FogExp2::new(Color::from_hex(0xc6cace), 0.11)).node();
    NodeBuilder::new().build(&setup(material, &context, Some(&fog)))
}

/// The page's two unshadowed lights.
fn lights() -> Vec<LightDesc> {
    [LightKind::Hemisphere, LightKind::Directional]
        .into_iter()
        .enumerate()
        .map(|(index, kind)| LightDesc {
            color_node: None,
            projection: None,
            probe_grid: None,
            ies_map: None,
            index,
            kind,
            shadow_map: None,
        })
        .collect()
}

/// The fragment stage with every uniform of one source under one name. The
/// port's hemisphere light declares its colours and direction again where the
/// specular reads them, and three shares the ones the irradiance read.
fn one_uniform_per_source(program: &NodeProgram) -> String {
    let mut wgsl = program.fragment_wgsl.clone();
    for binding in program.groups.iter().flatten() {
        let BindingDesc::Uniforms { members, .. } = binding else {
            continue;
        };
        for (i, member) in members.iter().enumerate() {
            let first = members[..i].iter().find(|m| m.source == member.source);
            if let Some(first) = first {
                for end in [" ", ","] {
                    wgsl = wgsl.replace(
                        &format!(".{}{end}", member.name),
                        &format!(".{}{end}", first.name),
                    );
                }
            }
        }
    }
    wgsl
}

#[test]
fn the_instanced_trees_match_three() {
    let program = build(
        &tree_material(),
        SetupContext {
            instance: Some(InstanceEntry::new(10, 1, false, false)),
            instanced: true,
            lights: lights(),
            ..SetupContext::default()
        },
    );
    let varyings = [
        "varyings.positionLocal",
        "varyings.v_positionView",
        "varyings.v_normalViewGeometry",
        "varyings.v_positionViewDirection",
        "varyings.builtinClipSpace",
    ];
    assert_computes(&program.vertex_wgsl, TREES[0], &varyings, &[]);
    let fragment = one_uniform_per_source(&program);
    let surface = ["DiffuseColor", "Metalness", "Roughness", "normalView"];
    assert_computes(&fragment, TREES[1], &surface, &[]);
    let color = ["output.color"];
    assert_computes(&fragment, TREES[1], &color, &["Output"]);
    assert_computes(&fragment, TREES[1], &color, &[]);
}

#[test]
fn the_ground_matches_three() {
    let program = build(
        &MeshBasicNodeMaterial::new(),
        SetupContext {
            lights: lights(),
            ..SetupContext::default()
        },
    );
    let varyings = ["varyings.v_positionView", "varyings.builtinClipSpace"];
    assert_computes(&program.vertex_wgsl, GROUND[0], &varyings, &[]);
    // Three adds an unlit colour to zeros and multiplies it by an occlusion of
    // one, and the port writes the colour. What each makes of it is compared.
    assert_computes(&program.fragment_wgsl, GROUND[1], &["DiffuseColor"], &[]);
    assert_computes(
        &program.fragment_wgsl,
        GROUND[1],
        &["output.color"],
        &["Output"],
    );
}

/// Both passes of the blur, and the composite the fog factor makes of it and
/// the scene, with the page's sRGB output.
#[test]
fn the_blur_and_the_composite_match_three() {
    let camera = PerspectiveCamera::new(55.0, 1.6, 0.1, 120.0);
    let scene_pass = pass(
        Rc::new(RefCell::new(Scene::new())),
        Rc::new(RefCell::new(camera)),
    );
    // As the page's antialiased renderer leaves it.
    scene_pass.depth_texture().set_multisample(true);
    let scattering = scatter(&scene_pass);
    let fragment = |material: &MeshBasicNodeMaterial| {
        NodeBuilder::new()
            .build(&setup(material, &SetupContext::default(), None))
            .fragment_wgsl
    };
    for (material, three) in scattering.blurred.quad_materials().into_iter().zip(BLUR) {
        assert_computes(&fragment(material), three, &["output.color"], &[]);
    }
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(render_output(scattering.composite, ToneMapping::None));
    assert_computes(&fragment(&material), COMPOSITE, &["output.color"], &[]);
}
