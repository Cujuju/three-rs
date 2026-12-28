//! `three.js/examples/jsm/modifiers`, `GeometryCompressionUtils` and the
//! conversions of `BufferGeometryUtils` against three.js itself, run under
//! Node by `tools/addons_modifiers_reference.mjs`. Each case repeats the
//! script's, in the same order.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use support::oracle::{assert_same, attribute, geometry, random_source, random_vector, run};
use three_rs::addons::buffer_geometry_utils::{
    compute_mikktspace_tangents, compute_morphed_attributes, deep_clone_attribute,
    deinterleave_geometry, estimate_bytes_used, interleave_attributes, to_creased_normals,
    to_triangles_draw_mode, DrawMode, DEFAULT_CREASE_ANGLE,
};
use three_rs::addons::geometry_compression_utils::{
    compress_normals, compress_positions, compress_uvs, NormalEncoding,
};
use three_rs::addons::modifiers::{EdgeSplitModifier, SimplifyModifier, TessellateModifier};
use three_rs::core::{BufferAttribute, BufferGeometry, GpuType, ObjectRef, TypedArray, Usage};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Box3, Matrix4, Vector3};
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

fn short_plane() -> BufferGeometry {
    let mut plane = plane_geometry(1.0, 1.0, 1, 1);
    plane.set_attribute(
        "opacity",
        BufferAttribute::from_typed_instanced(TypedArray::F32(vec![0.75]), 1, false),
    );
    plane
}

fn edge_split() -> Value {
    let bare_box = only(boxy().to_non_indexed(), &["position"]);
    [
        (typed_plane(), 0.5, true),
        (boxy(), 0.5, true),
        (boxy(), 2.0, false),
        (knot(), 0.4, true),
        (knot(), 0.4, false),
        (bare_box, 1.0, true),
        (sphere(8, 6).to_non_indexed(), 0.7, true),
    ]
    .iter()
    .map(|(g, angle, keep)| geometry(&EdgeSplitModifier.modify(g, *angle, *keep).unwrap()))
    .collect()
}

fn simplify() -> Value {
    let cases = [
        // indexed
        (terrain(12, &[]), 100),
        (terrain(12, &["normal"]), 80),
        (terrain(12, &["uv"]), 80),
        (terrain(20, &["normal", "uv"]), 300),
        (boxy(), 20),
        (only(boxy(), &["position"]), 30),
        (knot(), 200),
        (knot(), 420),
        (only(knot(), &["position"]), 300),
        (only(knot(), &["position", "uv"]), 250),
        (sphere(24, 16), 200),
        (only(sphere(24, 16), &["position", "normal"]), 300),
        // welded
        (knot().to_non_indexed(), 200),
        (only(knot().to_non_indexed(), &["position"]), 250),
        (
            only(sphere(24, 16).to_non_indexed(), &["position", "normal"]),
            150,
        ),
        // nothing to remove, and more than there is
        (short_plane(), 0),
        (boxy(), 0),
        (knot(), 100_000),
    ];
    cases
        .iter()
        .map(|(g, count)| geometry(&SimplifyModifier.modify(g, *count).unwrap()))
        .collect()
}

fn tessellate() -> Value {
    let mut colored = boxy();
    let vertices = count(&colored);
    let mut random = random_source(22);
    for (name, size) in [("color", 3), ("uv1", 2)] {
        let values = (0..vertices * size).map(|_| random() as f32).collect();
        colored.set_attribute(name, BufferAttribute::new(values, size));
    }
    [
        (TessellateModifier::new(1.0, 1), typed_plane()),
        (TessellateModifier::default(), boxy()),
        (TessellateModifier::new(0.5, 4), colored),
        (TessellateModifier::new(0.3, 2), only(knot(), &["position"])),
    ]
    .iter()
    .map(|(modifier, g)| geometry(&modifier.modify(g).unwrap()))
    .collect()
}

#[test]
fn interleaving_preserves_double_precision_components() {
    let precise = 1.0 + f64::EPSILON;
    let uv = BufferAttribute::from_typed(TypedArray::F64(vec![precise, 2.0, 3.0, 4.0]), 2, false);
    let weight = BufferAttribute::from_typed(TypedArray::F64(vec![5.0, -precise]), 1, false);
    let views = interleave_attributes(&[&uv, &weight]).unwrap();
    let mut geometry = BufferGeometry::new();
    for (name, view) in ["uv", "weight"].into_iter().zip(views) {
        geometry.set_attribute(name, view);
    }
    deinterleave_geometry(&mut geometry);
    assert_eq!(*geometry.get_attribute("uv").unwrap().data(), *uv.data());
    assert_eq!(
        *geometry.get_attribute("weight").unwrap().data(),
        *weight.data()
    );
    assert_eq!(
        estimate_bytes_used(&geometry),
        6 * std::mem::size_of::<f64>()
    );
}

#[test]
fn compression_preserves_object_bounds() {
    let mut cube = box_geometry(2.0, 2.0, 2.0, 1, 1, 1);
    let sphere = cube.compute_bounding_sphere();
    compress_positions(&mut cube).unwrap();
    compress_uvs(&mut cube).unwrap();
    assert_eq!(cube.compute_bounding_sphere(), sphere);
    let mesh = Mesh::new(Rc::new(cube), None);
    let mut bounds = Box3::default();
    bounds.set_from_object(&mesh, false);
    assert_eq!(bounds.min, Vector3::new(-1.0, -1.0, -1.0));
    assert_eq!(bounds.max, Vector3::new(1.0, 1.0, 1.0));
}

#[test]
fn copying_packed_positions_preserves_bounds_and_upload_metadata() {
    let mut source = boxy();
    let bounds = source.compute_bounding_box();
    compress_positions(&mut source).unwrap();
    let positions = source.get_attribute_mut("position").unwrap();
    positions.name = "packed positions".into();
    positions.usage = Usage::DynamicDraw;
    positions.gpu_type = GpuType::Int;

    let mut copy = BufferAttribute::new(Vec::new(), 3);
    copy.copy(positions);
    assert_eq!(copy.name, positions.name);
    assert_eq!(copy.usage, positions.usage);
    assert_eq!(copy.gpu_type, positions.gpu_type);

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", copy);
    compress_positions(&mut geometry).unwrap();
    assert_eq!(geometry.compute_bounding_box(), bounds);
}

fn compress() -> Value {
    let normals = [
        NormalEncoding::Default,
        NormalEncoding::Oct1Byte,
        NormalEncoding::Oct2Byte,
        NormalEncoding::Angles,
    ]
    .map(|encoding| {
        let mut g = sphere(16, 12);
        compress_normals(&mut g, encoding).unwrap();
        geometry(&g)
    });
    let mut typed = typed_plane();
    compress_normals(&mut typed, NormalEncoding::Oct1Byte).unwrap();
    compress_normals(&mut typed, NormalEncoding::Default).unwrap();
    let mut positions = knot();
    compress_positions(&mut positions).unwrap();
    let bbox = positions.compute_bounding_box().unwrap();
    assert_eq!(positions.clone().compute_bounding_box(), Some(bbox));
    let bounds = positions.bounding_sphere.expect("compressing measures it");
    let uvs = [1.0, 3.0].map(|scale| {
        let mut g = boxy();
        for value in g.get_attribute("uv").unwrap().array_mut().iter_mut() {
            *value *= scale;
        }
        compress_uvs(&mut g).unwrap();
        geometry(&g)
    });
    json!({
        "normals": normals,
        "typed": geometry(&typed),
        "box": [bbox.min.to_array(), bbox.max.to_array()],
        "positions": geometry(&positions),
        "sphere": [bounds.center.x, bounds.center.y, bounds.center.z, bounds.radius],
        "uvs": uvs,
    })
}

fn tangents() -> Value {
    [
        (short_plane(), true),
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
        to_triangles_draw_mode(&mut g, mode);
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

    let part = morphing(true);
    part.set_draw_range(6, 60);
    let materials = vec![MeshBasicNodeMaterial::default(); 2];
    let part = Mesh::with_materials(Rc::new(part), materials);
    set_influences(&part, [0.0, 1.0]);

    [plain, relative, absolute, part, skinned()]
        .iter()
        .map(|mesh| {
            let result = compute_morphed_attributes(mesh).unwrap();
            json!([
                attribute(&result.morphed_position_attribute),
                attribute(&result.morphed_normal_attribute),
            ])
        })
        .collect()
}

fn creased() -> Value {
    [
        (boxy(), DEFAULT_CREASE_ANGLE),
        (knot(), 0.3),
        (sphere(8, 6), 0.9),
        (terrain(6, &[]), 0.4),
    ]
    .iter()
    .map(|(g, angle)| geometry(&to_creased_normals(g, *angle).unwrap()))
    .collect()
}

#[test]
fn modifier_addons_match_three_js() {
    let Some(expected) = run("addons_modifiers_reference.mjs") else {
        return;
    };
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(edge_split(), "edgeSplit");
    same(simplify(), "simplify");
    same(tessellate(), "tessellate");
    same(compress(), "compress");
    same(tangents(), "tangents");
    same(interleaved(), "interleaved");
    same(draw_modes(), "drawModes");
    same(morphed(), "morphed");
    same(creased(), "creased");
}

#[test]
fn unusable_geometries_are_errors() {
    fn check<T>(result: Result<T, Error>, operation: &str) {
        match result {
            Err(Error::InvalidGeometry { operation: o, .. }) => assert!(o.contains(operation)),
            Err(other) => panic!("{operation}: {other}"),
            Ok(_) => panic!("{operation}: no error"),
        }
    }

    let empty = BufferGeometry::new();
    check(
        EdgeSplitModifier.modify(&empty, 1.0, true),
        "EdgeSplitModifier",
    );
    check(SimplifyModifier.modify(&empty, 1), "SimplifyModifier");
    check(
        TessellateModifier::default().modify(&empty),
        "TessellateModifier",
    );
    check(to_creased_normals(&empty, 1.0), "toCreasedNormals");
    check(interleave_attributes(&[]), "interleaveAttributes");

    let mut out_of_range = boxy();
    out_of_range.set_index(&[0, 1, 1000]);
    check(
        EdgeSplitModifier.modify(&out_of_range, 1.0, true),
        "EdgeSplitModifier",
    );
    check(
        SimplifyModifier.modify(&out_of_range, 1),
        "SimplifyModifier",
    );

    let mut bare = only(boxy(), &["position"]);
    check(
        compress_normals(&mut bare, NormalEncoding::Default),
        "compressNormals",
    );
    check(compress_uvs(&mut bare), "compressUvs");
    check(
        compute_mikktspace_tangents(&mut bare, true),
        "computeMikkTSpaceTangents",
    );
    bare.delete_attribute("position");
    bare.index = None;
    check(compress_positions(&mut bare), "compressPositions");
    to_triangles_draw_mode(&mut bare, DrawMode::TriangleFan);
    assert!(bare.index.is_none());

    for target in [
        BufferAttribute::new(vec![0.0; 3], 3),
        BufferAttribute::new(vec![0.0; count(&boxy()) * 2], 2),
    ] {
        let mut geometry = boxy();
        geometry.set_morph_attribute("position", vec![target]);
        let mesh = Mesh::new(Rc::new(geometry), None);
        set_influences(&mesh, [1.0, 0.0]);
        check(
            compute_morphed_attributes(&mesh),
            "computeMorphedAttributes",
        );
    }

    let mut malformed = boxy();
    malformed.set_attribute("normal", BufferAttribute::new(vec![0.0; 6], 2));
    check(
        compress_normals(&mut malformed, NormalEncoding::Default),
        "compressNormals",
    );
    let mesh = Mesh::new(Rc::new(malformed), None);
    check(
        compute_morphed_attributes(&mesh),
        "computeMorphedAttributes",
    );

    let group = Group::new();
    check(
        compute_morphed_attributes(&group),
        "computeMorphedAttributes",
    );
}
