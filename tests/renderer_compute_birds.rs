//! `webgpu_compute_birds`' two kernels with a real time step.
//!
//! The graded frame has `deltaTime` 0, where every force is multiplied away and
//! only the speed limit is left. Each case here is worked out by hand from the
//! page's kernels. The birds are few and far enough apart that each force acts
//! alone; none depends on the order the invocations run in, which matters
//! because the kernel updates the velocities it reads.
//!
//! The first case is Kam's, from PR #367.

#[path = "../examples/webgpu_compute_birds.rs"]
#[allow(dead_code)]
mod example;

use three_rs::nodes::tsl::{float, instance_index, instanced_array, vec4_join, StorageArray};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{Renderer, RendererParameters};

const DT: f64 = 0.1;

/// A `vec3` storage array through a `vec4` copy, which has the same stride.
fn read_vec3(renderer: &mut Renderer, data: &StorageArray) -> Vec<[f32; 3]> {
    let packed = instanced_array(data.count(), Type::Vec4);
    let copy = ComputeFlow::new(
        vec![packed
            .element(instance_index())
            .assign(vec4_join(vec![data.element(instance_index()), float(1.0)]))],
        data.count(),
    );
    renderer.compute(&copy).unwrap();
    let buffer = renderer.read_storage_buffer(&packed).unwrap();
    buffer.chunks(4).map(|v| [v[0], v[1], v[2]]).collect()
}

/// One step of birds on the x axis, given as `(x, velocity.x)`, with the
/// pointer's ray down the z axis. `(velocity, position, phase)` of each.
fn step(birds: &[(f32, f32)]) -> Vec<(f32, f32, f32)> {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let positions: Vec<f32> = birds.iter().flat_map(|b| [b.0, 0.0, 0.0]).collect();
    let velocities: Vec<f32> = birds.iter().flat_map(|b| [b.1, 0.0, 0.0]).collect();
    let flock = example::Flock::new(&positions, &velocities);
    flock.delta_time.set(vec![DT]);
    flock.ray_origin.set(vec![0.0, 0.0, 1000.0]);
    flock.ray_direction.set(vec![0.0, 0.0, -1.0]);
    renderer.compute(&flock.compute_velocity).unwrap();
    renderer.compute(&flock.compute_position).unwrap();

    let velocities = read_vec3(&mut renderer, &flock.velocities);
    let positions = read_vec3(&mut renderer, &flock.positions);
    let phases = renderer.read_storage_buffer(&flock.phases).unwrap();
    for off_axis in velocities.iter().chain(&positions) {
        assert_eq!(off_axis[1..], [0.0, 0.0]);
    }
    (0..birds.len())
        .map(|i| (velocities[i][0], positions[i][0], phases[i]))
        .collect()
}

#[track_caller]
fn close(actual: f32, expected: f64) {
    assert!(
        (f64::from(actual) - expected).abs() < 2e-4,
        "expected {expected}, got {actual}"
    );
}

/// The pull to the centre is `5 * dt` for every bird. The third is 75 units
/// from the ray, inside its 150, and is pushed out by
/// `( 1 - 75² / 150² ) * dt * 100`.
#[test]
fn the_ray_and_the_centre_steer_each_bird() {
    let result = step(&[(200.0, 2.0), (-200.0, -2.0), (75.0, 0.0)]);
    for ((velocity, position, phase), (v, x)) in
        result
            .into_iter()
            .zip([(1.5, 202.25), (-1.5, -202.25), (7.0, 85.5)])
    {
        close(velocity, v);
        close(position, x);
        close(phase, 1.0 + DT + f64::abs(v) * DT * 3.0);
    }
}

/// 9, and 5 more for a bird near the ray.
#[test]
fn speed_is_limited() {
    let result = step(&[(200.0, 30.0), (75.0, 30.0)]);
    close(result[0].0, 9.0);
    close(result[1].0, 14.0);
}

/// Two birds `distance` apart, flying the same way at 3: what the neighbour
/// loop adds to each velocity.
fn neighbour_forces(distance: f32) -> (f64, f64) {
    let result = step(&[(200.0, 3.0), (200.0 + distance, 3.0)]);
    let alone = 3.0 - 5.0 * DT;
    (
        f64::from(result[0].0) - alone,
        f64::from(result[1].0) - alone,
    )
}

/// The three bands of the 55-unit zone and what is outside it.
#[test]
fn neighbours_separate_align_and_attract() {
    let zone = 15.0 + 20.0 + 20.0;
    let (separation, alignment) = (15.0 / zone, 35.0 / zone);
    let percent = |distance: f64| distance * distance / (zone * zone);
    let turn = std::f64::consts::TAU;
    let check = |actual: (f64, f64), expected: (f64, f64)| {
        close(actual.0 as f32, expected.0);
        close(actual.1 as f32, expected.1);
    };

    let apart = (separation / percent(20.0) - 1.0) * DT;
    assert!(apart > 0.1);
    check(neighbour_forces(20.0), (-apart, apart));

    let along = (percent(36.0) - separation) / (alignment - separation);
    let along = (1.0 - (along * turn).cos() * 0.5) * DT;
    assert!(along > 0.05);
    check(neighbour_forces(36.0), (along, along));

    let towards = (percent(54.0) - alignment) / (1.0 - alignment);
    let towards = (towards * turn).cos() * 0.5 * DT;
    assert!(towards > 0.03);
    check(neighbour_forces(54.0), (towards, -towards));

    check(neighbour_forces(56.0), (0.0, 0.0));
}
