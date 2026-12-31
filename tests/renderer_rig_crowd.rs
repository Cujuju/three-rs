//! Shared scene with the example. Requires THREE_JS_DIR at r187.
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

const CELL_W: usize = 128;
const CELL_H: usize = 96;
const WIDTH: usize = CELL_W * rigs::SIDE;
const HEIGHT: usize = CELL_H * rigs::SIDE;

fn frame(renderer: &mut Renderer, app: &mut rigs::App) -> Vec<u8> {
    app.render(renderer);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w as usize, h as usize), (WIDTH, HEIGHT));
    pixels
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
            group.mesh.borrow().material().unwrap().emissive_intensity,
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
    app.groups[0].pose(0, std::f64::consts::FRAC_PI_3);
    assert_eq!(*palette.layer_updates(), [0].into_iter().collect());
    let after = frame(&mut renderer, &mut app);
    assert!(palette.layer_updates().is_empty());
    assert_eq!(renderer.info().build.textures_uploaded, 1);

    // The arm ends at x=96/127. Only its shadow reaches x>0.85 on the wall.
    let mut arm = 0;
    let mut newly_shaded = false;
    let mut newly_lit = false;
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
        let local_x = (x as f64 / CELL_W as f64 - 0.5) * rigs::CELL_WIDTH;
        if local_x > 0.85 {
            newly_shaded |= a[2] > b[2];
            newly_lit |= a[2] < b[2];
        } else if y < CELL_H / 2 && local_x > 0.0 && local_x < 0.8 {
            arm += 1;
        }
    }
    assert!(arm > 0, "the posed arm never moved");
    assert!(
        newly_shaded && newly_lit,
        "the shadow did not move across the wall"
    );
}

#[test]
fn rgba_fallback_renders_and_samples_every_supplied_mip() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let mut app = rigs::App::new(&Ktx2Loader::new());
    app.resize(&mut renderer, WIDTH as f64, HEIGHT as f64);
    let before = frame(&mut renderer, &mut app);
    app.update(std::f64::consts::FRAC_PI_2);
    let after = frame(&mut renderer, &mut app);
    assert!(before != after, "fallback crowd did not animate");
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
    let mesh = app.groups[0].mesh.downgrade();
    let geometry = Rc::downgrade(app.groups[0].mesh.borrow().geometry().unwrap());
    let (_, views, groups) = renderer.binding_cache_lens();
    let maps = renderer.info().memory.textures;
    let app_maps = app.groups.len();
    drop(app);
    let empty = Scene::new();
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    // docs/api.md §13 gives built states and then their programs four frames each.
    const GRACE: usize = 4;
    for _ in 0..=2 * (GRACE + 1) {
        renderer.render(&empty, &mut camera);
    }
    assert!(mesh.upgrade().is_none());
    assert!(geometry.upgrade().is_none());
    assert!(renderer.info().memory.textures + app_maps <= maps);
    let (_, remaining_views, remaining_groups) = renderer.binding_cache_lens();
    // Each troupe owns a base map and a palette, plus bindings for its draws.
    assert!(remaining_views + 2 * app_maps <= views);
    assert!(remaining_groups + app_maps <= groups);
}
