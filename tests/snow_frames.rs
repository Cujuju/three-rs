//! What `webgpu_compute_particles_snow` does after its graded frame: flakes
//! reach the ground, stay there, and are what later flakes land on.
//!
//! The graded frame is one step of the kernel at time zero, with the flakes
//! that have landed all inside the tree. Snow landing on snow needs the
//! collision camera to see the second mesh, on its layer, moved by its own
//! `positionNode` under `scene.overrideMaterial`; with any of those missing the
//! picture of the first frame is the same.

#[path = "../examples/webgpu_compute_particles_snow.rs"]
#[allow(dead_code)]
mod example;

use example::MAX_PARTICLE_COUNT;
use three_rs::nodes::tsl::{float, instance_index, instanced_array, vec4_join, StorageArray};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::Renderer;

const FRAMES: usize = 200;
/// How much faster than the page's the flakes fall here. The low ones are the
/// slow ones, and at the page's speed the first reach the ground after 150
/// frames.
const HASTE: f64 = 4.0;
/// What the page's `surfaceOffset` is: the radius of a flake of scale 1.
const RADIUS: f32 = 0.2;

/// A `vec3` buffer's elements at a stride of four, by way of a `vec4` one: a
/// padded array has no readback.
fn read_vec3(renderer: &mut Renderer, buffer: &StorageArray) -> Vec<f32> {
    let wide = instanced_array(buffer.count(), Type::Vec4);
    let copy = wide.element(instance_index()).assign(vec4_join(vec![
        buffer.element(instance_index()),
        float(0.0),
    ]));
    renderer
        .compute(&ComputeFlow::new(vec![copy], buffer.count()))
        .unwrap();
    renderer.read_storage_buffer(&wide).unwrap()
}

#[test]
fn flakes_settle_on_the_ground_and_on_each_other() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    let velocity = app.snow.data_buffer.element(instance_index()).y();
    app.renderer
        .compute(&ComputeFlow::new(
            vec![velocity.assign(velocity.mul(HASTE))],
            MAX_PARTICLE_COUNT,
        ))
        .unwrap();
    for _ in 0..FRAMES {
        example::fall(&mut app);
    }

    let renderer = &mut app.renderer;
    let position = read_vec3(renderer, &app.snow.position_buffer);
    let settled = read_vec3(renderer, &app.snow.static_position_buffer);
    let scale = read_vec3(renderer, &app.snow.scale_buffer);
    let data = renderer.read_storage_buffer(&app.snow.data_buffer).unwrap();

    let (mut falling, mut on_ground, mut on_snow) = (0, 0, 0);
    for i in 0..MAX_PARTICLE_COUNT {
        let at = |values: &[f32]| [values[4 * i], values[4 * i + 1], values[4 * i + 2]];
        let ([x, y, z], rest) = (at(&position), at(&settled));

        let velocity = data[4 * i + 1];

        if rest == [1000.0, 10000.0, 1000.0] {
            // `computeInit`'s, never written: `y` is down by every step.
            let start = y - velocity * FRAMES as f32;
            assert!((2.99..=503.01).contains(&start), "flake {i}: {start}");
            falling += 1;
            continue;
        }
        assert_eq!([x, y, z], rest, "flake {i} moved after it landed");

        // Clear of the tree, the floor at 0 is the only other surface.
        if x.hypot(z) < 10.0 || x.abs() > 49.0 || z.abs() > 49.0 {
            continue;
        }
        // Stopped by the step that reached the surface, so within it. The
        // floor's own height comes back from the target up to 0.003 off 0.
        let above_ground = y - scale[4 * i] * RADIUS;
        if above_ground <= 0.02 {
            assert!(
                above_ground > velocity - 1e-3,
                "flake {i} fell through: {y}"
            );
            on_ground += 1;
        } else {
            // On a flake, whose own top is at most its centre and radius.
            assert!(above_ground < 4.0 * RADIUS, "flake {i} stopped at {y}");
            on_snow += 1;
        }
    }

    println!("{falling} falling, {on_ground} on the ground, {on_snow} on snow");
    assert!(falling > MAX_PARTICLE_COUNT * 9 / 10);
    assert!(on_ground > 500, "{on_ground}");
    assert!(on_snow > 5, "{on_snow}");
}
