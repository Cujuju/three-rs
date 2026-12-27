//! `webgpu_compute_geometry`'s jelly with a pointer on it.
//!
//! The graded frame has no pointer and every spring at rest. Each step here is
//! worked out by hand from the page's kernel, on a mesh scaled by 0.1 as the
//! page's is, with a brush strong enough for the numbers to be legible.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::nodes::tsl::{float, instance_index, instanced_array, vec4_join, StorageArray};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::{Mesh, MeshBasicNodeMaterial, Renderer, RendererParameters};

#[path = "../examples/webgpu_compute_geometry.rs"]
#[allow(dead_code)]
mod example;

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

#[track_caller]
fn close(actual: [f32; 3], expected: [f64; 3]) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (f64::from(*a) - e).abs() < 1e-5,
            "expected {expected:?}, got {actual:?}"
        );
    }
}

/// `speed = ( speed - elasticity * displacement² ) * damping`, along the
/// displacement.
fn spring(displacement: f64, speed: f64) -> (f64, f64) {
    let speed = (speed - 0.4 * displacement.abs() * displacement) * 0.94;
    (displacement + speed, speed)
}

#[test]
fn a_pinch_pulls_near_vertices_and_the_spring_pulls_them_back() {
    // In the world: under the pointer's left, above it, and out of reach.
    let rest = [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [20.0, 0.0, 0.0]];
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(rest.concat(), 3));
    let mesh = Mesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new());
    mesh.borrow_mut().scale.set_scalar(0.1);
    mesh.borrow_mut().update_matrix_world(None);

    let jelly = example::Jelly::default();
    let kernels = jelly.kernels(&mesh);
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();

    // No pointer: `onInit` has put every vertex at its rest position, and
    // there it stays.
    renderer.compute(&kernels.update).unwrap();
    for (position, rest) in read_vec3(&mut renderer, &kernels.positions)
        .into_iter()
        .zip(rest)
    {
        assert_eq!(position, rest);
    }

    jelly.brush_strength.set(vec![10.0]);
    jelly.pointer_position.set(vec![0.1, 0.0, 0.0, 1.0]);
    renderer.compute(&kernels.update).unwrap();
    let positions = read_vec3(&mut renderer, &kernels.positions);
    // The pull is `( 0.25 - distance ) * 10`, in the mesh's own space.
    let (x, x_speed) = spring(1.5, 0.0);
    close(positions[0], [x, 0.0, 0.0]);
    let (y, y_speed) = spring((0.25 - 0.02_f64.sqrt()) * 10.0, 0.0);
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    close(positions[1], [y * diagonal, 1.0 - y * diagonal, 0.0]);
    assert_eq!(positions[2], rest[2]);
    let speeds = read_vec3(&mut renderer, &kernels.speeds);
    close(speeds[0], [x_speed, 0.0, 0.0]);
    close(speeds[1], [y_speed * diagonal, -y_speed * diagonal, 0.0]);
    assert_eq!(speeds[2], [0.0; 3]);

    // The pointer leaves. The second step carries on from the first, so
    // `onInit` ran once.
    jelly.pointer_position.set(vec![0.1, 0.0, 0.0, 0.0]);
    renderer.compute(&kernels.update).unwrap();
    let positions = read_vec3(&mut renderer, &kernels.positions);
    let (x, _) = spring(x, x_speed);
    close(positions[0], [x, 0.0, 0.0]);
    assert!(x < 0.0, "it overshoots");
}

/// The page end to end: a frame runs the material's `geometryNode` once, after
/// `onInit` on the first, and a pointer on the head moves what is drawn.
#[test]
fn a_frame_steps_the_jelly_once_and_draws_it() {
    let mut app = example::init();
    let frame = |app: &mut example::App| {
        let before = app.renderer.info().compute.calls;
        example::animate(app);
        let calls = app.renderer.info().compute.calls - before;
        (calls, app.renderer.read_canvas_pixels().unwrap().2)
    };
    let (calls, at_rest) = frame(&mut app);
    assert_eq!(calls, 2);
    let (calls, still) = frame(&mut app);
    assert_eq!(calls, 1);
    assert!(still == at_rest, "nothing touched it");

    example::on_pointer_move(&mut app, 400.0, 250.0);
    assert_eq!(app.jelly.pointer_position.get()[3], 1.0);
    let (calls, pinched) = frame(&mut app);
    assert_eq!(calls, 1);
    assert!(pinched != at_rest);

    example::on_pointer_move(&mut app, 0.0, 0.0);
    assert_eq!(app.jelly.pointer_position.get()[3], 0.0);
}
