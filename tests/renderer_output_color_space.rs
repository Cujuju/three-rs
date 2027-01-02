//! `renderer.outputColorSpace` against r188.
//!
//! `tests/fixtures/output_color_space/<space>.fragment.wgsl` is the output
//! pass three builds for that canvas of
//! `tools/dump-pages/output_color_space.html`, and [`CANVASES`] the bytes its
//! four canvases hold (`actual_full.png` of the same dump):
//!
//! ```sh
//! node tools/dump-webgpu.mjs output_color_space --html tools/dump-pages/output_color_space.html
//! ```

use three_rs::materials::{output_fragment_node_to, setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::vec4;
use three_rs::nodes::NodeBuilder;
use three_rs::renderer::{DirectRenderPipeline, RenderPipeline};
use three_rs::{
    Background, Color, ColorSpace, PerspectiveCamera, Renderer, RendererParameters, Scene,
    TextureType, ToneMapping,
};

const CANVASES: [(ColorSpace, [u8; 4]); 4] = [
    (ColorSpace::DisplayP3, [239, 143, 108, 255]),
    (ColorSpace::LinearDisplayP3, [221, 70, 38, 255]),
    (ColorSpace::LinearRec2020, [182, 77, 38, 255]),
    (ColorSpace::Srgb, [255, 137, 99, 255]),
];

fn renderer(output_type: Option<TextureType>) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.output_type = output_type;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(2.0, 2.0);
    renderer
}

fn scene(color: Color) -> Scene {
    let mut scene = Scene::new();
    scene.background = Some(Background::Color(color));
    scene
}

fn camera() -> PerspectiveCamera {
    PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0)
}

fn first_pixel(renderer: &mut Renderer) -> [u8; 4] {
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    pixels[..4].try_into().unwrap()
}

#[test]
fn every_way_to_the_canvas_writes_the_output_space() {
    let mut renderer = renderer(None);
    let mut scene = scene(Color::new(1.0, 0.25, 0.125));
    let mut camera = camera();
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(vec4(1.0, 0.25, 0.125, 1.0));
    let direct = DirectRenderPipeline::new();
    for (space, expected) in CANVASES {
        renderer.set_output_color_space(space);
        assert_eq!(renderer.output_color_space(), space);
        renderer.render(&scene, &mut camera);
        assert_eq!(first_pixel(&mut renderer), expected, "{space:?}");
        pipeline.render(&mut renderer);
        assert_eq!(first_pixel(&mut renderer), expected, "{space:?} pipeline");
        direct.render(&mut renderer, &mut scene, &mut camera);
        assert_eq!(first_pixel(&mut renderer), expected, "{space:?} direct");
    }
}

/// The matrix of each output pass, and whether an sRGB transfer follows it.
#[test]
fn the_output_pass_converts_as_three_does() {
    let framebuffer = three_rs::Texture::render_target(100, 100, wgpu::TextureFormat::Rgba16Float);
    let matrix = |wgsl: &str| {
        let start = wgsl.find("mat3x3<f32>(").expect("a gamut matrix");
        let end = start + wgsl[start..].find(')').unwrap();
        let text = wgsl[start + "mat3x3<f32>(".len()..end].to_string();
        text.split(',')
            .map(|entry| entry.trim().parse::<f64>().unwrap())
            .collect::<Vec<_>>()
    };
    for (name, space) in [
        ("display_p3", ColorSpace::DisplayP3),
        ("linear_display_p3", ColorSpace::LinearDisplayP3),
        ("linear_rec2020", ColorSpace::LinearRec2020),
    ] {
        let path = format!(
            "{}/tests/fixtures/output_color_space/{name}.fragment.wgsl",
            env!("CARGO_MANIFEST_DIR")
        );
        let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(output_fragment_node_to(
            &framebuffer,
            ToneMapping::None,
            space,
            false,
        ));
        let ours = NodeBuilder::new()
            .build(&setup(&material, &SetupContext::default(), None))
            .fragment_wgsl;
        assert_eq!(matrix(&ours), matrix(&theirs), "{name}\n{ours}");
        let encodes = |wgsl: &str| wgsl.contains("0.41666");
        assert_eq!(encodes(&ours), encodes(&theirs), "{name}\n{ours}");
    }
}

#[test]
fn a_half_float_canvas_keeps_display_p3_past_one() {
    let mut renderer = renderer(Some(TextureType::HalfFloat));
    renderer.set_output_color_space(ColorSpace::DisplayP3);
    renderer.render(&scene(Color::new(4.0, 4.0, 4.0)), &mut camera());
    let (_, _, pixels) = renderer.read_canvas_pixels_rgba16f().unwrap();
    // White has the same components in both gamuts: the sRGB OETF of 4.
    let expected = 1.055 * 4.0_f32.powf(1.0 / 2.4) - 0.055;
    // One binary16 step between 1 and 2.
    const HALF_ULP: f32 = 1.0 / 1024.0;
    for channel in &pixels[..3] {
        assert!((channel - expected).abs() <= HALF_ULP, "{pixels:?}");
    }
}
