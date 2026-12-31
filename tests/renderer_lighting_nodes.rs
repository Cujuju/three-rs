//! The frame of `tools/dump-pages/lighting_nodes.html` against three.js
//! 5f610f5's own (`tests/fixtures/lighting_nodes/frame.png`, regenerated as the
//! page says), and what a light held by a graph does between frames: its map
//! follows it, and programs of different light sets stay apart (issue #89).

use std::rc::Rc;
use std::sync::Mutex;

use page::{colored, diffuse, directional, point};
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::nodes::tsl::{lights, point_shadow, shadow, vec3, vec4};
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, QuadMesh, RenderTarget,
    Renderer, RendererParameters, Scene, Vector3,
};

#[path = "support/lighting_nodes.rs"]
mod page;

const TILE: usize = 200;
const COLUMNS: usize = 4;
const ROWS: usize = 2;
/// The page's viewport, which its canvas does not fill.
const FRAME_HEIGHT: usize = 500;
const HALF_EXTENT: f64 = 4.0;
const CACHE_GRACE_FRAMES: usize = 4;
/// The e2e ladder's limits (`docs/parity.md`, "Pages"): a pixel differs above
/// 2 of 255, and 0.1% of the frame may.
const CHANNEL_TOLERANCE: u8 = 2;
const MAX_DIFFERENT: usize = TILE * COLUMNS * TILE * ROWS / 1000;

static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn renderer(width: usize, height: usize) -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(width as f64, height as f64);
    renderer.shadow_map_enabled = true;
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(
        -HALF_EXTENT,
        HALF_EXTENT,
        HALF_EXTENT,
        -HALF_EXTENT,
        0.1,
        20.0,
    );
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.look_at(&Vector3::ZERO);
    camera
}

/// The page's `makeScene()`: the scene, its receiver and its caster.
fn scene(material: MeshBasicNodeMaterial) -> (Scene, ObjectRef, ObjectRef) {
    let scene = Scene::new();
    let receiver = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), material);
    receiver.borrow_mut().receive_shadow = true;
    scene.add(&receiver);

    let mut black = MeshBasicNodeMaterial::new();
    black.color = Color::from_hex(0x000000);
    let caster = Mesh::new(Rc::new(box_geometry(0.9, 0.9, 0.4, 1, 1, 1)), black);
    {
        let mut object = caster.borrow_mut();
        object.position.set(1.0, 2.5, 2.0);
        object.cast_shadow = true;
    }
    scene.add(&caster);
    (scene, receiver, caster)
}

/// three's frame, cut to the page's canvas, as RGB.
fn reference() -> Vec<[u8; 3]> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/lighting_nodes/frame.png"
    );
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(
        (info.width as usize, info.height as usize),
        (TILE * COLUMNS, FRAME_HEIGHT)
    );
    pixels
        .chunks(info.color_type.samples())
        .take(TILE * COLUMNS * TILE * ROWS)
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

#[test]
fn lighting_nodes_match_three() {
    let _gpu = gpu();
    let mut renderer = renderer(TILE * COLUMNS, TILE * ROWS);
    renderer.auto_clear = false;
    let mut camera = camera();
    let tiles = page::tiles();
    let names: Vec<_> = tiles.iter().map(|tile| tile.name).collect();
    let scenes: Vec<Scene> = tiles
        .into_iter()
        .map(|tile| {
            let (scene, _, _) = scene(tile.material);
            if let Some(light) = &tile.scene_light {
                scene.add(light);
            }
            scene
        })
        .collect();
    for (index, scene) in scenes.iter().enumerate() {
        renderer.set_viewport(
            ((index % COLUMNS) * TILE) as f64,
            ((index / COLUMNS) * TILE) as f64,
            TILE as f64,
            TILE as f64,
        );
        renderer.render(scene, &mut camera);
    }
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(
        (width as usize, height as usize),
        (TILE * COLUMNS, TILE * ROWS)
    );
    let expected = reference();
    assert_eq!(pixels.len(), expected.len() * 4);

    let mut different = vec![0usize; names.len()];
    let mut worst = 0;
    for (i, (ours, theirs)) in pixels.as_chunks::<4>().0.iter().zip(expected).enumerate() {
        let (x, y) = (i % (TILE * COLUMNS), i / (TILE * COLUMNS));
        let delta = (0..3).map(|c| ours[c].abs_diff(theirs[c])).max().unwrap();
        worst = worst.max(delta);
        if delta > CHANNEL_TOLERANCE {
            different[y / TILE * COLUMNS + x / TILE] += 1;
        }
    }
    let by_tile: Vec<_> = names.iter().zip(&different).collect();
    println!("worst channel {worst}, different {by_tile:?}");
    assert!(
        different.iter().sum::<usize>() <= MAX_DIFFERENT,
        "over {MAX_DIFFERENT} pixels differ, worst channel {worst}: {by_tile:?}"
    );
}

/// Where the caster's shadow lands on the receiver.
const PARALLEL_SHADOW: (f64, f64) = (1.0, 0.0);
const POINT_SHADOW: (f64, f64) = (2.0, 0.0);
/// Mirrors [`PARALLEL_SHADOW`] and [`POINT_SHADOW`]; no shadow reaches them.
const PARALLEL_LIT: (f64, f64) = (-1.0, 0.0);
const POINT_LIT: (f64, f64) = (-2.0, 0.0);
const LIT_MIN: u8 = 100;
const SHADOW_MAX: u8 = 40;

struct Stage {
    renderer: Renderer,
    camera: OrthographicCamera,
    scene: Scene,
    receiver: ObjectRef,
    caster: ObjectRef,
}

impl Stage {
    fn new(material: MeshBasicNodeMaterial) -> Self {
        let (scene, receiver, caster) = scene(material);
        Self {
            renderer: renderer(TILE, TILE),
            camera: camera(),
            scene,
            receiver,
            caster,
        }
    }

    fn render(&mut self) {
        self.renderer.render(&self.scene, &mut self.camera);
    }

    /// The red channel of the last frame at world `(x, y, 0)`.
    fn at(&mut self, (x, y): (f64, f64)) -> u8 {
        let (_, _, pixels) = self.renderer.read_canvas_pixels().unwrap();
        let texel = |offset: f64| (offset / (2.0 * HALF_EXTENT) * TILE as f64) as usize;
        pixels[(texel(HALF_EXTENT - y) * TILE + texel(x + HALF_EXTENT)) * 4]
    }

    #[track_caller]
    fn assert_shadowed(&mut self, at: (f64, f64), what: &str) {
        self.render();
        let value = self.at(at);
        assert!(value <= SHADOW_MAX, "{what}: expected shadow, got {value}");
    }

    #[track_caller]
    fn assert_lit(&mut self, at: (f64, f64), what: &str) {
        self.render();
        let value = self.at(at);
        assert!(value >= LIT_MIN, "{what}: expected light, got {value}");
    }
}

/// The map a graph's light renders is drawn anew each frame: it follows the
/// caster, the light, and the shadow's own settings.
#[test]
fn a_shadow_node_follows_the_scene() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(shadow(&light, None)));
    stage.assert_shadowed(PARALLEL_SHADOW, "first frame");
    stage.assert_lit(PARALLEL_LIT, "first frame, beside the shadow");

    stage.caster.borrow_mut().position.x = PARALLEL_LIT.0;
    stage.assert_lit(PARALLEL_SHADOW, "caster gone");
    stage.assert_shadowed(PARALLEL_LIT, "caster arrived");

    // Two units over the caster's height halve to one on the receiver's side.
    light.borrow_mut().position.x = -2.0;
    light.update_matrix_world(true);
    stage.assert_lit(PARALLEL_LIT, "light moved");
    stage.assert_shadowed((0.0, 0.0), "light moved");

    let set_intensity = |intensity: f64| {
        let mut light = light.borrow_mut();
        let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.intensity = intensity;
    };
    set_intensity(0.0);
    stage.assert_lit((0.0, 0.0), "shadow intensity 0");
    set_intensity(1.0);
    stage.caster.borrow_mut().cast_shadow = false;
    stage.assert_lit((0.0, 0.0), "caster no longer casts");
}

/// Every filter draws both nodes' maps, and changing it rebuilds the program.
#[test]
fn shadow_nodes_follow_the_shadow_map_type() {
    let _gpu = gpu();
    let mut parallel = Stage::new(colored(shadow(&directional(1.0), None)));
    let mut cube = Stage::new(colored(point_shadow(&point(1.0), None)));
    for kind in [
        ShadowMapType::Basic,
        ShadowMapType::Pcf,
        ShadowMapType::PcfSoft,
        ShadowMapType::Vsm,
        ShadowMapType::Basic,
    ] {
        for (name, stage, shaded, clear) in [
            ("directional", &mut parallel, PARALLEL_SHADOW, PARALLEL_LIT),
            ("point", &mut cube, POINT_SHADOW, POINT_LIT),
        ] {
            stage.renderer.shadow_map_type = kind;
            stage.assert_shadowed(shaded, &format!("{name} {kind:?}"));
            stage.assert_lit(clear, &format!("{name} {kind:?}"));
        }
    }
    parallel.renderer.shadow_map_enabled = false;
    parallel.assert_lit(PARALLEL_SHADOW, "shadow maps off");
    parallel.renderer.shadow_map_enabled = true;
    parallel.assert_shadowed(PARALLEL_SHADOW, "shadow maps on again");
}

/// `shadow( light, shadow )` leaves the light's own shadow alone.
#[test]
fn a_shadow_node_takes_its_own_shadow() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut own = light
        .borrow()
        .light()
        .unwrap()
        .shadow
        .as_deref()
        .unwrap()
        .clone();
    own.intensity = 0.0;
    let mut stage = Stage::new(colored(shadow(&light, Some(own))));
    stage.assert_lit(PARALLEL_SHADOW, "the node's shadow");
    stage.receiver.borrow_mut().mesh_mut().unwrap().material = Some(colored(shadow(&light, None)));
    stage.assert_shadowed(PARALLEL_SHADOW, "the light's shadow");
}

/// `castShadow` and `receiveShadow` are part of the program of a lit graph,
/// and of no `shadow()` graph.
#[test]
fn a_lighting_context_follows_cast_and_receive_shadow() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(diffuse([&light])));
    stage.assert_shadowed(PARALLEL_SHADOW, "casting and receiving");
    stage.receiver.borrow_mut().receive_shadow = false;
    stage.assert_lit(PARALLEL_SHADOW, "not receiving");
    stage.receiver.borrow_mut().receive_shadow = true;
    stage.assert_shadowed(PARALLEL_SHADOW, "receiving again");
    light.borrow_mut().cast_shadow = false;
    stage.assert_lit(PARALLEL_SHADOW, "not casting");

    let mut bare = Stage::new(colored(shadow(&light, None)));
    bare.receiver.borrow_mut().receive_shadow = false;
    bare.assert_shadowed(PARALLEL_SHADOW, "shadow() asks for neither");
}

/// One graph drawn while its light is out of the scene, in it, second in it and
/// out again: each is a program of its own, and all light the same.
#[test]
fn a_lighting_context_survives_its_light_changing_scene() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(diffuse([&light])));
    stage.assert_lit(PARALLEL_LIT, "outside");
    let expected = stage.at(PARALLEL_LIT);
    let other = directional(0.1);
    let check = |stage: &mut Stage, what: &str| {
        stage.assert_shadowed(PARALLEL_SHADOW, what);
        assert_eq!(stage.at(PARALLEL_LIT), expected, "{what}");
    };
    stage.scene.add(&light);
    check(&mut stage, "inside");
    stage.scene.remove(&light);
    stage.scene.add(&other);
    check(&mut stage, "outside, beside another");
    stage.scene.add(&light);
    check(&mut stage, "inside, beside another");
    stage.scene.remove(&other);
    stage.scene.remove(&light);
    check(&mut stage, "outside again");
}

/// Graphs alike in everything but the light they name share no program.
#[test]
fn graphs_of_different_lights_stay_apart() {
    let _gpu = gpu();
    let (dim, bright) = (directional(0.2), directional(1.0));
    let mut stage = Stage::new(colored(diffuse([&dim])));
    stage.receiver.borrow_mut().scale.set(0.5, 1.0, 1.0);
    stage.receiver.borrow_mut().position.x = -2.5;
    let second = Mesh::new(
        Rc::new(plane_geometry(5.0, 10.0, 1, 1)),
        colored(diffuse([&bright])),
    );
    second.borrow_mut().position.x = 2.5;
    stage.scene.add(&second);
    stage.render();
    let (left, right) = (stage.at((-3.0, -2.0)), stage.at((3.0, -2.0)));
    assert!(left > 0 && left < right, "dim {left}, bright {right}");

    // The uniforms are read each frame, not baked in.
    dim.borrow_mut().light_mut().unwrap().light.intensity = 0.0;
    stage.render();
    assert_eq!(stage.at((-3.0, -2.0)), 0);
    assert_eq!(stage.at((3.0, -2.0)), right);
}

/// `lights( [ index ] )` still picks a scene light, as does naming it.
#[test]
fn lights_node_selects_by_index_or_by_light() {
    let _gpu = gpu();
    let (dim, bright) = (directional(0.2), directional(2.0));
    let white = || MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    let mut stage = Stage::new(white());
    stage.scene.add(&dim);
    stage.scene.add(&bright);
    let mut drawn = |lights_node| {
        let mut material = white();
        material.lights_node = Some(lights_node);
        stage.receiver.borrow_mut().mesh_mut().unwrap().material = Some(material);
        stage.render();
        stage.at(PARALLEL_LIT)
    };
    let by_index = [drawn(lights([0])), drawn(lights([1]))];
    assert!(by_index[0] < by_index[1], "{by_index:?}");
    assert_eq!(by_index, [drawn(lights([&dim])), drawn(lights([&bright]))]);
    assert_eq!(drawn(three_rs::nodes::LightsNode::default()), 0);
}

/// `compile()` builds what the first frame draws with.
#[test]
fn compile_covers_a_graphs_lights() {
    let _gpu = gpu();
    let graph = diffuse([&directional(0.5), &point(5.0)]).add(shadow(&directional(1.0), None));
    let mut stage = Stage::new(colored(graph.mul(vec3(0.5, 0.5, 0.5))));
    stage.renderer.compile(&stage.scene, &mut stage.camera);
    let compiled = stage.renderer.program_cache_lens();
    stage.assert_lit(PARALLEL_LIT, "after compile");
    assert_eq!(stage.renderer.program_cache_lens(), compiled);
    assert_eq!(stage.renderer.info().build.programs_compiled, 0);
}

/// Different programs reading one slot share its update guard. A different
/// slot must draw the caster again, even in the same render.
#[test]
fn shadow_updates_are_shared_by_light_per_render() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(shadow(&light, None)));
    // Offscreen renders share a frame but each needs a fresh shadow.
    stage
        .renderer
        .set_render_target(Some(RenderTarget::new(TILE as u32, TILE as u32)));
    stage.render();
    let first = stage.renderer.info().render.calls;

    let second = Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        colored(diffuse([&light])),
    );
    second.borrow_mut().receive_shadow = true;
    stage.scene.add(&second);
    stage.render();
    let shared = stage.renderer.info().render.calls;
    assert_eq!(shared, first + 1, "only the second receiver adds a draw");
    let frame = stage.renderer.node_frame().frame_id;
    stage.render();
    assert_eq!(stage.renderer.node_frame().frame_id, frame);
    assert_eq!(
        stage.renderer.info().render.calls,
        shared,
        "one caster draw again in the same frame"
    );

    second.borrow_mut().mesh_mut().unwrap().material = Some(colored(diffuse([&directional(1.0)])));
    stage.render();
    assert_eq!(
        stage.renderer.info().render.calls,
        shared + 1,
        "one more caster draw"
    );
}

/// Two renderers draw one graph's light, each into maps on its own device.
#[test]
fn renderers_share_a_light() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stages = [(); 2].map(|()| Stage::new(colored(shadow(&light, None))));
    for round in 0..2 {
        for stage in &mut stages {
            stage.assert_shadowed(PARALLEL_SHADOW, &format!("round {round}"));
            stage.assert_lit(PARALLEL_LIT, &format!("round {round}"));
        }
    }
}

/// VSM draws receivers into the map too, so a graph that reads its own light's
/// shadow is drawn into that shadow. Three's frame is lost to a WebGPU
/// validation error here.
#[test]
fn a_vsm_receiver_can_read_its_own_shadow() {
    let _gpu = gpu();
    for scene_light in [false, true] {
        let light = directional(1.0);
        let mut stage = Stage::new(colored(diffuse([&light])));
        if scene_light {
            stage.scene.add(&light);
        }
        stage.renderer.shadow_map_type = ShadowMapType::Vsm;
        stage.assert_shadowed(PARALLEL_SHADOW, &format!("in scene: {scene_light}"));
        stage.assert_lit(PARALLEL_LIT, &format!("in scene: {scene_light}"));
    }
}

/// `shadowMap.transmitted` tints a graph's shadow by the caster's
/// `castShadowNode`.
#[test]
fn a_shadow_node_is_tinted_by_its_caster() {
    let _gpu = gpu();
    let mut stage = Stage::new(colored(shadow(&directional(1.0), None)));
    stage.renderer.shadow_map_transmitted = true;
    let red = vec4(1.0, 0.0, 0.0, 1.0);
    let mut caster = stage.caster.borrow_mut();
    caster
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .cast_shadow_node = Some(red);
    drop(caster);
    stage.render();
    let (_, _, pixels) = stage.renderer.read_canvas_pixels().unwrap();
    let column = ((PARALLEL_SHADOW.0 + HALF_EXTENT) / (2.0 * HALF_EXTENT) * TILE as f64) as usize;
    let at = (TILE / 2 * TILE + column) * 4;
    assert_eq!(&pixels[at..at + 3], [255, 0, 0]);
}

/// A quad belongs to no scene: it reads the map a scene render left, or an
/// empty one before any has.
#[test]
fn a_quad_reads_the_last_shadow_map() {
    let _gpu = gpu();
    let graph = shadow(&directional(1.0), None);
    // A quad's geometry has no normal for the shadow's normal bias.
    let mut material = MeshBasicNodeMaterial::lambert(Color::from_hex(0x000000));
    material.normal_node = Some(vec3(0.0, 0.0, 1.0));
    material.received_shadow_position_node = Some(vec3(PARALLEL_SHADOW.0, PARALLEL_SHADOW.1, 0.0));
    material.emissive_node = Some(graph.clone());
    let quad = QuadMesh::new(material);
    let mut stage = Stage::new(colored(graph));
    stage.renderer.render_quad(&quad);
    let centre = (0.0, 0.0);
    assert!(stage.at(centre) >= LIT_MIN);
    stage.assert_shadowed(PARALLEL_SHADOW, "the scene");
    stage.renderer.render_quad(&quad);
    assert!(
        stage.at(centre) <= SHADOW_MAX,
        "quad reads the scene's depth"
    );

    // First use of VSM is on the quad, with no scene to redraw.
    stage.renderer.shadow_map_type = ShadowMapType::Vsm;
    stage.renderer.render_quad(&quad);
    assert!(
        stage.at(centre) <= SHADOW_MAX,
        "quad blurs the retained depth"
    );

    // A later PCF draw replaces the depth underneath the cached moments.
    stage.renderer.shadow_map_type = ShadowMapType::Pcf;
    stage.caster.borrow_mut().cast_shadow = false;
    stage.assert_lit(PARALLEL_SHADOW, "the scene after the quad");
    stage.renderer.shadow_map_type = ShadowMapType::Vsm;
    stage.renderer.render_quad(&quad);
    assert!(stage.at(centre) >= LIT_MIN, "quad refreshes stale moments");
}

/// Compile pins last through loading frames while the graph owns the VSM
/// targets. Keeping just the light cannot keep the blur programs alive.
#[test]
fn compiled_vsm_passes_follow_the_graph_even_when_the_light_survives() {
    // Decision 13, then one sweep to retire the graph and one for its blur passes.
    const SWEEPS_AFTER_GRACE: usize = 2;
    let _gpu = gpu();
    let mut renderer = renderer(TILE, TILE);
    renderer.shadow_map_type = ShadowMapType::Vsm;
    let mut camera = camera();
    let loading = Scene::new();
    let loading_frames = |renderer: &mut Renderer, camera: &mut OrthographicCamera| {
        for _ in 0..CACHE_GRACE_FRAMES + SWEEPS_AFTER_GRACE {
            renderer.render(&loading, &mut *camera);
        }
    };
    let caches =
        |renderer: &Renderer| (renderer.material_cache_len(), renderer.program_cache_lens());
    renderer.render(&loading, &mut camera);
    let baseline = caches(&renderer);

    let light = directional(1.0);
    let (graph, _, _) = scene(colored(shadow(&light, None)));
    renderer.render(&graph, &mut camera);
    renderer.compile(&graph, &mut camera);
    assert!(renderer.material_cache_len() > baseline.0);
    loading_frames(&mut renderer, &mut camera);
    renderer.render(&graph, &mut camera);
    assert_eq!(renderer.info().build.programs_compiled, 0);
    assert_eq!(renderer.info().build.pipelines_built, 0);

    renderer.compile(&graph, &mut camera);
    drop(graph);
    loading_frames(&mut renderer, &mut camera);
    assert_eq!(
        caches(&renderer),
        baseline,
        "the light alone retained programs"
    );
    drop(light);
}

#[test]
fn replacing_a_custom_shadow_releases_its_nested_light() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(diffuse([&light])));
    let replace = |lamp: &ObjectRef| {
        let mut object = light.borrow_mut();
        let shadow_map = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow_map.shadow_node = Some(shadow(lamp, None));
    };
    let first = directional(1.0);
    replace(&first);
    stage.render();
    let retired = first.downgrade();
    drop(first);
    assert!(retired.upgrade().is_some());
    for _ in 0..=CACHE_GRACE_FRAMES {
        replace(&directional(1.0));
        stage.render();
    }
    assert!(
        retired.upgrade().is_none(),
        "replaced shadow retained its lamp"
    );
}

#[test]
fn a_later_shadow_pass_can_disable_an_earlier_scene_shadow() {
    use three_rs::nodes::tsl::custom;
    use three_rs::nodes::{CustomNode, NodeBuilder, NodeRef, NodeUpdateType, Type};

    struct DisableShadow(ObjectRef);

    impl CustomNode for DisableShadow {
        fn type_name(&self) -> &'static str {
            "DisableShadow"
        }
        fn node_type(&self) -> Type {
            Type::Vec4
        }
        fn setup(&self, _: &NodeBuilder) -> NodeRef {
            vec4(0.0, 0.0, 0.0, 1.0)
        }
        fn update_before_type(&self) -> NodeUpdateType {
            NodeUpdateType::Render
        }
        fn update_before(&self, _: &mut Renderer) -> bool {
            let mut object = self.0.borrow_mut();
            object.cast_shadow = false;
            object.light_mut().unwrap().shadow = None;
            true
        }
    }

    let _gpu = gpu();
    let first = directional(1.0);
    let second = directional(1.0);
    let graph = shadow(&first, None);
    {
        let mut object = first.borrow_mut();
        let map = object.light_mut().unwrap().shadow.as_mut().unwrap();
        map.shadow_node = Some(graph);
    }
    let mut stage = Stage::new(colored(diffuse([&first])));
    stage.scene.add(&first).add(&second);
    stage
        .caster
        .borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .cast_shadow_node = Some(custom(DisableShadow(first.clone())));

    stage.assert_lit(PARALLEL_SHADOW, "first shadow disabled by the second pass");
    assert!(first.borrow().light().unwrap().shadow.is_none());
}

#[test]
fn disabling_a_scene_shadow_releases_its_nested_light() {
    let _gpu = gpu();
    let light = directional(1.0);
    let mut stage = Stage::new(colored(diffuse([&light])));
    stage.scene.add(&light);
    let nested = directional(1.0);
    let retired = nested.downgrade();
    {
        let mut object = light.borrow_mut();
        let map = object.light_mut().unwrap().shadow.as_mut().unwrap();
        map.shadow_node = Some(shadow(&nested, None));
    }
    drop(nested);
    stage.render();
    assert!(retired.upgrade().is_some());
    {
        let mut object = light.borrow_mut();
        object.cast_shadow = false;
        let map = object.light_mut().unwrap().shadow.as_mut().unwrap();
        map.shadow_node = None;
    }
    for _ in 0..=CACHE_GRACE_FRAMES {
        stage.render();
    }
    assert!(
        retired.upgrade().is_none(),
        "disabled scene shadow retained its lamp"
    );
}

/// Graphs over lights that come and go leave no programs behind.
#[test]
fn dropped_lights_leave_no_programs() {
    const WARM_UP: usize = 4;
    const FRAMES: usize = 24;
    let _gpu = gpu();
    let mut stage = Stage::new(MeshBasicNodeMaterial::new());
    let mut held = Vec::new();
    for _ in 0..FRAMES {
        stage.receiver.borrow_mut().mesh_mut().unwrap().material =
            Some(colored(diffuse([&directional(1.0)])));
        stage.assert_lit(PARALLEL_LIT, "a new light each frame");
        held.push(stage.renderer.program_cache_lens());
    }
    assert_eq!(held[FRAMES - 1], held[WARM_UP], "{held:?}");
}

#[test]
fn nested_shadow_keeps_the_opted_out_casters_main_camera() {
    let _gpu = gpu();
    let mut stage = Stage::new(colored(shadow(&directional(1.0), None)));
    // Upload the caster before the receiver triggers its nested light pass.
    stage.receiver.borrow_mut().render_order = 1.0;
    let at = {
        let mut caster = stage.caster.borrow_mut();
        caster
            .mesh_mut()
            .unwrap()
            .material
            .as_mut()
            .unwrap()
            .allow_override = false;
        (caster.position.x, caster.position.y)
    };
    stage.render();
    let red = stage.at(at);
    assert!(red <= SHADOW_MAX, "expected the black caster, got {red}");
}

// At the fixture's lit sample the point is about seven units away.
// Offset inverse-square attenuation and Lambert's division by pi.
const POINT_INTENSITY: f64 = 7.0 * 7.0 * std::f64::consts::PI;

fn register_gated_point() -> three_rs::lights::LightNodeRegistration {
    three_rs::PointLight::register_node(|light| {
        let lit = light.intensity().greater_than(0.0);
        vec![three_rs::nodes::tsl::if_then(lit, light.setup_builtin())]
    })
}

#[test]
fn registered_point_toggles_without_pipeline_builds() {
    let _gpu = gpu();
    // A positive cutoff distinguishes the branch from ordinary zero radiance.
    const CUTOFF: f64 = POINT_INTENSITY / 2.0;
    let _registration = three_rs::PointLight::register_node(|light| {
        let lit = light.intensity().greater_than(CUTOFF);
        vec![three_rs::nodes::tsl::if_then(lit, light.setup_builtin())]
    });
    let mut stage = Stage::new(MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)));
    stage.render();
    let unlit = stage.renderer.read_canvas_pixels().unwrap().2;

    let light = point(0.0);
    light.borrow_mut().cast_shadow = false;
    stage.scene.add(&light);
    stage.render();
    assert_eq!(stage.renderer.read_canvas_pixels().unwrap().2, unlit);

    for intensity in [POINT_INTENSITY, CUTOFF / 2.0, 0.0] {
        light.borrow_mut().light_mut().unwrap().light.intensity = intensity;
        stage.render();
        let build = stage.renderer.info().build;
        assert_eq!(build.programs_compiled, 0);
        assert_eq!(build.pipelines_built, 0);
        if intensity > CUTOFF {
            assert!(stage.at(POINT_LIT) >= LIT_MIN);
        } else {
            assert_eq!(stage.renderer.read_canvas_pixels().unwrap().2, unlit);
        }
    }
}

#[test]
fn an_unregistered_directional_light_keeps_its_program_and_shadows() {
    let _gpu = gpu();
    let mut stage = Stage::new(MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)));
    stage.scene.add(&directional(std::f64::consts::PI));
    stage.assert_lit(PARALLEL_LIT, "built-in directional");
    stage.assert_shadowed(PARALLEL_SHADOW, "built-in directional");
    let expected = stage.renderer.read_canvas_pixels().unwrap().2;
    let _registration = three_rs::PointLight::register_node(|_| Vec::new());
    stage.render();
    assert_eq!(stage.renderer.info().build.programs_compiled, 0);
    assert_eq!(stage.renderer.read_canvas_pixels().unwrap().2, expected);
}

#[test]
fn replacing_a_registered_node_updates_an_off_scene_light() {
    let _gpu = gpu();
    let light = point(POINT_INTENSITY);
    let mut stage = Stage::new(colored(diffuse([&light])));
    stage.assert_lit(POINT_LIT, "built-in point");
    let older = register_gated_point();
    let empty = three_rs::PointLight::register_node(|_| Vec::new());
    drop(older);
    stage.assert_shadowed(POINT_LIT, "empty setup");
    let gated = register_gated_point();
    stage.assert_lit(POINT_LIT, "wrapped point");
    stage.assert_shadowed(POINT_SHADOW, "wrapped shadow");
    drop(gated);
    stage.assert_shadowed(POINT_LIT, "previous empty setup restored");
    drop(empty);
    stage.assert_lit(POINT_LIT, "restored point");
}

#[test]
fn standard_gated_point_preserves_shadows() {
    let _gpu = gpu();
    let mut stage = Stage::new(MeshBasicNodeMaterial::standard(
        Color::from_hex(0xffffff),
        1.0,
        0.0,
    ));
    let light = point(POINT_INTENSITY);
    stage.scene.add(&light);
    let _registration = register_gated_point();
    stage.assert_lit(POINT_LIT, "standard point");
    stage.assert_shadowed(POINT_SHADOW, "standard point shadow");
    light.borrow_mut().light_mut().unwrap().light.intensity = 0.0;
    stage.assert_shadowed(POINT_LIT, "standard gate closed");
    assert_eq!(stage.renderer.info().build.pipelines_built, 0);
}

#[test]
fn same_slot_uses_each_points_captured_uniform() {
    use three_rs::nodes::tsl::{if_then, uniform_settable};
    use three_rs::nodes::Type;

    let _gpu = gpu();
    let mut stage = Stage::new(MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)));
    let a = point(POINT_INTENSITY);
    let b = point(POINT_INTENSITY);
    a.borrow_mut().cast_shadow = false;
    b.borrow_mut().cast_shadow = false;
    let a_id = a.borrow().id;
    let (first, first_value) = uniform_settable(Type::F32, vec![1.0]);
    let (second, second_value) = uniform_settable(Type::F32, vec![0.0]);
    let registration = three_rs::PointLight::register_node(move |node| {
        let gate = if node.light().borrow().id == a_id {
            &first
        } else {
            &second
        };
        vec![if_then(gate.greater_than(0.0), node.setup_builtin())]
    });
    stage.scene.add(&a);
    stage.assert_lit(POINT_LIT, "first uniform");
    stage.scene.remove(&a);
    stage.scene.add(&b);
    stage.assert_shadowed(POINT_LIT, "second uniform");
    second_value.set(vec![1.0]);
    stage.assert_lit(POINT_LIT, "second uniform updated");
    stage.scene.remove(&b);
    stage.scene.add(&a);
    first_value.set(vec![0.0]);
    stage.assert_shadowed(POINT_LIT, "first uniform updated");
    drop(registration);
    stage.assert_lit(POINT_LIT, "built-in restored");
}
