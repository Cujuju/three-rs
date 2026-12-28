//! A texture's uv transform changed after its material was first drawn.
//!
//! `TextureNode.update()` refreshes `uniform( texture.matrix )` per object, so
//! `TextureUtils.cover()` on resize, or a scrolled `offset`, reaches the next
//! frame without `material.needsUpdate`.

use std::rc::Rc;

use three_rs::animation::{AnimationClip, AnimationMixer, KeyframeTrack, SceneResolver};
use three_rs::extras::texture_utils::{cover, fill};
use three_rs::loaders::TextureLoader;
use three_rs::nodes::tsl::{texture, texture_sample, uv};
use three_rs::nodes::NodeRef;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene, Texture,
};

const SIZE: u32 = 32;
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const STRIP: [[u8; 4]; 4] = [RED, GREEN, GREEN, BLUE];

fn rgb([r, g, b, _]: [u8; 4]) -> [u8; 3] {
    [r, g, b]
}

/// A 4x1 strip: red, green, green, blue.
fn strip() -> Texture {
    let map = Texture::new(STRIP.len() as u32, 1, Some(STRIP.concat()));
    map.set_generate_mipmaps(false);
    map.set_min_filter(MinFilter::Nearest);
    // One linear filter keeps the map on the sampler path.
    map.set_mag_filter(TextureFilter::Linear);
    map
}

fn quad(material: MeshBasicNodeMaterial) -> Scene {
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        material,
    ));
    scene
}

/// The colours a quarter texel in from the left and right edges.
fn edges(renderer: &mut Renderer, scene: &Scene) -> [[u8; 3]; 2] {
    let mut camera = OrthographicCamera::new(-0.5, 0.5, 0.5, -0.5, -1.0, 1.0);
    renderer.render(scene, &mut camera);
    let (width, _, pixels) = renderer.read_canvas_pixels().unwrap();
    [1, SIZE - 2].map(|x| {
        let at = ((SIZE / 2 * width + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    })
}

#[test]
fn uv_transform_changes_reach_drawn_materials() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));

    loaded_material_map(&mut renderer);

    type Tap = (&'static str, fn(&Texture) -> NodeRef);
    let taps: [Tap; 2] = [
        ("texture", texture),
        ("texture.sample", |map| texture_sample(map, uv())),
    ];
    for (name, tap) in taps {
        let map = strip();
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(tap(&map));
        let scene = quad(material);

        assert_eq!(
            edges(&mut renderer, &scene),
            [rgb(RED), rgb(BLUE)],
            "{name}: the whole strip"
        );

        // A square surface shows the middle quarter of a 4:1 image: the
        // boundary between the two green texels.
        cover(&map, 1.0);
        assert_eq!(
            edges(&mut renderer, &scene),
            [rgb(GREEN), rgb(GREEN)],
            "{name}: after cover()"
        );

        fill(&map);
        assert_eq!(
            edges(&mut renderer, &scene),
            [rgb(RED), rgb(BLUE)],
            "{name}: after fill()"
        );

        map.set_repeat(0.25, 1.0);
        map.set_offset(0.75, 0.0);
        assert_eq!(
            edges(&mut renderer, &scene)[1],
            rgb(BLUE),
            "{name}: scrolled to the end"
        );
    }
}

/// A loaded PNG on `material.map` keeps its upload and program across a refit.
fn loaded_material_map(renderer: &mut Renderer) {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("texture_matrix.png");
    three_rs::testing::write_png(
        path.to_str().unwrap(),
        STRIP.len() as u32,
        1,
        &STRIP.concat(),
    );
    let map = TextureLoader::new().load(path).unwrap();
    map.set_color_space(ColorSpace::Srgb);
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(map.clone());
    let scene = quad(material);

    assert_eq!(edges(renderer, &scene), [rgb(RED), rgb(BLUE)]);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    cover(&map, 1.0);
    assert_eq!(edges(renderer, &scene), [rgb(GREEN); 2]);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert_eq!(renderer.info().build.programs_compiled, 0);

    // Restore the full strip, then animate its offset by half the image width.
    fill(&map);
    let mesh = scene.children()[0].clone();
    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(mesh)));
    let track = KeyframeTrack::vector(
        ".map.offset",
        vec![0.0, 1.0],
        vec![0.0, 0.0, 1.0, 0.0],
        None,
    )
    .unwrap();
    let clip = AnimationClip::from_tracks("scroll", vec![track]);
    let action = mixer.clip_action(&clip, None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_eq!(edges(renderer, &scene), [rgb(GREEN), rgb(BLUE)]);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert_eq!(renderer.info().build.programs_compiled, 0);
}
