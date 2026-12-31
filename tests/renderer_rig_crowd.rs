//! Shared scene with the example.
#[path = "../examples/rigs/mod.rs"]
pub mod rigs;

use std::{rc::Rc, sync::Mutex};

use three_rs::loaders::Ktx2Loader;
use three_rs::nodes::tsl::{int, ivec2, texture_load_level};
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters,
    Scene,
};

static GPU: Mutex<()> = Mutex::new(());

const CELL_W: usize = 256;
const CELL_H: usize = 192;
const WIDTH: usize = CELL_W * rigs::SIDE;
const HEIGHT: usize = CELL_H * rigs::SIDE;

fn frame(renderer: &mut Renderer, app: &mut rigs::App) -> Vec<u8> {
    app.render(renderer);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w as usize, h as usize), (WIDTH, HEIGHT));
    pixels
}

const RAISED: f64 = std::f64::consts::FRAC_PI_3;

fn pixel(image: &[u8], cell: usize, x: f64, y: f64) -> [u8; 3] {
    let col = cell % rigs::SIDE * CELL_W + ((0.5 + x / rigs::CELL_WIDTH) * CELL_W as f64) as usize;
    let row = cell / rigs::SIDE * CELL_H + ((0.5 - y / rigs::CELL_HEIGHT) * CELL_H as f64) as usize;
    let at = (row * WIDTH + col) * 4;
    image[at..at + 3].try_into().unwrap()
}

// First instance: scale 0.8, yaw 30 degrees. Project a point on the hand around (30,20).
fn hand(angle: f64) -> (f64, f64, f64) {
    let unit = 0.8 / 127.0;
    let radius = 87.0 - 30.0;
    let reach = (30.0 + radius * angle.cos()) * unit;
    let yaw = std::f64::consts::FRAC_PI_6;
    (
        reach * yaw.cos(),
        (20.0 + radius * angle.sin()) * unit,
        -reach * yaw.sin(),
    )
}

fn assert_raised(flat: &[u8], raised: &[u8]) {
    let (x, y, z) = hand(RAISED);
    let white = pixel(raised, 0, x, y);
    assert!(
        white[0] == white[2] && white[0] > 0 && white != pixel(flat, 0, x, y),
        "raised hand {white:?}"
    );
    // Wall z=-1. Light direction from (-7,4,10) towards the origin.
    let shadow =
        |image: &[u8], x, y, z| pixel(image, 0, x + 0.7 * (1.0 + z), y - 0.4 * (1.0 + z))[2];
    assert!(shadow(raised, x, y, z) < shadow(flat, x, y, z));
    let (x, y, z) = hand(0.0);
    assert!(shadow(raised, x, y, z) > shadow(flat, x, y, z));
    // Probe (61,25) near the upper sleeve edge so exchanging the last two weights moves it outside.
    let (dx, dy) = (61.0 - 30.0, 25.0 - 20.0);
    let unit = 0.8 / 127.0;
    let mut x = 30.0;
    let mut y = 20.0;
    for (degrees, weight) in [(0.0_f64, 31.0), (60.0, 48.0), (20.0, 16.0), (40.0, 160.0)] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        x += (dx * cos - dy * sin) * weight / 255.0;
        y += (dx * sin + dy * cos) * weight / 255.0;
    }
    let sleeve = pixel(
        raised,
        0,
        x * unit * std::f64::consts::FRAC_PI_6.cos(),
        y * unit,
    );
    assert_eq!(sleeve, white, "four-joint sleeve");
}

#[test]
fn posing_one_instance_moves_its_arm_and_shadow_only() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let loader = Ktx2Loader::new().detect_support(&renderer);
    let support = loader.support();
    let mut app = rigs::App::new(&loader);
    app.resize(&mut renderer, WIDTH as f64, HEIGHT as f64);
    let before = frame(&mut renderer, &mut app);
    for group in &app.groups {
        assert_eq!(
            group.meshes[0]
                .borrow()
                .material()
                .unwrap()
                .emissive_intensity,
            2.0
        );
    }
    let palette = app.groups[0].palette.clone();
    assert_eq!(palette.format(), wgpu::TextureFormat::Rgba32Float);
    if support.bptc || support.astc || support.etc2 {
        assert!(app.groups[0].map.format().is_compressed());
    }
    app.update(0.0);
    assert!(
        before == frame(&mut renderer, &mut app),
        "steady frame changed"
    );
    assert_eq!(renderer.info().build.textures_uploaded, 0);

    // Poison every unflagged CPU layer. A whole-array upload would collapse those figures.
    let (width, _, _) = palette.size();
    let layer_floats = width as usize * 4;
    palette.with_f32_mut(|data| data[layer_floats..].fill(0.0));
    app.groups[0].pose(0, RAISED, 0.0);
    assert_eq!(*palette.layer_updates(), [0].into_iter().collect());
    let after = frame(&mut renderer, &mut app);
    assert!(palette.layer_updates().is_empty());
    assert_eq!(renderer.info().build.textures_uploaded, 1);

    assert_raised(&before, &after);
    for (i, (a, b)) in before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0.iter())
        .enumerate()
    {
        if a == b {
            continue;
        }
        let (x, y) = (i % WIDTH, i / WIDTH);
        assert!(
            x < CELL_W && y < CELL_H,
            "unchanged instance moved at {x},{y}"
        );
    }
}

#[test]
fn sharing_then_reassigning_a_slot_moves_the_arm_and_shadow_without_uploading_poses() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let mut app = rigs::App::new(&Ktx2Loader::new());
    app.resize(&mut renderer, WIDTH as f64, HEIGHT as f64);
    app.groups[0].pose(1, RAISED, 0.0);
    let separate = frame(&mut renderer, &mut app);
    app.groups[0].set_slot(1, 0);
    let shared = frame(&mut renderer, &mut app);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert!(
        separate != shared,
        "second figure did not take the first pose"
    );
    app.groups[0].set_slot(0, 1);
    let swapped = frame(&mut renderer, &mut app);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert_raised(&shared, &swapped);
    // Only the second figure now reads layer zero. Turning its hand towards the sun must brighten it.
    app.groups[0].pose(0, 0.0, -RAISED);
    let lit = frame(&mut renderer, &mut app);
    let cell = 2;
    let fraction = cell as f64 / (rigs::SIDE * rigs::SIDE - 1) as f64;
    let yaw = std::f64::consts::FRAC_PI_6 * (1.0 - 2.0 * fraction);
    let unit = (0.8 + 0.2 * fraction) / 127.0;
    let centre = |twist: f64| (30.0 * yaw.cos() + 57.0 * (yaw + twist).cos()) * unit;
    let dark = pixel(&swapped, cell, centre(0.0), 20.0 * unit);
    let bright = pixel(&lit, cell, centre(-RAISED), 20.0 * unit);
    assert!(
        bright[0] > dark[0],
        "normal did not turn toward sun: {dark:?} -> {bright:?}"
    );
}

#[test]
fn rgba_fallback_renders_and_samples_every_supplied_mip() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let mut app = rigs::App::new(&Ktx2Loader::new());
    app.resize(&mut renderer, WIDTH as f64, HEIGHT as f64);
    let before = frame(&mut renderer, &mut app);
    let loader = Ktx2Loader::new().detect_support(&renderer);
    let mut native = rigs::App::new(&loader);
    let compressed = frame(&mut renderer, &mut native);
    // A body sample inside the torso. Allow 5% of the display range for lossy block transcoding and filtering.
    const BLOCK_ERROR: u8 = 13;
    for cell in 0..2 {
        let rgba = pixel(&before, cell, 0.0, 0.0);
        let detected = pixel(&compressed, cell, 0.0, 0.0);
        assert_ne!(rgba, [0; 3]);
        assert!(
            rgba.into_iter()
                .zip(detected)
                .all(|(a, b)| a.abs_diff(b) <= BLOCK_ERROR),
            "body {cell}: {rgba:?} vs {detected:?}"
        );
    }
    // The unused identity matrix puts an extra torso at the origin only once capacity is drawn.
    let origin = (HEIGHT / 2 * WIDTH + WIDTH / 2) * 4;
    for mesh in &app.groups[0].meshes {
        let mut node = mesh.borrow_mut();
        let batch = node.payload.instanced_mesh_mut().unwrap();
        assert!(batch.count < batch.instance_matrix.count());
        batch.count = batch.instance_matrix.count();
    }
    let full = frame(&mut renderer, &mut app);
    assert_ne!(
        &before[origin..origin + 3],
        &full[origin..origin + 3],
        "live count ignored"
    );
    app.update(std::f64::consts::FRAC_PI_2);
    let after = frame(&mut renderer, &mut app);
    assert!(full != after, "fallback crowd did not animate");
    for group in &app.groups {
        check_mips(&mut renderer, &group.map);
    }
}

fn check_mips(renderer: &mut Renderer, map: &three_rs::textures::Texture) {
    assert_eq!(map.format(), wgpu::TextureFormat::Rgba8UnormSrgb);
    let levels = map.size().0.ilog2() + 1;
    assert_eq!(map.with_gpu(|gpu| gpu.mip_level_count()), levels);
    assert_eq!(map.borrow().mipmaps.len(), levels as usize);

    // Render one texel per level through the same uploaded map, including the 1x1 tail.
    let scene = Scene::new();
    let quad = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
    let mut expected = Vec::new();
    for (i, mip) in map.borrow().mipmaps.iter().enumerate() {
        let (x, y) = (mip.width / 2, mip.height / 2);
        let at = ((y * mip.width + x) * 4) as usize;
        expected.push([mip.data[at], mip.data[at + 1], mip.data[at + 2]]);
        let mut material = MeshBasicNodeMaterial::new();
        let coord = ivec2(int(x.into()), int(y.into()));
        material.color_node = Some(texture_load_level(map, coord, int(i as i64)).xyz());
        let tile = Mesh::new(quad.clone(), material);
        tile.borrow_mut().position.x = i as f64 + 0.5;
        scene.add(&tile);
    }
    let mut camera = OrthographicCamera::new(0.0, levels.into(), 0.5, -0.5, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 1.0;
    renderer.set_size(levels.into(), 1.0);
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    // sRGB decoding and the canvas transfer can round by a code point.
    for (level, rgb) in expected.iter().enumerate() {
        for channel in 0..3 {
            assert!(
                pixels[level * 4 + channel].abs_diff(rgb[channel]) <= 1,
                "incorrect mip {level}"
            );
        }
    }
}

#[test]
fn dropping_the_crowd_releases_geometry_maps_and_palette_views() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let mut app = rigs::App::new(&Ktx2Loader::new());
    app.resize(&mut renderer, WIDTH as f64, HEIGHT as f64);
    app.render(&mut renderer);
    let mesh = app.groups[0].meshes[0].downgrade();
    let geometry = Rc::downgrade(app.groups[0].meshes[0].borrow().geometry().unwrap());
    let (_, views, groups) = renderer.binding_cache_lens();
    let maps = renderer.info().memory.textures;
    let app_maps = app.groups.len();
    let owners = app
        .groups
        .each_ref()
        .map(|group| three_rs::testing::array_texture_owner(&group.palette));
    assert!(owners.iter().all(|owner| owner.strong_count() > 0));
    drop(app);
    let empty = Scene::new();
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    // docs/api.md §13 gives built states and then their programs four frames each.
    const GRACE: usize = 4;
    for _ in 0..=2 * (GRACE + 1) {
        renderer.render(&empty, &mut camera);
    }
    assert!(owners.iter().all(|owner| owner.strong_count() == 0));
    assert!(mesh.upgrade().is_none());
    assert!(geometry.upgrade().is_none());
    assert!(renderer.info().memory.textures + app_maps <= maps);
    let (_, remaining_views, remaining_groups) = renderer.binding_cache_lens();
    // Each troupe owns a base map and a palette, plus bindings for its draws.
    assert!(remaining_views + 2 * app_maps <= views);
    assert!(remaining_groups + app_maps <= groups);
}
