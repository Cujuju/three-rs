//! `RendererParameters::logarithmic_depth_buffer`, drawn: what it is for, and
//! that the same scene comes out of it with and without shadows.
//!
//! Each test takes `GPU`: each frame builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{PointLight, SpotLight};
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial,
    PerspectiveCamera, RenderCamera, Renderer, RendererParameters, Scene, Vector3,
};

const SIZE: usize = 200;

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The renderer parameters under test, by name.
fn depth_buffers() -> Vec<(&'static str, RendererParameters)> {
    let mut logarithmic = RendererParameters::default();
    logarithmic.logarithmic_depth_buffer = true;
    vec![("logarithmic", logarithmic)]
}

fn draw(
    parameters: RendererParameters,
    scene: &Scene,
    camera: &mut impl RenderCamera,
) -> Vec<[u8; 3]> {
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;
    renderer.render(scene, camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

/// Two planes 1 apart, 1000 away, from a near plane of a tenth of a
/// millimetre: the usual depth buffer has one value for both, so the one drawn
/// last is seen.
#[test]
fn near_and_far_surfaces_keep_their_order() {
    let _gpu = gpu();
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 1e-4, 1e6);
    let scene = Scene::new();
    let geometry = Rc::new(plane_geometry(4000.0, 4000.0, 1, 1));
    // The nearer one first: `render_order` keeps them in this order.
    for (order, z, hex) in [(0, -1000.0, 0xff0000), (1, -1001.0, 0x00ff00)] {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::from_hex(hex);
        let plane = Mesh::new(geometry.clone(), material);
        plane.borrow_mut().position.z = z;
        plane.borrow_mut().render_order = f64::from(order);
        scene.add(&plane);
    }
    let red = |pixels: &[[u8; 3]]| pixels.iter().filter(|p| **p == [255, 0, 0]).count();

    let usual = draw(RendererParameters::default(), &scene, &mut camera);
    assert!(red(&usual) < SIZE * SIZE / 2, "{} red", red(&usual));
    for (name, parameters) in depth_buffers() {
        let pixels = draw(parameters, &scene, &mut camera);
        assert_eq!(red(&pixels), SIZE * SIZE, "{name}");
    }
}

/// A box over a floor. The depth a shadow map holds and the depth it is
/// compared with are both the renderer's kind, for each kind of shadow
/// camera, so the shadow falls where it does without the parameter.
#[test]
fn shadows_fall_in_the_same_place() {
    let _gpu = gpu();
    let white = Color::from_hex(0xffffff);
    let lights: [(&str, ObjectRef); 3] = [
        ("directional", DirectionalLight::new(white, 3.0)),
        ("spot", SpotLight::new(white, 200.0)),
        ("point", PointLight::new(white, 200.0, 0.0)),
    ];
    for (kind, light) in lights {
        let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
        camera.node.borrow_mut().position.set(0.0, 10.0, 4.0);
        camera.look_at(&Vector3::ZERO);

        let scene = Scene::new();
        let material = || MeshStandardNodeMaterial::standard(white, 1.0, 0.0);
        let floor = Mesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), material());
        {
            let mut floor = floor.borrow_mut();
            floor.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
            floor.receive_shadow = true;
        }
        scene.add(&floor);
        let caster = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material());
        {
            let mut caster = caster.borrow_mut();
            caster.position.set(0.0, 2.0, 0.0);
            caster.cast_shadow = true;
        }
        scene.add(&caster);
        light.borrow_mut().position.set(3.0, 6.0, 0.0);
        scene.add(&light);

        let unshadowed = draw(RendererParameters::default(), &scene, &mut camera);
        light.borrow_mut().cast_shadow = true;
        let usual = draw(RendererParameters::default(), &scene, &mut camera);
        let differ = |a: &[[u8; 3]], b: &[[u8; 3]]| {
            let far = |(a, b): (&[u8; 3], &[u8; 3])| a[0].abs_diff(b[0]) > 16;
            a.iter().zip(b).filter(|pair| far(*pair)).count()
        };
        let shadow = differ(&unshadowed, &usual);
        assert!(shadow > 200, "{kind}: the shadow covers {shadow} pixels");

        for (name, parameters) in depth_buffers() {
            let pixels = draw(parameters, &scene, &mut camera);
            let moved = differ(&usual, &pixels);
            println!("{kind}, {name}: {moved} of {shadow} shadow pixels differ");
            assert!(moved * 50 < shadow, "{kind}, {name}: {moved} of {shadow}");
        }
    }
}
