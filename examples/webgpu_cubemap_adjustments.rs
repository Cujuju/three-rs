//! Port of `three.js/examples/webgpu_cubemap_adjustments.html` (r188).
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Two equirectangular HDRs are blended by height into one graph, which is
//! both `scene.environmentNode`, lighting DamagedHelmet and two metal spheres,
//! and `scene.backgroundNode`. The graph can turn each map about the vertical
//! axis, mix `normalWorld` in, and scale, hue-shift and saturate the result.
//!
//! # `getEnvironmentNode( reflectNode, positionNode )`
//!
//! The page gives `pmremTexture()` its UV and takes only the level from the
//! build context: the lighting reads both its radiance and its irradiance
//! along `reflectVector`, at the material's roughness and at 1, and the
//! background's `.context( { getTextureLevel: () => blurNode } )` reads along
//! `positionWorldDirection` at `blurNode`. The port has no node context, so
//! `getEnvironmentNode` takes the level as an argument.
//!
//! The background is held in a deferred `Fn()` call so that its body is built
//! inside the skybox's `BackSide` material, where `normalWorld` is flipped.
//!
//! The first version of this port is Kam's, from #367.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::environment::EnvironmentNode;
use three_rs::nodes::node::{SettableValue, UniformGroup, UniformSource};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    call, hue, inline_fn, mix, normal_world, position_local, position_world,
    position_world_direction, reflect_vector, saturation, uniform, uniform_settable,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::MinFilter;
use three_rs::{
    sphere_geometry, Background, Color, Matrix4, Mesh, MeshStandardNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The PMREMs of `pmremTexture( hdr1Texture )` and
    /// `pmremTexture( hdr2Texture )`.
    pub maps: [PmremEnvironment; 2],
    pub adjustments: Adjustments,
}

/// What the page's inspector moves: `adjustments`, `blurNode` and the two
/// rotation matrices. Writing one re-uploads a uniform and rebuilds nothing.
pub struct Adjustments {
    pub mix: SettableValue,
    pub procedural: SettableValue,
    pub intensity: SettableValue,
    pub hue: SettableValue,
    pub saturation: SettableValue,
    /// `blurNode`, "blurBackground" in the inspector.
    pub blur_background: SettableValue,
    rotations: [SettableValue; 2],
}

impl Adjustments {
    /// "offsetHDR1": `rotateY1Matrix.makeRotationY( value )`.
    pub fn set_offset_hdr1(&self, angle: f64) {
        self.rotations[0].set(rotation_y(angle));
    }

    /// "offsetHDR2": `rotateY2Matrix.makeRotationY( value )`.
    pub fn set_offset_hdr2(&self, angle: f64) {
        self.rotations[1].set(rotation_y(angle));
    }
}

fn rotation_y(angle: f64) -> Vec<f64> {
    let mut matrix = Matrix4::identity();
    matrix.make_rotation_y(angle);
    matrix.to_array().to_vec()
}

/// `uniform( value ).setGroup( renderGroup )`, and
/// `reference( name, type, adjustments ).setGroup( renderGroup )`.
fn render_uniform(ty: Type, value: &SettableValue) -> NodeRef {
    uniform(
        UniformSource::Settable(value.clone()),
        ty,
        UniformGroup::Render,
        None,
    )
}

/// The page's "nodes and environment": `scene.environmentNode` and
/// `scene.backgroundNode`, and the values its inspector would move.
pub fn environment(maps: &[PmremEnvironment; 2]) -> (EnvironmentNode, Background, Adjustments) {
    let scalar = |value: f64| SettableValue::new(vec![value]);

    let mix_value = scalar(0.0);
    let procedural = scalar(0.0);
    let intensity = scalar(1.0);
    let hue_value = scalar(0.0);
    let saturation_value = scalar(1.0);

    let mix_node = render_uniform(Type::F32, &mix_value);
    let procedural_node = render_uniform(Type::F32, &procedural);
    let intensity_node = render_uniform(Type::F32, &intensity);
    let hue_node = render_uniform(Type::F32, &hue_value);
    let saturation_node = render_uniform(Type::F32, &saturation_value);

    let rotations = [
        SettableValue::new(rotation_y(0.0)),
        SettableValue::new(rotation_y(0.0)),
    ];

    let (hdr1, hdr2) = (maps[0].handle(), maps[1].handle());

    // `getEnvironmentNode( reflectNode, positionNode )`: `reflect` and
    // `position` are functions, because the background's are read inside its
    // material's build.
    let get_environment_node = |reflect: fn() -> NodeRef, position: fn() -> NodeRef| {
        let rotate_y1 = render_uniform(Type::Mat4, &rotations[0]);
        let rotate_y2 = render_uniform(Type::Mat4, &rotations[1]);
        let (hdr1, hdr2) = (hdr1.clone(), hdr2.clone());
        let mix_node = mix_node.clone();
        let procedural_node = procedural_node.clone();
        let intensity_node = intensity_node.clone();
        let hue_node = hue_node.clone();
        let saturation_node = saturation_node.clone();

        move |level: NodeRef| {
            let custom1_uv = reflect().xyz().mul(rotate_y1.clone());
            let custom2_uv = reflect().xyz().mul(rotate_y2.clone());
            let mix_cube_maps = mix(
                hdr1.sample(custom1_uv, level.clone()),
                hdr2.sample(custom2_uv, level),
                position().y().add(mix_node.clone()).clamp(0.0, 1.0),
            );

            let procedural_env = mix(mix_cube_maps, normal_world(), procedural_node.clone());

            let intensity_filter = procedural_env.mul(intensity_node.clone());
            let hue_filter = hue(intensity_filter, hue_node.clone());
            saturation(hue_filter, saturation_node.clone())
        }
    };

    let (blur_node, blur_background) = uniform_settable(Type::F32, vec![0.0]);

    let environment = get_environment_node(reflect_vector, position_world);
    let environment_node = EnvironmentNode::new(move |_, level| environment(level));

    let background = get_environment_node(position_world_direction, position_local);
    let background_node = Background::Node(call(
        &inline_fn(0, Type::Vec3, move |_| background(blur_node.clone())),
        Vec::new(),
    ));

    let adjustments = Adjustments {
        mix: mix_value,
        procedural,
        intensity,
        hue: hue_value,
        saturation: saturation_value,
        blur_background,
        rotations,
    };
    (environment_node, background_node, adjustments)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 20.0);
    // `initialDistance` is 2.
    camera.node.borrow_mut().position.set(-3.6, 1.2, 5.4);

    let mut scene = Scene::new();

    // HDR textures

    let examples = three_rs::testing::three_js_dir().join("examples");
    let maps = ["pedestrian_overpass_1k.hdr", "752-hdri-skies-com_1k.hdr"].map(|name| {
        let texture = HdrLoader::new()
            .load(examples.join("textures/equirectangular").join(name))
            .unwrap();
        texture.set_generate_mipmaps(true);
        texture.set_min_filter(MinFilter::LinearMipmapLinear);
        PmremEnvironment::from_equirectangular(&texture)
    });

    let (environment_node, background_node, adjustments) = environment(&maps);
    scene.environment_node = Some(environment_node);
    scene.background = Some(background_node);

    // scene objects

    let gltf = GltfLoader::load(examples.join("models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf"))
        .expect("DamagedHelmet.gltf");
    scene.add(&gltf.scene);

    let sphere = Rc::new(sphere_geometry(0.5, 64, 32));
    // `sphereLeftView`, then `sphereRightView`.
    for (x, roughness) in [(-2., 1.), (2., 0.)] {
        let material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), roughness, 1.);
        let mesh = Mesh::new(sphere.clone(), material);
        mesh.borrow_mut().position.x = x;
        scene.add(&mesh);
    }

    // renderer and controls

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Linear;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.;
    controls.max_distance = 10.;

    App {
        renderer,
        scene,
        camera,
        controls,
        maps,
        adjustments,
    }
}

/// The page's `render()`, with the two `PMREMNode.updateBefore()`s that build
/// each PMREM the first time it is read.
pub fn animate(app: &mut App) {
    for map in &mut app.maps {
        map.update(&mut app.renderer).unwrap();
    }
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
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
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_cubemap_adjustments.png".to_owned());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
