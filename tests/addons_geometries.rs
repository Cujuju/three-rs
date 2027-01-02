//! `three.js/examples/jsm/geometries` against three.js itself, run under Node
//! by `tools/addons_geometries_reference.mjs`. Each case repeats the script's,
//! in the same order.

mod support;

use serde_json::Value;
use support::oracle::{assert_same, geometry, random_source, random_vector, run};
use three_rs::addons::geometries::convex_geometry;
use three_rs::math::Vector3;

fn convex() -> Value {
    let random = &mut random_source(11);
    [4, 20, 100]
        .map(|n| {
            let points: Vec<Vector3> = (0..n).map(|_| random_vector(random, 2.0)).collect();
            geometry(&convex_geometry(&points))
        })
        .into_iter()
        .collect()
}

#[test]
fn geometry_addons_match_three_js() {
    let expected = run("addons_geometries_reference.mjs");
    let same = |actual: Value, key: &str| assert_same(&actual, &expected[key], key);
    same(convex(), "convex");
}
