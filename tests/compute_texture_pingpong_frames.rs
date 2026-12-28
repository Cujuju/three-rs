//! `webgpu_compute_texture_pingpong` over frames, by readback. three.js fails
//! its own reference for that page (its noise is a GPU's `sin()` scaled by
//! 43758), so its e2e rung is ignored; the kernels are gated against three's
//! dumps in `tests/nodes_texture_wgsl.rs`, and this checks what they do.
//!
//! The noise is not reproducible across devices, but the blur is, given the
//! texels it read. So each frame reads a tile of both textures back and
//! checks the one written against the one read. Over five frames that also
//! pins the page's sequencing: which texture is shown, that a frame starts
//! from the last one's output, and that a new second reseeds only when it is
//! `ping`'s turn to be read.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_compute_texture_pingpong.rs"]
#[allow(dead_code)]
mod webgpu_compute_texture_pingpong;

use three_rs::nodes::tsl::{instance_index, ivec2, storage_f32, storage_texture, uint};
use three_rs::nodes::{ComputeFlow, StorageAccess, Type};
use three_rs::{Renderer, Texture};
use webgpu_compute_texture_pingpong::{animate, init, App};

/// The tile's side, and its corner in the 512² texture.
const N: usize = 16;
const X: u32 = 125;
const Y: u32 = 250;

/// `N * N` texels of `texture`, through a kernel that loads them.
fn tile(renderer: &mut Renderer, texture: &Texture) -> Vec<[f32; 4]> {
    let output = storage_f32(&[0.0; 4 * N * N], Type::Vec4);
    let read = storage_texture(texture).set_access(StorageAccess::ReadOnly);
    let x = instance_index().modulo(uint(N as u32)).add(uint(X));
    let y = instance_index().div(uint(N as u32)).add(uint(Y));
    let value = read.load(ivec2(x.to(Type::I32), y.to(Type::I32)));
    let store = output.element(instance_index()).assign(value);
    renderer
        .compute(&ComputeFlow::new(vec![store], N * N))
        .unwrap();
    let texels = renderer.read_storage_buffer(&output).unwrap();
    assert_eq!(texels.len(), N * N * 4);
    texels.as_chunks::<4>().0.to_vec()
}

/// One frame: the tile it read and the tile it wrote, checked against each
/// other.
fn step(app: &mut App, to_pong: bool) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    animate(app);

    let (source, target) = if to_pong {
        (app.ping_texture.clone(), app.pong_texture.clone())
    } else {
        (app.pong_texture.clone(), app.ping_texture.clone())
    };
    let shown = {
        let plane = app.plane.borrow();
        let material = plane.mesh().unwrap().material.as_ref().unwrap();
        material.map.as_ref().unwrap().id()
    };
    assert_eq!(
        shown,
        target.id(),
        "the plane shows the texture just written"
    );

    let input = tile(&mut app.renderer, &source);
    let result = tile(&mut app.renderer, &target);
    assert!(input.iter().any(|texel| texel[0].abs() > 0.05));

    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = y * N + x;
            for channel in 0..3 {
                let sum: f32 = [i + N - 1, i - N - 1, i, i - N + 1, i + N + 1]
                    .iter()
                    .map(|&j| input[j][channel])
                    .sum();
                let expected = sum / 5.0 * 1.05;
                // The half-float store rounds each component.
                assert!(
                    (result[i][channel] - expected).abs() < 0.001,
                    "texel ({x}, {y}), channel {channel}: {} is not {expected}",
                    result[i][channel]
                );
            }
            assert_eq!(result[i][3], 1.0);
        }
    }

    (input, result)
}

#[test]
fn each_frame_blurs_the_last_and_a_new_second_reseeds_ping() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();

    let (noise, first) = step(&mut app, true);

    // A new second, but it is `pong`'s turn to be read: no reseed yet.
    three_rs::testing::pin_time(Some(1000.0));
    let (input, second) = step(&mut app, false);
    assert_eq!(input, first);

    // `ping`'s turn: fresh noise, from the next two random numbers.
    let (reseeded, third) = step(&mut app, true);
    assert_ne!(reseeded, second);
    assert_ne!(reseeded, noise);

    // And only once in that second.
    let (input, fourth) = step(&mut app, false);
    assert_eq!(input, third);
    let (input, _) = step(&mut app, true);
    assert_eq!(input, fourth);
}
