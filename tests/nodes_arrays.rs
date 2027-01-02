//! `array()`, `uniformArray()` and `SetNode` against three.js' own WGSL.
//!
//! Every probe is one material of `tests/fixtures/nodes_arrays/probe.html`;
//! `<probe>.wgsl` is three's fragment shader for it. [`canonical`] removes what
//! differs between the two builders: numbering, and `let` against `var` for a
//! shared value (`docs/nodes.md` §8).
//!
//! No GPU: this reads the generated WGSL. `renderer_uniform_arrays.rs` draws.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{NodeBuilder, NodeRef, Type};

/// The fragment shader of a material whose `fragmentNode` is `node`.
fn fragment(node: NodeRef) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    for wgsl in [&program.vertex_wgsl, &program.fragment_wgsl] {
        let module = wgpu::naga::front::wgsl::parse_str(wgsl)
            .unwrap_or_else(|e| panic!("{}\n{wgsl}", e.emit_to_string(wgsl)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}\n{wgsl}"));
    }
    program.fragment_wgsl
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/nodes_arrays/{name}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Numbers every generated name by first appearance and drops `let` and
/// whitespace.
fn canonical(wgsl: &str) -> String {
    const FAMILIES: [(&str, &str); 4] = [
        ("nodeConst", "temp"),
        ("nodeVarying", "varying"),
        ("nodeVar", "temp"),
        ("nodeUniform", "uniform"),
    ];
    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut rename = |word: &str| {
        let family = FAMILIES.iter().find(|(prefix, _)| {
            word.strip_prefix(prefix)
                .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        });
        let Some((_, family)) = family else {
            return word.to_string();
        };
        names
            .entry(word.to_string())
            .or_insert_with(|| {
                let count = counts.entry(family).or_insert(0);
                *count += 1;
                format!("{family}{count}")
            })
            .clone()
    };
    let mut out = String::new();
    let mut word = String::new();
    for c in wgsl.chars().chain([' ']) {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(&rename(&std::mem::take(&mut word)));
        out.push(c);
    }
    out.split_whitespace()
        .filter(|token| *token != "let")
        .collect::<Vec<_>>()
        .join(" ")
}

/// The statements of `main`, canonical.
fn body(wgsl: &str) -> String {
    let start = wgsl.find("// flow").expect("no // flow");
    let end = start + wgsl[start..].find("return output;").expect("no return");
    let statements: Vec<_> = wgsl[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    canonical(&statements.join("\n"))
}

/// What the uniform blocks' `value` arrays are declared as.
fn arrays(wgsl: &str) -> Vec<&str> {
    wgsl.lines()
        .filter_map(|line| line.trim().strip_prefix("value : "))
        .map(|ty| ty.trim_end_matches(','))
        .collect()
}

fn assert_probe(name: &str, node: NodeRef) {
    let (ours, theirs) = (fragment(node), fixture(name));
    assert_eq!(
        body(&ours),
        body(&theirs),
        "{name}: main differs\n--- port ---\n{ours}"
    );
    assert_eq!(arrays(&ours), arrays(&theirs), "{name}: arrays differ");
}

fn x() -> NodeRef {
    uv().x()
}

fn y() -> NodeRef {
    uv().y()
}

fn index() -> NodeRef {
    x().mul(2.0).to_int()
}

fn vec4_of(parts: &[NodeRef]) -> NodeRef {
    vec4_join(parts.to_vec())
}

/// `vec4( value, 0, 0, 1 )`.
fn from_float(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(0.0), float(0.0), float(1.0)])
}

/// `vec4( value, 0, 1 )`.
fn from_vec2(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(0.0), float(1.0)])
}

/// `vec4( value, 1 )`.
fn from_vec3(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(1.0)])
}

/// `vec4( uv(), 0, 1 )`.
fn uv4() -> NodeRef {
    from_vec2(uv())
}

/// `vec3( uv(), 1 )`.
fn uv3() -> NodeRef {
    vec3_join(vec![uv(), float(1.0)])
}

/// `count` identity matrices of `size` columns, by column.
fn identities(size: usize, count: usize) -> Vec<f64> {
    (0..count * size * size)
        .map(|i| f64::from(u8::from((i % (size * size)).is_multiple_of(size + 1))))
        .collect()
}

#[test]
fn uniform_arrays() {
    let element = |ty, values: &[f64]| uniform_array(ty, values.to_vec()).element_node(index());
    assert_probe(
        "uniform_array_float",
        from_float(element(Type::F32, &[1.0, 2.0, 3.0])),
    );
    assert_probe(
        "uniform_array_int",
        from_float(element(Type::I32, &[1.0, -2.0, 3.0]).to_float()),
    );
    assert_probe(
        "uniform_array_uint",
        from_float(element(Type::U32, &[1.0, 2.0, 3.0]).to_float()),
    );
    assert_probe(
        "uniform_array_vec2",
        from_vec2(element(Type::Vec2, &[1.0, 2.0, 3.0, 4.0])),
    );
    assert_probe(
        "uniform_array_vec4",
        element(Type::Vec4, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]),
    );
    assert_probe(
        "uniform_array_color",
        from_vec3(element(Type::Vec3, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
    );
    assert_probe(
        "uniform_array_ivec2",
        from_vec2(element(Type::IVec2, &[1.0, 2.0, 3.0, 4.0]).to_vec2()),
    );
    assert_probe(
        "uniform_array_uvec3",
        from_vec3(element(Type::UVec3, &[1.0, 2.0, 3.0]).to_vec3()),
    );
    assert_probe(
        "uniform_array_mat2",
        from_vec2(element(Type::Mat2, &identities(2, 2)).mul(uv())),
    );
    assert_probe(
        "uniform_array_mat3",
        from_vec3(element(Type::Mat3, &identities(3, 2)).mul(uv3())),
    );
    assert_probe(
        "uniform_array_mat4",
        element(Type::Mat4, &identities(4, 2)).mul(uv4()),
    );
}

#[test]
fn array_nodes() {
    assert_probe(
        "array_nodes",
        from_float(array(vec![x(), y(), float(0.5)]).element_node(index())),
    );
    assert_probe(
        "array_vectors",
        from_vec3(array(vec![uv3(), vec3(1.0, 2.0, 3.0)]).element_node(index())),
    );
    let values = array(vec![x(), y()]);
    assert_probe(
        "array_shared",
        vec4_of(&[
            values.element(0),
            values.element(1),
            values.element_node(index()),
            float(1.0),
        ]),
    );
    assert_probe(
        "array_empty",
        from_vec3(array_of_type(Type::Vec3, 4).element_node(index())),
    );
    assert_probe(
        "array_splat",
        from_float(x().to_array(3).element_node(index())),
    );
    assert_probe(
        "array_mixed",
        from_float(array(vec![x(), int(2)]).element_node(index())),
    );
}

#[test]
fn set_nodes() {
    assert_probe("set_x", uv4().set_x(y()));
    assert_probe("set_xy", uv4().set("xy", vec2(1.0, 2.0)));
    assert_probe("set_yz", uv4().set("yz", x()));
    assert_probe("set_zy_sorted", uv4().set("zy", vec2(1.0, 2.0)));
    assert_probe("set_xz", uv4().set("xz", vec2(3.0, 4.0)));
    assert_probe("set_int_target", uv4().set_w(int(1)));
    let value = uv4().set_z(0.5);
    assert_probe("set_shared", value.clone().add(value));
}

#[test]
#[should_panic(expected = "runs past the end")]
fn set_past_the_end() {
    uv().set("yz", 1.0);
}
