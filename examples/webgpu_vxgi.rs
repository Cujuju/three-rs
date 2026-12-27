//! Port of `three.js/examples/webgpu_vxgi.html`, calling the three-rs API in
//! the same order the page's `init()` / `animate()` do.
//!
//! A Cornell box with one shadow-casting point light under a glowing disc. A
//! pre-pass draws packed view normals and velocity; [`vxgi`] voxelizes the
//! scene, lights the voxels, and gathers three cones per pixel into an AO and
//! an irradiance texture; the scene pass's materials take that irradiance as
//! their indirect diffuse light (`builtinIndirectDiffuseContext()`); and
//! [`traa`] resolves the noise.
//!
//! `prePass.name` is an inspector label and has no counterpart. The GUI is
//! not ported. Its defaults are, and its settings are the public
//! fields and setters of [`VxgiNode`]; [`update_postprocessing`] is what its
//! `output` and `voxel view` lists call.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::vxgi::{vxgi, VxgiNode};
use three_rs::geometries::{box_geometry, cylinder_geometry, plane_geometry};
use three_rs::lights::PointLight;
use three_rs::nodes::display::{traa, TraaNode};
use three_rs::nodes::tsl::{
    float, normal_view, pack_normal_to_rgb, sample, screen_uv, texture_uv, unpack_rgb_to_normal,
    vec4_join,
};
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{mrt, NodeRef};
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
/// `vxgi( …, 64 )`: voxels along the longest axis.
pub const RESOLUTION: usize = 64;

/// `params.output`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    Combined,
    Direct,
    Ao,
    Gi,
}

pub struct App {
    pub renderer: Renderer,
    /// Shared with both passes and `gi_pass`.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with both passes, `gi_pass` and `traa_node`, which jitters it.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's `controls`.
    pub controls: OrbitControls,
    pub pre_pass: PassNode,
    pub gi_pass: VxgiNode,
    pub scene_pass: PassNode,
    /// `giContext`'s node.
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
    // Shared with `scene_pass`, which renders it; the meshes are added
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

    let mut pre_pass = pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    // 8-bit normals. `normalView` is per material upstream, so it is handed
    // over as a closure (`docs/nodes.md` §23).
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_rgb(normal_view()));
    pre_pass_mrt.set("velocity", velocity());
    pre_pass.set_mrt(pre_pass_mrt);
    // `{ type: UnsignedByteType }`, before the attachments are cloned off it.
    pre_pass
        .texture_named("output")
        .set_texture_type(TextureType::UnsignedByte);

    let normal_texture = pre_pass.texture_named("output");
    let _ = pre_pass.texture_node("output");
    let pre_pass_normal = sample(move |uv| unpack_rgb_to_normal(texture_uv(&normal_texture, uv)));

    let _ = pre_pass.texture_node("depth");
    let _ = pre_pass.texture_node("velocity");

    // 16-bit velocity: `HalfFloatType`, `RGFormat`.
    pre_pass
        .texture_named("velocity")
        .set_format(wgpu::TextureFormat::Rg16Float);

    // gi

    let gi_pass = vxgi(
        &pre_pass.depth_texture(),
        Some(&pre_pass_normal),
        scene.clone(),
        camera.clone(),
        RESOLUTION,
    );

    // scene pass: indirect irradiance is injected into the materials'
    // lighting. Coverage is the complement of AO.

    let scene_pass = pass(scene.clone(), camera.clone());
    let _ = scene_pass.texture_node("output");
    let gi_context = vec4_join(vec![
        texture_uv(&gi_pass.gi_texture(), screen_uv()).xyz(),
        float(1.0).sub(texture_uv(&gi_pass.ao_texture(), screen_uv()).x()),
    ]);
    scene_pass.set_context_indirect_diffuse(gi_context.clone());

    // traa (resolves the temporal noise of the cone tracing)

    let traa_node = traa(
        &scene_pass.texture(),
        &pre_pass.depth_texture(),
        &pre_pass.texture_named("velocity"),
        camera.clone(),
    );
    let mut render_pipeline = RenderPipeline::new();
    traa_node.attach(&mut render_pipeline);
    render_pipeline.output_node = Some(traa_node.node());

    add_cornell_box(&scene.borrow());

    App {
        renderer,
        scene,
        camera,
        controls,
        pre_pass,
        gi_pass,
        scene_pass,
        gi_context,
        traa_node,
        render_pipeline,
    }
}

/// The page's scene, added after the pipeline as the page does.
pub fn add_cornell_box(scene: &Scene) {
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
    scene.add(&left_wall);

    // Right wall - green
    let right_wall = Mesh::new(wall_geometry.clone(), physical(0x00ff00));
    {
        let mut object = right_wall.borrow_mut();
        object.scale.set(20.0, 15.0, 1.0);
        object.set_rotation(0.0, std::f64::consts::PI * -0.5, 0.0);
        object.position.set(9.999, 7.5, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&right_wall);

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
    scene.add(&floor);

    // Back wall
    let back_wall = Mesh::new(wall_geometry.clone(), white_material.clone());
    {
        let mut object = back_wall.borrow_mut();
        object.scale.set(15.0, 20.0, 1.0);
        object.set_rotation(0.0, 0.0, std::f64::consts::PI * -0.5);
        object.position.set(0.0, 7.5, -10.0);
        object.receive_shadow = true;
    }
    scene.add(&back_wall);

    // Ceiling
    let ceiling = Mesh::new(wall_geometry, white_material.clone());
    {
        let mut object = ceiling.borrow_mut();
        object.scale.set(20.0, 20.0, 1.0);
        object.set_rotation(std::f64::consts::PI * 0.5, 0.0, 0.0);
        object.position.set(0.0, 14.999, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ceiling);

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
    scene.add(&tall_box);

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
    scene.add(&short_box);

    // Light source geometry (unlit materials are injected as emitters)
    let light_source = Mesh::new(
        Rc::new(cylinder_geometry(2.5, 2.5, 1.0, 64)),
        MeshBasicNodeMaterial::new(),
    );
    light_source.borrow_mut().position.y = 15.0;
    scene.add(&light_source);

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
    scene.add(&point_light);

    // Ambient light
    scene.add(&AmbientLight::new(Color::from_hex(0x0c0c0c), 1.0));
}

/// The page's `updatePostprocessing()`: what is shown, and with `debug` above
/// 0 the voxels' radiance (1) or opacity (2) instead.
pub fn update_postprocessing(app: &mut App, output: Output, debug: u32) {
    app.gi_pass.debug.set(vec![f64::from(debug)]);
    let opaque = |rgb: NodeRef| vec4_join(vec![rgb, float(1.0)]);
    app.render_pipeline.output_node = Some(if debug != 0 {
        opaque(app.gi_pass.gi_node().xyz())
    } else {
        match output {
            Output::Ao => {
                let ao = app.gi_pass.ao_node();
                vec4_join(vec![ao.clone(), ao.clone(), ao, float(1.0)])
            }
            Output::Gi => opaque(app.gi_pass.gi_node().xyz()),
            Output::Direct => app.scene_pass.node(),
            Output::Combined if app.gi_pass.use_temporal_filtering() => app.traa_node.node(),
            Output::Combined => app.scene_pass.node(),
        }
    });
    // Direct lighting only: render the scene without the GI context.
    if output == Output::Direct {
        app.scene_pass.clear_context_indirect_diffuse();
    } else {
        app.scene_pass
            .set_context_indirect_diffuse(app.gi_context.clone());
    }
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
        .unwrap_or_else(|| "target/webgpu_vxgi.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
