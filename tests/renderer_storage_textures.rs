//! `StorageArrayTexture` and `Storage3DTexture` on a real device: a kernel
//! stores into every layer (slice), and a sampled draw reads each one back.

use std::rc::Rc;

use three_rs::nodes::tsl::{
    float, instance_index, instanced_array, int, ivec2, storage_texture, storage_texture_3d,
    texture_3d, texture_array, texture_store, texture_store_layer, to_const, uint, uv, vec2_join,
    vec3_join, vec4_join,
};
use three_rs::nodes::{ComputeFlow, NodeRef, StorageAccess, Type};
use three_rs::{
    plane_geometry, Data3DTexture, Mesh, MeshBasicNodeMaterial, MinFilter, OrthographicCamera,
    RenderTarget, Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 4;
const DEPTH: u32 = 3;

/// `( x, y, layer )` of the invocation over a `size² × DEPTH` grid.
fn texel(size: u32) -> [NodeRef; 3] {
    let i = instance_index();
    let size = f64::from(size);
    [
        to_const(None, i.modulo(uint(size as u32))),
        to_const(None, i.div(uint(size as u32)).modulo(uint(size as u32))),
        to_const(None, i.div(uint((size * size) as u32))),
    ]
}

/// `( x / 8, y / 8, ( layer + 1 ) / 8, 1 )`: distinct in every texel.
fn value([x, y, layer]: &[NodeRef; 3]) -> NodeRef {
    vec4_join(vec![
        x.to(Type::F32).div(8.0),
        y.to(Type::F32).div(8.0),
        layer.to(Type::F32).add(1.0).div(8.0),
        float(1.0),
    ])
}

fn expected(x: u32, y: u32, layer: u32) -> [u8; 3] {
    [x, y, layer + 1].map(|v| (f64::from(v) / 8.0 * 255.0).round() as u8)
}

/// Draw `color` over a `size²` target and read its rows back, top down.
fn draw(renderer: &mut Renderer, size: u32, color: NodeRef) -> Vec<u8> {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color);
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();
    let target = RenderTarget::new(size, size);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    renderer.set_render_target(None);
    renderer.read_target_pixels(&target).unwrap().2
}

/// Draw `color` over a `size²` target and compare it with `layer`'s texels.
fn assert_layer(renderer: &mut Renderer, size: u32, color: NodeRef, layer: u32, what: &str) {
    let pixels = draw(renderer, size, color);
    for y in 0..size {
        for x in 0..size {
            let at = ((y * size + x) * 4) as usize;
            let want = expected(x, y, layer);
            assert!(
                (0..3).all(|c| pixels[at + c].abs_diff(want[c]) <= 1),
                "{what}: layer {layer} texel ({x}, {y}) is {:?}, not {want:?}",
                &pixels[at..at + 3]
            );
        }
    }
}

/// `uv()` with `v` measured down the target, so row 0 reads texel row 0.
fn texel_uv() -> NodeRef {
    vec2_join(vec![uv().x(), float(1.0).sub(uv().y())])
}

#[test]
fn a_storage_array_texture_is_stored_and_sampled_by_layer() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let texture = Texture::storage_array(SIZE, SIZE, DEPTH);
    let mut size = SIZE;
    for round in ["first size", "after set_array_size()"] {
        let at = texel(size);
        let store = texture_store_layer(
            &storage_texture(&texture),
            vec2_join(vec![at[0].clone(), at[1].clone()]),
            at[2].clone(),
            value(&at),
        );
        let flow = ComputeFlow::new(vec![store], (size * size * DEPTH) as usize);
        renderer.compute(&flow).unwrap();
        for layer in 0..DEPTH {
            let color = texture_array(&texture, texel_uv(), int(i64::from(layer)));
            assert_layer(&mut renderer, size, color, layer, round);
        }
        size *= 2;
        texture.set_array_size(size, size, DEPTH);
    }
}

/// A 1 x 1 draw reads the last level, which only `mipmapsAutoUpdate` fills.
#[test]
fn the_mip_chain_of_every_layer_follows_mipmaps_auto_update() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    for auto_update in [true, false] {
        let texture = Texture::storage_array(SIZE, SIZE, DEPTH);
        texture.set_min_filter(MinFilter::LinearMipmapLinear);
        texture.set_mipmaps_auto_update(auto_update);
        let [x, y, layer] = texel(SIZE);
        let blue = layer.clone().to(Type::F32).add(1.0).div(8.0);
        let store = texture_store_layer(
            &storage_texture(&texture),
            vec2_join(vec![x, y]),
            layer,
            vec4_join(vec![float(0.0), float(0.0), blue, float(1.0)]),
        );
        let count = (SIZE * SIZE * DEPTH) as usize;
        renderer
            .compute(&ComputeFlow::new(vec![store], count))
            .unwrap();
        for layer in 0..DEPTH {
            let color = texture_array(&texture, uv(), int(i64::from(layer)));
            let pixels = draw(&mut renderer, 1, color);
            let filled = expected(0, 0, layer)[2];
            let want = if auto_update { filled } else { 0 };
            assert!(
                pixels[2].abs_diff(want) <= 1,
                "auto update {auto_update}: layer {layer} is {}, not {want}",
                pixels[2]
            );
        }
    }
}

/// `r32float` is the one format WebGPU guarantees `read_write` storage for.
#[test]
fn a_kernel_loads_the_layer_it_names() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    if !renderer
        .features()
        .contains(wgpu::Features::FLOAT32_FILTERABLE)
    {
        eprintln!("renderer_storage_textures: skipped, no FLOAT32_FILTERABLE");
        return;
    }
    let texture = Texture::storage_array(SIZE, SIZE, DEPTH);
    texture.set_format(wgpu::TextureFormat::R32Float);
    let node = storage_texture(&texture).set_access(StorageAccess::ReadWrite);
    let count = (SIZE * SIZE * DEPTH) as usize;
    let at = texel(SIZE);
    let coord = ivec2(at[0].clone(), at[1].clone());
    let index = instance_index().to(Type::F32);
    let store = texture_store_layer(
        &node,
        coord.clone(),
        at[2].clone(),
        vec4_join(vec![index, float(0.0), float(0.0), float(1.0)]),
    );
    renderer
        .compute(&ComputeFlow::new(vec![store], count))
        .unwrap();

    let out = instanced_array(count, Type::F32);
    let load = node.load_layer(coord, at[2].clone()).x();
    let read = out.element(instance_index()).assign(load);
    renderer
        .compute(&ComputeFlow::new(vec![read], count))
        .unwrap();
    let expected: Vec<f32> = (0..count).map(|i| i as f32).collect();
    assert_eq!(renderer.read_storage_buffer(&out).unwrap(), expected);
}

#[test]
fn a_storage_3d_texture_is_stored_and_sampled_by_slice() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let texture = Data3DTexture::storage(SIZE, SIZE, DEPTH);
    let mut size = SIZE;
    for round in ["first size", "after set_size()"] {
        let at = texel(size);
        let store = texture_store(
            &storage_texture_3d(&texture),
            vec3_join(at.to_vec()),
            value(&at),
        );
        let flow = ComputeFlow::new(vec![store], (size * size * DEPTH) as usize);
        renderer.compute(&flow).unwrap();
        for layer in 0..DEPTH {
            let slice = (f64::from(layer) + 0.5) / f64::from(DEPTH);
            let coord = vec3_join(vec![texel_uv(), float(slice)]);
            let color = texture_3d(&texture, float(0.0)).sample(coord);
            assert_layer(&mut renderer, size, color, layer, round);
        }
        size *= 2;
        texture.set_size(size, size, DEPTH);
    }
}

#[test]
#[should_panic(expected = "needs texture_store_layer()")]
fn storing_into_an_array_without_a_layer_is_refused() {
    let texture = Texture::storage_array(1, 1, 1);
    texture_store(
        &storage_texture(&texture),
        vec2_join(vec![uint(0), uint(0)]),
        float(0.0),
    );
}
