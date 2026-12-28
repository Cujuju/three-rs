//! `texture( arrayTexture, uv ).depth( layer )`, drawn: formats, filters,
//! wrapping and mipmaps of a `DataArrayTexture`, and a `CompressedArrayTexture`
//! with `NearestFilter` both ways.
//!
//! One test function, because each renderer builds its own device and cargo
//! runs test functions concurrently.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use three_rs::nodes::tsl::{
    data_array_texture, float, int, join, texture_array, texture_load_array,
    texture_load_array_level, vec2_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{DataArrayTexture, Image, MinFilter, TextureFilter, Wrapping};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 8;
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn at(u: f64, v: f64) -> NodeRef {
    vec2_join(vec![float(u), float(v)])
}

fn rgb(color: [u8; 4]) -> [u8; 3] {
    [color[0], color[1], color[2]]
}

/// Draws a full-frame quad of one colour node and reads its middle pixel.
fn draw(renderer: &mut Renderer, color: NodeRef) -> [u8; 3] {
    draw_scene(renderer, &quad(color).0)
}

fn quad(color: NodeRef) -> (Scene, ObjectRef) {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color);
    let scene = Scene::new();
    let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&mesh);
    (scene, mesh)
}

fn draw_scene(renderer: &mut Renderer, scene: &Scene) -> [u8; 3] {
    let mut camera = OrthographicCamera::new(-0.5, 0.5, 0.5, -0.5, -1.0, 1.0);
    renderer.render(scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    let middle = ((height / 2 * width + width / 2) * 4) as usize;
    [pixels[middle], pixels[middle + 1], pixels[middle + 2]]
}

/// What the renderer's adapter supports, whether or not the device asked for it.
fn adapter_features(renderer: &Renderer) -> wgpu::Features {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: three_rs::BACKENDS,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    pollster::block_on(instance.enumerate_adapters(three_rs::BACKENDS))
        .iter()
        .find(|adapter| adapter.get_info() == *renderer.adapter_info())
        .expect("the renderer's adapter")
        .features()
}

/// Two 2x1 layers: red and green, then blue and black.
fn two_layers(format: wgpu::TextureFormat) -> DataArrayTexture {
    DataArrayTexture::with_format([RED, GREEN, BLUE, BLACK].concat(), 2, 1, 2, format)
}

#[test]
fn array_textures_sample_with_their_own_settings() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    let renderer = &mut renderer;
    let unorm = wgpu::TextureFormat::Rgba8Unorm;

    // -- NearestFilter, the constructor's default: a wrapped `textureLoad` --
    let map = two_layers(unorm);
    let tap = |renderer: &mut Renderer, u: f64, layer: i64| {
        draw(renderer, data_array_texture(&map, at(u, 0.5), int(layer)))
    };
    assert_eq!(tap(renderer, 0.45, 0), rgb(RED), "nearest");
    assert_eq!(tap(renderer, 0.55, 0), rgb(GREEN), "nearest");
    assert_eq!(tap(renderer, 0.25, 1), rgb(BLUE), "layer 1");
    assert_eq!(tap(renderer, 1.25, 0), rgb(GREEN), "clamped");
    map.set_wrapping(Wrapping::Repeat, Wrapping::ClampToEdge);
    assert_eq!(tap(renderer, 1.25, 0), rgb(RED), "repeated");

    // -- the shader does that wrapping, so a drawn material has to rebuild ---
    let (scene, mesh) = quad(data_array_texture(&map, at(1.25, 0.5), int(0)));
    assert_eq!(draw_scene(renderer, &scene), rgb(RED), "repeated");
    map.set_wrapping(Wrapping::ClampToEdge, Wrapping::ClampToEdge);
    mesh.borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .set_needs_update();
    assert_eq!(draw_scene(renderer, &scene), rgb(GREEN), "clamped again");
    map.set_wrapping(Wrapping::Repeat, Wrapping::ClampToEdge);

    // -- LinearFilter: a real sampler, on the same texture ------------------
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    let [r, g, b] = tap(renderer, 0.5, 0);
    assert!(
        r.abs_diff(128) <= 1 && g.abs_diff(128) <= 1 && b == 0,
        "half red, half green: {r} {g} {b}"
    );
    assert_eq!(tap(renderer, 1.25, 0), rgb(RED), "repeated by the sampler");

    // -- its clone keeps the settings and not the id ------------------------
    let clone = map.clone_texture();
    assert_ne!(clone.id(), map.id());
    map.set_wrapping(Wrapping::ClampToEdge, Wrapping::ClampToEdge);
    assert_eq!(
        draw(renderer, data_array_texture(&clone, at(1.25, 0.5), int(0))),
        rgb(RED),
        "the clone still repeats"
    );

    // -- an sRGB format is decoded on the way in ----------------------------
    let grey = vec![128, 128, 128, 255];
    let srgb = DataArrayTexture::with_format(grey, 1, 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb);
    let [r, ..] = draw(renderer, data_array_texture(&srgb, at(0.5, 0.5), int(0)));
    assert!(r.abs_diff(55) <= 1, "sRGB 128 is linear 55, got {r}");

    // -- a one-channel format is a `float` ----------------------------------
    let red = DataArrayTexture::with_format(vec![51, 204], 1, 1, 2, wgpu::TextureFormat::R8Unorm);
    let value = data_array_texture(&red, at(0.5, 0.5), int(1));
    let color = vec4_join(vec![value.clone(), value, float(0.0), float(1.0)]);
    assert_eq!(draw(renderer, color), [204, 204, 0]);

    // -- integer formats: `u32` and `i32` components, sampled and loaded -----
    let unsigned =
        DataArrayTexture::with_format(vec![7, 204], 1, 1, 2, wgpu::TextureFormat::R8Uint);
    let signed = DataArrayTexture::with_format(
        [-51i8, 51].map(|v| v as u8).to_vec(),
        1,
        1,
        2,
        wgpu::TextureFormat::R8Sint,
    );
    let texel = join(Type::IVec2, vec![int(0), int(0)]);
    let channel = |value: NodeRef| value.to(Type::F32).div(float(255.0));
    let color = vec4_join(vec![
        channel(data_array_texture(&unsigned, at(0.5, 0.5), int(1))),
        channel(data_array_texture(&signed, at(0.5, 0.5), int(0))).abs(),
        channel(texture_load_array(&signed, texel.clone(), int(1))),
        float(1.0),
    ]);
    assert_eq!(draw(renderer, color), [204, 51, 51]);
    let value = texture_load_array_level(&unsigned, texel, int(1), int(0));
    let color = vec4_join(vec![channel(value), float(0.0), float(0.0), float(1.0)]);
    assert_eq!(draw(renderer, color), [204, 0, 0]);

    // -- 16-bit normalized: `textureLoad`, whatever the filters -------------
    let norm16 = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
    if adapter_features(renderer).contains(norm16) {
        assert!(renderer.device().features().contains(norm16));
        let texels = [0u16, 0, 0x3333, 0xffff].map(u16::to_le_bytes).concat();
        let deep = DataArrayTexture::with_format(texels, 2, 1, 2, wgpu::TextureFormat::R16Unorm);
        deep.set_min_filter(MinFilter::Linear);
        deep.set_mag_filter(TextureFilter::Linear);
        let value = data_array_texture(&deep, at(0.4, 0.5), int(1));
        let color = vec4_join(vec![value.clone(), value.clone(), value, float(1.0)]);
        assert_eq!(draw(renderer, color), [51, 51, 51]);
    }

    // -- flipY turns every layer over on upload -----------------------------
    let column = DataArrayTexture::with_format([RED, GREEN, BLUE, BLACK].concat(), 1, 2, 2, unorm);
    let first_row = |renderer: &mut Renderer, layer: i64| {
        draw(
            renderer,
            data_array_texture(&column, at(0.5, 0.25), int(layer)),
        )
    };
    assert_eq!(first_row(renderer, 1), rgb(BLUE));
    column.set_flip_y(true);
    column.set_needs_update();
    assert_eq!(first_row(renderer, 0), rgb(GREEN), "flipped layer 0");
    assert_eq!(first_row(renderer, 1), rgb(BLACK), "flipped layer 1");

    // -- mipmaps, regenerated when one layer changes ------------------------
    let checker = |a: [u8; 4], b: [u8; 4]| [a, b, b, a].concat();
    let mipped = DataArrayTexture::with_format(
        [checker(RED, BLACK), checker(GREEN, BLACK)].concat(),
        2,
        2,
        2,
        unorm,
    );
    mipped.set_generate_mipmaps(true);
    mipped.set_min_filter(MinFilter::LinearMipmapLinear);
    mipped.set_mag_filter(TextureFilter::Linear);
    // A uv that crosses many texels per pixel lands on the last level.
    let minified = |layer: i64| {
        let uv = three_rs::nodes::tsl::uv().mul(float(1000.0));
        data_array_texture(&mipped, uv, int(layer))
    };
    mipped.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    let near_half = |value: u8| value.abs_diff(128) <= 1;
    let [r, g, _] = draw(renderer, minified(0));
    assert!(near_half(r) && g == 0, "layer 0's last level: {r} {g}");
    let [r, g, _] = draw(renderer, minified(1));
    assert!(r == 0 && near_half(g), "layer 1's last level: {r} {g}");
    let layer_bytes = 2 * 2 * 4;
    mipped.with_bytes_mut(|data| {
        data[layer_bytes..].copy_from_slice(&checker(BLUE, BLUE));
    });
    mipped.add_layer_update(1);
    assert_eq!(draw(renderer, minified(1)), rgb(BLUE), "updated layer");

    // -- a CompressedArrayTexture with NearestFilter both ways --------------
    if renderer
        .device()
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        const BC1_RED: [u8; 8] = [0x00, 0xf8, 0x00, 0xf8, 0, 0, 0, 0];
        const BC1_BLUE: [u8; 8] = [0x1f, 0x00, 0x1f, 0x00, 0, 0, 0, 0];
        let level = Image {
            width: 4,
            height: 4,
            data: [BC1_RED, BC1_BLUE].concat(),
        };
        let compressed =
            Texture::compressed_array(vec![level], 4, 4, 2, wgpu::TextureFormat::Bc1RgbaUnorm);
        compressed.set_filters(MinFilter::Nearest, TextureFilter::Nearest);
        for (layer, expected) in [(0, RED), (1, BLUE)] {
            assert_eq!(
                draw(
                    renderer,
                    texture_array(&compressed, at(0.5, 0.5), int(layer))
                ),
                rgb(expected),
                "compressed layer {layer}"
            );
        }
    }

    // -- a format the mipmap pass cannot draw into is refused by name -------
    let integers =
        DataArrayTexture::with_format(vec![0; 16], 2, 2, 1, wgpu::TextureFormat::Rgba8Uint);
    integers.set_generate_mipmaps(true);
    let color = data_array_texture(&integers, at(0.5, 0.5), int(0)).to(Type::Vec4);
    let refused = catch_unwind(AssertUnwindSafe(|| draw(renderer, color))).unwrap_err();
    let message = refused.downcast_ref::<String>().unwrap();
    assert!(
        message.contains("cannot have generated mipmaps"),
        "{message}"
    );
}
