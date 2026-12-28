//! `ImpostorAtlas` and `Impostor` over frames. `webgpu_lod_transition`'s rung
//! draws one frame of one bake with the default options, and this checks what
//! it cannot show:
//!
//! * the bake runs once, inside the first frame that draws an impostor, and
//!   leaves the renderer as it was;
//! * the impostor covers what the object covers, from the side and from above,
//!   under a perspective and an orthographic camera;
//! * `needsUpdate` bakes the object again, and only then does a change of the
//!   object show;
//! * a custom output, a custom material and a dithered blend.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::addons::objects::Impostor;
use three_rs::addons::utils::{impostor_blend_dither, ImpostorAtlas, ImpostorAtlasOptions};
use three_rs::nodes::mrt;
use three_rs::nodes::tsl::vec4;
use three_rs::{
    box_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PerspectiveCamera, RenderCamera, Renderer, RendererParameters, Scene, Vector3,
};

const WIDTH: usize = 160;
const HEIGHT: usize = 120;

fn frame(renderer: &mut Renderer, scene: &Scene, camera: &mut dyn RenderCamera) -> Vec<u8> {
    renderer.render(scene, camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));
    pixels
}

fn center(frame: &[u8]) -> [u8; 3] {
    let at = (HEIGHT / 2 * WIDTH + WIDTH / 2) * 4;
    [frame[at], frame[at + 1], frame[at + 2]]
}

/// The pixels that are not the background's black.
fn covered(frame: &[u8]) -> Vec<bool> {
    frame
        .chunks(4)
        .map(|p| p[..3].iter().any(|&v| v > 127))
        .collect()
}

/// How far the silhouettes are apart: the most pixels between one that only one
/// of the two covers and the nearest that the other covers.
fn apart(object: &[u8], impostor: &[u8]) -> usize {
    let (object, impostor) = (covered(object), covered(impostor));
    let total = object.iter().filter(|&&a| a).count();
    assert!(total > 500, "the object covers {total} pixels");

    let nearest = |x: usize, y: usize, other: &[bool]| {
        (1..WIDTH)
            .find(|&d| {
                (y.saturating_sub(d)..=(y + d).min(HEIGHT - 1)).any(|y| {
                    (x.saturating_sub(d)..=(x + d).min(WIDTH - 1)).any(|x| other[y * WIDTH + x])
                })
            })
            .unwrap_or(WIDTH)
    };
    let mut apart = 0;
    for at in (0..WIDTH * HEIGHT).filter(|&at| object[at] != impostor[at]) {
        let other = if object[at] { &impostor } else { &object };
        apart = apart.max(nearest(at % WIDTH, at / WIDTH, other));
    }
    apart
}

fn basic(hex: u32) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(hex);
    material
}

/// An impostor drawn unlit with an output of `atlas`.
fn unlit(atlas: &ImpostorAtlas, output: &str) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(atlas.sample(output));
    material.alpha_test = 0.5;
    atlas.set_material(material);
    Impostor::new(atlas)
}

#[test]
fn an_impostor_stands_in_for_its_object() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let object = Mesh::new(
        Rc::new(box_geometry(1.0, 2.0, 1.0, 1, 1, 1)),
        basic(0xff0000),
    );
    let atlas = ImpostorAtlas::with_options(
        &object,
        ImpostorAtlasOptions {
            outputs: mrt(vec![("tag", vec4(0.0, 1.0, 1.0, 1.0))]),
            ..Default::default()
        },
    );
    let impostor = unlit(&atlas, "albedo");

    // Two cameras, at the horizon and at the highest row of views, both in
    // front of a view.
    let aspect = WIDTH as f64 / HEIGHT as f64;
    let mut perspective = PerspectiveCamera::new(30.0, aspect, 0.1, 100.0);
    let mut orthographic =
        OrthographicCamera::new(-2.0 * aspect, 2.0 * aspect, 2.0, -2.0, 0.1, 100.0);
    let (sin, cos) = 0.8f64.sin_cos();
    let views = [
        Vector3::new(0.0, 0.0, 10.0),
        Vector3::new(0.0, 10.0 * sin, 10.0 * cos),
    ];
    let mut shot = |renderer: &mut Renderer, view: Vector3, ortho: bool| {
        let origin = Vector3::new(0.0, 0.0, 0.0);
        let camera: &mut dyn RenderCamera = if ortho {
            orthographic.object.position = view;
            orthographic.look_at(&origin);
            &mut orthographic
        } else {
            perspective.node.borrow_mut().position = view;
            perspective.look_at(&origin);
            &mut perspective
        };
        frame(renderer, &scene, camera)
    };
    // Not by the object's `visible`, which the bake reads as upstream's does.
    let show = |real: bool| {
        scene.remove(if real { &impostor } else { &object });
        scene.add(if real { &object } else { &impostor });
    };

    for view in views {
        for ortho in [false, true] {
            show(true);
            let real = shot(&mut renderer, view, ortho);
            show(false);
            let card = shot(&mut renderer, view, ortho);
            assert!(!atlas.needs_update());
            assert_eq!(center(&card), [255, 0, 0]);
            // Two pixels: the views are orthographic, so under perspective the
            // near face is a twentieth too small, and `impostorBlendLinear`
            // keeps the least coverage of a view where the next view, here
            // the wider one at 45 degrees, is covered.
            let off = apart(&real, &card);
            assert!(off <= 2, "{off} pixels apart, {view:?}, ortho {ortho}");
        }
    }
    // The bake leaves a margin around the object.
    let margin = |half: f64| half * 1.02 + 1e-4;
    assert_eq!(atlas.center(), Vector3::new(0.0, 0.0, 0.0));
    assert!((atlas.half_width() - margin(0.5f64.hypot(0.5))).abs() < 1e-6);
    assert!((atlas.half_heights()[0] - margin(1.0)).abs() < 1e-6);

    // Steady, and a change of the object that waits for `needsUpdate`.
    let red = shot(&mut renderer, views[0], false);
    assert_eq!(red, shot(&mut renderer, views[0], false), "steady");
    object
        .borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .color = Color::from_hex(0x00ff00);
    assert_eq!(red, shot(&mut renderer, views[0], false), "not baked again");
    atlas.set_needs_update();
    let green = shot(&mut renderer, views[0], false);
    assert_eq!(center(&green), [0, 255, 0], "baked again");
    assert_eq!(covered(&green), covered(&red));

    // `bake()` by hand, of an object that has grown.
    object.borrow_mut().mesh_mut().unwrap().geometry =
        Rc::new(box_geometry(1.0, 3.0, 1.0, 1, 1, 1));
    atlas.bake(&mut renderer);
    assert!((atlas.half_heights()[0] - margin(1.5)).abs() < 1e-6);
    show(true);
    let real = shot(&mut renderer, views[0], false);
    show(false);
    let off = apart(&real, &shot(&mut renderer, views[0], false));
    assert!(off <= 2, "{off} pixels apart, the taller object");

    // The custom output, on the same atlas.
    scene.remove(&impostor);
    let tagged = unlit(&atlas, "tag");
    scene.add(&tagged);
    let mut camera = PerspectiveCamera::new(30.0, aspect, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 10.0;
    assert_eq!(
        center(&frame(&mut renderer, &scene, &mut camera)),
        [0, 255, 255]
    );
    scene.remove(&tagged);

    // Between two views, dithered: each fragment takes one of them, so the
    // color stays pure.
    let dithered = ImpostorAtlas::with_options(
        &object,
        ImpostorAtlasOptions {
            impostor_blend_node: Rc::new(impostor_blend_dither),
            ..Default::default()
        },
    );
    let card = unlit(&dithered, "albedo");
    scene.add(&card);
    let angle = std::f64::consts::PI / 8.0;
    camera.node.borrow_mut().position = Vector3::new(10.0 * angle.sin(), 1.0, 10.0 * angle.cos());
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
    assert_eq!(
        center(&frame(&mut renderer, &scene, &mut camera)),
        [0, 255, 0]
    );
}
