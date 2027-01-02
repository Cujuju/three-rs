//! `Renderer.needsFrameBufferTarget` of r188: tone mapping or dithering alone
//! is a reason for the output pass, so a canvas in the working colour space
//! still gets both.

use three_rs::{
    Background, Color, ColorSpace, PerspectiveCamera, Renderer, RendererParameters, Scene,
    ToneMapping,
};

/// A 32x32 linear canvas cleared to a grey of 0.25.
fn pixels(configure: impl FnOnce(&mut Renderer)) -> Vec<u8> {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(32.0, 32.0);
    renderer.set_output_color_space(ColorSpace::LinearSrgb);
    configure(&mut renderer);
    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::new(0.25, 0.25, 0.25)));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    renderer.render(&scene, &mut camera);
    renderer.read_canvas_pixels().unwrap().2
}

#[test]
fn a_linear_canvas_is_tone_mapped() {
    let mapped = pixels(|renderer| renderer.tone_mapping = ToneMapping::Reinhard);
    // Reinhard: 0.25 / ( 1 + 0.25 ) = 0.2, and no transfer function.
    assert_eq!(&mapped[..4], &[51, 51, 51, 255]);
}

#[test]
fn a_linear_canvas_is_dithered() {
    let flat = pixels(|_| {});
    assert!(flat.chunks(4).all(|pixel| pixel == &flat[..4]));
    let dithered = pixels(|renderer| renderer.dithering = true);
    assert!(dithered.chunks(4).any(|pixel| pixel != &dithered[..4]));
}
