//! `godrays()` of a directional light, drawn. The generated WGSL is gated in
//! `tests/nodes_display_wgsl.rs`; that the light's own shadow map reaches the
//! march, and that the frustum planes enclose it, is checked here.
//!
//! A light straight above looks down on a floor. A slab casts its shadow over
//! the left half of the light's frustum, so the air under it gathers less
//! light than the air on the right.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::ObjectRef;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::nodes::display::{godrays, GodraysNode};
use three_rs::nodes::tsl::{float, vec4_join};
use three_rs::{
    pass, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, PassNode, PerspectiveCamera,
    RenderPipeline, Renderer, RendererParameters, Scene, Vector3,
};

const SIZE: u32 = 64;
/// Scales the rays into the canvas' eight bits.
const GAIN: f64 = 8.0;

struct Setup {
    scene: Rc<RefCell<Scene>>,
    camera: Rc<RefCell<PerspectiveCamera>>,
    light: ObjectRef,
    slab: ObjectRef,
}

fn setup() -> Setup {
    let scene = Scene::new();
    let floor = Mesh::new(
        Rc::new(plane_geometry(20.0, 20.0, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&floor);

    // x from -5 to 0, just under the light.
    let slab = Mesh::new(
        Rc::new(box_geometry(5.0, 0.2, 10.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    {
        let mut object = slab.borrow_mut();
        object.position.set(-2.5, 7.0, 0.0);
        object.cast_shadow = true;
    }
    scene.add(&slab);

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let mut object = light.borrow_mut();
        // Off the axis by a hair, so `lookAt()` has a defined up.
        object.position.set(0.0, 8.0, 0.01);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_near(0.5);
        shadow.camera.set_far(12.0);
    }
    scene.add(&light);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position = Vector3::new(0.0, 2.5, 9.0);
    camera.look_at(&Vector3::new(0.0, 2.5, 0.0));
    Setup {
        scene: Rc::new(RefCell::new(scene)),
        camera: Rc::new(RefCell::new(camera)),
        light,
        slab,
    }
}

/// The scene pass, the rays over its depth, and the rays alone as the output.
fn rays(setup: &Setup) -> (PassNode, GodraysNode, RenderPipeline) {
    let scene_pass = pass(setup.scene.clone(), setup.camera.clone());
    let node = godrays(
        &scene_pass.depth_texture(),
        setup.camera.clone(),
        &setup.light,
    );
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(vec4_join(vec![
        node.node().xyz().mul(float(GAIN)),
        float(1.0),
    ]));
    (scene_pass, node, pipeline)
}

/// The mean red of the air under the slab and of its mirror image.
fn halves(pipeline: &mut RenderPipeline, renderer: &mut Renderer) -> (f64, f64) {
    pipeline.render(renderer);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (SIZE, SIZE));
    let mean = |x0: u32| {
        let mut sum = 0.0;
        for y in 24..40 {
            for x in x0..x0 + 16 {
                sum += f64::from(pixels[((y * SIZE + x) * 4) as usize]);
            }
        }
        sum / 256.0
    };
    (mean(8), mean(40))
}

#[test]
fn directional_light_shafts() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;

    let setup = setup();
    let (_scene_pass, node, mut pipeline) = rays(&setup);
    let (shadowed, lit) = halves(&mut pipeline, &mut renderer);
    println!("slab: under it {shadowed:.1}, beside it {lit:.1}");
    assert!(lit > 40.0, "lit air scatters light ({lit:.1})");
    assert!(
        shadowed < lit * 0.5,
        "the slab's shadow cuts the shaft ({shadowed:.1} of {lit:.1})"
    );

    let texture = node.texture();
    let size = texture.size();
    let builds = renderer.info().build.programs_compiled;
    node.dispose();
    node.dispose();
    assert_eq!(texture.size(), (1, 1));
    assert_eq!(halves(&mut pipeline, &mut renderer), (shadowed, lit));
    assert_eq!(texture.size(), size);
    assert!(renderer.info().build.programs_compiled > builds);

    // Without a caster both halves gather the same light.
    setup.slab.borrow_mut().cast_shadow = false;
    let (left, right) = halves(&mut pipeline, &mut renderer);
    println!("no caster: {left:.1} and {right:.1}");
    assert!(
        left > 40.0 && (left - right).abs() < 0.1 * right,
        "an open frustum is evenly lit ({left:.1}, {right:.1})"
    );
    setup.slab.borrow_mut().cast_shadow = true;

    // A light the renderer has already drawn a shadow map for: the node still
    // reads the map the light's next shadow is drawn into.
    let late = self::setup();
    let mut plain = RenderPipeline::new();
    let plain_pass = pass(late.scene.clone(), late.camera.clone());
    plain.output_node = Some(plain_pass.texture_node("output"));
    plain.render(&mut renderer);
    let (_late_pass, _late_node, mut late_pipeline) = rays(&late);
    let (late_shadowed, late_lit) = halves(&mut late_pipeline, &mut renderer);
    println!("made late: under it {late_shadowed:.1}, beside it {late_lit:.1}");
    assert_eq!((late_shadowed, late_lit), (shadowed, lit));

    // The same under VSM, whose blur reads the depth texture it was built on.
    let mut vsm = Renderer::new(RendererParameters::default()).unwrap();
    vsm.set_pixel_ratio(1.0);
    vsm.set_size(SIZE as f64, SIZE as f64);
    vsm.shadow_map_enabled = true;
    vsm.shadow_map_type = ShadowMapType::Vsm;
    let blurred = self::setup();
    vsm.compile(&blurred.scene.borrow(), &blurred.camera);
    let (_vsm_pass, _vsm_node, mut vsm_pipeline) = rays(&blurred);
    let (vsm_shadowed, vsm_lit) = halves(&mut vsm_pipeline, &mut vsm);
    println!("VSM: under it {vsm_shadowed:.1}, beside it {vsm_lit:.1}");
    assert!(vsm_lit > 40.0 && vsm_shadowed < vsm_lit * 0.5);

    // And the first scene's rays still read the first light's own map.
    late.slab.borrow_mut().cast_shadow = false;
    halves(&mut late_pipeline, &mut renderer);
    assert_eq!(halves(&mut pipeline, &mut renderer), (shadowed, lit));
}

#[test]
fn logarithmic_depth_keeps_the_shadowed_shaft() {
    let mut parameters = RendererParameters::default();
    parameters.logarithmic_depth_buffer = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;
    let setup = setup();
    let (_pass, _node, mut pipeline) = rays(&setup);
    let (shadow, lit) = halves(&mut pipeline, &mut renderer);
    assert!(lit > 40.0 && shadow < lit * 0.5, "{shadow} vs {lit}");
}
