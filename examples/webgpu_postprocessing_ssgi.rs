//! Port of `three.js/examples/webgpu_postprocessing_ssgi.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! A Cornell box — red and green side walls, white floor, back wall, ceiling
//! and two white boxes — lit by one shadow-casting point light under a
//! light-disc mesh. A pre-pass draws packed normals and velocity; [`ssgi`]
//! traces the previous frame's beauty through [`reprojected_beauty`] into an
//! AO and a GI texture; the beauty pass's materials then shade that light
//! with their own BRDF (`builtinIndirectDiffuseContext()`), and [`traa`]
//! resolves the per-frame noise.
//!
//! The GI is of the *previous* frame, so the first frame, which is the one
//! three's e2e harness takes, gathers a beauty pass nothing has drawn yet:
//! it has the AO and no bounce. `docs/webgpu_postprocessing_ssgi-progress.md`
//! has what that means for the grade.
//!
//! The GUI is not ported; its output views are, through the page's own
//! `updatePostprocessing()`, and the uniforms are public fields of
//! [`SsgiNode`].

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{box_geometry, cylinder_geometry, plane_geometry};
use three_rs::lights::PointLight;
use three_rs::nodes::display::{reprojected_beauty, rtt, ssgi, traa, RttNode, SsgiNode, TraaNode};
use three_rs::nodes::tsl::{
    float, normal_view, pack_normal_to_rgb, screen_uv, texture_uv, to_var, vec3_join, vec4_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{mrt, NodeRef, Type};
use three_rs::objects::Background;
use three_rs::textures::TextureType;
use three_rs::{
    pass, AmbientLight, Color, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// The page leaves `renderer.setPixelRatio( window.devicePixelRatio )`
/// commented out ("probably too costly for most hardware").
pub const DPR: f64 = 1.0;

/// The GUI's `output` types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Combined,
    Direct,
    Ao,
    Coverage,
    Gi,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with the two passes, which render it from `updateBefore()`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with the passes, `gi_pass` and `traa_node`, which jitters it.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub pre_pass: PassNode,
    pub beauty_pass: PassNode,
    /// `rtt( reprojectedBeauty( … ) )`, the light `gi_pass` gathers.
    pub history: RttNode,
    pub gi_pass: SsgiNode,
    /// The node `builtinIndirectDiffuseContext()` is given.
    pub gi_context: NodeRef,
    pub traa_node: TraaNode,
    pub render_pipeline: RenderPipeline,
}

/// `new THREE.MeshPhysicalMaterial( { color } )`: roughness 1, metalness 0.
fn physical(hex: u32) -> MeshPhysicalNodeMaterial {
    MeshPhysicalNodeMaterial::physical(Color::from_hex(hex), 1.0, 0.0)
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 10.0, 30.0);
    let camera = Rc::new(RefCell::new(camera));

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0xaaaaaa)));
    // Shared with the passes, which render it; the meshes are added
    // through the shared handle, as the page adds them after `pass()`.
    let scene = Rc::new(RefCell::new(scene));

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    //

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 7.0, 0.0);
    controls.enable_pan = true;
    controls.min_distance = 1.0;
    controls.max_distance = 100.0;
    let _ = controls.update(&mut camera.borrow_mut(), None);

    //

    let mut render_pipeline = RenderPipeline::new();

    // The execution order for this pipeline is: Pre-Pass -> SSGI -> Beauty ->
    // TRAA.

    // Pre-pass: provides the data SSGI needs. The normals take the color
    // attachment, so the pre-pass does not compute lighting. `normalView` is
    // a per-material expression, so deferred (`docs/nodes.md` §23).
    let pre_pass = pass(scene.clone(), camera.clone());
    // `{ type: THREE.UnsignedByteType }`: 8-bit normals.
    pre_pass
        .texture_named("output")
        .set_texture_type(TextureType::UnsignedByte);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_rgb(normal_view()));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);

    let _ = pre_pass.texture_node("depth");
    let _ = pre_pass.texture_node("output");
    let _ = pre_pass.texture_node("velocity");

    // The other attachments copy the output's 8-bit type, but velocity needs
    // half floats.
    pre_pass
        .texture_named("velocity")
        .set_texture_type(TextureType::HalfFloat);

    // Beauty, defined before SSGI since SSGI traces its previous frame.
    let beauty_pass = pass(scene.clone(), camera.clone());
    let _ = beauty_pass.texture_node("output");

    // gi. The reprojection is cached since SSGI samples it many times per
    // pixel. `sceneNormal` is `sample( ( uv ) => unpackRGBToNormal( … ) )`;
    // [`ssgi`] takes the packed texture and unpacks it itself.
    let history = rtt(reprojected_beauty(&beauty_pass, &pre_pass).node());
    let gi_pass = ssgi(
        &history.texture(),
        &pre_pass.depth_texture(),
        &pre_pass.texture_named("output"),
        camera.clone(),
    );
    gi_pass.step_count.set(vec![8.0]);
    gi_pass.gi_intensity.set(vec![8.0]);

    // Convert GI to irradiance for the material BRDF. Coverage is the
    // complement of AO.
    let gi_context = vec4_join(vec![
        texture_uv(&gi_pass.gi_texture(), screen_uv())
            .rgb()
            .mul(float(std::f64::consts::PI)),
        texture_uv(&gi_pass.ao_texture(), screen_uv())
            .x()
            .one_minus(),
    ]);
    beauty_pass.set_context_indirect_diffuse(gi_context.clone());

    // traa
    let traa_node = traa(
        &beauty_pass.texture(),
        &pre_pass.depth_texture(),
        &pre_pass.texture_named("velocity"),
        camera.clone(),
    );
    traa_node.attach(&mut render_pipeline);
    render_pipeline.output_node = Some(traa_node.node());

    // Cornell Box inspired scene

    // Walls
    let wall_geometry = Rc::new(plane_geometry(1.0, 1.0, 1, 1));

    // Left wall - red
    let left_wall = Mesh::new(wall_geometry.clone(), physical(0xff0000));
    {
        let mut object = left_wall.borrow_mut();
        object.scale.set(20.0, 15.0, 1.0);
        object.set_rotation(0.0, std::f64::consts::PI * 0.5, 0.0);
        object.position.set(-10.0, 7.5, 0.0);
        object.receive_shadow = true;
    }
    scene.borrow().add(&left_wall);

    // Right wall - green
    let right_wall = Mesh::new(wall_geometry.clone(), physical(0x00ff00));
    {
        let mut object = right_wall.borrow_mut();
        object.scale.set(20.0, 15.0, 1.0);
        object.set_rotation(0.0, std::f64::consts::PI * -0.5, 0.0);
        object.position.set(10.0, 7.5, 0.0);
        object.receive_shadow = true;
    }
    scene.borrow().add(&right_wall);

    // White walls and boxes — one material shared by all five meshes.
    let white_material = physical(0xffffff);

    // Floor
    let floor = Mesh::new(wall_geometry.clone(), white_material.clone());
    {
        let mut object = floor.borrow_mut();
        object.scale.set(20.0, 20.0, 1.0);
        object.set_rotation(std::f64::consts::PI * -0.5, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.borrow().add(&floor);

    // Back wall
    let back_wall = Mesh::new(wall_geometry.clone(), white_material.clone());
    {
        let mut object = back_wall.borrow_mut();
        object.scale.set(15.0, 20.0, 1.0);
        object.set_rotation(0.0, 0.0, std::f64::consts::PI * -0.5);
        object.position.set(0.0, 7.5, -10.0);
        object.receive_shadow = true;
    }
    scene.borrow().add(&back_wall);

    // Ceiling
    let ceiling = Mesh::new(wall_geometry, white_material.clone());
    {
        let mut object = ceiling.borrow_mut();
        object.scale.set(20.0, 20.0, 1.0);
        object.set_rotation(std::f64::consts::PI * 0.5, 0.0, 0.0);
        object.position.set(0.0, 15.0, 0.0);
        object.receive_shadow = true;
    }
    scene.borrow().add(&ceiling);

    // Boxes
    let tall_box = Mesh::new(
        Rc::new(box_geometry(5.0, 7.0, 5.0, 1, 1, 1)),
        white_material.clone(),
    );
    {
        let mut object = tall_box.borrow_mut();
        object.set_rotation(0.0, std::f64::consts::PI * 0.25, 0.0);
        object.position.set(-3.0, 3.5, -2.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.borrow().add(&tall_box);

    let short_box = Mesh::new(
        Rc::new(box_geometry(4.0, 4.0, 4.0, 1, 1, 1)),
        white_material,
    );
    {
        let mut object = short_box.borrow_mut();
        object.set_rotation(0.0, std::f64::consts::PI * -0.1, 0.0);
        object.position.set(4.0, 2.0, 4.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.borrow().add(&short_box);

    // Light source geometry
    let light_source = Mesh::new(
        Rc::new(cylinder_geometry(2.5, 2.5, 1.0, 64)),
        MeshBasicNodeMaterial::new(),
    );
    light_source.borrow_mut().position.y = 15.0;
    scene.borrow().add(&light_source);

    // Point light — `new THREE.PointLight( '#ffffff', 100 )` with `distance =
    // 100` set afterwards.
    let point_light = PointLight::new(Color::from_hex(0xffffff), 100.0, 100.0);
    {
        let mut object = point_light.borrow_mut();
        object.position.set(0.0, 13.0, 0.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
    }
    scene.borrow().add(&point_light);

    // Ambient light
    scene
        .borrow()
        .add(&AmbientLight::new(Color::from_hex(0x0c0c0c), 1.0));

    App {
        renderer,
        scene,
        camera,
        controls,
        pre_pass,
        beauty_pass,
        history,
        gi_pass,
        gi_context,
        traa_node,
        render_pipeline,
    }
}

/// The page's `updatePostprocessing()`, for `params.output = output`.
pub fn update_postprocessing(app: &mut App, output: Output) {
    if output == Output::Direct {
        app.beauty_pass.clear_context_indirect_diffuse();
    } else {
        app.beauty_pass
            .set_context_indirect_diffuse(app.gi_context.clone());
    }

    // `updateBeauty`: keep the beauty history current when displaying an
    // SSGI output.
    let beauty = app.beauty_pass.texture_node("output");
    let update_beauty = to_var(None, beauty.clone());
    let ao = app.gi_pass.ao_node();
    let view = |rgb: NodeRef| vec4_join(vec![rgb, float(1.0)]).bypass(update_beauty);

    app.render_pipeline.output_node = Some(match output {
        Output::Ao => view(ao.to(Type::Vec3)),
        Output::Gi => view(app.gi_pass.gi_node()),
        Output::Coverage => view(ao.one_minus().to(Type::Vec3)),
        Output::Combined | Output::Direct if app.gi_pass.use_temporal_filtering() => {
            app.traa_node.node()
        }
        Output::Combined | Output::Direct => beauty,
    });
}

/// The page's `animate()`: `controls.update()`, then the pipeline.
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera.borrow_mut(), None);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`. The TRAA history restarts at the new size
/// on the next frame.
pub fn resize(app: &mut App, width: f64, height: f64) {
    {
        let mut camera = app.camera.borrow_mut();
        camera.aspect = width / height;
        camera.update_projection_matrix();
    }
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so the frame this writes does not depend on how long
    // `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_postprocessing_ssgi.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
