//! Swapping the texture of a `uniformTexture()` or `uniformCubeTexture()`
//! between draws.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::nodes::tsl::{vec3, vec4, UniformCubeTexture, UniformTexture};
use three_rs::nodes::NodeRef;
use three_rs::textures::{Image, Wrapping};
use three_rs::{
    pass, plane_geometry, CubeTexture, Mesh, MeshBasicNodeMaterial, MinFilter, ObjectRef,
    OrthographicCamera, PassNode, Renderer, RendererParameters, Scene, Texture, TextureFilter,
};

const SIZE: u32 = 16;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

fn renderer() -> Renderer {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 20.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    camera
}

/// A plane that fills the frame with `color`.
fn quad(color: NodeRef) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color);
    Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material)
}

fn scene(color: NodeRef) -> Scene {
    let scene = Scene::new();
    scene.add(&quad(color));
    scene
}

/// The middle pixel of a frame of `scene`.
fn middle(renderer: &mut Renderer, scene: &Scene) -> [u8; 3] {
    renderer.render(scene, &mut camera());
    let (width, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((SIZE / 2 * width + width / 2) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn solid([r, g, b]: [u8; 3]) -> Texture {
    Texture::new(1, 1, Some(vec![r, g, b, 255]))
}

#[test]
fn a_swap_needs_no_new_program() {
    let mut renderer = renderer();
    let map = UniformTexture::new(&solid(RED));
    let scene = scene(map.node().xyz());
    assert_eq!(middle(&mut renderer, &scene), RED);
    assert!(renderer.info().build.programs_compiled > 0);

    map.set_value(&solid(GREEN));
    assert_eq!(middle(&mut renderer, &scene), GREEN);
    assert_eq!(renderer.info().build.programs_compiled, 0);
}

#[test]
fn a_cube_swap_needs_no_new_program() {
    let cube = |[r, g, b]: [u8; 3]| {
        let face = || Image::rgba8(1, 1, vec![r, g, b, 255]);
        CubeTexture::new((0..6).map(|_| face()).collect())
    };
    let mut renderer = renderer();
    let map = UniformCubeTexture::new(&cube(RED));
    let scene = scene(map.sample(vec3(0.0, 0.0, 1.0)).xyz());
    assert_eq!(middle(&mut renderer, &scene), RED);

    map.set_value(&cube(GREEN));
    assert_eq!(middle(&mut renderer, &scene), GREEN);
    assert_eq!(renderer.info().build.programs_compiled, 0);
}

/// The texture a slot is swapped to may be a pass's, which has to render.
#[test]
fn a_swap_to_a_pass_renders_the_pass() {
    let pass_of = |color: NodeRef| -> PassNode {
        pass(
            Rc::new(RefCell::new(scene(color))),
            Rc::new(RefCell::new(camera())),
        )
    };
    let green = pass_of(vec4(0.0, 1.0, 0.0, 1.0));
    let red = pass_of(vec4(1.0, 0.0, 0.0, 1.0));
    let map = UniformTexture::new(&green.texture());
    let scene = scene(map.node().xyz());
    let mut renderer = renderer();
    assert_eq!(middle(&mut renderer, &scene), GREEN);
    map.set_value(&red.texture());
    assert_eq!(middle(&mut renderer, &scene), RED);
}

/// The held texture's uv matrix is read at the draw, and is the new texture's
/// after a swap.
#[test]
fn the_uv_matrix_follows_the_held_texture() {
    let stripes = |offset: f64| {
        // Three texels, so the middle of the frame is inside one.
        let map = Texture::new(
            3,
            1,
            Some(
                [RED, GREEN, RED]
                    .iter()
                    .flat_map(|c| [c[0], c[1], c[2], 255])
                    .collect(),
            ),
        );
        map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
        map.set_mag_filter(TextureFilter::Nearest);
        map.set_min_filter(MinFilter::Linear);
        map.set_offset(offset, 0.0);
        map
    };
    let third = 1.0 / 3.0;
    let first = stripes(0.0);
    let map = UniformTexture::new(&first);
    let scene = scene(map.node().xyz());
    let mut renderer = renderer();
    assert_eq!(middle(&mut renderer, &scene), GREEN);
    first.set_offset(third, 0.0);
    assert_eq!(middle(&mut renderer, &scene), RED);
    map.set_value(&stripes(0.0));
    assert_eq!(middle(&mut renderer, &scene), GREEN);
    map.set_value(&stripes(third));
    assert_eq!(middle(&mut renderer, &scene), RED);
}
