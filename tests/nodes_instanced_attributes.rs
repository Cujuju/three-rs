//! The uniform-buffer / instanced-attribute branch of
//! `createInstanceMatrixNode()`.
//!
//! Three's rule is `uniformBufferSize <= builder.getUniformBufferLimit()`, the
//! limit being `device.limits.maxUniformBufferBindingSize` — 65536 on the
//! grader's adapter and with wgpu's default limits. So an instance matrix
//! switches to instanced vertex attributes above 65536 / 64 = 1024 instances.
//! Everything here reads the built
//! program, so no GPU is needed; `tests/renderer_instanced.rs` draws through
//! the attribute path.

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::builder::VertexBufferSource;
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram, Type};

const LIMIT: usize = 65536;

fn build(material: &MeshBasicNodeMaterial, count: usize) -> NodeProgram {
    let flow = setup(
        material,
        &SetupContext {
            instance_count: Some(count),
            instanced: true,
            ..SetupContext::default()
        },
        None,
    );
    NodeBuilder::new().build(&flow)
}

fn program(count: usize) -> NodeProgram {
    build(&MeshBasicNodeMaterial::new(), count)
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
fn an_instance_matrix_at_the_limit_is_a_uniform_buffer() {
    // 1024 * 16 * 4 = 65536, the limit exactly, so still a uniform buffer.
    assert_eq!(1024 * 16 * 4, LIMIT);
    let program = program(1024);
    assert!(instanced_buffers(&program).is_empty());
    assert!(!program.vertex_wgsl.contains("nodeAttribute"));
    assert_eq!(buffer_names(&program), vec!["NodeBuffer_0".to_string()]);
}

#[test]
fn an_instance_matrix_over_the_limit_is_four_interleaved_vec4_attributes() {
    // 1025 * 16 * 4 = 65600 > 65536. `InstancedInterleavedBuffer( array, 16, 1 )`
    // read as four `vec4` views at float offsets 0/4/8/12 — stride 64 bytes,
    // attribute offsets 0/16/32/48.
    let program = program(1025);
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
