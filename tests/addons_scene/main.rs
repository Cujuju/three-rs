//! The scene addons against three.js' own: `tools/scene_addons_reference.mjs`
//! runs the originals under node, and each test here builds the same scene
//! and compares every number.

mod building;
mod objects;
mod optimizing;

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;
use three_rs::math::ColorSpace;
use three_rs::{BufferGeometry, ObjectRef};

/// Relative room for values that must match to the bit: JSON parsing may be
/// one `f64` ulp out.
const EXACT: f64 = 1e-15;
/// Room for `f64` trigonometry, whose last bits differ between libraries.
const F64: f64 = 1e-12;
/// Room for the same, rounded to `f32`: two ulps.
const F32: f64 = 2.4e-7;

/// What three.js built for `case`, or `None` without a checkout or node.
fn reference(case: &str) -> Option<&'static Value> {
    static REFERENCE: OnceLock<Option<Value>> = OnceLock::new();
    REFERENCE.get_or_init(run_reference).as_ref().map(|data| {
        data.get(case)
            .unwrap_or_else(|| panic!("the reference has no {case}"))
    })
}

fn run_reference() -> Option<Value> {
    let on_ci = std::env::var_os("CI").is_some();
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/utils/SceneUtils.js").is_file() {
        assert!(!on_ci, "missing three.js at {}", three.display());
        eprintln!("skipped the scene addons oracle: set THREE_JS_DIR");
        return None;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/scene_addons_reference.mjs");
    let output = match Command::new("node").arg(script).arg(three).output() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !on_ci => {
            eprintln!("skipped the scene addons oracle: install Node");
            return None;
        }
        output => output.expect("node runs"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(serde_json::from_slice(&output.stdout).expect("the reference prints JSON"))
}

/// The numbers in `value`, however deeply nested.
fn numbers(value: &Value) -> Vec<f64> {
    match value {
        Value::Array(values) => values.iter().flat_map(numbers).collect(),
        value => vec![value.as_f64().expect("a number")],
    }
}

fn assert_close(
    label: &str,
    actual: impl IntoIterator<Item = f64>,
    expected: &Value,
    tolerance: f64,
) {
    let actual: Vec<f64> = actual.into_iter().collect();
    let expected = numbers(expected);
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            (a - e).abs() <= tolerance * e.abs().max(1.0),
            "{label}[{i}]: {a}, three.js has {e}"
        );
    }
}

/// Compares every attribute, and that there are no others.
fn assert_attributes(label: &str, actual: &BufferGeometry, expected: &Value, tolerance: f64) {
    let expected = expected.as_object().expect("attributes by name");
    let mut names: Vec<&str> = actual.attributes().map(|(name, _)| name).collect();
    names.sort_unstable();
    let mut expected_names: Vec<&str> = expected.keys().map(String::as_str).collect();
    expected_names.sort_unstable();
    assert_eq!(names, expected_names, "{label}: attributes");
    for (name, attribute) in actual.attributes() {
        let data = attribute.data();
        let values = (0..data.len()).map(|i| data.get(i));
        assert_close(
            &format!("{label}.{name}"),
            values,
            &expected[name],
            tolerance,
        );
    }
}

/// Compares the reference's `tree( root )`: types, names, child counts, world
/// matrices and material colours, parents first.
fn assert_tree(label: &str, root: &ObjectRef, expected: &Value) {
    let expected = expected.as_array().expect("a list of nodes");
    let mut nodes = Vec::new();
    root.traverse(&mut |node| nodes.push(node.clone()));
    assert_eq!(nodes.len(), expected.len(), "{label}: node count");
    for (i, (node, expected)) in nodes.iter().zip(expected).enumerate() {
        let label = format!("{label}, node {i}");
        let node = node.borrow();
        // three.js leaves these subclasses' `type` as `Mesh`.
        let object_type = match node.object_type {
            "BatchedMesh" | "InstancedMesh" => "Mesh",
            object_type => object_type,
        };
        assert_eq!(object_type, expected["type"], "{label}: type");
        assert_eq!(node.name, expected["name"], "{label}: name");
        assert_eq!(
            node.children.len() as u64,
            expected["children"],
            "{label}: children"
        );
        let color = node
            .material()
            .map(|material| material.color.get_hex(ColorSpace::Srgb));
        assert_eq!(
            color.map(u64::from),
            expected["color"].as_u64(),
            "{label}: colour"
        );
        assert_close(
            &label,
            node.matrix_world.elements,
            &expected["matrixWorld"],
            F64,
        );
    }
}
