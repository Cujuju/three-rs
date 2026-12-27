//! `webgpu_storage_buffer`'s arrays, read back after each step: the values
//! three.js' kernels leave, independent of any screenshot.

use three_rs::nodes::tsl::{instance_index, instanced_array};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::testing::pin_time;

#[path = "../examples/webgpu_storage_buffer.rs"]
#[allow(dead_code)]
mod example;

use example::SIZE;

fn assert_order(app: &mut example::App, reversed: bool, what: &str) {
    for (side, canvas) in app.canvases.iter().enumerate() {
        // One vec4 per element for the readback: WGSL pads a vec3 array to a
        // 16-byte stride, so the four arrays differ in layout.
        let packed = instanced_array(SIZE * 4, Type::Vec4);
        let writes = canvas
            .buffers
            .iter()
            .enumerate()
            .map(|(band, buffer)| {
                packed
                    .element(instance_index().add((band * SIZE) as u32))
                    .assign(buffer.element(instance_index()))
            })
            .collect();
        app.renderer
            .compute(&ComputeFlow::new(writes, SIZE))
            .unwrap();
        let values = app.renderer.read_storage_buffer(&packed).unwrap();
        for band in 0..4 {
            for i in 0..SIZE {
                let start = (band * SIZE + i) * 4;
                for got in &values[start..=start + band] {
                    let expected = if reversed { SIZE - 1 - i } else { i } as f32;
                    // Lanes 32 to 63 are out of range and, where the driver
                    // clamps, all write the last element: see the example's
                    // "The last bar". Anything the arrays hold may win.
                    if what != "init" && i == SIZE - 1 {
                        assert!(
                            (0.0..SIZE as f32).contains(got),
                            "{what}, canvas {side}, band {band}, last element: {got}"
                        );
                        continue;
                    }
                    // Element 0 of a second reversal is that last element.
                    if what == "second" && i == 0 {
                        continue;
                    }
                    assert_eq!(
                        *got, expected,
                        "{what}, canvas {side}, band {band}, element {i}"
                    );
                }
            }
        }
    }
}

/// The first step reverses at once, and the next one is a second later,
/// however often the frame is drawn.
#[test]
fn each_step_reverses_every_array_once() {
    pin_time(Some(0.0));
    let mut app = example::init();
    assert_order(&mut app, false, "init");
    for (time, reversed, what) in [
        (0.0, true, "first"),
        (999.0, true, "redraw"),
        (1000.0, false, "second"),
    ] {
        pin_time(Some(time));
        example::animate(&mut app);
        assert_order(&mut app, reversed, what);
    }
}
