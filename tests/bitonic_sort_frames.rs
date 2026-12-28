//! The `BitonicSort` addon and `webgpu_compute_sort_bitonic` on the GPU: what
//! each step leaves behind, and what is sorted at the end. The page's steps
//! run on a timer, so no single frame of it can be graded.
//!
//! The key patterns, the sizes and the step sequence of eight elements are
//! Kam's, from #367.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

#[path = "../examples/webgpu_compute_sort_bitonic.rs"]
#[allow(dead_code)]
mod page;

use page::{animate, init, App, Sorter, MAX_STEPS, SIZE};
use three_rs::addons::gpgpu::bitonic_sort::step_type::{
    DISPERSE_GLOBAL, DISPERSE_LOCAL, FLIP_GLOBAL, NONE, SWAP_LOCAL,
};
use three_rs::addons::gpgpu::BitonicSort;
use three_rs::nodes::tsl::{storage_data, StorageArray};
use three_rs::nodes::Type;
use three_rs::testing::pin_time;
use three_rs::Renderer;

fn read(renderer: &mut Renderer, buffer: &StorageArray) -> Vec<u32> {
    renderer.read_storage_buffer_u32(buffer).unwrap()
}

/// Duplicates, both ends of the range and both sides of the sign bit.
fn keys(count: u32) -> Vec<u32> {
    (0..count)
        .map(|i| match i % 11 {
            0 => u32::MAX,
            1 => 0,
            2 => 0x8000_0001,
            3 => 0x8000_0000,
            4 => u32::MAX - 1,
            _ => 0x9e37_79b9u32.wrapping_mul(i),
        })
        .collect()
}

#[test]
fn every_step_and_every_size_sorts() {
    pin_time(Some(0.0));
    let mut app = init();

    info_storage_names_the_next_step(&mut app.renderer);
    sorts_in_place(&mut app.renderer);
    sorts_as_the_element_type_does(&mut app.renderer);
    the_page_runs_both_sorts_and_starts_over(&mut app);

    pin_time(None);
}

fn info_storage_names_the_next_step(renderer: &mut Renderer) {
    let data = storage_data(&[7, 4, 2, 5, 1, 0, 6, 3], Type::U32);
    let mut sort = BitonicSort::new(&data, 1);
    for expected in [
        [FLIP_GLOBAL, 4, 4],
        [DISPERSE_LOCAL, 2, 4],
        [FLIP_GLOBAL, 8, 8],
        [DISPERSE_GLOBAL, 4, 8],
        [DISPERSE_LOCAL, 2, 8],
        [SWAP_LOCAL, 2, 2],
    ] {
        sort.compute_step(renderer).unwrap();
        assert_eq!(read(renderer, sort.info_storage()), expected);
    }
    assert_eq!(read(renderer, &data), [0, 1, 2, 3, 4, 5, 6, 7]);
}

fn sorts_in_place(renderer: &mut Renderer) {
    // 16 and 512 take one and three global swaps and end with the copy back. The page's
    // size takes 28 and does not.
    for (count, workgroup_size) in [(2, 64), (8, 64), (16, 4), (64, 4), (512, 64), (SIZE, 64)] {
        let what = format!("{count} elements, workgroups of {workgroup_size}");
        let mut keys = keys(count);
        let data = storage_data(&keys, Type::U32);
        let mut sort = BitonicSort::new(&data, workgroup_size);
        assert_eq!(sort.dispatch_size(), count / 2);
        assert_eq!(sort.workgroup_size(), workgroup_size.min(count / 2));

        sort.compute_step(renderer).unwrap();
        for block in keys.chunks_exact_mut(sort.workgroup_size() as usize * 2) {
            block.sort_unstable();
        }
        assert_eq!(read(renderer, &data), keys, "{what}: the first step");

        // A second step leaves the wider sorts in the temporary buffer.
        if sort.step_count() > 1 {
            sort.compute_step(renderer).unwrap();
        }
        sort.compute(renderer).unwrap();
        keys.sort_unstable();
        assert_eq!(read(renderer, &data), keys, "{what}");
        assert_eq!(
            read(renderer, sort.info_storage()),
            [SWAP_LOCAL, 2, 2],
            "{what}"
        );

        // Again, over sorted data and from the start.
        let calls = renderer.info().compute.calls;
        sort.compute(renderer).unwrap();
        assert_eq!(read(renderer, &data), keys, "{what}: again");
        let copies = u32::from(matches!(count, 16 | 512));
        assert_eq!(
            renderer.info().compute.calls - calls,
            u64::from(sort.step_count() * 2 + copies),
            "{what}"
        );
    }

    let sort = BitonicSort::new(&storage_data(&keys(SIZE), Type::U32), 64);
    assert_eq!((sort.swap_op_count(), sort.step_count()), (105, 36));
}

/// `min()` and `max()` of floats and of signed integers, not of their bits.
fn sorts_as_the_element_type_does(renderer: &mut Renderer) {
    let mut floats: Vec<f32> = (0..256)
        .map(|i| ((i * 97) % 256) as f32 * 0.5 - 64.0)
        .collect();
    let bits: Vec<u32> = floats.iter().map(|value| value.to_bits()).collect();
    let data = storage_data(&bits, Type::F32);
    BitonicSort::new(&data, 32).compute(renderer).unwrap();
    floats.sort_by(f32::total_cmp);
    assert_eq!(renderer.read_storage_buffer(&data).unwrap(), floats);

    let mut integers: Vec<i32> = (0..256).map(|i| (i * 97) % 256 - 128).collect();
    let bits: Vec<u32> = integers.iter().map(|value| value.cast_unsigned()).collect();
    let data = storage_data(&bits, Type::I32);
    BitonicSort::new(&data, 32).compute(renderer).unwrap();
    integers.sort_unstable();
    let sorted: Vec<i32> = renderer
        .read_storage_buffer(&data)
        .unwrap()
        .into_iter()
        .map(|value| value.to_bits().cast_signed())
        .collect();
    assert_eq!(sorted, integers);
}

/// Whether the middle column of a side's plane has no colour.
fn is_grey(app: &mut App, side: usize) -> bool {
    let (width, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    (125..375).all(|y| {
        let at = 4 * (y * width as usize + 400 * side + 200);
        pixels[at] == pixels[at + 1] && pixels[at] == pixels[at + 2]
    })
}

fn the_page_runs_both_sorts_and_starts_over(app: &mut App) {
    let sorted: Vec<u32> = (0..SIZE).collect();
    let shuffled = [0, 1].map(|side| {
        let elements = app.sides[side].elements.clone();
        read(&mut app.renderer, &elements)
    });
    assert_ne!(shuffled[0], shuffled[1]);
    for shuffled in &shuffled {
        let mut elements = shuffled.clone();
        elements.sort_unstable();
        assert_eq!(elements, sorted);
    }

    // The first frame takes the first step on both sides.
    animate(app);
    assert_eq!(app.sides.each_ref().map(|side| side.current_step), [1, 1]);
    let elements = app.sides.each_ref().map(|side| side.elements.clone());
    let [mut left, mut right] = shuffled.clone();
    for span in left.as_chunks_mut::<128>().0 {
        span.sort_unstable();
    }
    for pair in right.as_chunks_mut::<2>().0 {
        pair.sort_unstable();
    }
    assert_eq!(read(&mut app.renderer, &elements[0]), left);
    assert_eq!(read(&mut app.renderer, &elements[1]), right);
    assert!(!is_grey(app, 0) && !is_grey(app, 1));

    // Nothing moves until the timer is due.
    pin_time(Some(99.0));
    animate(app);
    assert_eq!(app.sides.each_ref().map(|side| side.current_step), [1, 1]);

    let mut now = 0.0;
    let mut animate_after = |app: &mut App, ms: f64| {
        now += ms;
        pin_time(Some(now));
        animate(app);
    };
    let left_steps = app.sides[0].last_step();
    assert_eq!((left_steps, app.sides[1].last_step()), (36, MAX_STEPS));
    for _ in 1..left_steps {
        animate_after(app, 100.0);
    }
    assert_eq!(app.sides[0].current_step, left_steps);
    assert_eq!(read(&mut app.renderer, &elements[0]), sorted);
    assert!(is_grey(app, 0), "a sorted left side has no colours");

    // It stays for a second, and is shuffled again.
    for _ in 0..9 {
        animate_after(app, 100.0);
    }
    assert_eq!(app.sides[0].current_step, left_steps);
    animate_after(app, 100.0);
    assert_eq!(app.sides[0].current_step, 0);
    assert_eq!(read(&mut app.renderer, &elements[0]), shuffled[0]);

    // The right side is further from done.
    while app.sides[1].current_step < MAX_STEPS {
        assert!(!is_grey(app, 1));
        animate_after(app, 100.0);
    }
    assert_eq!(read(&mut app.renderer, &elements[1]), sorted);
    assert!(is_grey(app, 1), "a sorted right side has no colours");
    let Sorter::GlobalSwapOnly(swaps) = &app.sides[1].sorter else {
        panic!("the right side swaps globally");
    };
    let buffers = [swaps.info.clone(), swaps.next_block_height.clone()];
    assert_eq!(read(&mut app.renderer, &buffers[0])[0], NONE);

    animate_after(app, 1000.0);
    assert_eq!(app.sides[1].current_step, 0);
    assert_eq!(read(&mut app.renderer, &elements[1]), shuffled[1]);
    assert_eq!(read(&mut app.renderer, &buffers[0]), [FLIP_GLOBAL, 2, 2]);
    assert_eq!(read(&mut app.renderer, &buffers[1]), [2]);

    // The GUI's `'Elements'`: a plane without colours at any step.
    animate_after(app, 100.0);
    assert!(!is_grey(app, 1));
    app.highlight.set(vec![0.0]);
    animate(app);
    assert!(is_grey(app, 0) && is_grey(app, 1));
}
