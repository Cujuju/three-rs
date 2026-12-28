//! Port of `three.js/examples/webgpu_shadowmap_csm.html`, calling the
//! three-rs API the way the page calls three.js.
//!
//! Two rows of 40 boxes run away from the camera over a floor. One directional
//! light shadows all of it out to `maxFar = 1000` through a `CSMShadowNode`:
//! four 2048² maps, each fitted to one slice of the camera's frustum (see
//! `docs/nodes.md` §102).
//!
//! The page's GUI has no counterpart here; [`App`] keeps what its callbacks
//! reach, and [`set_orthographic`] is the one that does more than set a field.

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::csm::{CsmHelper, CsmMode, CsmParameters, CsmShadowNode};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    box_geometry, plane_geometry, AmbientLight, Color, DirectionalLight, Mesh,
    MeshPhongNodeMaterial, ObjectRef, OrthographicCamera, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub ortho_camera: OrthographicCamera,
    /// `params.orthographic`.
    pub orthographic: bool,
    pub controls: OrbitControls,
    pub csm: Rc<CsmShadowNode>,
    pub csm_helper: CsmHelper,
    pub csm_directional_light: ObjectRef,
}

/// The page's `updateOrthoCamera()`.
fn update_ortho_camera(app: &mut App) {
    let node = app.camera.node.borrow();
    let size = app.controls.target.distance_to(&node.position);
    let aspect = app.camera.aspect;
    let ortho_camera = &mut app.ortho_camera;

    ortho_camera.left = size * aspect / -2.0;
    ortho_camera.right = size * aspect / 2.0;

    ortho_camera.top = size / 2.0;
    ortho_camera.bottom = size / -2.0;
    ortho_camera.object.position = node.position;
    ortho_camera.object.set_rotation_from_euler(&node.rotation);
    ortho_camera.update_projection_matrix();
}

pub fn init() -> App {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x454e61));
    let mut camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 5000.0);
    let ortho_camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 2000.0);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = FRAC_PI_2;
    camera.node.borrow_mut().position.set(60.0, 60.0, 0.0);
    controls.target.set(-100.0, 10.0, 0.0);
    controls.update(&mut camera, None);

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.5));

    let mut light_position = Vector3::new(-1.0, -1.0, -1.0);
    light_position.normalize().multiply_scalar(-200.0);

    let additional_directional_light = DirectionalLight::new(Color::from_hex(0x000020), 1.5);
    additional_directional_light.borrow_mut().position = light_position;
    scene.add(&additional_directional_light);

    let csm_directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    let csm = CsmShadowNode::new(
        &csm_directional_light,
        CsmParameters {
            cascades: 4,
            max_far: 1000.0,
            mode: CsmMode::Practical,
            ..CsmParameters::default()
        },
    );
    {
        let mut object = csm_directional_light.borrow_mut();
        object.cast_shadow = true;
        object.position = light_position;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(2048.0, 2048.0);
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(2000.0);
        shadow.camera.set_bounds(-1000.0, 1000.0, 1000.0, -1000.0);
        shadow.shadow_base_node = Some(csm.clone());
    }
    scene.add(&csm_directional_light);

    let csm_helper = CsmHelper::new(&csm);
    csm_helper.node.borrow_mut().visible = false;
    scene.add(&csm_helper.node);

    let floor = Mesh::new(
        Rc::new(plane_geometry(10000.0, 10000.0, 8, 8)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0x252a34)),
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-FRAC_PI_2, 0.0, 0.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&floor);

    let materials = [
        MeshPhongNodeMaterial::phong(Color::from_hex(0x08d9d6)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xff2e63)),
    ];
    let geometry = Rc::new(box_geometry(10.0, 10.0, 10.0, 1, 1, 1));

    let mut random = DeterministicRandom::new();
    for i in 0..40 {
        for (row, z) in [30.0, -30.0].into_iter().enumerate() {
            let cube = Mesh::new(geometry.clone(), materials[(i + row) % 2].clone());
            {
                let mut object = cube.borrow_mut();
                object.cast_shadow = true;
                object.receive_shadow = true;
                object.position.set(-(i as f64) * 25.0, 20.0, z);
                object.scale.y = random.next() * 2.0 + 6.0;
            }
            scene.add(&cube);
        }
    }

    App {
        renderer,
        scene,
        camera,
        ortho_camera,
        orthographic: false,
        controls,
        csm,
        csm_helper,
        csm_directional_light,
    }
}

/// The GUI's `orthographic` toggle. The page's callback refits the cascades to
/// the orthographic camera as the last frame left it; `animate()` updates the
/// camera and refits them again before they are drawn.
pub fn set_orthographic(app: &mut App, value: bool) {
    app.orthographic = value;
    if value {
        app.csm.update_frustums(&app.ortho_camera);
    } else {
        app.csm.update_frustums(&app.camera);
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.camera.update_matrix_world();
    app.controls.update(&mut app.camera, None);

    if app.orthographic {
        update_ortho_camera(app);
        app.csm.update_frustums(&app.ortho_camera);
        app.csm_helper.update();
        app.renderer.render(&app.scene, &mut app.ortho_camera);
    } else {
        app.csm_helper.update();
        app.renderer.render(&app.scene, &mut app.camera);
    }
}

/// The page's `resize` listener.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    update_ortho_camera(app);
    if app.orthographic {
        app.csm.update_frustums(&app.ortho_camera);
    } else {
        app.csm.update_frustums(&app.camera);
    }

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_shadowmap_csm.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
