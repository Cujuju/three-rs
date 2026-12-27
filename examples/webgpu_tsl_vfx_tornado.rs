//! Port of `three.js/examples/webgpu_tsl_vfx_tornado.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `time` is 0.
//!
//! Two open cylinders on one `twistedCylinder()` displacement, the inner one
//! 0.05 narrower and emissive, the outer one black, and a plane under them.
//! Each of the three replaces its whole output with a `Fn` over two reads of
//! one Perlin texture, scrolled and skewed. The emissive colours are over 1,
//! and `bloom( scenePassColor, 1, 0.1, 1 )` picks those out.

use std::cell::{RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::cylinder_geometry_full;
use three_rs::materials::Side;
use three_rs::nodes::display::{bloom, BloomNode};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, float, luminance, position_local, texture_level, time, to_const, to_var, two_pi,
    uniform_settable, uv, vec2, vec2_join, vec3, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{Texture, Wrapping};
use three_rs::{
    pass, plane_geometry, Color, Mesh, MeshBasicNodeMaterial, PassNode, PerspectiveCamera,
    RenderPipeline, Renderer, RendererParameters, Scene, TextureLoader, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's uniforms, which its GUI edits.
pub struct Uniforms {
    pub emissive_color: SettableValue,
    pub time_scale: SettableValue,
    pub parabol_strength: SettableValue,
    pub parabol_offset: SettableValue,
    pub parabol_amplitude: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub render_pipeline: RenderPipeline,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub uniforms: Uniforms,
}

/// `toRadialUv( uv, multiplier, rotation, offset )`, its statements pushed
/// onto the caller's.
fn to_radial_uv(
    s: &mut Vec<NodeRef>,
    uv: NodeRef,
    multiplier: NodeRef,
    rotation: NodeRef,
    offset: NodeRef,
) -> NodeRef {
    //   const centeredUv = uv.sub( 0.5 ).toVar();
    let centered_uv = to_var(None, uv.sub(0.5));
    s.push(centered_uv.clone());
    let distance_to_center = centered_uv.length();
    let angle = centered_uv.y().atan2(centered_uv.x());
    //   const radialUv = vec2( angle.add( PI ).div( TWO_PI ), distanceToCenter ).toVar();
    let radial_uv = to_var(
        None,
        vec2_join(vec![angle.add(PI).div(two_pi()), distance_to_center]),
    );
    s.push(radial_uv.clone());
    s.push(radial_uv.mul_assign(multiplier));
    s.push(radial_uv.x().add_assign(rotation));
    s.push(radial_uv.y().add_assign(offset));

    radial_uv
}

/// `toSkewedUv( uv, skew )`.
fn to_skewed_uv(uv: &NodeRef, skew: NodeRef) -> NodeRef {
    vec2_join(vec![
        uv.x().add(uv.y().mul(skew.x())),
        uv.y().add(uv.x().mul(skew.y())),
    ])
}

/// `twistedCylinder( position, parabolStrength, parabolOffset,
/// parabolAmplitude, time )`.
fn twisted_cylinder(
    position: NodeRef,
    parabol_strength: &NodeRef,
    parabol_offset: &NodeRef,
    parabol_amplitude: NodeRef,
    time: NodeRef,
) -> NodeRef {
    let mut s = Vec::new();

    let angle = to_var(None, position.z().atan2(position.x()));
    s.push(angle.clone());
    let elevation = position.y();

    // parabol
    let radius = to_var(
        None,
        parabol_strength
            .mul(position.y().sub(parabol_offset))
            .pow(2.0)
            .add(parabol_amplitude),
    );
    s.push(radius.clone());

    // turbulences
    s.push(
        radius.add_assign(
            elevation
                .sub(time)
                .mul(20.0)
                .add(angle.mul(2.0))
                .sin()
                .mul(0.05),
        ),
    );

    let twisted_position = vec3_join(vec![
        angle.cos().mul(&radius),
        elevation,
        angle.sin().mul(&radius),
    ]);

    block(s, twisted_position)
}

/// The page's uniforms as nodes, for its three `Fn`s.
pub struct Nodes {
    emissive_color: NodeRef,
    time_scale: NodeRef,
    parabol_strength: NodeRef,
    parabol_offset: NodeRef,
    parabol_amplitude: NodeRef,
}

/// `floorMaterial`.
fn floor_material(perlin_texture: &Texture, nodes: &Nodes) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.transparent = true;
    material.wireframe = false;

    let mut s = Vec::new();
    let scaled_time = to_const(None, time().mul(&nodes.time_scale));

    // noise 1
    let radial = to_radial_uv(
        &mut s,
        uv(),
        vec2(0.5, 0.5),
        scaled_time.clone(),
        scaled_time.clone(),
    );
    // Assigning to what a `Fn` returned makes three declare it as a var in
    // place; the port asks for the var.
    let noise1_uv = to_var(None, radial);
    s.push(noise1_uv.clone());
    s.push(noise1_uv.assign(to_skewed_uv(&noise1_uv, vec2(-1.0, 0.0))));
    s.push(noise1_uv.mul_assign(vec2(4.0, 1.0)));

    // noise 2
    let radial = to_radial_uv(
        &mut s,
        uv(),
        vec2(2.0, 8.0),
        scaled_time.mul(2.0),
        scaled_time.mul(8.0),
    );
    let noise2_uv = to_var(None, radial);
    s.push(noise2_uv.clone());
    s.push(noise2_uv.assign(to_skewed_uv(&noise2_uv, vec2(-0.25, 0.0))));
    s.push(noise2_uv.mul_assign(vec2(2.0, 0.25)));

    // outer fade
    let distance_to_center = to_var(None, uv().sub(0.5));
    s.push(distance_to_center.clone());
    let outer_fade = distance_to_center
        .length()
        .one_minus()
        .smoothstep(0.5, 0.9)
        .min(distance_to_center.length().smoothstep(0.0, 0.2));

    let noise1 = texture_level(perlin_texture, noise1_uv, float(1.0))
        .x()
        .remap(0.45, 0.7, 0.0, 1.0);
    let noise2 = texture_level(perlin_texture, noise2_uv, float(1.0))
        .z()
        .remap(0.45, 0.7, 0.0, 1.0);

    // effect
    let effect = to_var(None, noise1.mul(noise2).mul(outer_fade));
    s.push(effect.clone());

    // output
    material.output_node = Some(block(
        s,
        vec4_join(vec![
            nodes.emissive_color.mul(effect.step(0.2)).mul(3.0), // Emissive
            effect.smoothstep(0.0, 0.01),                        // Alpha
        ]),
    ));

    material
}

/// The part of a cylinder's `outputNode` the two share: `noise1.mul( noise2 )
/// .mul( outerFade )`, `channels` the texture channel each noise reads and
/// `fade` where the bottom of the cylinder is fully in.
fn cylinder_effect(
    s: &mut Vec<NodeRef>,
    perlin_texture: &Texture,
    scaled_time: &NodeRef,
    channels: [fn(&NodeRef) -> NodeRef; 2],
    fade: f64,
) -> NodeRef {
    let mut noise_uv = |across: NodeRef, scale: NodeRef| {
        //   uv().add( vec2( …, scaledTime.negate() ) ).toVar();
        let noise_uv = to_var(
            None,
            uv().add(vec2_join(vec![across, scaled_time.negate()])),
        );
        s.push(noise_uv.clone());
        s.push(noise_uv.assign(to_skewed_uv(&noise_uv, vec2(-1.0, 0.0))));
        s.push(noise_uv.mul_assign(scale));
        noise_uv
    };
    let noise1_uv = noise_uv(scaled_time.clone(), vec2(2.0, 0.25));
    let noise2_uv = noise_uv(scaled_time.mul(0.5), vec2(5.0, 1.0));

    // noise 1
    let noise1 = channels[0](&texture_level(perlin_texture, noise1_uv, float(1.0)))
        .remap(0.45, 0.7, 0.0, 1.0);
    // noise 2
    let noise2 = channels[1](&texture_level(perlin_texture, noise2_uv, float(1.0)))
        .remap(0.45, 0.7, 0.0, 1.0);

    // outer fade
    let outer_fade = uv()
        .y()
        .smoothstep(0.0, fade)
        .min(uv().y().one_minus().smoothstep(0.0, 0.4));

    // effect
    noise1.mul(noise2).mul(outer_fade)
}

/// `emissiveMaterial`.
fn emissive_material(perlin_texture: &Texture, nodes: &Nodes) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.transparent = true;
    material.side = Side::Double;
    material.wireframe = false;

    material.position_node = Some(twisted_cylinder(
        position_local(),
        &nodes.parabol_strength,
        &nodes.parabol_offset,
        nodes.parabol_amplitude.sub(0.05),
        time().mul(&nodes.time_scale),
    ));

    let mut s = Vec::new();
    let scaled_time = to_const(None, time().mul(&nodes.time_scale));
    let effect = cylinder_effect(
        &mut s,
        perlin_texture,
        &scaled_time,
        [NodeRef::x, NodeRef::y],
        0.1,
    );
    let emissive_color_luminance = luminance(nodes.emissive_color.clone());

    // output
    material.output_node = Some(block(
        s,
        vec4_join(vec![
            nodes.emissive_color.mul(1.2).div(emissive_color_luminance), // emissive
            effect.smoothstep(0.0, 0.1),                                 // alpha
        ]),
    ));

    material
}

/// `darkMaterial`.
fn dark_material(perlin_texture: &Texture, nodes: &Nodes) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.transparent = true;
    material.side = Side::Double;
    material.wireframe = false;

    material.position_node = Some(twisted_cylinder(
        position_local(),
        &nodes.parabol_strength,
        &nodes.parabol_offset,
        nodes.parabol_amplitude.clone(),
        time().mul(&nodes.time_scale),
    ));

    let mut s = Vec::new();
    // Offset, so that the dark layer's noise is not the emissive one's.
    let scaled_time = to_const(None, time().mul(&nodes.time_scale).add(123.4));
    let effect = cylinder_effect(
        &mut s,
        perlin_texture,
        &scaled_time,
        [NodeRef::y, NodeRef::z],
        0.2,
    );

    material.output_node = Some(block(
        s,
        vec4_join(vec![vec3(0.0, 0.0, 0.0), effect.smoothstep(0.0, 0.01)]),
    ));

    material
}

/// The page's three materials, `[ floorMaterial, emissiveMaterial,
/// darkMaterial ]`, over one set of uniforms.
pub fn materials(perlin_texture: &Texture) -> ([MeshBasicNodeMaterial; 3], Uniforms) {
    let number = |value: f64| uniform_settable(Type::F32, vec![value]);
    let color = Color::from_hex(0xff8b4d);
    let (emissive_color, emissive_color_value) =
        uniform_settable(Type::Vec3, color.to_array().to_vec());
    let (time_scale, time_scale_value) = number(0.2);
    let (parabol_strength, parabol_strength_value) = number(1.0);
    let (parabol_offset, parabol_offset_value) = number(0.3);
    let (parabol_amplitude, parabol_amplitude_value) = number(0.2);

    let nodes = Nodes {
        emissive_color,
        time_scale,
        parabol_strength,
        parabol_offset,
        parabol_amplitude,
    };

    (
        [
            floor_material(perlin_texture, &nodes),
            emissive_material(perlin_texture, &nodes),
            dark_material(perlin_texture, &nodes),
        ],
        Uniforms {
            emissive_color: emissive_color_value,
            time_scale: time_scale_value,
            parabol_strength: parabol_strength_value,
            parabol_offset: parabol_offset_value,
            parabol_amplitude: parabol_amplitude_value,
        },
    )
}

/// `init()`.
pub fn init() -> App {
    let camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(1.0, 1.0, 3.0);

    let scene = Scene::new();

    // textures
    let perlin_texture = TextureLoader::new()
        .load(
            three_rs::testing::three_js_dir()
                .join("examples/textures/noises/perlin/rgb-256x256.png"),
        )
        .expect("rgb-256x256.png");
    perlin_texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    let ([floor_material, emissive_material, dark_material], uniforms) = materials(&perlin_texture);

    // tornado floor
    let floor = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), floor_material);
    floor.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
    scene.add(&floor);

    // tornado cylinder geometry
    let mut cylinder_geometry = cylinder_geometry_full(1.0, 1.0, 1.0, 20, 20, true, 0.0, PI * 2.0);
    cylinder_geometry.translate(0.0, 0.5, 0.0);
    let cylinder_geometry = Rc::new(cylinder_geometry);

    // tornado emissive cylinder
    let emissive = Mesh::new(cylinder_geometry.clone(), emissive_material);
    emissive.borrow_mut().scale.set(1.0, 1.0, 1.0);
    scene.add(&emissive);

    // tornado dark cylinder
    let dark = Mesh::new(cylinder_geometry, dark_material);
    dark.borrow_mut().scale.set(1.0, 1.0, 1.0);
    scene.add(&dark);

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_clear_color(Color::from_hex(0x201919), 1.0);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    // post processing
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");

    //   bloom( scenePassColor, 1, 0.1, 1 )
    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![1.0]);
    bloom_pass.radius.set(vec![0.1]);
    bloom_pass.threshold.set(vec![1.0]);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    // controls
    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.y = 0.4;
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        render_pipeline,
        scene_pass,
        bloom_pass,
        uniforms,
    }
}

/// `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    app.render_pipeline.render(&mut app.renderer);
}

/// `onWindowResize()`. The rung harness never calls this.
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
/// event handlers needs. The scene pass shares the camera, so it is handed
/// out behind the pass' own `RefCell`.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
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
        .unwrap_or_else(|| "target/webgpu_tsl_vfx_tornado.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
