//! Port of `three.js/examples/webgpu_lod_transition.html`, calling the
//! three-rs API the way the page calls three.js.
//!
//! A field of 625 statues, each a [`Lod`] of the statue near the camera and of
//! its [`Impostor`] in the distance, which crossfade over a band of distances
//! with complementary dithered masks, in the shadows too. The levels are tinted
//! to show which one draws each pixel.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::objects::Impostor;
use three_rs::addons::utils::ImpostorAtlas;
use three_rs::core::ObjectRef;
use three_rs::loaders::PlyLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{color, lod_dither, mix, uniform_settable, vec4_join};
use three_rs::nodes::Type;
use three_rs::objects::Lod;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Color, DirectionalLight, Fog, HemisphereLight, Mesh, MeshBasicNodeMaterial,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// Statues per side.
const COUNT: usize = 25;
const SPACING: f64 = 6.0;

/// The page's `parameters`, its GUI.
#[derive(Clone, Copy, Debug)]
pub struct Parameters {
    /// "LOD distance", 5 to 100.
    pub distance: f64,
    /// "Transition band", 0 to 1: with transitions, the band before the
    /// distance over which the levels crossfade.
    pub hysteresis: f64,
    /// "Tint levels".
    pub tint: bool,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            distance: 30.0,
            hysteresis: 0.4,
            tint: true,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub lods: Vec<ObjectRef>,
    /// The views the impostors draw.
    pub atlas: ImpostorAtlas,
    pub parameters: Parameters,
    /// The page's `stats` element: the statues, the ones in transition and the
    /// impostors of the frame.
    pub stats: (usize, usize, usize),
    tint: SettableValue,
}

pub fn init() -> App {
    let parameters = Parameters::default();

    // Colors the levels to show which one draws each pixel in the transitions.

    let (tint, tint_value) =
        uniform_settable(Type::F32, vec![if parameters.tint { 1.0 } else { 0.0 }]);

    let mut renderer_parameters = RendererParameters::default();
    renderer_parameters.antialias = true;
    let mut renderer = Renderer::new(renderer_parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.shadow_map_enabled = true;

    let mut scene = Scene::new();
    let sky = Color::from_hex(0xa8c0d8);
    scene.set_background(sky);
    scene.fog = Some(Fog::new(sky, 65.0, 185.0).into());

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 450.0);
    camera.node.borrow_mut().position.set(0.0, 6.0, 16.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.target.set(0.0, 2.0, 0.0);
    controls.max_polar_angle = PI * 0.48;
    controls.update(&mut camera, None);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xdfe8ff),
        Color::from_hex(0x5a5040),
        1.2,
    ));

    let sun = DirectionalLight::new(Color::from_hex(0xfff0dd), 2.5);
    {
        let mut sun = sun.borrow_mut();
        sun.position.set(20.0, 30.0, 15.0);
        sun.cast_shadow = true;
        let shadow = sun.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 4096.0;
        shadow.map_size.y = 4096.0;
        shadow.camera.set_bounds(-85.0, 85.0, 85.0, -85.0);
        shadow.camera.set_near(-80.0);
        shadow.camera.set_far(140.0);
    }
    scene.add(&sun);

    let ground = Mesh::new(
        Rc::new(plane_geometry(500.0, 500.0, 1, 1)),
        MeshBasicNodeMaterial::standard(Color::from_hex(0x7d7262), 0.95, 0.0),
    );
    {
        let mut ground = ground.borrow_mut();
        ground.set_rotation(-PI / 2.0, 0.0, 0.0);
        ground.receive_shadow = true;
    }
    scene.add(&ground);

    // The statue, 3 m high, standing on the ground.

    let mut geometry = PlyLoader::new()
        .load(three_rs::testing::three_js_dir().join("examples/models/ply/binary/Lucy100k.ply"))
        .unwrap();
    geometry.compute_vertex_normals();
    let bounds = geometry.compute_bounding_box().unwrap();
    let height = bounds.max.y - bounds.min.y;

    geometry.translate(
        -(bounds.min.x + bounds.max.x) / 2.0,
        -bounds.min.y,
        -(bounds.min.z + bounds.max.z) / 2.0,
    );
    geometry.scale(3.0 / height, 3.0 / height, 3.0 / height);

    let mut statue_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.55, 0.0);
    statue_material.color_node = Some(mix(color(0xd8d2c4), color(0xd85040), &tint));

    let statue = Mesh::new(Rc::new(geometry), statue_material);
    {
        let mut statue = statue.borrow_mut();
        statue.cast_shadow = true;
        statue.receive_shadow = true;
    }

    // The impostor, baked from the statue before the levels crossfade: outside
    // of a LOD the mask keeps every pixel.

    let atlas = ImpostorAtlas::new(&statue);

    // The masks of the statue and of its impostor are complementary in the
    // transitions, in the shadows too.

    {
        let mut material = atlas.material_mut();
        // The alpha is the coverage of the view.
        let albedo = material.color_node.take().unwrap();
        material.color_node = Some(vec4_join(vec![
            mix(albedo.rgb(), color(0x4070d8), &tint),
            albedo.a(),
        ]));
        material.mask_node = Some(lod_dither());
    }
    statue
        .borrow_mut()
        .payload
        .material_mut()
        .unwrap()
        .mask_node = Some(lod_dither());

    // A field of LOD objects: the statue near the camera, its impostor in the
    // distance.

    let mut random = DeterministicRandom::new();
    let mut lods = Vec::new();
    for z in 0..COUNT {
        for x in 0..COUNT {
            let impostor = Impostor::new(&atlas);
            {
                let mut impostor = impostor.borrow_mut();
                impostor.cast_shadow = true;
                impostor.receive_shadow = true;
            }

            let lod = Lod::new();
            {
                let mut node = lod.borrow_mut();
                node.payload.lod_mut().unwrap().transition = true;
                let at = |i: usize| (i as f64 - (COUNT - 1) as f64 / 2.0) * SPACING;
                node.position.set(at(x), 0.0, at(z));
                node.set_rotation(0.0, random.next() * PI * 2.0, 0.0);
            }

            let copy = statue.borrow().clone().into_node();
            Lod::add_level(&lod, &copy, 0.0, 0.0);
            Lod::add_level(&lod, &impostor, parameters.distance, parameters.hysteresis);

            scene.add(&lod);
            lods.push(lod);
        }
    }

    App {
        renderer,
        scene,
        camera,
        controls,
        lods,
        atlas,
        parameters,
        stats: (0, 0, 0),
        tint: tint_value,
    }
}

/// The GUI's `updateLevels()` and `onChange` of the tint: the distance of the
/// impostor and the band before it over which the statue fades into it.
pub fn set_parameters(app: &mut App, parameters: Parameters) {
    app.parameters = parameters;
    for lod in &app.lods {
        let mut node = lod.borrow_mut();
        let level = &mut node.payload.lod_mut().unwrap().levels_mut()[1];
        level.distance = parameters.distance;
        level.hysteresis = parameters.hysteresis;
    }
    app.tint.set(vec![if parameters.tint { 1.0 } else { 0.0 }]);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);

    // The levels selected by `Lod::update()` in this frame.

    let (mut impostors, mut transitions) = (0, 0);
    for lod in &app.lods {
        let node = lod.borrow();
        let lod = node.payload.lod().unwrap();
        if lod.transition_progress() > 0.0 {
            transitions += 1;
        } else if lod.current_level() == 1 {
            impostors += 1;
        }
    }
    app.stats = (
        app.lods.len() - impostors - transitions,
        transitions,
        impostors,
    );
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once; see `webgpu_postprocessing_ca`.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    let (statues, transitions, impostors) = app.stats;
    println!("{statues} statues, {transitions} in transition, {impostors} impostors");

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lod_transition.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
