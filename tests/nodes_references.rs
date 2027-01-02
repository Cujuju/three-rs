//! `reference()`, `referenceBuffer()` and `rendererReference()` against
//! three.js' own WGSL, and the values they write.
//!
//! Every probe is one material of `tests/fixtures/nodes_references/
//! probe.html`; `<probe>.wgsl` is three's fragment shader for it. [`canonical`]
//! removes what differs between the two builders: numbering, and `let` against
//! `var` for a shared value (`docs/nodes.md` §8).
//!
//! No GPU: `renderer_references.rs` draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::reference::RendererProperty;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram, NodeRef, Type};
use three_rs::renderer::UniformContext;

/// The program of a material whose `fragmentNode` is `node`.
fn program(node: NodeRef) -> NodeProgram {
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
    program
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/nodes_references/{name}.wgsl",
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

fn assert_probe(name: &str, node: NodeRef) -> NodeProgram {
    let program = program(node);
    let (ours, theirs) = (&program.fragment_wgsl, fixture(name));
    assert_eq!(
        body(ours),
        body(&theirs),
        "{name}: main differs\n--- port ---\n{ours}"
    );
    assert_eq!(arrays(ours), arrays(&theirs), "{name}: arrays differ");
    program
}

fn x() -> NodeRef {
    uv().x()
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

/// `vec4( uv(), 0, 1 )`.
fn uv4() -> NodeRef {
    from_vec2(uv())
}

fn settings() -> serde_json::Value {
    serde_json::json!({
        "level": 0.5,
        "tint": { "r": 0.25, "g": 0.5, "b": 0.75 },
        "nested": { "offset": { "x": 1, "y": 2 } },
        "weights": [1, 2, 3],
        "matrices": vec![vec![0.0; 16]; 2],
    })
}

/// What `ctx` writes into the block `program`'s unnamed uniforms are in.
fn uniforms(program: &NodeProgram, ctx: &UniformContext) -> Vec<f32> {
    let bytes = program
        .groups
        .iter()
        .flatten()
        .find_map(|binding| match binding {
            BindingDesc::Uniforms { members, size, .. }
                if members.iter().any(|m| m.name.starts_with("nodeUniform")) =>
            {
                Some(ctx.bytes(members, *size))
            }
            _ => None,
        })
        .expect("no uniform block");
    bytemuck::cast_slice(&bytes).to_vec()
}

#[test]
fn the_drawn_object() {
    let mesh = three_rs::Mesh::new(
        Rc::new(three_rs::geometries::box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    {
        let mut object = mesh.borrow_mut();
        object.position.set(1.0, 2.0, 3.0);
        object.render_order = 4.0;
        object.user_data.insert("level".into(), 0.5.into());
    }
    let object = mesh.borrow();
    let ctx = UniformContext {
        object: Some(&*object),
        ..UniformContext::default()
    };
    let program = assert_probe(
        "reference_object",
        vec4_of(&[
            reference("position", Type::Vec3),
            reference("renderOrder", Type::F32),
        ]),
    );
    assert_eq!(uniforms(&program, &ctx)[..4], [1.0, 2.0, 3.0, 4.0]);
    let program = assert_probe(
        "reference_path",
        vec4_of(&[
            reference("position.x", Type::F32),
            reference("userData.level", Type::F32),
            float(0.0),
            float(1.0),
        ]),
    );
    assert_eq!(uniforms(&program, &ctx)[..2], [1.0, 0.5]);

    let node = vec4_of(&[
        reference("nope", Type::Vec3),
        reference("position.x", Type::F32),
    ]);
    assert_eq!(
        uniforms(&crate::program(node), &ctx)[..4],
        [0.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn an_object_of_the_application() {
    let settings = Rc::new(RefCell::new(settings()));
    let program = assert_probe(
        "reference_explicit",
        vec4_of(&[
            reference_of("tint", Type::Vec3, settings.clone()),
            reference_of("level", Type::F32, settings.clone()).mul(2.0),
        ]),
    );
    let ctx = UniformContext::default();
    assert_eq!(uniforms(&program, &ctx)[..4], [0.25, 0.5, 0.75, 0.5]);
    settings.borrow_mut()["level"] = 0.875.into();
    assert_eq!(uniforms(&program, &ctx)[3], 0.875);

    assert_probe(
        "reference_nested",
        from_vec2(reference_of("nested.offset", Type::Vec2, settings.clone())),
    );
    assert_probe(
        "reference_array",
        from_float(reference_array("weights", Type::F32, settings.clone()).element_node(index())),
    );
    assert_probe(
        "reference_buffer",
        reference_buffer_of("matrices", Type::Mat4, 2, settings.clone())
            .element_node(index())
            .mul(uv4()),
    );
    let level = reference_of("level", Type::F32, settings);
    assert_probe(
        "reference_shared",
        vec4_of(&[level.clone(), level.clone(), level.mul(2.0), float(1.0)]),
    );
}

/// A `mat3` uniform's columns are `vec4`s in the block.
#[test]
fn a_mat3_is_padded() {
    let columns: Vec<f64> = (1..=9).map(f64::from).collect();
    let owner = serde_json::json!({ "basis": columns });
    let node = vec4_of(&[
        reference_of("basis", Type::Mat3, owner).mul(vec3(1.0, 1.0, 1.0)),
        float(1.0),
    ]);
    assert_eq!(
        uniforms(&program(node), &UniformContext::default())[..11],
        [1.0, 2.0, 3.0, 0.0, 4.0, 5.0, 6.0, 0.0, 7.0, 8.0, 9.0]
    );
}

#[test]
#[should_panic(expected = "finds no F32 array")]
fn an_array_needs_a_length() {
    reference_array("missing", Type::F32, settings());
}

#[test]
fn the_renderer() {
    assert_probe(
        "renderer_reference",
        from_float(renderer_reference(RendererProperty::ToneMappingExposure)),
    );
}
