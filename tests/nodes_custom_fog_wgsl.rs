//! `webgpu_custom_fog`'s materials against the WGSL three.js r188 compiled for
//! the page.
//!
//! `tests/fixtures/webgpu_custom_fog/` holds the dump's files as
//! `tools/dump-webgpu.mjs webgpu_custom_fog` wrote them. The
//! stages are compared by what they compute ([`values::computation`]), since
//! the port's lighting model caches and orders its statements in its own way.

#[path = "wgsl/values.rs"]
mod values;
#[path = "../examples/webgpu_custom_fog.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog;

use three_rs::addons::generators::{
    ForestGenerator, ForestGeneratorParameters, TerrainGenerator, TerrainGeneratorParameters,
};
use three_rs::lights::LightKind;
use three_rs::materials::environment::{Environment, PmremHandle};
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{background_node_color_node, setup, SetupContext, Side};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{uniform, FogNode, InstanceEntry};
use three_rs::nodes::{NodeBuilder, NodeProgram, Type, UniformGroup, UniformSource};
use three_rs::textures::{CubeTexture, DepthTexture};
use three_rs::MeshBasicNodeMaterial;
use values::{assert_same, computation};

const BACKGROUND: &str =
    include_str!("fixtures/webgpu_custom_fog/m10_fragment_fragment_Background.material.wgsl");
const TERRAIN: [&str; 2] = [
    include_str!("fixtures/webgpu_custom_fog/m15_vertex_vertex.wgsl"),
    include_str!("fixtures/webgpu_custom_fog/m16_fragment_fragment.wgsl"),
];
const FOREST: [&str; 2] = [
    include_str!("fixtures/webgpu_custom_fog/m17_vertex_vertex.wgsl"),
    include_str!("fixtures/webgpu_custom_fog/m18_fragment_fragment.wgsl"),
];

/// The page's one shadowed sun and its sky, without a renderer: the shader
/// takes only the kinds and the bindings from them.
fn lit() -> SetupContext {
    let max_lod = uniform(
        UniformSource::Settable(SettableValue::new(vec![4.0])),
        Type::F32,
        UniformGroup::Object,
        None,
    );
    SetupContext {
        environment: Some(Environment::Pmrem(PmremHandle {
            texture: CubeTexture::new(Vec::new()),
            max_lod,
        })),
        lights: vec![LightDesc {
            color_node: None,
            projection: None,
            probe_grid: None,
            ies_map: None,
            index: 0,
            kind: LightKind::Directional,
            shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
        }],
        ..SetupContext::default()
    }
}
fn build(m: &MeshBasicNodeMaterial, c: &SetupContext, fog: Option<&FogNode>) -> NodeProgram {
    NodeBuilder::new().build(&setup(m, c, fog))
}
/// Both stages of `program` against three's.
fn assert_computes(program: &NodeProgram, vertex: &str, fragment: &str) {
    let varyings = [
        "varyings.v_positionWorld",
        "varyings.v_positionView",
        "varyings.v_normalViewGeometry",
        "varyings.v_positionViewDirection",
        "varyings.builtinClipSpace",
    ];
    for (outputs, opaque, ours, three) in [
        (&varyings[..], &[][..], &program.vertex_wgsl, vertex),
        // The surface the lighting is given…
        (
            &[
                "DiffuseColor",
                "Metalness",
                "Roughness",
                "EmissiveColor",
                "normalView",
                "normalWorld",
            ][..],
            &[][..],
            &program.fragment_wgsl,
            fragment,
        ),
        // … the fog over whatever it returns, and all of it at once.
        (
            &["output.color"][..],
            &["Output"][..],
            &program.fragment_wgsl,
            fragment,
        ),
        (
            &["output.color"][..],
            &[][..],
            &program.fragment_wgsl,
            fragment,
        ),
    ] {
        assert_same(
            &computation(ours, outputs, opaque),
            &computation(three, outputs, opaque),
        );
    }
}

/// The gradient reads `normalWorld`, which on the inside-out background sphere
/// is the negated normal.
#[test]
fn the_background_matches_three() {
    let fog = webgpu_custom_fog::valley_fog();
    let mut material = MeshBasicNodeMaterial::new();
    material.side = Side::Back;
    material.color_node = Some(background_node_color_node(fog.background_node.clone()));
    let ours = build(&material, &SetupContext::default(), None).fragment_wgsl;
    let outputs = ["normalView", "output.color"];
    assert_same(
        &computation(&ours, &outputs, &[]),
        &computation(BACKGROUND, &outputs, &[]),
    );
}

#[test]
fn the_terrain_and_the_forest_match_three() {
    let fog = webgpu_custom_fog::valley_fog();
    let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters {
        segments: 64,
        ..Default::default()
    });
    let group = terrain.build();
    let ground = group.borrow().children[0].clone();
    let ground = ground.borrow();
    let material = ground.payload.mesh().unwrap().material.as_ref().unwrap();
    let program = build(material, &lit(), Some(&fog.fog_node));
    assert_computes(&program, TERRAIN[0], TERRAIN[1]);

    let mut forest = ForestGenerator::new(ForestGeneratorParameters {
        count: 10,
        ..Default::default()
    });
    forest.build(&terrain);
    let trees = forest.mesh.as_ref().unwrap().borrow();
    let mesh = &trees.payload.instanced_mesh().unwrap().mesh;
    let context = SetupContext {
        instance: Some(InstanceEntry::new(10, 5, false, false)),
        instanced: true,
        ..lit()
    };
    let material = mesh.material.as_ref().unwrap();
    let program = build(material, &context, Some(&fog.fog_node));
    // The port runs a `positionNode` before the instance matrix and three
    // after it (`setup_inner` says why), so the cull is moved up here. Its
    // factor is 0 or 1: a culled tree is one point in either order, at its
    // own root or at the mesh's origin.
    let lines: Vec<&str> = FOREST[0].lines().collect();
    let instance = lines
        .iter()
        .position(|l| l.contains("positionLocal = ( mat4x4"))
        .unwrap();
    let cull = lines
        .iter()
        .position(|l| l.contains("positionLocal * vec3<f32>( step("))
        .unwrap();
    let mut vertex = lines.clone();
    let line = vertex.remove(cull);
    vertex.insert(instance, line);
    assert_computes(&program, &vertex.join("\n"), FOREST[1]);
}
