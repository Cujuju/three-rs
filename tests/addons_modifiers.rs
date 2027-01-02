//! `three.js/examples/jsm/modifiers` against three.js itself, run under Node
//! by `tools/addons_modifiers_reference.mjs`. Each case repeats the script's,
//! in the same order. `SimplifyModifier` is compared with the meshoptimizer
//! build three.js vendors.

mod support;

use serde_json::Value;
use support::oracle::{assert_same, geometry, random_source, run};
use three_rs::addons::modifiers::{EdgeSplitModifier, SimplifyModifier, TessellateModifier};
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry};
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
        (typed_plane(), 0),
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
fn modifier_addons_match_three_js() {
    let expected = run("addons_modifiers_reference.mjs");
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(edge_split(), "edgeSplit");
    same(simplify(), "simplify");
    same(tessellate(), "tessellate");
}

#[test]
fn unusable_geometries_are_errors() {
    let mut out_of_range = boxy();
    out_of_range.set_index(&[0, 1, 1000]);
    let mut partial = boxy();
    partial.set_index(&[0, 1]);
    let empty = BufferGeometry::new();
    for (result, what) in [
        (EdgeSplitModifier.modify(&empty, 1.0, true), "empty"),
        (SimplifyModifier.modify(&empty, 1), "empty"),
        (TessellateModifier::default().modify(&empty), "empty"),
        (EdgeSplitModifier.modify(&out_of_range, 1.0, true), "index"),
        (SimplifyModifier.modify(&out_of_range, 1), "index"),
        (SimplifyModifier.modify(&partial, 1), "half a triangle"),
    ] {
        assert!(
            matches!(result, Err(Error::InvalidGeometry { .. })),
            "{what}"
        );
    }
}
