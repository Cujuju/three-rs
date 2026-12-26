//! GPU verification for `RectAreaLight` on Standard and Physical (including
//! clearcoat) materials: front-face illumination, back-face bailout,
//! clearcoat specular contribution, dynamic transform/dimension updates, and
//! PBR-only filtering (Phong ignores rect area lights).

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::geometries::{box_geometry, plane_geometry, torus_knot_geometry};
use three_rs::nodes::tsl::{checker, uv};
use three_rs::nodes::RectAreaLightNode;
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RectAreaLight, Renderer,
    RendererParameters, Scene, Vector3,
};

const W: u32 = 64;
const H: u32 = 64;

fn center_rgb(pixels: &[u8]) -> [u8; 3] {
    let i = ((H as usize / 2) * W as usize + W as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn mean_channel(pixels: &[u8], ch: usize) -> f64 {
    let sum: u64 = pixels.as_chunks::<4>().0.iter().map(|p| p[ch] as u64).sum();
    sum as f64 / (W * H) as f64
}

fn make_renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

fn make_camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 6.0);
    camera.update_matrix_world();
    camera
}

#[test]
fn rect_area_light_illuminates_standard_front_and_bails_on_back() {
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let plane = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.6, 0.0),
    );
    // Light sits at z = 3, shining along local -Z towards the plane at z = 0.
    let light = RectAreaLight::new(Color::from_hex(0xff4020), 4.0, 2.0, 2.0);
    light.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&plane);
    scene.add(&light);

    renderer.render(&scene, &mut camera);
    let (_, _, front_pixels) = renderer.read_canvas_pixels().unwrap();
    let front = center_rgb(&front_pixels);
    assert!(
        front[0] > 120 && front[0] > front[1] && front[1] > front[2],
        "expected warm red-orange illumination on front side, got {front:?}"
    );

    // Rotating the light 180 deg makes it shine along +Z, away from the plane.
    // LTC_Evaluate bails when P is behind the light plane -> black.
    light.borrow_mut().set_rotation(0.0, PI, 0.0);
    renderer.render(&scene, &mut camera);
    let (_, _, back_pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(
        center_rgb(&back_pixels),
        [0, 0, 0],
        "surface behind the RectAreaLight plane must receive no light"
    );

    // Facing the plane again with a much larger light increases illumination.
    light.borrow_mut().set_rotation(0.0, 0.0, 0.0);
    {
        let mut obj = light.borrow_mut();
        let l = obj.light_mut().unwrap();
        l.width = 8.0;
        l.height = 8.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, wide_pixels) = renderer.read_canvas_pixels().unwrap();
    assert!(
        mean_channel(&wide_pixels, 0) > mean_channel(&front_pixels, 0),
        "wider RectAreaLight should brighten the plane ({} vs {})",
        mean_channel(&wide_pixels, 0),
        mean_channel(&front_pixels, 0),
    );
}

#[test]
fn rect_area_light_clearcoat_adds_specular_lobe_on_physical_material() {
    let mut renderer = make_renderer();
    let mut camera = make_camera();

    // Very rough dark base so the smooth clearcoat reflection dominates.
    let render_with_clearcoat =
        |renderer: &mut Renderer, camera: &mut PerspectiveCamera, cc: f64| {
            let mut mat = MeshBasicNodeMaterial::physical(Color::from_hex(0x080808), 1.0, 0.0);
            mat.clearcoat = cc;
            mat.clearcoat_roughness = 0.05;

            let plane = Mesh::new(Rc::new(plane_geometry(4.0, 4.0, 1, 1)), mat);
            let light = RectAreaLight::new(Color::from_hex(0xffffff), 5.0, 2.0, 2.0);
            light.borrow_mut().position.set(0.0, 0.0, 3.0);

            let mut scene = Scene::new();
            scene.set_background(Color::from_hex(0x000000));
            scene.add(&plane);
            scene.add(&light);

            renderer.render(&scene, camera);
            let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
            center_rgb(&pixels)
        };

    let base_only = render_with_clearcoat(&mut renderer, &mut camera, 0.0);
    let with_coat = render_with_clearcoat(&mut renderer, &mut camera, 1.0);
    assert!(
        with_coat[0] > base_only[0] + 40,
        "clearcoat should add a bright directRectArea reflection: base={base_only:?} coat={with_coat:?}"
    );
}

#[test]
fn rect_area_light_is_ignored_by_phong_and_supports_explicit_set_ltc() {
    RectAreaLightNode::set_ltc(RectAreaLightTexturesLib::init());

    let mut renderer = make_renderer();
    let mut camera = make_camera();

    let plane = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
    );
    let light = RectAreaLight::new(Color::from_hex(0xffffff), 5.0, 4.0, 4.0);
    light.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&plane);
    scene.add(&light);

    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(
        center_rgb(&pixels),
        [0, 0, 0],
        "Phong material must not be illuminated by RectAreaLight"
    );

    // `ShadowNodeMaterial` + `RectAreaLight` (which casts no shadow) must
    // build and render transparently, showing the background unchanged.
    let shadow_plane = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshBasicNodeMaterial::shadow(),
    );
    let mut shadow_scene = Scene::new();
    shadow_scene.set_background(Color::from_hex(0x00ff00));
    shadow_scene.add(&shadow_plane);
    shadow_scene.add(&light);
    renderer.render(&shadow_scene, &mut camera);
    let (_, _, shadow_pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(
        center_rgb(&shadow_pixels),
        [0, 255, 0],
        "ShadowNodeMaterial with RectAreaLight must remain transparent"
    );
}

/// Three-light scene matching `webgpu_lights_rectarealight.html` (without
/// `RectAreaLightHelper`, which is out of scope): camera at `(0, 5, -15)`
/// looking at `(0, 5.5, 0)`, so blue (`x=+5`) reflects on the left of the
/// checkerboard floor, green (`x=0`) in the centre, and red (`x=-5`) on the
/// right.
#[test]
fn three_rect_area_lights_match_scene_orientation_and_floor_reflections() {
    let w = 400u32;
    let h = 250u32;
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(w as f64, h as f64);

    let mut camera = PerspectiveCamera::new(45.0, w as f64 / h as f64, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(0.0, 5.0, -15.0);
    camera.look_at(&Vector3::new(0.0, 5.5, 0.0));
    camera.update_matrix_world();

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let rect1 = RectAreaLight::new(Color::from_hex(0xff0000), 5.0, 4.0, 10.0);
    rect1.borrow_mut().position.set(-5.0, 6.0, 5.0);
    scene.add(&rect1);

    let rect2 = RectAreaLight::new(Color::from_hex(0x00ff00), 5.0, 4.0, 10.0);
    rect2.borrow_mut().position.set(0.0, 6.0, 5.0);
    scene.add(&rect2);

    let rect3 = RectAreaLight::new(Color::from_hex(0x0000ff), 5.0, 4.0, 10.0);
    rect3.borrow_mut().position.set(5.0, 6.0, 5.0);
    scene.add(&rect3);

    let mut floor_mat = MeshBasicNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    floor_mat.roughness_node = Some(checker(uv().mul(400.0)));
    let floor = Mesh::new(
        Rc::new(box_geometry(2000.0, 0.1, 2000.0, 1, 1, 1)),
        floor_mat,
    );
    scene.add(&floor);

    let knot_mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 0.0);
    let knot = Mesh::new(
        Rc::new(torus_knot_geometry(1.5, 0.5, 200, 16, 2.0, 3.0)),
        knot_mat,
    );
    knot.borrow_mut().position.set(0.0, 5.5, 0.0);
    scene.add(&knot);

    renderer.render(&scene, &mut camera);
    let (rw, _rh, pixels) = renderer.read_canvas_pixels().unwrap();

    // Sample the floor band (y in 210..245) in left / centre / right thirds.
    let band_mean = |x0: u32, x1: u32| -> [f64; 3] {
        let mut sums = [0u64; 3];
        let mut n = 0u64;
        for y in 210..245 {
            for x in x0..x1 {
                let i = (y * rw + x) as usize * 4;
                sums[0] += pixels[i] as u64;
                sums[1] += pixels[i + 1] as u64;
                sums[2] += pixels[i + 2] as u64;
                n += 1;
            }
        }
        sums.map(|s| s as f64 / n as f64)
    };
    let left = band_mean(80, 160);
    let mid = band_mean(170, 230);
    let right = band_mean(240, 320);

    assert!(
        left[2] > left[0] + 20.0 && left[2] > left[1] + 20.0,
        "left floor should reflect blue light: {left:?}"
    );
    assert!(
        mid[1] > mid[0] + 20.0 && mid[1] > mid[2] + 20.0,
        "centre floor should reflect green light: {mid:?}"
    );
    assert!(
        right[0] > right[1] + 20.0 && right[0] > right[2] + 20.0,
        "right floor should reflect red light: {right:?}"
    );
}
