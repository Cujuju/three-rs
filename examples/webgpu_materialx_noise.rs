//! Port of `three.js/examples/webgpu_materialx_noise.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Twenty-one spheres, each coloured by one of MaterialX's noises over the
//! uv or over the normal, and the last by a checkerboard on hexagonal tiles.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::text_geometry::{text_geometry, TextGeometryOptions};
use three_rs::core::ObjectRef;
use three_rs::geometries::sphere_geometry;
use three_rs::lights::PointLight;
use three_rs::loaders::{Font, FontLoader, HdrCubeTextureLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::materialx::{
    mx_cell_noise_float, mx_fractal_noise_vec3, mx_hextile_compute_blend_weights, mx_hextile_coord,
    mx_modulo, mx_noise_vec3, mx_unifiednoise2d, mx_unifiednoise3d, mx_worley_noise_float_2d,
    mx_worley_noise_float_3d, UnifiedNoise,
};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    dot, floor, int, mix, normal_world, time, uv, vec2, vec2_join, vec3, vec3_join,
};
use three_rs::nodes::NodeRef;
use three_rs::objects::Background;
use three_rs::{
    Color, Group, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub environment: PmremEnvironment,
    pub particle_light: ObjectRef,
    pub spheres: Vec<ObjectRef>,
}

fn checkerboard(
    color1: &NodeRef,
    color2: &NodeRef,
    uvtiling: &NodeRef,
    uvoffset: &NodeRef,
    texcoord: &NodeRef,
) -> NodeRef {
    let tiled_uv = texcoord.mul(uvtiling).sub(uvoffset);
    let checker_mix = mx_modulo(dot(floor(tiled_uv), vec2(1.0, 1.0)), 2.0);
    mix(color2, color1, checker_mix)
}

/// The page's `hextiledCheckerboard()`, with the options its one call gives
/// and the defaults of the others.
fn hextiled_checkerboard(texcoord: NodeRef) -> NodeRef {
    let color1 = vec3(1.0, 1.0, 1.0);
    let color2 = vec3(0.0, 0.0, 0.0);
    let uvtiling = vec2(8.0, 8.0);
    let uvoffset = vec2(0.0, 0.0);
    let falloffcontrast = 0.25;
    let lumacoeffs = vec3(0.2722287, 0.6740818, 0.0536895);

    let tile_data = mx_hextile_coord(
        texcoord.mul(vec2(2.2, 2.2)),
        0.25,
        vec2(0.0, 360.0),
        0.1,
        vec2(0.5, 2.0),
        0.2,
        vec2(0.0, 1.0),
    );
    let [c0, c1, c2] = tile_data
        .coords
        .each_ref()
        .map(|coord| checkerboard(&color1, &color2, &uvtiling, &uvoffset, coord));
    let luminance_weights = mix(
        vec3(1.0, 1.0, 1.0),
        vec3_join(vec![
            dot(&c0, &lumacoeffs),
            dot(&c1, &lumacoeffs),
            dot(&c2, &lumacoeffs),
        ]),
        vec3(falloffcontrast, falloffcontrast, falloffcontrast),
    );
    let blend_weights =
        mx_hextile_compute_blend_weights(luminance_weights, tile_data.weights, 0.35);
    blend_weights
        .element(0)
        .mul(c0)
        .add(blend_weights.element(1).mul(c1))
        .add(blend_weights.element(2).mul(c2))
}

/// The page's `noiseExamples`: the two lines of each label, and
/// `createNode()`.
pub fn noise_examples() -> Vec<([&'static str; 2], NodeRef)> {
    let offset_2d = || vec2_join(vec![time().mul(0.35), time().mul(0.19)]);
    let offset_3d = || vec3_join(vec![time().mul(0.35), time().mul(0.19), time().mul(0.27)]);

    let position_2d = uv().mul(12.0).add(offset_2d());
    let position_3d = normal_world().mul(4.0).add(offset_3d());
    let fractal_2d = vec3_join(vec![position_2d.x(), position_2d.y(), 0.0.into()]).mul(0.35);
    let fractal_3d = position_3d.mul(0.35);

    let p2 = || position_2d.clone();
    let p3 = || position_3d.clone();
    let unified_2d = |noise_type: i64, octaves: i64, style: i64| {
        mx_unifiednoise2d(UnifiedNoise {
            offset: offset_2d(),
            octaves: int(octaves),
            style: int(style),
            ..UnifiedNoise::new_2d(int(noise_type), p2())
        })
    };
    let unified_3d = |noise_type: i64, octaves: i64, style: i64| {
        mx_unifiednoise3d(UnifiedNoise {
            offset: offset_3d(),
            octaves: int(octaves),
            style: int(style),
            ..UnifiedNoise::new_3d(int(noise_type), p3())
        })
    };
    // `textileTexcoord( .08, .04 )`.
    let textile_texcoord = uv()
        .mul(3.0)
        .add(vec2_join(vec![time().mul(0.08), time().mul(0.04)]));

    vec![
        (["Noise", "2D"], mx_noise_vec3(p2(), 1.0, 0.0)),
        (["Noise", "3D"], mx_noise_vec3(p3(), 1.0, 0.0)),
        (["Cellnoise", "2D"], mx_cell_noise_float(p2())),
        (["Cellnoise", "3D"], mx_cell_noise_float(p3())),
        (
            ["Worley", "2D style 0"],
            mx_worley_noise_float_2d(p2(), 1.0, 0),
        ),
        (
            ["Worley", "3D style 0"],
            mx_worley_noise_float_3d(p3(), 1.0, 0),
        ),
        (
            ["Worley", "2D style 1"],
            mx_worley_noise_float_2d(p2(), 1.0, 1),
        ),
        (
            ["Worley", "3D style 1"],
            mx_worley_noise_float_3d(p3(), 1.0, 1),
        ),
        (
            ["Fractal", "2D"],
            mx_fractal_noise_vec3(fractal_2d, 3, 2.0, 0.5, 1.0),
        ),
        (
            ["Fractal", "3D"],
            mx_fractal_noise_vec3(fractal_3d, 3, 2.0, 0.5, 1.0),
        ),
        (["Unified Perlin", "2D"], unified_2d(0, 1, 0)),
        (["Unified Perlin", "3D"], unified_3d(0, 1, 0)),
        (["Unified Cell", "2D"], unified_2d(1, 1, 0)),
        (["Unified Cell", "3D"], unified_3d(1, 1, 0)),
        (["Unified Worley", "2D style 0"], unified_2d(2, 1, 0)),
        (["Unified Worley", "3D style 0"], unified_3d(2, 1, 0)),
        (["Unified Worley", "2D style 1"], unified_2d(2, 1, 1)),
        (["Unified Worley", "3D style 1"], unified_3d(2, 1, 1)),
        (["Unified Fractal", "2D"], unified_2d(3, 3, 0)),
        (["Unified Fractal", "3D"], unified_3d(3, 3, 0)),
        (
            ["Hex Tiled", "checkerboard"],
            hextiled_checkerboard(textile_texcoord),
        ),
    ]
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(27.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 190.0;

    let mut scene = Scene::new();

    let group = Group::new();
    scene.add(&group);

    let hdr_texture = HdrCubeTextureLoader::new()
        .set_path(examples_dir().join("textures/cube/pisaHDR/"))
        .load(["px.hdr", "nx.hdr", "py.hdr", "ny.hdr", "pz.hdr", "nz.hdr"])
        .unwrap();
    let font = FontLoader::new()
        .load(examples_dir().join("fonts/helvetiker_regular.typeface.json"))
        .unwrap();

    let label_material = MeshBasicNodeMaterial::new();

    let spheres = create_noise_grid(&group, noise_examples(), &font, &label_material);

    scene.background = Some(Background::CubeTexture(hdr_texture.clone()));

    // LIGHTS

    let particle_light = Mesh::new(
        Rc::new(sphere_geometry(0.4, 8, 8)),
        MeshBasicNodeMaterial::new(),
    );
    scene.add(&particle_light);

    particle_light.add(&PointLight::new(Color::from_hex(0xffffff), 1000.0, 0.0));

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.25;

    // `scene.environment = hdrTexture`, which the renderer turns into a PMREM.
    let mut environment = PmremEnvironment::new(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // EVENTS

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's `clientWidth` /
    // `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        particle_light,
        spheres,
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    // `Date.now() * 0.00025`.
    let timer = three_rs::utils::date_now_ms() * 0.00025;

    app.particle_light.borrow_mut().position.set(
        (timer * 7.0).sin() * 30.0,
        (timer * 5.0).cos() * 40.0,
        (timer * 3.0).cos() * 30.0,
    );

    for child in &app.spheres {
        let mut child = child.borrow_mut();
        let rotation = child.rotation;
        child.set_rotation(rotation.x, rotation.y + 0.005, rotation.z);
    }

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `createNoiseGrid()`. It returns the spheres.
fn create_noise_grid(
    group: &ObjectRef,
    noise_examples: Vec<([&str; 2], NodeRef)>,
    font: &Font,
    label_material: &MeshBasicNodeMaterial,
) -> Vec<ObjectRef> {
    let geometry = Rc::new(sphere_geometry(5.0, 64, 32));

    let columns = 7;
    let spacing_x = 15.5;
    let spacing_y = 18.0;
    let row_offset = (noise_examples.len().div_ceil(columns) - 1) as f64 * spacing_y * 0.5;
    let column_offset = (columns - 1) as f64 * spacing_x * 0.5;

    let mut spheres = Vec::new();
    for (i, (label_lines, color_node)) in noise_examples.into_iter().enumerate() {
        let column = i % columns;
        let row = i / columns;
        let x = column as f64 * spacing_x - column_offset;
        let y = row_offset - row as f64 * spacing_y;

        let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0);
        material.color_node = Some(color_node);

        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut().position.set(x, y, 0.0);
        group.add(&mesh);
        spheres.push(mesh);

        let label = create_label(&label_lines, font, label_material);
        label.borrow_mut().position.set(x, y - 7.5, 0.0);
        group.add(&label);
    }
    spheres
}

/// The page's `createLabel()`.
fn create_label(lines: &[&str], font: &Font, material: &MeshBasicNodeMaterial) -> ObjectRef {
    let label = Group::new();
    let line_height = 1.55;
    let start_y = (lines.len() - 1) as f64 * line_height * 0.5;

    for (i, line) in lines.iter().enumerate() {
        let mut parameters = TextGeometryOptions::new();
        parameters.size = 1.15;
        parameters.extrude.depth = 0.02;
        parameters.extrude.curve_segments = 2;
        let mut text_geometry = text_geometry(line, font, &parameters);

        let bounds = text_geometry.compute_bounding_box().unwrap();
        let offset_x = -0.5 * (bounds.max.x - bounds.min.x);
        let offset_y = -0.5 * (bounds.max.y - bounds.min.y);
        text_geometry.translate(offset_x, offset_y, 0.0);

        let text_mesh = Mesh::new(Rc::new(text_geometry), material.clone());
        text_mesh.borrow_mut().position.y = start_y - i as f64 * line_height;
        label.add(&text_mesh);
    }

    label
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materialx_noise.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
