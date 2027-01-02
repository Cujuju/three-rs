//! `three.js/examples/jsm/utils/BufferGeometryUtils` against three.js itself,
//! run under Node by `tools/addons_buffer_geometry_utils_reference.mjs`, and
//! `BufferGeometryUtils.tests.js`. Each case repeats the script's, in the same
//! order.

mod support;

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::{json, Value};
use support::oracle::{assert_same, attribute, geometry, random_source, random_vector, run};
use three_rs::addons::utils::{
    compute_mikktspace_tangents, compute_morphed_attributes, deep_clone_attribute,
    deinterleave_geometry, estimate_bytes_used, interleave_attributes, merge_geometries,
    merge_groups, to_creased_normals, to_triangles_draw_mode, DrawMode,
};
use three_rs::core::{
    BufferAttribute, BufferGeometry, DrawRange, InterleavedBuffer, ObjectRef, TypedArray,
};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Matrix4, Vector3};
use three_rs::objects::{Bone, Group, Mesh, Payload, Skeleton, SkinnedMesh};
use three_rs::Error;

fn boxy() -> BufferGeometry {
    box_geometry(1.0, 2.0, 3.0, 2, 2, 2)
}

fn knot() -> BufferGeometry {
    torus_knot_geometry(1.0, 0.4, 48, 8, 2.0, 3.0)
}

fn sphere(width_segments: usize, height_segments: usize) -> BufferGeometry {
    sphere_geometry(1.0, width_segments, height_segments)
}

fn only(mut geometry: BufferGeometry, names: &[&str]) -> BufferGeometry {
    for name in ["position", "normal", "uv"] {
        if !names.contains(&name) {
            geometry.delete_attribute(name);
        }
    }
    geometry
}

fn terrain(segments: usize, keep: &[&str]) -> BufferGeometry {
    let mut random = random_source(21);
    let mut plane = plane_geometry(4.0, 4.0, segments, segments);
    let position = plane.get_attribute_mut("position").unwrap();
    for i in 0..position.count() {
        position.set_component(i, 2, random() * 0.5);
    }
    only(plane, &[&["position"], keep].concat())
}

fn count(geometry: &BufferGeometry) -> usize {
    geometry.position().expect("a position").count()
}

fn typed_plane() -> BufferGeometry {
    let mut plane = plane_geometry(1.0, 1.0, 1, 1);
    plane.set_attribute(
        "normal",
        BufferAttribute::int8([0, 0, 127].repeat(4), 3, true),
    );
    plane.set_attribute(
        "color",
        BufferAttribute::uint8([255, 128, 0].repeat(4), 3, true),
    );
    plane
}

/// A box whose attributes share one interleaved buffer.
fn interleaved_box() -> BufferGeometry {
    let mut g = boxy();
    let names = ["position", "normal", "uv"];
    let views = interleave_attributes(&names.map(|n| g.get_attribute(n).unwrap())).unwrap();
    for (name, view) in names.iter().zip(views) {
        g.set_attribute(name, view);
    }
    g
}

fn message(error: Error) -> String {
    error.to_string()
}

fn merged() -> Value {
    let merge = |geometries: &[&BufferGeometry], groups| {
        geometry(&merge_geometries(geometries, groups).unwrap())
    };
    let mut relative = boxy();
    relative.morph_targets_relative = true;
    relative.set_morph_attribute("position", vec![relative.position().unwrap().clone()]);
    let merged = merge_geometries(&[&relative, &relative], false).unwrap();
    assert!(merged.morph_targets_relative);
    let bare = only(boxy(), &["position"]);
    json!([
        merge(&[&boxy(), &knot(), &sphere(8, 6)], true),
        merge(
            &[&boxy().to_non_indexed(), &sphere(8, 6).to_non_indexed()],
            true
        ),
        merge(&[&interleaved_box(), &boxy()], false),
        merge(&[&typed_plane(), &typed_plane()], false),
        merge(&[&bare], false),
        geometry(&merged),
    ])
}

fn merge_failures() -> Value {
    let fail = |a: &BufferGeometry, b: &BufferGeometry, groups| {
        message(merge_geometries(&[a, b], groups).unwrap_err())
    };
    let plain = boxy();
    let mut relative = boxy();
    relative.morph_targets_relative = true;
    let mut morphing = boxy();
    morphing.set_morph_attribute("position", vec![plain.position().unwrap().clone()]);
    let mut bytes = boxy();
    let count = count(&bytes);
    bytes.set_attribute(
        "normal",
        BufferAttribute::uint8(vec![0; count * 3], 3, false),
    );
    let mut wide = boxy();
    wide.set_attribute("normal", BufferAttribute::new(vec![0.0; count * 4], 4));
    let mut normalized = boxy();
    normalized.get_attribute_mut("normal").unwrap().normalized = true;
    let empty = BufferGeometry::new();
    json!([
        fail(&plain, &plain.to_non_indexed(), false),
        fail(&only(boxy(), &["position"]), &plain, false),
        fail(&plain, &only(boxy(), &["position"]), false),
        fail(&plain, &relative, false),
        fail(&plain, &morphing, false),
        fail(&morphing, &plain, false),
        fail(&empty, &empty, true),
        fail(&plain, &bytes, false),
        fail(&plain, &wide, false),
        fail(&plain, &normalized, false),
    ])
}

fn grouped() -> Value {
    [boxy(), boxy().to_non_indexed()]
        .into_iter()
        .map(|mut g| {
            for (group, material) in g.groups.iter_mut().zip([2, 0, 1, 0, 2, 1]) {
                group.material_index = material;
            }
            merge_groups(&mut g).unwrap();
            geometry(&g)
        })
        .collect()
}

fn tangents() -> Value {
    [
        (typed_plane(), true),
        (boxy(), true),
        (knot(), false),
        (knot(), true),
        (sphere(8, 6), true),
        (terrain(6, &["normal", "uv"]), true),
    ]
    .into_iter()
    .map(|(mut g, negate)| {
        compute_mikktspace_tangents(&mut g, negate).unwrap();
        geometry(&g)
    })
    .collect()
}

fn interleaved() -> Value {
    const NAMES: [&str; 3] = ["position", "normal", "uv"];
    let source = boxy();
    let views = interleave_attributes(&NAMES.map(|n| source.get_attribute(n).unwrap())).unwrap();

    let bytes = BufferAttribute::from_typed(TypedArray::U8(vec![0; 72]), 3, false);
    let mixed = interleave_attributes(&[source.position().unwrap(), &bytes]).unwrap_err();
    let mixed = mixed.to_string();
    let (_, mixed) = mixed.split_once(": ").expect("the operation comes first");

    let data = views[0].data();
    let buffer: Vec<f64> = (0..data.len()).map(|i| data.get(i)).collect();
    drop(data);
    let layout: Vec<[usize; 3]> = views
        .iter()
        .map(|v| [v.data_buffer().unwrap().stride(), v.offset(), v.item_size])
        .collect();
    let clone = attribute(&deep_clone_attribute(&views[1]));

    let mut g = BufferGeometry::new();
    for (name, view) in NAMES.iter().zip(views) {
        g.set_attribute(name, view);
    }
    let bytes = estimate_bytes_used(&g);
    deinterleave_geometry(&mut g);
    assert!(g.attributes().all(|(_, a)| !a.is_interleaved()));
    json!({
        "buffer": buffer,
        "layout": layout,
        "bytes": bytes,
        "boxBytes": estimate_bytes_used(&source),
        "mixed": mixed,
        "clone": clone,
        "plain": geometry(&g),
    })
}

fn draw_modes() -> Value {
    let strip = |index: Option<&[u32]>, mode| {
        let mut random = random_source(23);
        let points: Vec<Vector3> = (0..9).map(|_| random_vector(&mut random, 2.0)).collect();
        let mut g = BufferGeometry::new();
        g.set_from_points(&points);
        g.add_group(0, 6, 0);
        if let Some(index) = index {
            g.set_index(index);
        }
        to_triangles_draw_mode(&mut g, mode).unwrap();
        geometry(&g)
    };
    let index: Option<&[u32]> = Some(&[0, 2, 4, 6, 8, 1, 3]);
    json!([
        strip(None, DrawMode::TriangleStrip),
        strip(None, DrawMode::TriangleFan),
        strip(index, DrawMode::TriangleStrip),
        strip(index, DrawMode::TriangleFan),
    ])
}

fn set_influences(mesh: &ObjectRef, influences: [f64; 2]) {
    if let Payload::Mesh(mesh) = &mut mesh.borrow_mut().payload {
        mesh.morph_target_influences = influences.to_vec();
    }
}

fn skinned() -> ObjectRef {
    let mut g = boxy();
    let count = count(&g);
    let indices = (0..count * 4).map(|i| (i % 2) as u16).collect();
    let weights = [0.5, 0.25, 0.25, 0.0].repeat(count);
    g.set_attribute(
        "skinIndex",
        BufferAttribute::from_typed(TypedArray::U16(indices), 4, false),
    );
    g.set_attribute("skinWeight", BufferAttribute::new(weights, 4));

    let skin = SkinnedMesh::new(Rc::new(g), None);
    let bones = [Bone::new(), Bone::new()];
    bones[0].add(&bones[1]);
    skin.add(&bones[0]);
    let skeleton = Skeleton::new(bones.to_vec(), Some(vec![Matrix4::identity(); 2]));
    let skeleton = Rc::new(RefCell::new(skeleton));
    SkinnedMesh::bind(&skin, skeleton, Some(Matrix4::identity()));
    bones[0].borrow_mut().position = Vector3::new(0.0, 1.0, 0.0);
    bones[1].borrow_mut().set_rotation(0.0, 0.0, 0.5);
    skin.update_matrix_world(true);
    skin
}

fn morphed() -> Value {
    let mut random = random_source(24);
    let mut morphing = |relative| {
        let mut g = boxy();
        let count = count(&g);
        for name in ["position", "normal"] {
            let targets = (0..2)
                .map(|_| {
                    let values = (0..count * 3).map(|_| (random() - 0.5) as f32).collect();
                    BufferAttribute::new(values, 3)
                })
                .collect();
            g.set_morph_attribute(name, targets);
        }
        g.morph_targets_relative = relative;
        g
    };

    let plain = Mesh::new(Rc::new(boxy().to_non_indexed()), None);
    let relative = Mesh::new(Rc::new(morphing(true)), None);
    set_influences(&relative, [0.75, -0.5]);
    let absolute = Mesh::new(Rc::new(morphing(false)), None);
    set_influences(&absolute, [0.75, -0.5]);

    let mut part = morphing(true);
    part.draw_range = DrawRange {
        start: 6,
        count: Some(60),
    };
    let materials = vec![MeshBasicNodeMaterial::default(); 2];
    let part = Mesh::with_materials(Rc::new(part), materials);
    set_influences(&part, [0.0, 1.0]);

    [plain, relative, absolute, part, skinned()]
        .iter()
        .map(|mesh| {
            let result = compute_morphed_attributes(mesh).unwrap();
            json!([
                attribute(&result.morphed_position_attribute),
                attribute(&result.morphed_normal_attribute.unwrap()),
            ])
        })
        .collect()
}

fn creased() -> Value {
    [
        (boxy(), PI / 3.0, 1e-4),
        (knot(), 0.3, 1e-4),
        (sphere(8, 6), 0.9, 1e-4),
        (terrain(6, &[]), 0.4, 1e-4),
        (terrain(6, &[]), 0.4, 0.5),
    ]
    .iter()
    .map(|(g, angle, tolerance)| geometry(&to_creased_normals(g, *angle, *tolerance).unwrap()))
    .collect()
}

#[test]
fn buffer_geometry_utils_match_three_js() {
    let expected = run("addons_buffer_geometry_utils_reference.mjs");
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(merged(), "merged");
    same(merge_failures(), "mergeFailures");
    same(grouped(), "grouped");
    same(tangents(), "tangents");
    same(interleaved(), "interleaved");
    same(draw_modes(), "drawModes");
    same(morphed(), "morphed");
    same(creased(), "creased");
}

#[test]
fn unusable_geometries_are_errors() {
    fn check<T>(result: Result<T, Error>, what: &str) {
        let Err(Error::InvalidGeometry { .. }) = result else {
            panic!("{what}: no error");
        };
    }

    let mut empty = BufferGeometry::new();
    check(merge_geometries(&[], false), "no geometries");
    check(interleave_attributes(&[]), "no attributes");
    check(to_creased_normals(&empty, 1.0, 1e-4), "no position");
    check(
        to_triangles_draw_mode(&mut empty, DrawMode::TriangleFan),
        "no position",
    );
    check(
        compute_mikktspace_tangents(&mut only(boxy(), &["position"]), true),
        "no normal",
    );
    empty.add_group(0, 3, 0);
    check(merge_groups(&mut empty), "no position");

    let mut out_of_range = boxy();
    out_of_range.set_index(&[0, 1, 1000]);
    let mesh = Mesh::new(Rc::new(out_of_range), None);
    check(compute_morphed_attributes(&mesh), "index out of range");

    let mut short = boxy();
    short.set_morph_attribute("position", vec![BufferAttribute::new(vec![0.0; 3], 3)]);
    let mesh = Mesh::new(Rc::new(short), None);
    set_influences(&mesh, [1.0, 0.0]);
    check(compute_morphed_attributes(&mesh), "short morph target");
    check(compute_morphed_attributes(&Group::new()), "no geometry");
}

/// A group past the end of the index draws what there is.
#[test]
fn a_group_past_the_index_is_cut() {
    let mut g = plane_geometry(1.0, 1.0, 1, 1);
    g.clear_groups();
    g.add_group(3, usize::MAX, 1);
    g.add_group(0, 3, 0);
    merge_groups(&mut g).unwrap();
    let groups: Vec<[usize; 3]> = g
        .groups
        .iter()
        .map(|g| [g.start, g.count, g.material_index])
        .collect();
    assert_eq!(groups, [[0, 3, 0], [3, 3, 1]]);
}

/// A vertex without normals keeps none.
#[test]
fn morphed_attributes_without_normals() {
    let mesh = Mesh::new(Rc::new(only(boxy(), &["position"])), None);
    let result = compute_morphed_attributes(&mesh).unwrap();
    assert!(result.normal_attribute.is_none() && result.morphed_normal_attribute.is_none());
}

// --- `BufferGeometryUtils.tests.js` ------------------------------------------

/// 'rejects inconsistent morph target counts'.
#[test]
fn merge_geometries_rejects_inconsistent_morph_target_counts() {
    for (count1, count2) in [(2, 1), (1, 2), (0, 1), (1, 0)] {
        let [a, b] = [count1, count2].map(|count| {
            let mut g = boxy();
            let position = g.position().unwrap().clone();
            g.set_morph_attribute("position", vec![position; count]);
            g
        });
        assert!(merge_geometries(&[&a, &b], false).is_err());
    }
}

/// 'merges geometries with empty morph target arrays'.
#[test]
fn merge_geometries_drops_empty_morph_targets() {
    let mut g = boxy();
    g.set_morph_attribute("position", Vec::new());
    let merged = merge_geometries(&[&g, &g], false).unwrap();
    assert_eq!(count(&merged), 2 * count(&g));
    assert_eq!(merged.morph_attributes().count(), 0);
}

/// 'deinterleaves attributes and morph attributes'.
#[test]
fn deinterleave_geometry_includes_morph_targets() {
    let buffer = vec![
        0.0f32, 1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 1.0, 0.0, 1.0, 2.0, 0.0,
    ];
    let buffer = Rc::new(InterleavedBuffer::new(buffer, 6));
    let view = |offset| BufferAttribute::interleaved(buffer.clone(), 3, offset, false);
    let mut g = BufferGeometry::new();
    g.set_attribute("position", view(0));
    g.set_morph_attribute("position", vec![view(0), view(3)]);

    deinterleave_geometry(&mut g);

    assert!(!g.position().unwrap().is_interleaved());
    let targets = g.get_morph_attribute("position").unwrap();
    assert!(targets.iter().all(|target| !target.is_interleaved()));
    assert_eq!(*targets[0].array(), [0.0, 1.0, 0.0, 1.0, 1.0, 0.0]);
    assert_eq!(*targets[1].array(), [0.0, 2.0, 0.0, 1.0, 2.0, 0.0]);
}

/// 'keeps instanced interleaved attributes instanced'.
#[test]
fn deinterleave_geometry_keeps_instancing() {
    let buffer = vec![
        0.0f32, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0,
    ];
    let buffer = Rc::new(InterleavedBuffer::new_instanced(buffer, 6, 2));
    let mut g = BufferGeometry::new();
    g.set_attribute(
        "instanceEnd",
        BufferAttribute::interleaved(buffer, 3, 3, false),
    );

    deinterleave_geometry(&mut g);

    let end = g.get_attribute("instanceEnd").unwrap();
    assert!(end.is_instanced() && !end.is_interleaved());
    assert_eq!(end.mesh_per_attribute(), 2);
    assert_eq!(*end.array(), [1.0, 1.0, 1.0, 3.0, 3.0, 3.0]);
}
