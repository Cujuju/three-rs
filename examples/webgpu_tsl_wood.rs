//! Port of `three.js/examples/webgpu_tsl_wood.html`, calling the three-rs API
//! in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` are 800 and
//! 500; the page asks for a pixel ratio of 1 itself.
//!
//! Forty rounded blocks, ten woods by four finishes, and a forty-first the
//! page's GUI edits, all with
//! [`WoodNodeMaterial`](three_rs::addons::materials::WoodNodeMaterial) over
//! one grain graph. Each block takes its slice of the grain from
//! `Math.random()`. The grid under them is a `CircleGeometry( 40 )` with an
//! antialiased line pattern in its `colorNode`.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::materials::{Finish, WoodGenus, WoodNodeMaterial, WoodParameters};
use three_rs::addons::text_geometry::{text_geometry, TextGeometryOptions};
use three_rs::geometries::{circle_geometry, rounded_box_geometry};
use three_rs::loaders::{Font, FontLoader};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    color, float, fract, fwidth, length, max, position_world, smoothstep, to_const, vec4,
};
use three_rs::nodes::NodeRef;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Background, Color, Group, HdrLoader, Matrix4, Mesh, MeshBasicNodeMaterial,
    MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( 1.0 )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// `scene.environment`'s PMREM of the HDR.
    pub environment: PmremEnvironment,
    /// `customMaterial`'s properties, which the page's GUI edits.
    pub custom: Rc<RefCell<WoodParameters>>,
    /// The mesh `customMaterial` is on: `clearcoat_roughness`, the other value
    /// the GUI edits, is its material's own.
    pub custom_cube: ObjectRef,
}

/// `getGridPosition( woodIndex, finishIndex )`.
fn get_grid_position(wood_index: f64, finish_index: f64) -> Vector3 {
    Vector3::new(
        0.0,
        finish_index - Finish::ALL.len() as f64 / 2.0,
        wood_index - WoodGenus::ALL.len() as f64 / 2.0 + 0.45,
    )
}

/// The material of `createGridPlane()`.
pub fn grid_material() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();

    //   const gridXZ = TSL.Fn( ( [ gridSize, dotWidth, lineWidth ] ) => { … } );
    let grid_xz = |grid_size: f64, dot_width: f64, line_width: f64| -> NodeRef {
        let coord = to_const(None, position_world().xz().div(grid_size));

        // Screen-space derivative for automatic antialiasing
        let fw = to_const(None, fwidth(&coord));
        let smoothing = to_const(None, max(fw.x(), fw.y()).mul(0.5));

        let grid = to_const(None, fract(coord));

        let edge = |width: f64, distance: NodeRef| {
            smoothstep(
                float(width).add(&smoothing),
                float(width).sub(&smoothing),
                distance,
            )
        };

        // Create squares at cell centers
        let square_dist = max(grid.x().sub(0.5).abs(), grid.y().sub(0.5).abs());
        let dots = edge(dot_width, square_dist);

        // Create grid lines
        let line_x = edge(line_width, grid.x().sub(0.5).abs());
        let line_z = edge(line_width, grid.y().sub(0.5).abs());
        let lines = max(line_x, line_z);

        max(dots, lines)
    };

    //   const radialGradient = TSL.Fn( ( [ radius, falloff ] ) => { … } );
    let radial_gradient = |radius: f64, falloff: f64| {
        smoothstep(radius, float(radius).sub(falloff), length(position_world()))
    };

    // Create grid pattern
    let grid_pattern = grid_xz(1.0, 0.03, 0.005);
    let base_color = vec4(1.0, 1.0, 1.0, 0.0);
    let grid_color = vec4(0.5, 0.5, 0.5, 1.0);

    // Mix base color with grid lines
    material.color_node = Some(
        three_rs::nodes::tsl::mix(base_color, grid_color, grid_pattern)
            .mul(radial_gradient(30.0, 20.0)),
    );
    material.transparent = true;

    material
}

/// `createGridPlane()`.
fn create_grid_plane() -> ObjectRef {
    //   new THREE.CircleGeometry( 40 ), whose default is 32 segments.
    let plane = Mesh::new(Rc::new(circle_geometry(40.0, 32)), grid_material());
    plane.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
    plane.borrow_mut().render_order = -1.0;

    plane
}

/// `createLabel( text, font, material, position )`, the material the page's
/// one `text_mat`.
fn create_label(base: &ObjectRef, text: &str, font: &Font, position: Vector3) {
    let mut options = TextGeometryOptions::new();
    options.size = 0.1;
    options.extrude.depth = 0.001;
    options.extrude.curve_segments = 12;
    options.extrude.bevel_enabled = false;
    let mut txt_geo = text_geometry(text, font, &options);

    let bounding_box = txt_geo.compute_bounding_box().expect("the text has a box");
    let offx = -0.5 * (bounding_box.max.x - bounding_box.min.x);
    let offy = -0.5 * (bounding_box.max.y - bounding_box.min.y);
    let offz = -0.5 * (bounding_box.max.z - bounding_box.min.z);
    txt_geo.translate(offx, offy, offz);

    let label = Group::new();
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(color(0x000000));
    let mesh = Mesh::new(Rc::new(txt_geo), material);
    label.add(&mesh);

    // Apply default rotation for labels
    label.borrow_mut().rotate_y(-PI / 2.0);

    label.borrow_mut().position = position;
    base.add(&label);
}

/// `new THREE.Matrix4().setPosition( new THREE.Vector3( - 0.1, 0,
/// Math.random() ) )`.
fn grain_offset(random: &mut DeterministicRandom) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.set_position(-0.1, 0.0, random.next());
    matrix
}

/// `init()`.
pub fn init() -> App {
    let mut random = DeterministicRandom::new();

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0xffffff)));

    let mut camera = PerspectiveCamera::new(75.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 1000.0);
    camera.node.borrow_mut().position.set(-0.1, 5.0, 0.548);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.0, 0.548);

    let examples = three_rs::testing::three_js_dir().join("examples");
    let font = FontLoader::new()
        .load(examples.join("fonts/helvetiker_regular.typeface.json"))
        .expect("the page's font");

    // Create shared block geometry
    let block_geometry = Rc::new(rounded_box_geometry(0.125, 0.9, 0.9, 10, 0.02));

    let base = Group::new();
    base.borrow_mut().set_rotation(0.0, 0.0, -PI / 2.0);
    base.borrow_mut().position.set(0.0, 0.0, 0.548);
    scene.add(&base);

    // Create finish labels (using negative wood index for left column)
    for (y, finish) in Finish::ALL.into_iter().enumerate() {
        create_label(
            &base,
            finish.name(),
            &font,
            get_grid_position(-1.0, y as f64),
        );
    }

    // Create and add the grid plane
    let plane = create_grid_plane();
    scene.add(&plane);

    let hdr = HdrLoader::new()
        .load(examples.join("textures/equirectangular/san_giuseppe_bridge_2k.hdr"))
        .expect("the page's HDR");
    let mut environment = PmremEnvironment::from_equirectangular(&hdr);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());
    scene.environment_intensity = 2.0;

    // Create wood labels (using negative finish index for top row)
    for (x, genus) in WoodGenus::ALL.into_iter().enumerate() {
        create_label(
            &base,
            genus.name(),
            &font,
            get_grid_position(x as f64, -1.0),
        );
    }

    // Create wood blocks
    for (x, genus) in WoodGenus::ALL.into_iter().enumerate() {
        for (y, finish) in Finish::ALL.into_iter().enumerate() {
            let wood = WoodNodeMaterial::from_preset(genus, finish);
            let cube = Mesh::new(block_geometry.clone(), wood.material);

            cube.borrow_mut().position = get_grid_position(x as f64, y as f64);
            wood.parameters.borrow_mut().transformation_matrix = grain_offset(&mut random);
            base.add(&cube);
        }
    }

    // `add_custom_wood( text_mat )`: the label at the end of the grid…
    let half = WoodGenus::ALL.len() as f64 / 2.0;
    create_label(
        &base,
        "custom",
        &font,
        get_grid_position((half - 1.0).round(), 5.0),
    );

    // …and a material whose grain values the page spells out, each of them
    // teak's, which is the default.
    let custom = WoodNodeMaterial::new(WoodParameters {
        clearcoat: 1.0,
        clearcoat_roughness: 0.2,
        ..WoodParameters::default()
    });
    let custom_cube = Mesh::new(block_geometry, custom.material);
    custom.parameters.borrow_mut().transformation_matrix = grain_offset(&mut random);
    custom_cube.borrow_mut().position = get_grid_position(half.round(), 5.0);
    base.add(&custom_cube);

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        custom: custom.parameters,
        custom_cube,
    }
}

/// The page's `render()`, its animation loop.
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera, None);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize` listener. The rung harness never calls this.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_wood.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
