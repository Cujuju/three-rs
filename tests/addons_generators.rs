//! `src/addons/generators/` against three.js r188's own generators.
//!
//! Every hash is FNV-1a over the little-endian bytes of the typed array that
//! `examples/jsm/generators/*.js` built under node with the same parameters:
//! `Float32Array`s for the attributes, and the `Uint16Array` or `Uint32Array`
//! three picked for the index.

#[path = "../examples/webgpu_custom_fog_scattering.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog_scattering;

use three_rs::addons::generators::{
    ForestGenerator, ForestGeneratorParameters, TerrainGenerator, TerrainGeneratorParameters,
    TreeGenerator,
};
use three_rs::core::Index;
use three_rs::BufferGeometry;

fn fnv(bytes: impl Iterator<Item = u8>) -> u32 {
    bytes.fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

fn floats(values: &[f32]) -> u32 {
    fnv(values.iter().flat_map(|v| v.to_le_bytes()))
}

fn attribute(geometry: &BufferGeometry, name: &str) -> (usize, u32) {
    let attribute = geometry.get_attribute(name).unwrap();
    (attribute.count(), floats(&attribute.array()))
}

fn index(geometry: &BufferGeometry) -> (usize, u32) {
    match geometry.index.as_ref().unwrap() {
        Index::U16(v) => (v.len(), fnv(v.iter().flat_map(|i| i.to_le_bytes()))),
        Index::U32(v) => (v.len(), fnv(v.iter().flat_map(|i| i.to_le_bytes()))),
    }
}

/// `webgpu_custom_fog`'s terrain and forest: half a million trees on a
/// 512-segment grid.
#[test]
fn the_custom_fog_terrain_and_forest_match_three() {
    let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters {
        size: 900.0,
        segments: 512,
        frequency: 0.0065,
        height_scale: 150.0,
        ..Default::default()
    });
    let group = terrain.build();
    assert_eq!(group.borrow().name, "Terrain");
    let geometry = terrain.geometry.as_ref().unwrap();
    assert_eq!(attribute(geometry, "position"), (263169, 0x949335bc));
    assert_eq!(attribute(geometry, "normal"), (263169, 0x280b8de1));
    assert_eq!(index(geometry), (1572864, 0x9fc5bf01));
    assert_eq!(
        (terrain.min_y, terrain.max_y),
        (-5.297946929931641, 124.21244812011719)
    );
    assert_eq!(terrain.min_height.get(), [terrain.min_y]);
    assert_eq!(terrain.max_height.get(), [terrain.max_y]);
    assert_eq!(terrain.sample_height(12.3, -45.6), 30.637748737711547);
    assert_eq!(terrain.sample_slope(12.3, -45.6), 0.7194926419398143);
    // Past the edge the sample is the edge's.
    assert_eq!(terrain.sample_height(1e4, -1e4), 66.1364517211914);

    let mut forest = ForestGenerator::new(ForestGeneratorParameters {
        cast_shadow: true,
        ..Default::default()
    });
    let group = forest.build(&terrain);
    assert_eq!(group.borrow().name, "Forest");
    let mesh = forest.mesh.as_ref().unwrap().borrow();
    assert!(mesh.cast_shadow && mesh.receive_shadow);
    let instances = mesh.payload.instanced_mesh().unwrap();
    let tree = &instances.mesh.geometry;
    assert_eq!(instances.count, 500_000);
    assert_eq!(floats(instances.instance_matrix.array()), 0xdf52cc8b);
    assert_eq!(attribute(tree, "position"), (12, 0xab167ea7));
    assert_eq!(attribute(tree, "normal"), (12, 0xbbdd0631));
    assert_eq!(attribute(tree, "ao"), (12, 0x7f1ad831));
    assert_eq!(attribute(tree, "cull"), (500_000, 0x80f27705));
    assert_eq!(attribute(tree, "region"), (500_000, 0xaf36de96));
    assert_eq!(index(tree), (60, 0x427e5615));
}

/// The defaults, where the band is too small for the trees asked for: the
/// placement gives up, and the attributes keep their full length.
#[test]
fn the_default_terrain_leaves_part_of_a_forest_unplanted() {
    let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters::default());
    terrain.build();
    let geometry = terrain.geometry.as_ref().unwrap();
    assert_eq!(attribute(geometry, "position"), (37249, 0x9158a7d8));
    assert_eq!(attribute(geometry, "normal"), (37249, 0x1183e7ee));
    assert_eq!(index(geometry), (221184, 0xa2d86cf2));

    let mut forest = ForestGenerator::new(ForestGeneratorParameters {
        count: 2000,
        ..Default::default()
    });
    forest.build(&terrain);
    let mesh = forest.mesh.as_ref().unwrap().borrow();
    assert!(!mesh.cast_shadow && !mesh.receive_shadow);
    let instances = mesh.payload.instanced_mesh().unwrap();
    assert_eq!(instances.count, 17);
    let tree = &instances.mesh.geometry;
    assert_eq!(attribute(tree, "cull"), (2000, 0xf022cb19));
    assert_eq!(attribute(tree, "region"), (2000, 0x5cd720cc));
}

/// Parameters away from the defaults, with the erosion passes off and a
/// subdivided tree, whose shared corners weld by position.
#[test]
fn other_parameters_match_three() {
    let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters {
        seed: 7,
        segments: 64,
        octaves: 3,
        talus_passes: 0,
        talus: 0.5,
        gain: 0.4,
        lacunarity: 2.1,
        ..Default::default()
    });
    terrain.build();
    let geometry = terrain.geometry.as_ref().unwrap();
    assert_eq!(attribute(geometry, "position"), (4225, 0x057bc6e1));
    assert_eq!(attribute(geometry, "normal"), (4225, 0x0e173803));
    assert_eq!(index(geometry), (24576, 0x270acf85));

    let mut forest = ForestGenerator::new(ForestGeneratorParameters {
        seed: 9,
        count: 300,
        detail: 2,
        distortion: 0.2,
        min_slope: 0.8,
        ..Default::default()
    });
    forest.build(&terrain);
    let mesh = forest.mesh.as_ref().unwrap().borrow();
    let instances = mesh.payload.instanced_mesh().unwrap();
    let tree = &instances.mesh.geometry;
    assert_eq!(instances.count, 300);
    assert_eq!(floats(instances.instance_matrix.array()), 0x6de13d26);
    assert_eq!(attribute(tree, "position"), (92, 0x68d08376));
    assert_eq!(attribute(tree, "normal"), (92, 0x923b5175));
    assert_eq!(attribute(tree, "ao"), (92, 0x085df68d));
    assert_eq!(attribute(tree, "cull"), (300, 0x26eb5261));
    assert_eq!(attribute(tree, "region"), (300, 0x2e3771cd));
    assert_eq!(index(tree), (540, 0xc6730d82));
}

#[test]
fn the_default_tree_matches_three() {
    let tree = TreeGenerator::new(None).build();
    let tree = tree.borrow();
    assert_eq!(tree.name, "Tree");
    let geometry = &tree.payload.mesh().unwrap().geometry;
    assert_eq!(attribute(geometry, "position"), (4155, 0x80da6712));
    assert_eq!(attribute(geometry, "normal"), (4155, 0xec8608a4));
    assert_eq!(index(geometry), (18756, 0xa6dafba3));
}

/// `webgpu_custom_fog_scattering`'s ten variants, whose per-level lists are
/// shorter than its five levels.
#[test]
fn the_custom_fog_scattering_trees_match_three() {
    // Vertices, position, normal, indices, index.
    let three = [
        (3296, 0xda4da2fe, 0x87bc6419, 15114, 0xc0d1eee7),
        (3761, 0x841bea37, 0xea2ac220, 17244, 0x7df83ea8),
        (4311, 0xa8430139, 0xf84e774b, 19884, 0x6abf46af),
        (3315, 0xce87531e, 0xa40ee6fd, 15228, 0x3a25132a),
        (3868, 0x8ff5cc77, 0xe6c0c0d0, 17886, 0xaf48e357),
        (4371, 0x07e5a71a, 0x873a67e7, 20244, 0x000d96cb),
        (3445, 0xe5cf7294, 0x8814d1f4, 16008, 0x727a8480),
        (3924, 0xcb990ef8, 0xb8406432, 18222, 0xb2d4597e),
        (4395, 0xa2eb1943, 0x4586fbff, 20388, 0x6229793b),
        (3444, 0x419b8a3d, 0x9e8e9451, 16002, 0xcb2bc295),
    ];
    for (v, (vertices, position, normal, indices, hash)) in three.into_iter().enumerate() {
        let mut generator = TreeGenerator::new(None);
        generator.parameters = webgpu_custom_fog_scattering::tree_parameters(v);
        let geometry = generator.build_geometry();
        assert_eq!(
            attribute(&geometry, "position"),
            (vertices, position),
            "tree {v}"
        );
        assert_eq!(
            attribute(&geometry, "normal"),
            (vertices, normal),
            "tree {v}"
        );
        assert_eq!(index(&geometry), (indices, hash), "tree {v}");
    }
}
