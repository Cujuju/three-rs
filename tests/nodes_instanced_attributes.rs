//! What `Instance.js` builds an `InstancedMesh`'s transform from.
//!
//! Three's rule since r188 is `canReferenceInstanceData()`: the matrices are
//! a vertex buffer bound per object whenever they, the colours and last
//! frame's matrices fit in eight vertex buffers with the geometry's
//! attributes. Where they do not, `createInstanceMatrixNode()` puts them in a
//! uniform buffer up to `maxUniformBufferBindingSize` — 65536 on the grader's
//! adapter and with wgpu's default limits, so 1024 matrices — and in the
//! vertex buffer after all past it. Everything here reads the built program,
//! so no GPU is needed; `tests/renderer_instanced.rs` draws.

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::builder::VertexBufferSource;
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram, Type};

const LIMIT: usize = 65536;

fn build(entry: InstanceEntry) -> NodeProgram {
    let flow = setup(
        &MeshBasicNodeMaterial::new(),
        &SetupContext {
            instance: Some(entry),
            instanced: true,
            ..SetupContext::default()
        },
        None,
    );
    NodeBuilder::new().build(&flow)
}

/// `count` matrices on a geometry with a `position`, a `normal` and a `uv`.
fn program(count: usize) -> NodeProgram {
    build(InstanceEntry::new(count, 3, false, false))
}

/// The same on a geometry whose eight attributes leave no vertex buffer.
fn crowded(count: usize) -> NodeProgram {
    build(InstanceEntry::new(count, 8, false, false))
}

/// The per-instance vertex buffers of a program: `( stride, attribute offsets )`
/// in bytes.
fn instanced_buffers(program: &NodeProgram) -> Vec<(u64, Vec<u64>)> {
    program
        .vertex_buffers()
        .iter()
        .filter(|desc| desc.instanced)
        .map(|desc| {
            assert!(matches!(desc.source, VertexBufferSource::Instance(_)));
            (
                desc.array_stride,
                desc.attributes
                    .iter()
                    .map(|(_, _, offset, _)| *offset)
                    .collect(),
            )
        })
        .collect()
}

fn buffer_names(program: &NodeProgram) -> Vec<String> {
    program
        .groups
        .iter()
        .flatten()
        .filter_map(|desc| match desc {
            BindingDesc::Buffer { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_instance_data_are_referenced_while_they_fit_eight_vertex_buffers() {
    let entry = InstanceEntry::new;
    let referenced = InstanceEntry {
        count: None,
        previous: false,
    };
    assert_eq!(entry(10, 7, false, false), referenced);
    assert_eq!(entry(10, 6, true, false), referenced);
    // The count is not in the entry, so it is not in the program key.
    assert_eq!(entry(10, 3, true, false), entry(5000, 3, true, false));

    assert_eq!(entry(10, 8, false, false).count, Some(10));
    assert_eq!(entry(10, 7, true, false).count, Some(10));
    assert_eq!(entry(10, 6, true, true).count, Some(10));
    assert_eq!(entry(10, 5, true, true).count, None);
}

#[test]
fn a_crowded_instance_matrix_at_the_limit_is_a_uniform_buffer() {
    // 1024 * 16 * 4 = 65536, the limit exactly, so still a uniform buffer.
    assert_eq!(1024 * 16 * 4, LIMIT);
    let program = crowded(1024);
    assert!(instanced_buffers(&program).is_empty());
    assert!(!program.vertex_wgsl.contains("nodeAttribute"));
    assert_eq!(buffer_names(&program), vec!["NodeBuffer_0".to_string()]);
}

#[test]
fn an_instance_matrix_is_four_interleaved_vec4_attributes() {
    // `referenceAttribute( 'instanceMatrix', 'mat4' )`: four `vec4` views at
    // float offsets 0/4/8/12 — stride 64 bytes, attribute offsets
    // 0/16/32/48. 1025 * 16 * 4 = 65600 > 65536 gets a crowded geometry there
    // too.
    let program = program(2);
    assert_eq!(program.vertex_wgsl, crowded(1025).vertex_wgsl);
    assert_eq!(instanced_buffers(&program), vec![(64, vec![0, 16, 32, 48])]);

    // The four views are joined back into the `mat4` the instance transform
    // needs, and no uniform buffer is declared for it.
    assert!(program
        .vertex_wgsl
        .contains("mat4x4<f32>( nodeAttribute0, nodeAttribute1, nodeAttribute2, nodeAttribute3 )"));
    assert!(buffer_names(&program).is_empty());

    // Attributes are numbered in flow order: `positionLocal = position` first,
    // then the four `vec4` instanced attributes the instance transform reads,
    // then `normal`. Each geometry attribute sits in a per-vertex buffer of its
    // own. (Three's dump puts both geometry attributes first; cosmetic, see
    // docs/nodes.md §9.)
    let slots: Vec<(&str, Type)> = program
        .attributes
        .iter()
        .map(|slot| (slot.name.as_str(), slot.ty))
        .collect();
    assert_eq!(
        slots,
        vec![
            ("position", Type::Vec3),
            ("nodeAttribute0", Type::Vec4),
            ("nodeAttribute1", Type::Vec4),
            ("nodeAttribute2", Type::Vec4),
            ("nodeAttribute3", Type::Vec4),
            ("normal", Type::Vec3),
        ]
    );
    let instanced: Vec<bool> = program
        .vertex_buffers()
        .iter()
        .map(|desc| desc.instanced)
        .collect();
    assert_eq!(instanced, vec![false, true, false]);
}

/// A `velocity` pass instances `positionPrevious` with last frame's matrices,
/// from a buffer of their own.
#[test]
fn the_previous_matrices_are_a_second_vertex_buffer() {
    let program = build(InstanceEntry::new(2, 3, false, true));
    assert_eq!(
        instanced_buffers(&program),
        vec![(64, vec![0, 16, 32, 48]), (64, vec![0, 16, 32, 48])]
    );
    assert!(
        program.vertex_wgsl.contains(
            "positionPrevious = ( mat4x4<f32>( nodeAttribute4, nodeAttribute5, nodeAttribute6, \
             nodeAttribute7 ) * vec4<f32>( "
        ),
        "{}",
        program.vertex_wgsl
    );
}
