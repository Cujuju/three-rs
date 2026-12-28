//! The `PrefixSum` addon and `webgpu_compute_prefix_sum` on the GPU: the sums,
//! which the page only logs, and the page's cycle of a sum and a reset.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_compute_prefix_sum.rs"]
#[allow(dead_code)]
mod page;

use page::{animate, init, App, SIZE};
use three_rs::addons::gpgpu::{PrefixSum, PrefixSumOptions};
use three_rs::nodes::tsl::{instanced_array, storage_data, StorageArray};
use three_rs::nodes::Type;
use three_rs::renderer::SUBGROUP_FEATURES;
use three_rs::testing::pin_time;
use three_rs::Renderer;

fn read(renderer: &mut Renderer, buffer: &StorageArray) -> Vec<u32> {
    renderer.read_storage_buffer_u32(buffer).unwrap()
}

/// Small enough for sums that stay exact, and with no pattern to them.
fn values(count: u32) -> Vec<u32> {
    (0..count)
        .map(|i| i.wrapping_mul(0x9e37_79b9) >> 24)
        .collect()
}

fn sums(values: &[u32], is_inclusive: bool) -> Vec<u32> {
    let mut sum = 0u32;
    values
        .iter()
        .map(|value| {
            let before = sum;
            sum = sum.wrapping_add(*value);
            if is_inclusive {
                sum
            } else {
                before
            }
        })
        .collect()
}

#[test]
fn every_kernel_sums() {
    pin_time(Some(0.0));
    let mut app = init();
    let renderer = &mut app.renderer;
    println!(
        "adapter: {:?}, subgroups: {}",
        renderer.adapter_info(),
        renderer.features().contains(SUBGROUP_FEATURES)
    );

    sums_every_length(renderer);
    takes_the_options(renderer);
    sums_without_subgroups(renderer);
    sums_as_the_element_type_does(renderer);
    the_page_sums_and_resets(&mut app);

    pin_time(None);
}

fn sums_every_length(renderer: &mut Renderer) {
    let has_subgroups = renderer.features().contains(SUBGROUP_FEATURES)
        && renderer.adapter_info().subgroup_min_size > 0;
    // One workgroup reads 1024. So: a few elements, one workgroup, part of a
    // second, the short scan, the long one, more workgroups than one scan has
    // invocations (65536 and up), and more than its loop takes at once
    // (1048576). The odd ones have no `vec4`s.
    for count in [
        1, 3, 4, 8, 60, 1022, 1024, 1028, 2048, 4096, 8192, 9216, SIZE, 65536, 66560, 262_144,
        1_048_576, 1_049_600, 4_194_304,
    ] {
        let values = values(count);
        let data = storage_data(&values, Type::U32);
        for is_inclusive in [true, false] {
            let what = format!("{count} elements, inclusive: {is_inclusive}");
            let sum = PrefixSum::new(
                &data,
                PrefixSumOptions {
                    is_inclusive,
                    ..Default::default()
                },
            );
            assert_eq!(sum.num_workgroups(), count.div_ceil(1024));
            let calls = renderer.info().compute.calls;
            sum.compute(renderer).unwrap();
            let kernels = if has_subgroups && count % 4 == 0 {
                3
            } else {
                1
            };
            assert_eq!(renderer.info().compute.calls - calls, kernels, "{what}");

            let expected = sums(&values, is_inclusive);
            let actual = read(renderer, sum.output());
            if let Some(i) = (0..expected.len()).find(|&i| actual[i] != expected[i]) {
                panic!("{what}: [{i}] is {}, not {}", actual[i], expected[i]);
            }
            assert_eq!(actual.len(), expected.len());

            // The running sums of the workgroups' shares.
            if kernels == 3 {
                let shares: Vec<u32> = values
                    .chunks(1024)
                    .map(|share| share.iter().sum())
                    .collect();
                assert_eq!(
                    read(renderer, sum.reduction()),
                    sums(&shares, true),
                    "{what}"
                );
            }
        }
        assert_eq!(read(renderer, &data), values, "the input stays");
    }
}

fn takes_the_options(renderer: &mut Renderer) {
    let values = values(SIZE);
    let data = storage_data(&values, Type::U32);
    for (work_per_invocation, workgroup_size) in [(1, 64), (2, 32), (3, 64), (8, 64), (4, 128)] {
        for is_inclusive in [true, false] {
            let output = instanced_array(SIZE as usize, Type::U32);
            let sum = PrefixSum::new(
                &data,
                PrefixSumOptions {
                    output: Some(output.clone()),
                    is_inclusive,
                    work_per_invocation,
                    workgroup_size,
                },
            );
            sum.compute(renderer).unwrap();
            assert!(
                read(renderer, &output) == sums(&values, is_inclusive),
                "{work_per_invocation} vec4s, workgroups of {workgroup_size}, inclusive: {is_inclusive}"
            );
        }
    }
}

fn sums_without_subgroups(renderer: &mut Renderer) {
    let values = values(SIZE);
    let data = storage_data(&values, Type::U32);
    for is_inclusive in [true, false] {
        let options = PrefixSumOptions {
            is_inclusive,
            ..Default::default()
        };
        let sum = PrefixSum::new(&data, options);
        renderer.compute(sum.kernels()[0]).unwrap();
        assert!(
            read(renderer, sum.output()) == sums(&values, is_inclusive),
            "one invocation, inclusive: {is_inclusive}"
        );
    }
}

fn sums_as_the_element_type_does(renderer: &mut Renderer) {
    // Quarters, whose sums an `f32` holds exactly here.
    let floats: Vec<f32> = values(SIZE)
        .iter()
        .map(|&value| (value as f32 - 128.0) * 0.25)
        .collect();
    let bits: Vec<u32> = floats.iter().map(|value| value.to_bits()).collect();
    let sum = PrefixSum::new(&storage_data(&bits, Type::F32), PrefixSumOptions::default());
    sum.compute(renderer).unwrap();
    let mut total = 0.0;
    let expected: Vec<f32> = floats
        .iter()
        .map(|value| {
            total += value;
            total
        })
        .collect();
    assert!(renderer.read_storage_buffer(sum.output()).unwrap() == expected);

    // Negative ones, as `u32`s that wrap.
    let integers: Vec<u32> = values(SIZE)
        .iter()
        .map(|&value| value.wrapping_sub(200))
        .collect();
    let sum = PrefixSum::new(
        &storage_data(&integers, Type::I32),
        PrefixSumOptions::default(),
    );
    sum.compute(renderer).unwrap();
    let actual: Vec<u32> = renderer
        .read_storage_buffer(sum.output())
        .unwrap()
        .into_iter()
        .map(f32::to_bits)
        .collect();
    assert!(actual == sums(&integers, true));
}

/// The first and the last element's pixel, from the bottom and the top of the
/// plane.
fn corners(app: &mut App) -> [u8; 2] {
    let (width, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    [(276, 373), (523, 126)].map(|(x, y)| pixels[4 * (y * width as usize + x)])
}

fn the_page_sums_and_resets(app: &mut App) {
    let output = app.page.prefix_sum.output().clone();
    let indices: Vec<u32> = (0..SIZE).collect();
    let ones = vec![1; SIZE as usize];

    // The first frame sums; a second later it is ones again, for a second.
    for (now, complete) in [
        (0.0, true),
        (999.0, true),
        (1000.0, false),
        (1999.0, false),
        (2000.0, true),
        (3000.0, false),
    ] {
        pin_time(Some(now));
        animate(app);
        assert_eq!(app.prefix_sum_complete, complete, "at {now} ms");
        let expected = if complete { &indices } else { &ones };
        assert!(&read(&mut app.renderer, &output) == expected, "at {now} ms");
        let [first, last] = corners(app);
        assert!(first > 250, "at {now} ms: {first}");
        assert_eq!(last < 5, complete, "at {now} ms: {last}");
    }
}
