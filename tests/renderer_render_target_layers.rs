//! `renderer.setRenderTarget( target, layer )` for an array target
//! (`new RenderTarget( w, h, { depth } )`) and a `RenderTarget3D`: a pass, and
//! a `clear()`, reach the one layer or slice and leave the others alone, and
//! the result samples as `texture( t ).depth( layer )` or `texture3D( t )`.

use three_rs::nodes::tsl::{
    float, texture_3d_level, texture_array, uniform_settable, uv, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::{
    Color, MeshBasicNodeMaterial, QuadMesh, RenderTarget, Renderer, RendererParameters,
};

const LAYERS: u32 = 3;

fn colour_only() -> RenderTargetOptions {
    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    options
}

fn quad(output: NodeRef) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.output_node = Some(output);
    QuadMesh::new(material)
}

/// The first pixel, once every pixel has been checked to be the same.
fn flat(pixels: &[u8]) -> [u8; 4] {
    let first: [u8; 4] = pixels[..4].try_into().unwrap();
    assert!(
        pixels.as_chunks::<4>().0.iter().all(|p| *p == first),
        "{pixels:?}"
    );
    first
}

/// What layer `z` is painted.
fn value(z: u32) -> u8 {
    40 + z as u8 * 50
}

fn paint(renderer: &mut Renderer, target: &RenderTarget) {
    let (node, colour) = uniform_settable(Type::F32, vec![0.0]);
    let quad = quad(vec4_join(vec![
        node.clone(),
        node.clone(),
        node,
        float(1.0),
    ]));
    for z in 0..LAYERS {
        colour.set(vec![value(z) as f64 / 255.0]);
        renderer.set_render_target_layer(Some(target.clone()), z);
        assert_eq!(renderer.active_cube_face(), z);
        renderer.render_quad(&quad);
    }
    renderer.set_render_target(None);
    assert_eq!(renderer.active_cube_face(), 0);
}

fn layers(renderer: &mut Renderer, target: &RenderTarget) -> Vec<[u8; 4]> {
    (0..LAYERS)
        .map(|z| {
            let (_, _, pixels) = renderer.read_target_layer_pixels(target, z).unwrap();
            flat(&pixels)
        })
        .collect()
}

fn grey(v: u8) -> [u8; 4] {
    [v, v, v, 255]
}

/// Paints the layers, clears the middle one, and reads each back through a
/// sample made by `sample( layer )`.
fn check(target: &RenderTarget, sample: impl Fn(NodeRef) -> NodeRef) {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    paint(&mut renderer, target);
    let painted: Vec<_> = (0..LAYERS).map(|z| grey(value(z))).collect();
    assert_eq!(layers(&mut renderer, target), painted);

    let screen = RenderTarget::new(4, 4);
    let (node, layer) = uniform_settable(Type::F32, vec![0.0]);
    let read = quad(sample(node));
    for z in 0..LAYERS {
        layer.set(vec![z as f64]);
        renderer.set_render_target(Some(screen.clone()));
        renderer.render_quad(&read);
        renderer.set_render_target(None);
        let (_, _, pixels) = renderer.read_target_pixels(&screen).unwrap();
        assert_eq!(flat(&pixels), grey(value(z)), "sampled layer {z}");
    }

    renderer.set_clear_color(Color::new(1.0, 0.0, 0.0), 1.0);
    renderer.set_render_target_layer(Some(target.clone()), 1);
    renderer.clear(true, true);
    renderer.set_render_target(None);
    assert_eq!(
        layers(&mut renderer, target),
        [painted[0], [255, 0, 0, 255], painted[2]]
    );

    // A resize drops the texture, and the next passes make it again.
    target.set_size(8, 2);
    paint(&mut renderer, target);
    assert_eq!(layers(&mut renderer, target), painted);
}

#[test]
fn a_pass_draws_into_one_layer_of_an_array_target() {
    let target = RenderTarget::new_with_options(4, 4, colour_only()).unwrap();
    target.set_depth(LAYERS);
    assert_eq!(target.depth(), LAYERS);
    let map = target.texture();
    check(&target, |layer| texture_array(&map, uv(), layer));
}

#[test]
fn a_pass_draws_into_one_slice_of_a_3d_target() {
    let target = RenderTarget::new_3d(4, 4, LAYERS, colour_only()).unwrap();
    let volume = target.texture_3d().unwrap();
    check(&target, |layer| {
        // The centre of the slice.
        let w = layer.add(float(0.5)).div(float(LAYERS as f64));
        texture_3d_level(&volume, vec3_join(vec![uv().x(), uv().y(), w]), float(0.0))
    });
}

#[test]
#[should_panic(expected = "active cube face 3 is past the render target's 3 layer(s)")]
fn a_layer_past_the_last_is_refused() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let target = RenderTarget::new_with_options(4, 4, colour_only()).unwrap();
    target.set_depth(LAYERS);
    renderer.set_render_target_layer(Some(target), LAYERS);
    renderer.clear(true, true);
}
