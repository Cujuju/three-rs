//! What one `render()` through an `ArrayCamera` draws per sub-camera
//! (`docs/nodes.md` §40): `WebGPUBackend.draw()`'s layers and frustum tests,
//! `ClippingGroup` planes kept in world space, and light positions taken into
//! each sub-camera's own view space. `webgpu_camera_array` cannot show any of
//! it: its sub-cameras all see everything, nothing is clipped, and its one
//! positioned light is directional.

use std::rc::Rc;

use three_rs::core::ObjectRef;
use three_rs::geometries::sphere_geometry;
use three_rs::math::{Plane, Vector3, Vector4};
use three_rs::objects::ClippingGroup;
use three_rs::{
    ArrayCamera, Color, Mesh, MeshBasicNodeMaterial, MeshPhongNodeMaterial, PerspectiveCamera,
    PointLight, Renderer, RendererParameters, Scene,
};

/// One sub-camera's square viewport.
const CELL: u32 = 32;

fn renderer(cells: usize, antialias: bool) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.antialias = antialias;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(CELL) * cells as f64, f64::from(CELL));
    renderer
}

/// Sub-cameras at `positions`, side by side, each looking at its target.
fn array_camera(positions: &[([f64; 3], [f64; 3])]) -> ArrayCamera {
    let cell = f64::from(CELL);
    let cameras = positions
        .iter()
        .enumerate()
        .map(|(i, ([x, y, z], [tx, ty, tz]))| {
            let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
            camera.viewport = Some(Vector4::new(i as f64 * cell, 0.0, cell, cell));
            camera.node.borrow_mut().position.set(*x, *y, *z);
            camera.look_at(&Vector3::new(*tx, *ty, *tz));
            camera.update_matrix_world();
            camera
        })
        .collect();
    let camera = ArrayCamera::new(cameras);
    camera.node.borrow_mut().position.z = 4.0;
    camera
}

fn red_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff0000);
    material
}

/// A red unlit sphere of radius 1 at `x`.
fn sphere(x: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(sphere_geometry(1.0, 16, 8)), red_material());
    mesh.borrow_mut().position.x = x;
    mesh
}

/// Renders and returns the draws the scene's objects took: the frame's draw
/// calls less those of an empty scene.
fn draws(renderer: &mut Renderer, scene: &Scene, camera: &mut ArrayCamera) -> u64 {
    renderer.render(&Scene::new(), &mut *camera);
    let empty = renderer.info().render.calls;
    renderer.render(scene, &mut *camera);
    renderer.info().render.calls - empty
}

/// The red channel at (`x`, `y`) of the viewport of sub-camera `cell`.
fn red(renderer: &mut Renderer, cell: u32, x: u32, y: u32) -> u8 {
    let (width, _, pixels) = renderer.read_canvas_pixels().unwrap();
    pixels[((y * width + cell * CELL + x) * 4) as usize]
}

/// Which sub-cameras' viewports show the object at their centre.
fn seen(renderer: &mut Renderer, cells: u32) -> Vec<bool> {
    (0..cells)
        .map(|cell| red(renderer, cell, CELL / 2, CELL / 2) > 200)
        .collect()
}

const FRONT: ([f64; 3], [f64; 3]) = ([0.0, 0.0, 4.0], [0.0, 0.0, 0.0]);
const BACK: ([f64; 3], [f64; 3]) = ([0.0, 0.0, -4.0], [0.0, 0.0, 0.0]);

#[test]
fn a_sub_camera_draws_only_the_layers_it_is_on() {
    let mut renderer = renderer(3, false);
    let scene = Scene::new();
    let mesh = sphere(0.0);
    mesh.borrow_mut().layers.set(1);
    scene.add(&mesh);

    let mut camera = array_camera(&[FRONT, FRONT, FRONT]);
    camera.node.borrow_mut().layers.enable(1);
    camera.cameras[1].node.borrow_mut().layers.set(1);
    camera.cameras[2].node.borrow_mut().layers.enable(1);

    assert_eq!(draws(&mut renderer, &scene, &mut camera), 2);
    assert_eq!(seen(&mut renderer, 3), [false, true, true]);

    // The array camera sees layer 1 and no sub-camera does: the object is on
    // the render list and no viewport draws it.
    camera.cameras[1].node.borrow_mut().layers.set(0);
    camera.cameras[2].node.borrow_mut().layers.set(0);
    assert_eq!(draws(&mut renderer, &scene, &mut camera), 0);
    assert_eq!(seen(&mut renderer, 3), [false, false, false]);
}

/// Three sub-cameras 20 apart, and an object in front of the last two.
#[test]
fn per_camera_frustum_culled_skips_the_sub_cameras_that_do_not_see_the_object() {
    let mut renderer = renderer(3, false);
    let scene = Scene::new();
    let meshes = [sphere(20.0), sphere(40.0)];
    for mesh in &meshes {
        scene.add(mesh);
    }
    let mut camera = array_camera(&[
        FRONT,
        ([20.0, 0.0, 4.0], [20.0, 0.0, 0.0]),
        ([40.0, 0.0, 4.0], [40.0, 0.0, 0.0]),
    ]);

    // Off, the default: each object some sub-camera sees is drawn by all.
    assert_eq!(draws(&mut renderer, &scene, &mut camera), 6);
    assert_eq!(seen(&mut renderer, 3), [false, true, true]);
    let (_, _, all) = renderer.read_canvas_pixels().unwrap();

    // On, one draw each, through the matrices of the sub-camera that is left.
    camera.per_camera_frustum_culled = true;
    assert_eq!(draws(&mut renderer, &scene, &mut camera), 2);
    assert!(renderer.read_canvas_pixels().unwrap().2 == all);

    // `object.frustumCulled = false` opts out here as it does everywhere.
    meshes[0].borrow_mut().frustum_culled = false;
    assert_eq!(draws(&mut renderer, &scene, &mut camera), 4);
    assert!(renderer.read_canvas_pixels().unwrap().2 == all);
}

#[test]
fn a_sub_camera_without_a_viewport_draws_into_the_one_that_is_set() {
    let mut renderer = renderer(2, false);
    let scene = Scene::new();
    scene.add(&sphere(0.0));
    let mut camera = array_camera(&[FRONT]);
    camera.cameras[0].viewport = None;

    renderer.render(&scene, &mut camera);
    // The whole canvas, so the sphere is centred between the two cells.
    assert!(red(&mut renderer, 0, CELL - 1, CELL / 2) > 200);
    assert!(red(&mut renderer, 1, 0, CELL / 2) > 200);
}

/// A sphere cut at `x = 0`, keeping `x < 0`, seen from the front and from
/// behind: the left half in one viewport and the right half in the other.
/// Planes projected through one view matrix would cut one of them wrong.
fn cut_by_a_world_space_plane(clip_intersection: bool, alpha_to_coverage: bool) {
    let mut renderer = renderer(2, alpha_to_coverage);
    let scene = Scene::new();
    let mut group = ClippingGroup {
        clip_intersection,
        ..Default::default()
    };
    group.clipping_planes = vec![Plane::new(Vector3::new(-1.0, 0.0, 0.0), 0.0)];
    let group = ClippingGroup::of(group);
    let mut material = red_material();
    material.alpha_to_coverage = alpha_to_coverage;
    let mesh = Mesh::new(Rc::new(sphere_geometry(1.0, 16, 8)), material);
    group.add(&mesh);
    scene.add(&group);

    let mut camera = array_camera(&[FRONT, BACK]);
    renderer.render(&scene, &mut camera);
    let (left, right) = (CELL / 2 - 4, CELL / 2 + 4);
    let shown = [(0, left), (0, right), (1, left), (1, right)]
        .map(|(cell, x)| red(&mut renderer, cell, x, CELL / 2) > 200);
    assert_eq!(shown, [true, false, false, true]);
}

/// `hardwareClipping()` where the device has `clip-distances`, `clipping()`'s
/// union loop where it does not.
#[test]
fn union_planes_cut_every_sub_camera_in_world_space() {
    cut_by_a_world_space_plane(false, false);
}

/// `clipping()`'s intersection loop, on any device.
#[test]
fn intersection_planes_cut_every_sub_camera_in_world_space() {
    cut_by_a_world_space_plane(true, false);
}

/// `clippingAlpha()`.
#[test]
fn alpha_to_coverage_planes_cut_every_sub_camera_in_world_space() {
    cut_by_a_world_space_plane(true, true);
}

/// A point light on the sphere's `-x` side, seen from the front and from
/// behind: it lights the left of one viewport and the right of the other.
#[test]
fn a_point_light_is_in_each_sub_cameras_view_space() {
    let mut renderer = renderer(2, false);
    let scene = Scene::new();
    let light = PointLight::new(Color::from_hex(0xffffff), 50.0, 0.0);
    light.borrow_mut().position.set(-4.0, 0.0, 0.0);
    scene.add(&light);
    scene.add(&Mesh::new(
        Rc::new(sphere_geometry(1.0, 32, 16)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff)),
    ));

    let mut camera = array_camera(&[FRONT, BACK]);
    renderer.render(&scene, &mut camera);
    let (left, right) = (CELL / 2 - 6, CELL / 2 + 6);
    let lit = [(0, left), (0, right), (1, left), (1, right)]
        .map(|(cell, x)| red(&mut renderer, cell, x, CELL / 2) > 60);
    assert_eq!(lit, [true, false, false, true]);
}
