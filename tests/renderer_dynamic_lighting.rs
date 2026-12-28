//! `DynamicLighting`: `tools/dump-pages/dynamic_lights.html` drawn as three.js
//! draws it, and what the reference's class comment promises: a light more or
//! less compiles nothing.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;
use three_rs::addons::lighting::{DynamicLighting, DynamicLightingOptions};
use three_rs::{
    sphere_geometry, AmbientLight, BufferGeometry, Color, DirectionalLight, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, PointLight, Renderer, RendererParameters,
    Scene, SpotLight, Vector3,
};

const WIDTH: f64 = 800.;
const HEIGHT: f64 = 500.;

fn hex(hex: u32) -> Color {
    Color::from_hex(hex)
}

fn point(color: u32, intensity: f64, position: [f64; 3]) -> ObjectRef {
    let light = PointLight::new(hex(color), intensity, 0.);
    let [x, y, z] = position;
    light.borrow_mut().position.set(x, y, z);
    light
}

/// `light.target.position.set( x, 0, 0 )`, and the target added to the scene.
fn aim(scene: &Scene, light: &ObjectRef, x: f64) {
    let target = light.borrow().light().unwrap().target.clone().unwrap();
    target.borrow_mut().position.x = x;
    scene.add(light);
    scene.add(&target);
}

fn materials() -> [MeshBasicNodeMaterial; 5] {
    let color = hex(0xc0a080);
    let mut phong = MeshBasicNodeMaterial::phong(color);
    phong.shininess = 40.;
    let mut physical = MeshBasicNodeMaterial::physical(color, 0.4, 0.);
    physical.clearcoat = 1.;
    physical.clearcoat_roughness = 0.2;
    [
        MeshBasicNodeMaterial::lambert(color),
        phong,
        MeshBasicNodeMaterial::toon(color, None),
        MeshBasicNodeMaterial::standard(color, 0.4, 0.5),
        physical,
    ]
}

fn add_spheres(scene: &Scene, geometry: &Rc<BufferGeometry>) {
    for (i, material) in materials().into_iter().enumerate() {
        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut().position.x = (i as f64 - 2.) * 1.8;
        scene.add(&mesh);
    }
}

fn camera() -> PerspectiveCamera {
    let mut camera = PerspectiveCamera::new(25., WIDTH / (HEIGHT / 2.), 0.1, 100.);
    camera.node.borrow_mut().position.set(1., 2., 9.);
    camera.look_at(&Vector3::ZERO);
    camera
}

fn options(max_point_lights: usize) -> DynamicLightingOptions {
    DynamicLightingOptions {
        max_point_lights,
        max_directional_lights: 3,
        ..Default::default()
    }
}

/// The frame, and the number of programs the last `render()` compiled.
fn draw(renderer: &mut Renderer, scene: &Scene) -> (Vec<[u8; 4]>, u64) {
    renderer.render(scene, &mut camera());
    let compiled = renderer.info().build.programs_compiled;
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    (pixels.as_chunks::<4>().0.to_vec(), compiled)
}

/// How many pixels have a channel more than `by` apart.
fn differ(a: &[[u8; 4]], b: &[[u8; 4]], by: u8) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > by))
        .count()
}

fn the_page_is_threes(renderer: &mut Renderer, geometry: &Rc<BufferGeometry>) {
    let top = Scene::new();
    let own = point(0xff8040, 6., [-4., 2., 2.]);
    own.borrow_mut().cast_shadow = true;
    top.add(&own);

    let hemisphere = HemisphereLight::new(hex(0x4060ff), hex(0x302010), 0.8);
    hemisphere.borrow_mut().position.set(1., 2., 0.);
    top.add(&hemisphere);

    let spot = SpotLight::new(hex(0xffffff), 60.);
    {
        let mut node = spot.borrow_mut();
        node.position.set(1., 5., 3.);
        let light = node.light_mut().unwrap();
        light.distance = 12.;
        light.angle = 0.3;
        light.penumbra = 0.5;
        light.decay = 1.5;
    }
    aim(&top, &spot, 0.5);

    let bottom = Scene::new();
    let directional = DirectionalLight::new(hex(0x80ff80), 0.7);
    directional.borrow_mut().position.set(-2., 1., 3.);
    aim(&bottom, &directional, 1.);
    bottom.add(&AmbientLight::new(hex(0x203040), 0.5));
    bottom.add(&AmbientLight::new(hex(0x402010), 0.5));
    // The third is one too many.
    for (x, color) in [(-2., 0xff0000), (2., 0x0000ff), (0., 0xffffff)] {
        let light = point(color, 5., [x, -1.5, 1.5]);
        {
            let mut node = light.borrow_mut();
            let light = node.light_mut().unwrap();
            light.distance = 6.;
            light.decay = 1.;
        }
        bottom.add(&light);
    }

    add_spheres(&top, geometry);
    add_spheres(&bottom, geometry);

    renderer.lighting = Some(DynamicLighting::new(options(2)));
    renderer.auto_clear = false;
    renderer.set_clear_color(hex(0x202020), 1.);
    renderer.clear(true, true);
    renderer.set_viewport(0., 0., WIDTH, HEIGHT / 2.);
    renderer.render(&top, &mut camera());
    renderer.set_viewport(0., HEIGHT / 2., WIDTH, HEIGHT / 2.);
    let (ours, _) = draw(renderer, &bottom);
    renderer.auto_clear = true;
    renderer.set_viewport(0., 0., WIDTH, HEIGHT);

    let file = std::fs::File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/dynamic_lights/three.png"
    ))
    .unwrap();
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut three = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut three).unwrap();
    let three: Vec<[u8; 4]> = three[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| [p[0], p[1], p[2], 255])
        .collect();
    assert_eq!(ours.len(), three.len());

    let worst = ours
        .iter()
        .zip(&three)
        .enumerate()
        .max_by_key(|(_, (a, b))| (0..3).map(|i| a[i].abs_diff(b[i])).max());
    println!(
        "{} pixels differ from three.js, {} by more than one; the worst is {worst:?}",
        differ(&ours, &three, 0),
        differ(&ours, &three, 1)
    );
    assert!(differ(&ours, &three, 1) < 40, "not three.js' frame");
}

/// Every step against the same lights with a node each.
fn lights_come_and_go(renderer: &mut Renderer, geometry: &Rc<BufferGeometry>) {
    let scene = Scene::new();
    add_spheres(&scene, geometry);
    // A material's own light list is not the scene's: the second light by id.
    let mut selective = MeshBasicNodeMaterial::phong(hex(0xffffff));
    selective.lights_node = Some(vec![1]);
    let mesh = Mesh::new(geometry.clone(), selective);
    mesh.borrow_mut().position.set(0., 1.8, 0.);
    scene.add(&mesh);

    let blue = point(0x4040ff, 20., [-3., 2., 3.]);
    let green = point(0x40ff40, 20., [3., 2., 3.]);
    let caster = point(0xff4040, 20., [0., 3., 3.]);
    caster.borrow_mut().cast_shadow = true;
    // Not the order of their ids.
    scene.add(&caster);
    scene.add(&green);
    scene.add(&blue);

    let same = |renderer: &mut Renderer, what: &str| {
        let (batched, compiled) = draw(renderer, &scene);
        let dynamic = renderer.lighting.take();
        let (one_by_one, _) = draw(renderer, &scene);
        renderer.lighting = dynamic;
        let moved = differ(&batched, &one_by_one, 1);
        assert!(moved < 40, "{what}: {moved} pixels are not those lights'");
        (batched, compiled)
    };

    renderer.lighting = Some(DynamicLighting::new(options(3)));
    let (first, compiled) = same(renderer, "two lights and a caster");
    assert!(compiled > 0);

    let white = point(0xffffff, 20., [0., -3., 3.]);
    scene.add(&white);
    let (three_lights, compiled) = same(renderer, "a third light");
    assert_eq!(compiled, 0, "a third light compiled");
    assert!(differ(&first, &three_lights, 8) > 5_000);

    // One more than the maximum is not drawn.
    let excess = point(0xffffff, 200., [0., 0., 6.]);
    scene.add(&excess);
    assert_eq!(draw(renderer, &scene), (three_lights, 0));
    scene.remove(&excess);

    scene.remove(&white);
    assert_eq!(draw(renderer, &scene), (first.clone(), 0));

    // A kind of light that has gone keeps its node, and an empty loop.
    let spot = SpotLight::new(hex(0xffffff), 60.);
    spot.borrow_mut().position.set(0., 5., 3.);
    scene.add(&spot);
    let (_, compiled) = same(renderer, "a spot light");
    assert!(compiled > 0, "the first spot light is in no program");
    scene.remove(&spot);
    assert_eq!(draw(renderer, &scene), (first.clone(), 0));

    // A spot light with a `color_node` keeps its own node.
    spot.borrow_mut().light_mut().unwrap().color_node =
        Some(three_rs::lights::LightColorNode::new(|_| {
            three_rs::nodes::tsl::vec3(1., 0., 1.)
        }));
    scene.add(&spot);
    let (_, compiled) = same(renderer, "a special spot light");
    assert!(compiled > 0, "the special spot light was batched");
    scene.remove(&spot);

    assert_eq!(draw(renderer, &scene), (first, 0));
}

#[test]
fn dynamic_lighting() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(WIDTH, HEIGHT);
    let geometry = Rc::new(sphere_geometry(0.8, 48, 24));
    the_page_is_threes(&mut renderer, &geometry);
    lights_come_and_go(&mut renderer, &geometry);
}
