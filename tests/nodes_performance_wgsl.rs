//! The WGSL gate for the r188 performance pages, against three's own dumps of
//! them (`tests/fixtures/<page>/`, `tools/dump-webgpu.mjs` at r188). The
//! canonicaliser in `tests/wgsl/canonical.rs` lists what is normalised.

use three_rs::lights::LightKind;
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, SetupContext, Side};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Color, MeshBasicNodeMaterial, Texture};

#[path = "wgsl/canonical.rs"]
mod canonical;
#[path = "wgsl/fold.rs"]
mod fold;

use canonical::{assert_same, flow};
use fold::{assert_same_fragment, assert_same_lit_fragment, fold_read};

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    NodeBuilder::new().build(&setup(material, context, None))
}

/// `webgpu_performance`'s two programs: the dungeon's materials with ambient
/// occlusion, metalness and roughness maps, one double-sided and one not,
/// under an environment and no light.
#[test]
fn the_dungeon_matches_three() {
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(2, 1, Some(vec![0; 8])));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };

    let map = || Some(Texture::new(2, 2, Some(vec![0; 16])));
    let program = |side: Side| {
        let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 1.0);
        material.ao_map = map();
        material.metalness_map = map();
        material.roughness_map = map();
        material.side = side;
        build(&material, &context)
    };

    let wall = program(Side::Double);
    assert_same(
        flow(&wall.vertex_wgsl),
        flow(include_str!("fixtures/webgpu_performance/wall.vertex.wgsl")),
        "the wall's vertex stage",
    );
    assert_same_fragment(
        &wall.fragment_wgsl,
        include_str!("fixtures/webgpu_performance/wall.fragment.wgsl"),
        "the wall's fragment stage",
    );
    assert_same_fragment(
        &program(Side::Front).fragment_wgsl,
        include_str!("fixtures/webgpu_performance/floor.fragment.wgsl"),
        "the floor's fragment stage",
    );
}

/// `webgpu_performance_renderbundle`'s two pairs: a double-sided toon mesh and
/// the instanced one, under a directional light. The bundle itself leaves no
/// trace in the shaders.
#[test]
fn the_bundled_meshes_match_three() {
    let context = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            shadow_map: None,
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
        }],
        ..SetupContext::default()
    };

    let mut material = MeshBasicNodeMaterial::toon(Color::from_hex(0xff8800), None);
    material.side = Side::Double;
    let mesh = build(&material, &context);
    assert_same(
        flow(&mesh.vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_performance_renderbundle/mesh.vertex.wgsl"
        )),
        "the mesh's vertex stage",
    );
    assert_same_lit_fragment(
        &mesh.fragment_wgsl,
        include_str!("fixtures/webgpu_performance_renderbundle/mesh.fragment.wgsl"),
        "the mesh's fragment stage",
    );

    let material = MeshBasicNodeMaterial::toon(Color::from_hex(0xffffff), None);
    let instanced = build(
        &material,
        &SetupContext {
            instance: Some(InstanceEntry::new(10, 2, false, false)),
            ..context
        },
    );
    // The instance matrix, which the normal reads again, in a temp here and
    // written twice there, and its columns by an unsigned index.
    let vertex = |wgsl: &str| fold_read(flow(wgsl), usize::MAX).replace("u ]", " ]");
    assert_same(
        &vertex(&instanced.vertex_wgsl),
        &vertex(include_str!(
            "fixtures/webgpu_performance_renderbundle/instanced.vertex.wgsl"
        )),
        "the instanced mesh's vertex stage",
    );
    assert_same_lit_fragment(
        &instanced.fragment_wgsl,
        include_str!("fixtures/webgpu_performance_renderbundle/instanced.fragment.wgsl"),
        "the instanced mesh's fragment stage",
    );
}
