//! `RendererParameters::logarithmic_depth_buffer` and `reversed_depth_buffer`,
//! drawn: what they are for, and that the same scene comes out of them with
//! and without shadows.
//!
//! Each test takes `GPU`: each frame builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use three_rs::addons::csm::{CsmParameters, CsmShadowNode};
use three_rs::addons::lights::SunLight;
use three_rs::addons::shadows::{TileShadowNode, TileShadowParameters};
use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::{PointLight, ShadowBaseNode, ShadowMapType, SpotLight};
use three_rs::materials::Side;
use three_rs::nodes::tsl::{float, is_background_depth, pass_depth_texture, vec4_join};
use three_rs::renderer::pass;
use three_rs::textures::TextureType;
use three_rs::{
    Color, CubeCamera, CubeRenderTarget, DirectionalLight, Mesh, MeshBasicNodeMaterial,
    MeshStandardNodeMaterial, PerspectiveCamera, RenderCamera, RenderPipeline, Renderer,
    RendererParameters, Scene, Vector3,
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
    let mut reversed = RendererParameters::default();
    reversed.reversed_depth_buffer = true;
    let mut stencil = reversed;
    stencil.stencil = true;
    // The reversed ones last: they leave the camera reversed.
    vec![
        ("logarithmic", logarithmic),
        ("reversed", reversed),
        ("reversed with a stencil", stencil),
    ]
}

fn draw(
    parameters: RendererParameters,
    scene: &Scene,
    camera: &mut impl RenderCamera,
) -> Vec<[u8; 3]> {
    draw_with_shadows(parameters, scene, camera, ShadowMapType::Pcf)
}

fn draw_with_shadows(
    parameters: RendererParameters,
    scene: &Scene,
    camera: &mut impl RenderCamera,
    shadow_map_type: ShadowMapType,
) -> Vec<[u8; 3]> {
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = shadow_map_type;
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

/// The parts of a frame that place something at the far plane or read depth
/// back: a sky, a background, a `pass()` and its view-space depth.
#[test]
fn the_far_plane_and_a_pass_are_the_same() {
    let _gpu = gpu();
    let frame = |parameters: RendererParameters| {
        // Its own scene: textures belong to the renderer's device.
        let sky = three_rs::addons::objects::SkyMesh::new();
        sky.mesh.borrow_mut().scale.set_scalar(1000.0);
        let scene = Scene::new();
        scene.add(&sky.mesh);
        let cube = Mesh::new(
            Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1)),
            MeshBasicNodeMaterial::new(),
        );
        scene.add(&cube);
        let scene = Rc::new(RefCell::new(scene));
        let camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
        camera.node.borrow_mut().position.z = 6.0;
        let camera = Rc::new(RefCell::new(camera));
        let mut renderer = Renderer::new(parameters).unwrap();
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(SIZE as f64, SIZE as f64);
        let scene_pass = pass(scene.clone(), camera.clone());
        let mut pipeline = RenderPipeline::new();
        // The view distance, over 20, in the box and 5 in the sky.
        let depth = scene_pass.view_z_node("depth").negate().div(20.0);
        pipeline.output_node = Some(vec4_join(vec![
            scene_pass.texture_node("output").x(),
            depth,
            is_background_depth(pass_depth_texture(&scene_pass.depth_texture()))
                .select(float(1.0), float(0.0)),
            float(1.0),
        ]));
        pipeline.render(&mut renderer);
        renderer.read_canvas_pixels().unwrap().2
    };
    let usual = frame(RendererParameters::default());
    let sky = usual.as_chunks::<4>().0.iter().filter(|p| p[2] == 255);
    assert!((1000..SIZE * SIZE - 1000).contains(&sky.count()));
    for (name, parameters) in depth_buffers() {
        // `isBackgroundDepth()` and a pass's depth are only of the renderer's
        // kind for a reversed one.
        if name == "logarithmic" {
            continue;
        }
        let pixels = frame(parameters);
        let apart = usual.iter().zip(&pixels).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(apart.unwrap() <= 1, "{name}: {apart:?} apart");
    }
}

/// `CubeCamera.update()` clears the depth between its faces, which share one
/// buffer, with a reversed depth buffer and `autoClear` off. Without that the
/// near square of one face hides the walls behind it in the next.
#[test]
fn a_cube_camera_clears_the_depth_between_faces() {
    let _gpu = gpu();
    let mut scene = Scene::new();
    let mesh = |size: f64, color: u32, side: Side| {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::from_hex(color);
        material.side = side;
        let geometry = box_geometry(size, size, size, 1, 1, 1);
        Mesh::new(Rc::new(geometry), material)
    };
    scene.add(&mesh(20.0, 0xffffff, Side::Back));
    let near = mesh(1.0, 0xff0000, Side::Front);
    near.borrow_mut().position.x = 3.0;
    scene.add(&near);

    let mut parameters = RendererParameters::default();
    parameters.reversed_depth_buffer = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.auto_clear = false;
    let target = CubeRenderTarget::new(64, TextureType::UnsignedByte).unwrap();
    let mut camera = CubeCamera::new(0.1, 100.0, target);
    camera.update(&mut renderer, &mut scene);
    let faces = (0..6).filter(|face| {
        let texture = &camera.render_target.texture;
        let (_, _, pixels) = renderer.read_cube_pixels_rgba8(texture, *face, 0).unwrap();
        let red = |p: &[u8; 4]| p[0] == 255 && p[1] == 0;
        pixels.as_chunks::<4>().0.iter().any(red)
    });
    assert_eq!(faces.count(), 1);
}

/// A box over a floor. The depth a shadow map holds and the depth it is
/// compared with are both the renderer's kind, for each kind of shadow
/// camera, so the shadow falls where it does without the parameter.
#[test]
fn shadows_fall_in_the_same_place() {
    let _gpu = gpu();
    let white = Color::from_hex(0xffffff);
    let directional = || DirectionalLight::new(white, 3.0);
    let (pcf, vsm) = (ShadowMapType::Pcf, ShadowMapType::Vsm);
    let lights: [(&str, ObjectRef, ShadowMapType); 9] = [
        ("directional", directional(), pcf),
        ("directional, VSM", directional(), vsm),
        ("spot", SpotLight::new(white, 200.0), pcf),
        ("spot, VSM", SpotLight::new(white, 200.0), vsm),
        ("point", PointLight::new(white, 200.0, 0.0), pcf),
        ("point, VSM", PointLight::new(white, 200.0, 0.0), vsm),
        ("sun", SunLight::new(white, 3.0), pcf),
        ("tiles", directional(), pcf),
        ("cascades", directional(), pcf),
    ];
    for (kind, light, shadow_map_type) in lights {
        // The two that take over a light's shadow hold textures, which belong
        // to one renderer's device.
        let draw = |parameters, scene: &Scene, camera: &mut PerspectiveCamera| {
            let node: Option<Rc<dyn ShadowBaseNode>> = match kind {
                "tiles" => Some(TileShadowNode::new(&light, TileShadowParameters::default())),
                "cascades" => Some(CsmShadowNode::new(
                    &light,
                    CsmParameters {
                        max_far: 50.0,
                        ..CsmParameters::default()
                    },
                )),
                _ => None,
            };
            if let Some(node) = node {
                let mut light = light.borrow_mut();
                let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
                shadow.shadow_base_node = Some(node);
            }
            draw_with_shadows(parameters, scene, camera, shadow_map_type)
        };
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
        // Of the usual 500, a VSM's half floats would hold the far half of the
        // depths, where a reversed map has this scene, to a quarter of a unit.
        // What receives one is drawn into it, so it needs a bias.
        if shadow_map_type == vsm {
            let mut light = light.borrow_mut();
            let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.camera.set_far(20.0);
            shadow.bias = -0.01;
        }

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
            // The width of a VSM's edge follows from how far apart its depths
            // are, which a logarithm changes.
            if shadow_map_type == vsm && name == "logarithmic" {
                continue;
            }
            let pixels = draw(parameters, &scene, &mut camera);
            let moved = differ(&usual, &pixels);
            println!("{kind}, {name}: {moved} of {shadow} shadow pixels differ");
            // Three's tiles have no shadow with a logarithmic depth buffer: they
            // are drawn through an `ArrayCamera`, a perspective camera to
            // `NodeMaterial.setupDepth()`, and read as an orthographic map.
            if kind == "tiles" && name == "logarithmic" {
                assert_eq!(moved, shadow);
                continue;
            }
            assert!(moved * 50 < shadow, "{kind}, {name}: {moved} of {shadow}");
        }
    }
}
