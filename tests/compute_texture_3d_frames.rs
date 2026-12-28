//! `webgpu_compute_texture_3d` over frames. Its e2e rung grades one frame at
//! `time` 0; this checks what that frame cannot tell apart:
//!
//! * the kernel's 125000 workgroups do not fit one dimension, so the volume's
//!   second half is written by the dispatch's second row. A slice of it is
//!   read back;
//! * the kernel runs before the render, and still reads *this* frame's `time`,
//!   because `animate()` starts the frame with `Renderer::update_frame()`;
//! * the render samples the volume written in the same frame.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_compute_texture_3d.rs"]
#[allow(dead_code)]
mod webgpu_compute_texture_3d;

use three_rs::nodes::tsl::{instance_index, join, storage_f32, storage_texture_3d, uint};
use three_rs::nodes::{ComputeFlow, StorageAccess, Type};
use webgpu_compute_texture_3d::{animate, init, App, SIZE};

/// The side of the grid sampled across a slice.
const N: usize = 16;
/// Every voxel here has an index past `65535 * 64`.
const Z: u32 = 120;
const _: () = assert!(Z * SIZE * SIZE > 65535 * 64);

/// The red channel of a grid across the slice at `Z`, through a kernel that
/// loads it.
fn slice(app: &mut App) -> Vec<f32> {
    let output = storage_f32(&[0.0; 4 * N * N], Type::Vec4);
    let volume = storage_texture_3d(&app.storage_texture).set_access(StorageAccess::ReadOnly);
    let place = |i: three_rs::nodes::NodeRef| i.mul(uint(10)).add(uint(25));
    let x = place(instance_index().modulo(uint(N as u32)));
    let y = place(instance_index().div(uint(N as u32)));
    let coord = join(Type::UVec3, vec![x, y, uint(Z)]);
    let store = output.element(instance_index()).assign(volume.load(coord));
    app.renderer
        .compute(&ComputeFlow::new(vec![store], N * N))
        .unwrap();
    let voxels = app.renderer.read_storage_buffer(&output).unwrap();
    assert_eq!(voxels.len(), 4 * N * N);
    voxels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            // `vec4( vec3( data.x ), 1.0 )`
            assert_eq!([g, b, a], [r, r, 1.0]);
            r
        })
        .collect()
}

fn frame(app: &mut App) -> Vec<u8> {
    animate(app);
    app.renderer.read_canvas_pixels().unwrap().2
}

#[test]
fn the_cloud_follows_this_frames_time() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();

    let initial = slice(&mut app);
    assert!(
        initial.iter().any(|&v| v != initial[0]),
        "the second row of workgroups wrote nothing"
    );

    let still = frame(&mut app);
    assert_eq!(slice(&mut app), initial, "the clock has not moved");

    three_rs::testing::pin_time(Some(500.0));
    let moved = frame(&mut app);
    assert_eq!(app.renderer.node_frame().time, 0.5);
    let at_half = slice(&mut app);
    assert_ne!(at_half, initial, "the kernel read the last frame's time");
    assert!(moved != still, "the render did not sample the new volume");

    // The clock stands still again: the same volume, so the frame before was
    // not a step behind.
    assert!(frame(&mut app) == moved);
    assert_eq!(slice(&mut app), at_half);

    // `updateFrame( deltaTime )` takes the step it is given, and one screen
    // render later the frame is over.
    let id = app.renderer.node_frame().frame_id;
    app.renderer.update_frame(Some(0.25));
    app.renderer.render(&app.scene, &mut app.camera);
    assert_eq!(app.renderer.node_frame().frame_id, id + 1);
    assert_eq!(app.renderer.node_frame().time, 0.75);
    assert_eq!(app.renderer.node_frame().delta_time, 0.25);
    app.renderer.render(&app.scene, &mut app.camera);
    assert_eq!(app.renderer.node_frame().frame_id, id + 2);

    // The cloud covers the sky, and only through its opacity.
    app.settings.opacity.set(vec![0.0]);
    let clear = frame(&mut app);
    assert!(clear != moved);
}
