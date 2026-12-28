//! Port of `three.js/examples/webgpu_materials_retroreflection.html`, calling
//! the three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Five traffic cones on wet asphalt at night, seen by the light of a lamp on
//! the camera. Their two bands are a `MeshPhysicalNodeMaterial` with
//! `retroreflectivity: 1`, whose specular lobe points back at the eye, so they
//! light up where the lamp is.
//!
//! The settings are methods and fields of [`App`], where the page has a panel
//! for them.
//!
//! Things the page does that are easy to lose:
//!
//! * **A second light mirrors the lamp under the ground**, at 0.35 of its
//!   intensity, so the bands light up in the floor's reflection too.
//! * **The floor's reflection is its `emissiveNode`**: a `reflector()` whose
//!   uv is offset by the bump, blurred by `hashBlur()` with 32 taps.
//! * **The night environment is not in the scene.** It is drawn once, by
//!   `PMREMGenerator.fromScene( environment, 0.02 )`.

use std::cell::{RefCell, RefMut};
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::extras::Shape;
use three_rs::geometries::{
    cylinder_geometry_full, extrude_geometry, plane_geometry, sphere_geometry,
    ExtrudeGeometryOptions,
};
use three_rs::materials::Side;
use three_rs::math::math_utils::lerp;
use three_rs::nodes::display::{bloom, hash_blur_with, BloomNode, HashBlurOptions};
use three_rs::nodes::materialx::mx_noise_float;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use three_rs::nodes::tsl::{
    color, float, fwidth, material_color, material_roughness, mix, position_local, position_world,
    transform_normal_to_view, vec2, vec2_join, vec3_join,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    box_geometry, pass, Background, BufferGeometry, Color, ColorSpace, Fog, Group, Mesh,
    MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PassNode,
    PerspectiveCamera, PointLight, RenderPipeline, Renderer, RendererParameters, Scene,
    ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `params.flashLight`.
const FLASH_LIGHT: f64 = 5.0;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    pub front_light: ObjectRef,
    pub reflected_flash_light: ObjectRef,
    /// The ten meshes that share the page's `bandMaterial`.
    pub bands: Vec<ObjectRef>,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(2.3, 1.32, 3.25);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x0f131a)));
    scene.fog = Some(Fog::new(Color::from_hex(0x0f131a), 4.0, 18.0).into());
    scene.add(&camera.node);

    // camera-mounted LED flashlight (~6500K = sRGB white)
    let front_light = PointLight::new(Color::from_hex(0xffffff), FLASH_LIGHT, 12.0);
    camera.node.add(&front_light);

    // the flashlight's mirror image below the ground: it stands in for the
    // puddle-bounced beam, so the retro bands also light up in the reflection
    let reflected_flash_light =
        PointLight::new(Color::from_hex(0xffffff), FLASH_LIGHT * 0.35, 12.0);
    scene.add(&reflected_flash_light);

    create_floor(&scene);
    let bands = create_cones(&scene);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let environment =
        PmremEnvironment::from_scene(&mut renderer, &mut create_night_environment(), 0.02).unwrap();
    scene.environment = Some(environment.handle());

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.33, 0.0);
    controls.max_polar_angle = PI / 2.0 - 0.05; // keep the camera above the ground
    controls.enable_damping = true;
    controls.update(&mut camera, None);

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let mut render_pipeline = RenderPipeline::new();

    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");

    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![0.15]);

    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        front_light,
        reflected_flash_light,
        bands,
        scene_pass,
        bloom_pass,
        render_pipeline,
    }
}

/// The colour of the page's `skyMaterial`: faint city glow at the horizon
/// fading to a dark zenith.
pub fn sky_color() -> NodeRef {
    mix(
        color(0x05070c),
        color(0x2a3148),
        position_local().normalize().y().abs().one_minus().pow(4.0),
    )
}

/// The colour of the page's `buildingMaterial`: distant buildings with sparse
/// lit windows.
pub fn building_color() -> NodeRef {
    let cell = vec2_join(vec![
        position_world()
            .x()
            .add(position_world().z().mul(1.7))
            .mul(3.0),
        position_world().y().mul(2.5),
    ]);
    let cell_uv = cell.fract();
    let window = cell_uv
        .x()
        .smoothstep(0.15, 0.3)
        .mul(cell_uv.x().smoothstep(0.7, 0.85).one_minus())
        .mul(cell_uv.y().smoothstep(0.2, 0.35))
        .mul(cell_uv.y().smoothstep(0.65, 0.8).one_minus());
    let lit = mx_noise_float(cell.floor().mul(0.731).add(0.37), 1.0, 0.0).smoothstep(0.0, 0.1);
    let window_color = mix(
        color(0x88a8ff),
        color(0xffc16b),
        mx_noise_float(cell.floor().mul(0.317), 1.0, 0.0)
            .add(1.0)
            .mul(0.5),
    );
    mix(color(0x05060a), window_color.mul(12.0), window.mul(lit))
}

fn create_night_environment() -> Scene {
    let environment = Scene::new();

    let mut sky_material = MeshBasicNodeMaterial::new();
    sky_material.side = Side::Back;
    sky_material.color_node = Some(sky_color());
    environment.add(&Mesh::new(
        Rc::new(sphere_geometry(10.0, 32, 16)),
        sky_material,
    ));

    let mut building_material = MeshBasicNodeMaterial::new();
    building_material.color_node = Some(building_color());

    for i in 0..8 {
        let i = f64::from(i);
        let angle = (i / 8.0) * PI * 2.0 + 0.35;
        let height = 2.5 + ((i * 2.7) % 3.5);
        let building = Mesh::new(
            Rc::new(box_geometry(2.0, height, 1.0, 1, 1, 1)),
            building_material.clone(),
        );
        building.borrow_mut().position.set(
            angle.cos() * 9.0,
            height / 2.0 - 0.5,
            angle.sin() * 9.0,
        );
        building.look_at(&Vector3::new(0.0, height / 2.0 - 0.5, 0.0));
        environment.add(&building);
    }

    // street lamps: sodium and LED
    let basic = |r: f64, g: f64, b: f64| {
        let mut material = MeshBasicNodeMaterial::new();
        material.color.set_rgb(r, g, b, ColorSpace::LinearSrgb);
        material
    };
    let warm_lamp_material = basic(18.0, 11.0, 4.0);
    let cool_lamp_material = basic(7.0, 9.0, 13.0);

    for i in 0..6 {
        let angle = (f64::from(i) / 6.0) * PI * 2.0 + 0.7;
        let lamp = Mesh::new(
            Rc::new(sphere_geometry(0.35, 32, 16)),
            if i % 3 == 2 {
                cool_lamp_material.clone()
            } else {
                warm_lamp_material.clone()
            },
        );
        lamp.borrow_mut().position.set(
            angle.cos() * 8.0,
            2.5 + f64::from(i % 3),
            angle.sin() * 8.0,
        );
        environment.add(&lamp);
    }

    // moon
    let moon = Mesh::new(Rc::new(sphere_geometry(0.6, 32, 16)), basic(2.5, 3.0, 4.0));
    moon.borrow_mut().position.set(4.0, 7.0, -5.0);
    environment.add(&moon);

    environment
}

/// The page's floor material, and the reflector it samples.
pub fn create_floor_material() -> (ReflectorNode, MeshStandardNodeMaterial) {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x1b1e23), 0.6, 0.0);

    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5;
    let mut reflection = reflector(parameters);
    reflection.target().borrow_mut().rotate_x(-FRAC_PI_2);

    let position = position_world().xz();

    // fade procedural detail as its period approaches the pixel footprint,
    // which grows anisotropically at grazing angles and with distance
    let bandlimit = |p: NodeRef| fwidth(p).length().smoothstep(0.5, 1.5).one_minus();
    let noise = |p: NodeRef| mx_noise_float(p, 1.0, 0.0);

    // asphalt: tonal grain and broad worn patches
    let grain = noise(position.mul(60.0))
        .mul(bandlimit(position.mul(60.0)))
        .mul(0.2);
    let patches = noise(position.mul(1.5)).mul(0.08);
    let asphalt = material_color().mul(grain.add(patches).add(1.0));

    // puddles: flat, dark and mirror-like
    let puddle = noise(position.mul(0.45).add(6.27)).smoothstep(0.25, 0.45);

    // bump: heightfield normal from finite differences of a fine noise, flattened in puddles
    let bump_noise = |p: NodeRef| noise(p.mul(180.0));
    let e = 0.002;
    let strength = puddle
        .one_minus()
        .mul(bandlimit(position.mul(180.0)))
        .mul(0.0015);
    let h = bump_noise(position.clone());
    let hx = bump_noise(position.add(vec2(e, 0.0)));
    let hz = bump_noise(position.add(vec2(0.0, e)));
    let bump = vec3_join(vec![
        h.sub(hx).mul(strength.clone()),
        hz.sub(h).mul(strength),
        float(e),
    ])
    .normalize();

    material.normal_node = Some(transform_normal_to_view(bump.clone()));

    // the surface relief wobbles the reflection; puddles stay calm
    reflection.uv_node = reflection.uv_node.add(bump.xy().mul(0.03));

    material.color_node = Some(mix(asphalt.clone(), asphalt.mul(0.3), puddle.clone()));
    material.roughness_node = Some(mix(
        noise(position.mul(50.0))
            .mul(bandlimit(position.mul(50.0)))
            .mul(0.15)
            .add(material_roughness()),
        0.05,
        puddle.clone(),
    ));

    // rain-soaked: the whole surface reflects, streaky on wet asphalt and sharpest in the puddles
    let wetness = mix(0.15, 0.7, puddle.clone());
    let reflection_blur = mix(0.08, 0.005, puddle);
    let mut options = HashBlurOptions::default();
    options.repeats = float(32.0);
    let blurred = {
        let uv_node = reflection.uv_node.clone();
        let reflection = reflection.clone();
        hash_blur_with(
            move |uv| reflection.sample(uv),
            uv_node,
            reflection_blur.clone(),
            options,
        )
    };
    material.emissive_node = Some(blurred.rgb().mul(wetness));

    (reflection, material)
}

fn create_floor(scene: &Scene) {
    let (reflection, material) = create_floor_material();
    scene.add(&reflection.target());

    let floor = Mesh::new(Rc::new(plane_geometry(40.0, 40.0, 1, 1)), material);
    floor.borrow_mut().rotate_x(-FRAC_PI_2);
    scene.add(&floor);
}

/// The page's `orangeMaterial`. Worn plastic: uncorrelated noise on roughness
/// and tone.
pub fn orange_material() -> MeshPhysicalNodeMaterial {
    let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xff6a00), 0.45, 0.0);
    material.roughness_node = Some(
        mx_noise_float(position_local().mul(30.0), 1.0, 0.0)
            .mul(0.2)
            .add(material_roughness()),
    );
    material.color_node = Some(
        material_color().mul(
            mx_noise_float(position_local().add(7.3).mul(20.0), 1.0, 0.0)
                .mul(0.1)
                .add(1.0),
        ),
    );
    material
}

/// The page's `bandMaterial`.
pub fn band_material() -> MeshPhysicalNodeMaterial {
    let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xf7f0d6), 0.22, 0.0);
    material.retroreflectivity = 1.0;
    material
}

fn create_cones(scene: &Scene) -> Vec<ObjectRef> {
    let orange_material = orange_material();
    let band_material = band_material();

    let count = 5;
    let radius = 1.1;
    let mut all_bands = Vec::new();

    for i in 0..count {
        let cone = create_cone(&orange_material, &band_material, &mut all_bands);
        let angle = (f64::from(i) / f64::from(count)) * PI * 2.0;
        cone.borrow_mut()
            .position
            .set(angle.cos() * radius, 0.0, angle.sin() * radius);
        scene.add(&cone);
    }

    all_bands
}

fn create_cone(
    orange_material: &MeshPhysicalNodeMaterial,
    band_material: &MeshPhysicalNodeMaterial,
    all_bands: &mut Vec<ObjectRef>,
) -> ObjectRef {
    let cone = Group::new();

    let base = Mesh::new(
        Rc::new(create_base_geometry(0.42, 0.04, 0.08)),
        orange_material.clone(),
    );
    cone.add(&base);

    let body_height = 0.71;
    let body_bottom = 0.04;
    let body_radius_bottom = 0.17;
    let body_radius_top = 0.035;

    let body = Mesh::new(
        Rc::new(cylinder_geometry_full(
            body_radius_top,
            body_radius_bottom,
            body_height,
            96,
            1,
            false,
            0.0,
            PI * 2.0,
        )),
        orange_material.clone(),
    );
    body.borrow_mut().position.y = body_bottom + body_height * 0.5;
    cone.add(&body);

    let bands = [
        (body_bottom + body_height * 0.6, 0.10),
        (body_bottom + body_height * 0.4, 0.06),
    ];

    for (center, height) in bands {
        let radius_at = |y: f64| {
            let t = ((y - body_bottom) / body_height).clamp(0.0, 1.0);
            lerp(body_radius_bottom, body_radius_top, t) * 1.01
        };
        let band = Mesh::new(
            Rc::new(cylinder_geometry_full(
                radius_at(center + height * 0.5),
                radius_at(center - height * 0.5),
                height,
                96,
                1,
                true,
                0.0,
                PI * 2.0,
            )),
            band_material.clone(),
        );
        band.borrow_mut().position.y = center;
        cone.add(&band);
        all_bands.push(band);
    }

    cone
}

/// A rounded square plate.
fn create_base_geometry(size: f64, thickness: f64, radius: f64) -> BufferGeometry {
    let half = size / 2.0;

    let mut shape = Shape::new();
    shape.move_to(-half + radius, -half);
    shape.line_to(half - radius, -half);
    shape.absarc(half - radius, -half + radius, radius, -PI / 2.0, 0.0, false);
    shape.line_to(half, half - radius);
    shape.absarc(half - radius, half - radius, radius, 0.0, PI / 2.0, false);
    shape.line_to(-half + radius, half);
    shape.absarc(-half + radius, half - radius, radius, PI / 2.0, PI, false);
    shape.line_to(-half, -half + radius);
    shape.absarc(-half + radius, -half + radius, radius, PI, PI * 1.5, false);

    let mut options = ExtrudeGeometryOptions::default();
    options.depth = thickness;
    options.bevel_enabled = false;
    let mut geometry = extrude_geometry(&[shape], &options);
    geometry.rotate_x(-FRAC_PI_2);

    geometry
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    let position = {
        let mut camera = app.camera.borrow_mut();
        app.controls.update(&mut camera, None);
        let position = camera.node.borrow().position;
        position
    };

    let intensity = app.front_light.borrow().light().unwrap().light.intensity;
    {
        let mut light = app.reflected_flash_light.borrow_mut();
        light.position.set(position.x, -position.y, position.z);
        light.light_mut().unwrap().light.intensity = intensity * 0.35;
    }

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_retroreflection.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
