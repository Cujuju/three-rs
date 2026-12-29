//! r187 ColorSpaceNode uses ColorManagement._getMatrix(...).mul(rgb),
//! then the target transfer. CPU convert() composes the matrices in reverse.
use three_rs::nodes::tsl::vec4;
use three_rs::renderer::RenderPipeline;
use three_rs::{
    ColorSpace, MeshBasicNodeMaterial, QuadMesh, Renderer, RendererParameters, TextureType,
};

fn canvas(output_type: Option<TextureType>) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.output_type = output_type;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(2.0, 2.0);
    renderer
}

fn quad_with_color(value: f64) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4(value, 0.25, 0.125, 1.0));
    QuadMesh::new(material)
}

#[test]
fn output_tracks_space_and_preserves_extended_range() {
    use ColorSpace::*;
    let mut renderer = canvas(None);
    assert_eq!(renderer.output_color_space(), Srgb);
    let quad = quad_with_color(1.0);
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(vec4(1.0, 0.25, 0.125, 1.0));
    let direct = three_rs::DirectRenderPipeline::new();
    let mut scene = three_rs::Scene::new();
    scene.background = Some(three_rs::Background::Color(three_rs::Color::new(
        1.0, 0.25, 0.125,
    )));
    let mut camera = three_rs::OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    for (space, expected) in [
        (DisplayP3, [231, 125, 100, 255]),
        (LinearDisplayP3, [204, 52, 32, 255]),
        (Srgb, [255, 137, 99, 255]),
    ] {
        renderer.set_output_color_space(space);
        renderer.render_quad(&quad);
        assert_eq!(&renderer.read_canvas_pixels().unwrap().2[..4], &expected);
        pipeline.render(&mut renderer);
        assert_eq!(&renderer.read_canvas_pixels().unwrap().2[..4], &expected);
        direct.render(&mut renderer, &mut scene, &mut camera);
        assert_eq!(&renderer.read_canvas_pixels().unwrap().2[..4], &expected);
    }
    renderer.set_output_color_space(ExtendedSrgb);
    assert_eq!(renderer.output_color_space(), Srgb);
    assert!(renderer.read_canvas_pixels_rgba16f().is_err());
    renderer.set_output_color_space(LinearSrgb);
    renderer.tone_mapping = three_rs::ToneMapping::Reinhard;
    renderer.render_quad(&quad);
    // Reinhard maps 0.25 to 0.2; the linear output skips the transfer.
    assert_eq!(renderer.read_canvas_pixels().unwrap().2[1], 51);
    drop(renderer);

    let mut renderer = canvas(Some(TextureType::HalfFloat));
    renderer.set_output_color_space(ExtendedSrgb);
    assert_eq!(renderer.output_color_space(), ExtendedSrgb);
    renderer.render_quad(&quad_with_color(4.0));
    assert!(renderer.read_canvas_pixels().is_err());
    let (_, _, pixels) = renderer.read_canvas_pixels_rgba16f().unwrap();
    // One binary16 step between 1 and 2.
    const HALF_ULP: f32 = 1.0 / 1024.0;
    assert!((pixels[0] - 1.824779).abs() <= HALF_ULP, "{pixels:?}");
    assert!((pixels[1] - 0.5371042).abs() <= HALF_ULP);
    assert!((pixels[2] - 0.38857894).abs() <= HALF_ULP);
    assert_eq!(pixels[3], 1.0);

    // Read the blit destination back through the external canvas API.
    let (width, height) = renderer.drawing_buffer_size();
    let target = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    assert!(renderer.present(&target.create_view(&Default::default()), target.format()));
    renderer.set_canvas_texture(Some(target));
    assert_eq!(renderer.read_canvas_pixels_rgba16f().unwrap().2, pixels);
}
