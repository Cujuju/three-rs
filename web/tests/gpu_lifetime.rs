//! Browser-only probe driven by tools/web_gpu_lifetime.mjs.
#![cfg(target_arch = "wasm32")]

use std::rc::Rc;
use three_rs::core::{ArrayKind, BufferAttribute, StorageBufferAttribute};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, OrthographicCamera, ReadbackBuffer,
    RenderTarget, Renderer, RendererParameters, Scene, Texture,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub async fn exercise(checkpoint: js_sys::Function) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance.request_adapter(&Default::default()).await.unwrap();
    let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let host = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("host-image"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let vertices = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("host-positions"),
        size: 4 * 3 * std::mem::size_of::<f32>() as u64,
        usage: wgpu::BufferUsages::VERTEX,
        mapped_at_creation: false,
    });
    let check = |phase: &str| {
        checkpoint
            .call1(&JsValue::NULL, &JsValue::from_str(phase))
            .unwrap();
    };
    for _ in 0..3 {
        let mut renderer = Renderer::with_device(
            RendererParameters::default(),
            adapter.clone(),
            device.clone(),
            queue.clone(),
        );
        let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
        camera.node.borrow_mut().position.z = 3.0;
        let scene = Scene::new();
        let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
        geometry.set_attribute(
            "position",
            BufferAttribute::external(vertices.clone(), ArrayKind::F32, 3, 4, false).unwrap(),
        );
        let mut material = MeshBasicNodeMaterial::new();
        material.map = Some(Texture::external(host.clone(), ColorSpace::NoColorSpace));
        let mesh = Mesh::new(Rc::new(geometry), material);
        mesh.borrow_mut().frustum_culled = false;
        scene.add(&mesh);
        for size in [16.0, 32.0, 16.0] {
            renderer.set_size(size, size);
            renderer.render(&scene, &mut camera);
            renderer.read_canvas_pixels_async().await.unwrap();
            check("frame");
        }
        let target = RenderTarget::new(8, 8);
        renderer.init_render_target(&target);
        let held = target.texture().with_gpu(Clone::clone);
        let mut read = ReadbackBuffer::new(16);
        read.name = "held".into();
        let source = StorageBufferAttribute::new(4, 1, ArrayKind::U32);
        renderer
            .read_buffer_into_async(&source, &mut read, 0, None)
            .await
            .unwrap();
        drop((target, renderer, scene, mesh));
        check("held");
        assert_eq!(read.buffer().unwrap().len(), 16);
        drop((read, held));
        check("disposed");
    }
    host.destroy();
    vertices.destroy();
    assert!(errors.pop().await.is_none());
    check("done");
}
