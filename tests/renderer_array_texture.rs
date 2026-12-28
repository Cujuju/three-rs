//! `DataArrayTexture` on the GPU: every layer is uploaded, and
//! `texture( map, uv ).depth( layer )` reads the layer it is given, through
//! `textureLoad` at the default `NearestFilter`s and `textureSample` once the
//! texture is filterable.

use three_rs::nodes::tsl::{texture_array, uniform_settable, uv};
use three_rs::nodes::Type;
use three_rs::textures::MinFilter;
use three_rs::{
    MeshBasicNodeMaterial, QuadMesh, RenderTarget, Renderer, RendererParameters, Texture,
    TextureFilter,
};

/// Texel `( x, y )` of layer `z` of the 2 x 2 x 3 array.
fn texel(x: usize, y: usize, z: usize) -> u8 {
    (z * 4 + y * 2 + x) as u8 * 20 + 3
}

#[test]
fn each_layer_of_a_data_array_is_uploaded_and_read() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let data: Vec<u8> = (0..12).map(|i| texel(i % 2, i / 2 % 2, i / 4)).collect();
    let target = RenderTarget::new(2, 2);

    for (filter, flip_y) in [(false, false), (true, false), (false, true)] {
        let format = wgpu::TextureFormat::R8Unorm;
        let map = Texture::data_array(2, 2, 3, format, data.clone());
        map.set_flip_y(flip_y);
        if filter {
            map.set_min_filter(MinFilter::Linear);
            map.set_mag_filter(TextureFilter::Linear);
        }
        let (layer_node, layer) = uniform_settable(Type::F32, vec![0.0]);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(texture_array(&map, uv(), layer_node).x());
        let quad = QuadMesh::new(material);

        for z in 0..3 {
            layer.set(vec![z as f64]);
            renderer.set_render_target(Some(target.clone()));
            renderer.render_quad(&quad);
            renderer.set_render_target(None);
            let (_, _, pixels) = renderer.read_target_pixels(&target).unwrap();
            for y in 0..2 {
                for x in 0..2 {
                    // `QuadGeometry`'s `uv.y` is 0 at the top row.
                    let row = if flip_y { 1 - y } else { y };
                    let want = texel(x, row, z);
                    let at = (y * 2 + x) * 4;
                    assert_eq!(
                        pixels[at..at + 4],
                        [want, want, want, 255],
                        "linear {filter}, flipY {flip_y}, layer {z}, pixel {x} {y}"
                    );
                }
            }
        }
    }
}
