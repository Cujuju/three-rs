//! A storage texture's mip levels on a real device: one kernel writes level
//! 0, the next reads it through a read-only storage binding while it writes
//! level 1, and a third samples both levels back. `VXGIVolume.js` builds its
//! opacity and radiance chains this way, in `rgba8unorm` and `rgba16float`.
//!
//! Also a buffer that is atomic in one kernel and `read-only-storage` in the
//! next, which is how its voxel occupancy goes from the voxelization to the
//! resolve.

use three_rs::nodes::tsl::{
    atomic_or, float, instance_index, instanced_array, storage_texture_3d, texture_3d_sampled,
    texture_store, uint, uvec3, vec4, vec4_join,
};
use three_rs::nodes::{ComputeFlow, StorageAccess, Type};
use three_rs::textures::Data3DTexture;
use three_rs::{Renderer, RendererParameters};

fn renderer() -> Renderer {
    Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device")
}

fn a_level_is_reduced_into_the_next(format: wgpu::TextureFormat) {
    let mut renderer = renderer();
    let volume = Data3DTexture::storage(4, 4, 4);
    volume.set_format(format);
    volume.set_generate_mipmaps(true);
    assert_eq!(volume.mip_level_count(), 3);

    let cell = |size: u32| {
        uvec3(
            instance_index().modulo(uint(size)),
            instance_index().div(uint(size)).modulo(uint(size)),
            instance_index().div(uint(size * size)),
        )
    };

    let base = storage_texture_3d(&volume).set_access(StorageAccess::WriteOnly);
    let write = ComputeFlow::new(
        vec![texture_store(
            &base,
            cell(4),
            vec4_join(vec![
                cell(4).x().to(Type::F32).div(4.0),
                float(0.0),
                float(0.0),
                float(1.0),
            ]),
        )],
        64,
    );
    let source = storage_texture_3d(&volume)
        .set_access(StorageAccess::ReadOnly)
        .set_mip_level(0);
    let target = storage_texture_3d(&volume)
        .set_access(StorageAccess::WriteOnly)
        .set_mip_level(1);
    let reduce = ComputeFlow::new(
        vec![texture_store(
            &target,
            cell(2),
            source
                .load(cell(2).mul(uint(2)))
                .add(vec4(0.0, 0.5, 0.0, 0.0)),
        )],
        8,
    );
    let read = instanced_array(8, Type::Vec4);
    let sampled = texture_3d_sampled(&volume);
    let sample = ComputeFlow::new(
        vec![read
            .element(instance_index())
            .assign(sampled.sample_level(cell(2).to(Type::Vec3).add(0.5).div(2.0), float(1.0)))],
        8,
    );
    for flow in [&write, &reduce, &sample] {
        renderer.compute(flow).unwrap();
    }
    let values = renderer.read_storage_buffer(&read).unwrap();
    for (i, texel) in values.chunks(4).enumerate() {
        let want = [if i % 2 == 0 { 0.0 } else { 0.5 }, 0.5, 0.0, 1.0];
        for (got, want) in texel.iter().zip(want) {
            assert!((got - want).abs() < 0.01, "{format:?} cell {i}: {texel:?}");
        }
    }
}

#[test]
fn an_rgba8unorm_level_is_reduced_into_the_next() {
    a_level_is_reduced_into_the_next(wgpu::TextureFormat::Rgba8Unorm);
}

#[test]
fn an_rgba16float_level_is_reduced_into_the_next() {
    a_level_is_reduced_into_the_next(wgpu::TextureFormat::Rgba16Float);
}

#[test]
fn an_atomic_buffer_is_read_only_in_the_next_kernel() {
    let mut renderer = renderer();
    let bits = instanced_array(4, Type::U32);
    let atomic = bits.to_atomic();
    let set = ComputeFlow::new(
        vec![atomic_or(
            atomic.element(instance_index().modulo(uint(4))),
            uint(1).shift_left(instance_index().div(uint(4))),
        )],
        16,
    );
    let copy = instanced_array(4, Type::U32);
    let read_only = bits.to_read_only();
    let read = ComputeFlow::new(
        vec![copy
            .element(instance_index())
            .assign(read_only.element(instance_index()))],
        4,
    );
    renderer.compute(&set).unwrap();
    renderer.compute(&read).unwrap();
    assert_eq!(renderer.read_storage_buffer_u32(&copy).unwrap(), [15; 4]);
}
