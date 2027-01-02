//! `bufferAttribute()` and its forms against three.js' own WGSL and vertex
//! buffer layouts.
//!
//! Every probe is one material of `tests/fixtures/nodes_buffer_attributes/probe.html`;
//! `<probe>.wgsl` is three's fragment shader for it. [`canonical`] removes what
//! differs between the two builders: numbering, and `let` against `var` for a
//! shared value (`docs/nodes.md` §8).
//!
//! No GPU: this reads the generated WGSL. `renderer_buffer_attributes.rs` draws.

use std::collections::HashMap;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, InterleavedBuffer};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::builder::VertexBufferSource;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{NodeBuilder, NodeProgram, NodeRef};
use wgpu::VertexFormat as F;

/// A material whose `fragmentNode` is `node`.
fn build(node: NodeRef) -> NodeProgram {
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
        "{}/tests/fixtures/nodes_buffer_attributes/{name}.wgsl",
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

/// Stride, whether it steps per instance, and each attribute's offset and
/// format, of the vertex buffers `bufferAttribute()` nodes bind.
type Layout = (u64, bool, Vec<(u64, F)>);

fn layouts(program: &NodeProgram) -> Vec<Layout> {
    program
        .vertex_buffers()
        .into_iter()
        .filter(|desc| matches!(desc.source, VertexBufferSource::Instance(_)))
        .map(|desc| {
            let attributes = desc.attributes.iter().map(|a| (a.2, a.3)).collect();
            (desc.array_stride, desc.instanced, attributes)
        })
        .collect()
}

/// `expected` is the layout in the pipeline three made for the probe.
fn assert_probe(name: &str, node: NodeRef, expected: Layout) {
    let program = build(node);
    let ours = &program.fragment_wgsl;
    assert_eq!(body(ours), body(&fixture(name)), "{name}:\n{ours}");
    assert_eq!(layouts(&program), [expected], "{name}");
}

fn floats(count: usize, item_size: usize) -> Rc<BufferAttribute> {
    Rc::new(BufferAttribute::new(
        vec![0.0; count * item_size],
        item_size,
    ))
}

#[test]
fn vectors_and_scalars() {
    assert_probe(
        "buffer_attribute",
        vec4_join(vec![buffer_attribute(&floats(4, 3)), float(1.0)]),
        (12, false, vec![(0, F::Float32x3)]),
    );
    let bytes = Rc::new(BufferAttribute::uint8(vec![0; 16], 4, true));
    assert_probe(
        "buffer_attribute_object",
        vec4_join(vec![buffer_attribute(&bytes).xyz(), float(1.0)]),
        (4, false, vec![(0, F::Unorm8x4)]),
    );
    let ints = Rc::new(BufferAttribute::int32(vec![0; 4], 1, false));
    let value = buffer_attribute(&ints).to_float();
    assert_probe(
        "buffer_attribute_int",
        vec4_join(vec![value, float(0.0), float(0.0), float(1.0)]),
        (4, false, vec![(0, F::Sint32)]),
    );
    let value = dynamic_buffer_attribute(&floats(4, 2));
    assert_probe(
        "dynamic_buffer_attribute",
        vec4_join(vec![value, float(0.0), float(1.0)]),
        (8, false, vec![(0, F::Float32x2)]),
    );
    let instanced = Rc::new(BufferAttribute::new_instanced(vec![0.0; 3], 3));
    assert_probe(
        "instanced_buffer_attribute",
        vec4_join(vec![buffer_attribute(&instanced), float(0.5)]),
        (12, true, vec![(0, F::Float32x3)]),
    );
}

/// Two views of one interleaved buffer bind it once.
#[test]
fn views_share_a_buffer() {
    let data = Rc::new(InterleavedBuffer::new(vec![0.0f32; 20], 5));
    let view = |offset| {
        let view = BufferAttribute::interleaved(data.clone(), 2, offset, false);
        buffer_attribute(&Rc::new(view))
    };
    assert_probe(
        "buffer_attribute_views",
        vec4_join(vec![view(0), view(3)]),
        (20, false, vec![(0, F::Float32x2), (12, F::Float32x2)]),
    );
}

/// Three's layouts here step per vertex: see
/// `instanced_dynamic_buffer_attribute()`.
#[test]
fn matrices() {
    let mat3 = instanced_dynamic_buffer_attribute(&floats(1, 9));
    let uv3 = vec3_join(vec![uv(), float(1.0)]);
    assert_probe(
        "instanced_dynamic_mat3",
        vec4_join(vec![mat3.mul(uv3), float(1.0)]),
        (36, true, [0, 12, 24].map(|at| (at, F::Float32x3)).to_vec()),
    );
    let mat4 = instanced_dynamic_buffer_attribute(&floats(1, 16));
    let uv4 = vec4_join(vec![uv(), float(0.0), float(1.0)]);
    assert_probe(
        "instanced_dynamic_mat4",
        mat4.mul(uv4),
        (
            64,
            true,
            [0, 16, 32, 48].map(|at| (at, F::Float32x4)).to_vec(),
        ),
    );
}

#[test]
#[should_panic(expected = "no type for an item size of 5")]
fn an_item_size_with_no_type_is_refused() {
    buffer_attribute(&floats(1, 5));
}
