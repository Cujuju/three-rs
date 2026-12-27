//! `webgpu_centroid_sampling` with each option of its selector: what the
//! interpolation of a varying does to the pixels, without and with
//! multisampling.
//!
//! Where a sample sits in its pixel, and which vertex `either` takes, are the
//! device's choice, so nothing here counts the pixels at an edge.

use std::collections::BTreeSet;

#[path = "../examples/webgpu_centroid_sampling.rs"]
#[allow(dead_code)]
mod example;

use example::{App, Sampling, CAPTION_HEIGHT};

const TILES: [[u8; 3]; 4] = [[255, 0, 0], [0, 128, 0], [0, 0, 255], [255, 255, 0]];

/// The two canvases as the page shows them, less the line above and the border
/// between.
fn frame(app: &mut App) -> [Vec<[u8; 3]>; 2] {
    example::animate(app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let half = width / 2;
    [(0, half), (half + 1, width)].map(|(from, to)| {
        (CAPTION_HEIGHT as u32..height)
            .flat_map(|y| (from..to).map(move |x| (4 * (y * width + x)) as usize))
            .map(|i| [pixels[i], pixels[i + 1], pixels[i + 2]])
            .collect()
    })
}

/// The colours that are not black.
fn colours(canvas: &[[u8; 3]]) -> BTreeSet<[u8; 3]> {
    canvas.iter().copied().filter(|c| *c != [0; 3]).collect()
}

#[test]
fn the_selector_changes_the_interpolation() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    let tiles = BTreeSet::from(TILES);

    let normal = frame(&mut app);
    // One sample a pixel is always inside its triangle: the four tiles and
    // nothing in between. Four samples average at the outline.
    assert_eq!(colours(&normal[0]), tiles);
    assert!(colours(&normal[1]).len() > tiles.len());

    // At one sample, the pixel's centre is the centroid and the sample.
    for sampling in [Sampling::Centroid, Sampling::Sample] {
        example::set_sampling(&mut app, sampling);
        assert!(frame(&mut app)[0] == normal[0], "{sampling:?}");
    }

    // The first vertex of the one triangle is a corner of the atlas, which
    // repeats, and of the other its middle: every square gets the same two
    // colours.
    example::set_sampling(&mut app, Sampling::FlatFirst);
    let flat = colours(&frame(&mut app)[0]);
    assert_eq!(flat.len(), 2, "{flat:?}");
    assert!(flat.is_subset(&tiles), "{flat:?}");

    example::set_sampling(&mut app, Sampling::FlatEither);
    let flat = colours(&frame(&mut app)[0]);
    assert!(flat.is_subset(&tiles), "{flat:?}");

    example::set_sampling(&mut app, Sampling::Normal);
    assert!(frame(&mut app) == normal, "back to normal");
}

#[test]
fn both_canvases_follow_the_window() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    example::animate(&mut app);
    example::resize(&mut app, 640.0, 360.0);
    let [left, right] = frame(&mut app);
    for (canvas, target) in app.canvases.iter().enumerate() {
        assert_eq!(target.size(), (320, 360), "canvas {canvas}");
    }
    assert_eq!(colours(&left), BTreeSet::from(TILES));
    assert!(colours(&right).is_superset(&BTreeSet::from(TILES)));
}
