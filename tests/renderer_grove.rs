//! Orthographic readbacks of the example. World +Y points up.
#[path = "renderer_grove/effects.rs"]
mod effects;
#[path = "../examples/grove/mod.rs"]
pub mod grove;
#[path = "renderer_grove/storage.rs"]
mod storage;

use grove::{
    canopy::{plant, GUST},
    App, HALF_HEIGHT, LAMP_POWER,
};
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Mutex;
use three_rs::{Matrix4, Renderer, Scene};

static GPU: Mutex<()> = Mutex::new(());
const SIZE: usize = 256;

fn setup() -> (Renderer, App) {
    let mut renderer = Renderer::new(Default::default()).unwrap();
    let mut app = App::new();
    app.resize(&mut renderer, SIZE as f64, SIZE as f64);
    app.rain.mesh.borrow_mut().visible = false;
    app.streaks.lines.borrow_mut().visible = false;
    app.swarm.borrow_mut().visible = false;
    app.canopy.place(&[]);
    (renderer, app)
}

struct Frame(Vec<u8>);

fn draw(renderer: &mut Renderer, app: &mut App) -> Frame {
    app.render(renderer);
    Frame(renderer.read_canvas_pixels().unwrap().2)
}

impl Frame {
    fn rgb(&self, x: f64, y: f64) -> [u8; 3] {
        let texel = |distance: f64| (distance * SIZE as f64 / (2.0 * HALF_HEIGHT)) as usize;
        let index = (texel(HALF_HEIGHT - y) * SIZE + texel(HALF_HEIGHT + x)) * 4;
        self.0[index..index + 3].try_into().unwrap()
    }

    fn leaf(&self, x: f64, y: f64) {
        let [r, g, b] = self.rgb(x, y);
        assert!(
            g > r && g > b,
            "expected green at ({x},{y}), got {r},{g},{b}"
        );
    }
}

#[test]
fn transformed_prefix_recovers_after_culling_and_zero_count() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let clear = draw(&mut renderer, &mut app);
    let left = plant(-2.0, 1.0, FRAC_PI_2, 0.5, 1.5);
    let right = plant(2.0, 1.0, 0.0, 1.0, 1.0);
    app.canopy.place(&[left, right]);
    let pair = draw(&mut renderer, &mut app);
    // The lower blade now extends right. Its unrotated width would be 0.8.
    pair.leaf(-1.0, 1.0);
    pair.leaf(2.0, 0.5);
    // Slot one leads by a quarter cycle and bends half as far.
    let slit = 2.0 + GUST * 0.75 * 0.5;
    pair.leaf(2.0, 1.5);
    assert_eq!(pair.rgb(slit, 1.5), clear.rgb(slit, 1.5));
    assert_eq!(pair.rgb(-2.0, 1.6), clear.rgb(-2.0, 1.6));
    let far = plant(40.0, 1.0, 0.0, 1.0, 1.0);
    let farther = plant(45.0, 1.0, 0.0, 1.0, 1.0);
    let visible_calls = renderer.info().render.calls;
    app.canopy.place(&[far, farther]);
    assert_eq!(draw(&mut renderer, &mut app).0, clear.0);
    assert!(renderer.info().render.calls < visible_calls);
    app.canopy.place(&[left]);
    let single = draw(&mut renderer, &mut app);
    single.leaf(-1.0, 1.0);
    assert_eq!(single.rgb(2.0, 0.5), clear.rgb(2.0, 0.5));
    // The second GPU slot still holds the right plant. Its CPU pose stayed offscreen.
    app.canopy.place(&[left, farther]);
    assert_eq!(draw(&mut renderer, &mut app).0, single.0);
    app.canopy.place(&[]);
    assert_eq!(draw(&mut renderer, &mut app).0, clear.0);
    app.canopy.place(&[right]);
    let moved = draw(&mut renderer, &mut app);
    moved.leaf(2.0, 0.5);
    assert_eq!(moved.rgb(-1.0, 1.0), clear.rgb(-1.0, 1.0));
}

#[test]
fn wind_moves_both_lobes_and_the_hole_in_their_shadow() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let clear = draw(&mut renderer, &mut app);
    // From z=2 to the wall, sunlight travels -2 * 5/4 along Y.
    const SHADOW_DROP: f64 = 2.5;
    const CENTER: f64 = 1.0;
    const SCALE: f64 = 0.75;
    app.canopy.place(&[plant(0.0, CENTER, 0.0, SCALE, 1.0)]);
    for (phase, shift) in [(0.0, 0.0), (FRAC_PI_2, GUST), (-FRAC_PI_2, -GUST)] {
        app.canopy.phase.set(vec![phase]);
        let frame = draw(&mut renderer, &mut app);
        // Samples at 25% and 75% of blade height. Only the latter has a slit.
        for (weight, slit) in [(0.25, false), (0.75, true)] {
            let y = CENTER + (weight - 0.5) * grove::canopy::HEIGHT;
            let wall = y - SHADOW_DROP;
            for offset in [-0.7_f64, -0.3, 0.0, 0.3, 0.7] {
                let x = shift * weight + offset;
                if offset.abs() == 0.7 || (slit && offset == 0.0) {
                    assert_eq!(frame.rgb(x, y), clear.rgb(x, y), "cutout {x},{y}");
                    assert_eq!(
                        frame.rgb(x, wall),
                        clear.rgb(x, wall),
                        "lit wall {x},{wall}"
                    );
                } else {
                    frame.leaf(x, y);
                    let reference = clear.rgb(x, wall)[1];
                    assert!(
                        reference > 30 && frame.rgb(x, wall)[1] < reference / 2,
                        "shadow {x},{wall}"
                    );
                }
            }
        }
    }
}

#[test]
fn cpu_pose_compute_fall_and_uniform_drift_move_the_streak_in_sequence() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let clear = draw(&mut renderer, &mut app);
    app.rain.mesh.borrow_mut().visible = true;
    let mut pose = Matrix4::identity();
    pose.set_position(-1.0, 2.0, 3.0);
    let mut second = Matrix4::identity();
    second.set_position(-2.0, 2.5, 3.0);
    app.rain.upload(&[pose, second]);
    app.rain.advance(&mut renderer, 0.0);
    let sites = [(-1.0, 2.0), (1.0, 2.0), (1.0, -1.0), (2.0, -1.0)];
    let y = 2.5 - grove::rain::PHASE_STEP * grove::rain::FALL;
    let after_fall = y + grove::rain::FALL / 2.0;
    let other = [(-2.0, y), (-2.5, y), (-2.5, after_fall), (-3.5, after_fall)];
    for step in 0..sites.len() {
        match step {
            1 => {
                pose.set_position(1.0, 2.0, 3.0);
                second.set_position(-2.5, 2.5, 3.0);
                app.rain.upload(&[pose, second]);
            }
            2 => app.rain.advance(&mut renderer, 0.5),
            3 => app.rain.wind.set_values(vec![1.0, 0.0, -1.0, 0.0]),
            _ => {}
        }
        let frame = draw(&mut renderer, &mut app);
        for (index, (x, y)) in sites
            .into_iter()
            .enumerate()
            .chain(other.into_iter().enumerate())
        {
            if index == step {
                assert!(
                    frame.rgb(x, y)[2] > clear.rgb(x, y)[2] + 30,
                    "blue at {x},{y}"
                );
            } else {
                assert_eq!(frame.rgb(x, y), clear.rgb(x, y), "empty at {x},{y}");
            }
        }
    }
    app.dispose(&mut renderer);
}

#[test]
fn gated_standard_lights_toggle_independently_without_pipeline_builds() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let unlit = draw(&mut renderer, &mut app);
    for i in [0, 1, 2] {
        let lamp = app.lamps[i].clone();
        let x = lamp.borrow().position.x;
        lamp.borrow_mut().light_mut().unwrap().light.intensity = LAMP_POWER;
        let lit = draw(&mut renderer, &mut app);
        assert_eq!(renderer.info().build.pipelines_built, 0);
        assert!(lit.rgb(x, -1.8)[i] > unlit.rgb(x, -1.8)[i] + 20);
        lamp.borrow_mut().light_mut().unwrap().light.intensity = 0.0;
        assert_eq!(draw(&mut renderer, &mut app).0, unlit.0);
        assert_eq!(renderer.info().build.pipelines_built, 0);
    }
    for lamp in &app.lamps {
        lamp.borrow_mut().light_mut().unwrap().light.intensity = grove::DARK_CUTOFF;
    }
    assert_eq!(draw(&mut renderer, &mut app).0, unlit.0);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    for lamp in &app.lamps[..2] {
        lamp.borrow_mut().light_mut().unwrap().light.intensity = LAMP_POWER;
    }
    let pair = draw(&mut renderer, &mut app);
    assert_eq!(renderer.info().build.pipelines_built, 0);
    for (i, lamp) in app.lamps[..2].iter().enumerate() {
        let x = lamp.borrow().position.x;
        assert!(pair.rgb(x, -1.8)[i] > unlit.rgb(x, -1.8)[i] + 20);
    }
    for lamp in &app.lamps {
        app.scene.remove(lamp);
    }
    assert_eq!(draw(&mut renderer, &mut app).0, unlit.0);
}

#[test]
fn disposing_grove_releases_owners_and_both_simulation_buffers() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    app.canopy.place(&[plant(0.0, 1.0, 0.0, 1.0, 1.0)]);
    app.rain.mesh.borrow_mut().visible = true;
    app.streaks.lines.borrow_mut().visible = true;
    let lines = app.streaks.lines.downgrade();
    app.swarm.borrow_mut().visible = true;
    let swarm = app.swarm.downgrade();
    app.update(&mut renderer, 0.5);
    app.render(&mut renderer);
    let objects = [&app.canopy.mesh, &app.rain.mesh];
    let weak = objects.map(|o| {
        (
            o.downgrade(),
            Rc::downgrade(&o.borrow().mesh().unwrap().geometry),
        )
    });
    let lights = app.lamps.each_ref().map(|lamp| lamp.downgrade());
    let mask = three_rs::testing::texture_owner(&app.canopy.mask);
    let poses = app.rain.transforms.clone();
    let fall = app.rain.offsets.clone();
    assert!(mask.upgrade().is_some());
    assert!(renderer
        .read_storage_buffer(&poses)
        .unwrap()
        .iter()
        .any(|&v| v != 0.0));
    assert!(renderer.read_storage_buffer(&fall).unwrap()[0] > 0.0);
    app.dispose(&mut renderer);
    assert!(!renderer.dispose_storage_buffer(&poses));
    assert!(!renderer.dispose_storage_buffer(&fall));
    let empty = Scene::new();
    let mut camera = three_rs::OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 20.0);
    const CACHE_GRACE: usize = 4;
    // Built states and then compiled programs lose their last references.
    for _ in 0..=2 * (CACHE_GRACE + 1) {
        renderer.render(&empty, &mut camera);
    }
    for (object, geometry) in weak {
        assert!(object.upgrade().is_none());
        assert!(geometry.upgrade().is_none());
    }
    assert!(swarm.upgrade().is_none());
    assert!(lines.upgrade().is_none());
    assert!(lights.iter().all(|light| light.upgrade().is_none()));
    assert!(mask.upgrade().is_none());
    renderer.render(&empty, &mut camera);
    const SHARED_DFG_LUT: usize = 1;
    assert_eq!(renderer.info().memory.textures, SHARED_DFG_LUT);
}

#[test]
fn premultiplied_rain_attenuates_only_the_sprites_drawn_before_it() {
    let _guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let (mut renderer, mut app) = setup();
    let [x, y, z] = grove::fireflies::FIRST.map(f64::from);
    let mut pose = Matrix4::identity();
    pose.set_position(x, y, z);
    app.rain.mesh.borrow_mut().visible = true;
    app.rain.upload(&[pose]);
    app.rain.advance(&mut renderer, 0.0);
    let only_rain = draw(&mut renderer, &mut app);
    let rain = only_rain.rgb(x, y);
    app.swarm.borrow_mut().visible = true;
    let both = draw(&mut renderer, &mut app);
    let behind = both.rgb(x, y);
    let angle = std::f64::consts::TAU / grove::fireflies::COUNT as f64;
    let other = (4.0 * angle.cos(), 2.8 + 0.8 * (angle * 5.0).sin());
    assert!(both.rgb(other.0, other.1)[0] > only_rain.rgb(other.0, other.1)[0]);
    app.swarm.borrow_mut().render_order = app.rain.mesh.borrow().render_order + 1.0;
    let front = draw(&mut renderer, &mut app).rgb(x, y);
    assert!(
        rain[0] < behind[0] && behind[0] < front[0],
        "{rain:?} {behind:?} {front:?}"
    );
    app.dispose(&mut renderer);
}
