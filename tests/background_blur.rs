//! `Scene.backgroundBlurriness` over a raw environment map, and the
//! equirectangular background it shares a path with
//! (`NodeManager.updateBackground()`).
//!
//! The pages grade the shape of the blur. This holds what a page cannot show:
//! the kernel is normalised at every width, the two spellings of one
//! background agree, a bake happens when something moved and not otherwise,
//! and nothing outlives the texture it was made from.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use three_rs::renderer::cube_render_target::from_equirectangular_texture;
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::textures::{MinFilter, TextureType};
use three_rs::{
    Background, PerspectiveCamera, Renderer, RendererParameters, Scene, Texture, TextureFilter,
};

const SIZE: u32 = 64;

/// A 256x128 equirectangular map, `f( u, v )` of the texel centre.
fn map(f: impl Fn(f64, f64) -> [u8; 3]) -> Texture {
    let (width, height) = (256, 128);
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = f((x as f64 + 0.5) / 256.0, (y as f64 + 0.5) / 128.0);
            data.extend([r, g, b, 255]);
        }
    }
    let texture = Texture::data_rgba8(width, height, data);
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_min_filter(MinFilter::Linear);
    texture
}

struct View {
    renderer: Renderer,
    target: RenderTarget,
    camera: PerspectiveCamera,
}

impl View {
    fn draw(&mut self, scene: &Scene) -> Vec<f32> {
        self.renderer.set_render_target(Some(self.target.clone()));
        self.renderer.render(scene, &mut self.camera);
        self.renderer.set_render_target(None);
        self.renderer
            .read_target_pixels_rgba16f(&self.target)
            .unwrap()
            .2
    }
}

/// The largest difference between two frames' colours.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_raw_environment_map_as_the_background() {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    let mut view = View {
        renderer: Renderer::new(RendererParameters::default()).unwrap(),
        target: RenderTarget::new_with_options(SIZE, SIZE, options).unwrap(),
        camera: PerspectiveCamera::new(90.0, 1.0, 0.1, 100.0),
    };

    a_constant_map_stays_constant(&mut view);
    both_spellings_agree(&mut view);
    a_bake_follows_the_scene_and_goes_with_the_texture(&mut view);
}

/// A normalised kernel over a constant is the constant, whatever the width:
/// the bounded sum below blurriness ~2/3, the sum over the whole source above
/// it, and the cubic read of either.
fn a_constant_map_stays_constant(view: &mut View) {
    let mut scene = Scene::new();
    scene.background = Some(Background::Equirectangular(map(|_, _| [51, 102, 204])));
    let want = [51.0 / 255.0, 102.0 / 255.0, 204.0 / 255.0];
    for blurriness in [0.0, 0.01, 0.1, 0.3, 0.5, 0.8, 1.0] {
        scene.background_blurriness = blurriness;
        let pixels = view.draw(&scene);
        for texel in pixels.as_chunks::<4>().0 {
            for (got, want) in texel.iter().zip(want) {
                assert!(
                    (got - want).abs() <= 0.005 * want,
                    "blurriness {blurriness}: {got}, not {want}"
                );
            }
        }
    }
}

/// An equirectangular background is the cube it converts to, sharp or blurred.
fn both_spellings_agree(view: &mut View) {
    let map = map(|u, v| {
        [
            (u * 255.0) as u8,
            (v * 255.0) as u8,
            if (0.2..0.24).contains(&u) { 255 } else { 0 },
        ]
    });
    let cube = from_equirectangular_texture(&mut view.renderer, &map).unwrap();
    // `texture.generateMipmaps = true`, whatever the source had.
    let side = map.size().1;
    assert_eq!(cube.mip_level_count(), side.ilog2() + 1);

    let mut equirect = Scene::new();
    equirect.background = Some(Background::Equirectangular(map));
    let mut converted = Scene::new();
    converted.background = Some(Background::CubeTexture(cube));

    let sharp = view.draw(&equirect);
    assert_eq!(apart(&sharp, &view.draw(&converted)), 0.0);

    // Blurred, the two are captured from different resolutions, so they only
    // come close; a mirrored or permuted face is far off, and so is no blur.
    equirect.background_blurriness = 0.3;
    converted.background_blurriness = 0.3;
    let blurred = view.draw(&equirect);
    let between = apart(&blurred, &view.draw(&converted));
    let moved = apart(&blurred, &sharp);
    println!("blurred: {between} between the two, {moved} from the sharp one");
    assert!(between < 0.02 && moved > 0.2);

    // A narrow blur leaves the ramp where it was: same orientation as the
    // sharp skybox. Red wraps from 1 to 0 behind the camera, out of view.
    equirect.background_blurriness = 0.05;
    let narrow = view.draw(&equirect);
    for (a, b) in narrow
        .as_chunks::<4>()
        .0
        .iter()
        .zip(sharp.as_chunks::<4>().0)
    {
        assert!((a[0] - b[0]).abs() < 0.02 && (a[1] - b[1]).abs() < 0.03);
    }
}

/// `BackgroundBlurNode.updateBefore()`'s test, and `_onTextureDispose()`.
fn a_bake_follows_the_scene_and_goes_with_the_texture(view: &mut View) {
    let mut scene = Scene::new();
    scene.background = Some(Background::Equirectangular(map(|u, _| {
        [(u * 255.0) as u8, 0, 0]
    })));
    scene.background_blurriness = 0.5;
    let first = view.draw(&scene);
    let passes = |view: &View| view.renderer.info().render.calls;
    assert!(passes(view) > 1, "the first frame bakes");

    let again = view.draw(&scene);
    assert_eq!(
        passes(view),
        1,
        "a steady frame draws the skybox and nothing"
    );
    assert_eq!(apart(&first, &again), 0.0);

    scene.background_blurriness = 0.6;
    assert!(apart(&first, &view.draw(&scene)) > 0.0);
    assert!(passes(view) > 1, "a new width bakes again");

    // Another texture under the same scene.
    scene.background = Some(Background::Equirectangular(map(|_, _| [0, 255, 0])));
    let green = view.draw(&scene);
    assert!(green[0] < 0.01 && (green[1] - 1.0).abs() < 0.01);

    let held = view.renderer.info().memory.textures;
    scene.background = None;
    // To the screen: only that advances the clock materials age out by.
    for _ in 0..8 {
        view.renderer.render(&scene, &mut view.camera);
    }
    let left = view.renderer.info().memory.textures;
    assert!(
        left < held,
        "{held} textures cached, {left} after the map went"
    );
}
