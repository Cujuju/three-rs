//! Browser-only probe driven by tools/web_gpu_lifetime.mjs.
#![cfg(target_arch = "wasm32")]

use std::rc::Rc;
use three_rs::core::{ArrayKind, BufferAttribute, StorageBufferAttribute};
use three_rs::nodes::tsl::{instanced_array, on_after_object_update, texture, uint};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, OrthographicCamera, ReadbackBuffer,
    RenderTarget, Renderer, RendererParameters, Scene, Texture,
};
use wasm_bindgen::prelude::*;

fn nested_resize(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let sampled = RenderTarget::new(7, 7);
    renderer.init_render_target(&sampled);
    let mut material = MeshBasicNodeMaterial::new();
    let target = sampled.clone();
    // The outer draw has bound the old view but has not yet submitted it.
    material.fragment_node = Some(texture(&sampled.texture()).bypass(on_after_object_update(
        move |renderer| {
            if target.texture().with_gpu(wgpu::Texture::width) == 9 {
                return;
            }
            let previous = renderer.render_target();
            target.set_size(9, 9);
            renderer.set_render_target(Some(target.clone()));
            let mut inner = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
            renderer.render(&Scene::new(), &mut inner);
            renderer.set_render_target(previous);
        },
    )));
    let outer = Scene::new();
    outer.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    renderer.render(&outer, &mut *camera);
    assert_eq!(sampled.texture().with_gpu(wgpu::Texture::width), 9);
    // Keep sampling the replacement until the old view ages out.
    const VIEW_GRACE_FRAMES: usize = 4; // renderer::CACHE_GRACE_FRAMES
    for _ in 0..=VIEW_GRACE_FRAMES {
        renderer.render(&outer, &mut *camera);
    }
}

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
    let make_renderer = || {
        Renderer::with_device(
            RendererParameters::default(),
            adapter.clone(),
            device.clone(),
            queue.clone(),
        )
    };
    for _ in 0..3 {
        let mut renderer = make_renderer();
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
        let mut peer = make_renderer();
        peer.set_size(12.0, 12.0);
        peer.render(&scene, &mut camera);
        nested_resize(&mut peer, &mut camera);
        check("nested");
        let output = instanced_array(1, Type::U32);
        let kernel = ComputeFlow::new(vec![output.element(uint(0)).assign(uint(42))], 1);
        peer.compute(&kernel).unwrap();
        drop(peer);
        renderer.render(&scene, &mut camera);
        renderer.read_canvas_pixels_async().await.unwrap();
        check("frame-after-peer");
        let target = RenderTarget::new(8, 8);
        renderer.init_render_target(&target);
        let held = target.texture().with_gpu(Clone::clone);
        held.destroy();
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
