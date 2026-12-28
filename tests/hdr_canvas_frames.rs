//! `webgpu_hdr`'s half-float canvas, over frames, against three.js' own.
//!
//! The page's screenshot is white: everything it draws is above 1, so neither
//! the e2e rung nor any 8-bit frame can tell a working brush from none. This
//! compares the values the canvas holds, extended sRGB and unclamped, with the
//! ones three.js r188 leaves in its `rgba16float` canvas
//! (`tools/hdr_canvas_reference.mjs`): the brush in its corner, then moved
//! twice with the after-image trail behind it, then left alone.

#[path = "../examples/webgpu_hdr.rs"]
#[allow(dead_code)]
mod webgpu_hdr;

use three_rs::textures::TextureType;
use three_rs::{Error, Renderer, RendererParameters};

const WIDTH: usize = 800;
const HEIGHT: usize = 500;
/// The reference holds every `STEP`th texel of every `STEP`th row.
const STEP: usize = 10;
/// Half-float spacing just below 4 is 1/512; the whole chain (brush, MSAA
/// resolve, trail, transfer function) may round differently by this much.
const TOLERANCE: f32 = 1.0 / 256.0;

/// An IEEE 754 half, which is normal or zero everywhere on this page.
fn half(bits: u16) -> f32 {
    if bits & 0x7fff == 0 {
        return 0.0;
    }
    let exponent = i32::from((bits >> 10) & 0x1f);
    assert!((1..31).contains(&exponent), "{bits:#x} is not normal");
    let value = (1.0 + f32::from(bits & 0x3ff) / 1024.0) * 2f32.powi(exponent - 15);
    if bits & 0x8000 == 0 {
        value
    } else {
        -value
    }
}

/// One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
/// test functions inside a binary concurrently.
#[test]
fn the_canvas_holds_the_values_three_leaves_in_its_own() {
    let mut parameters = RendererParameters::default();
    parameters.output_type = Some(TextureType::Float);
    assert!(matches!(
        Renderer::new(parameters),
        Err(Error::UnsupportedTextureType {
            what: "canvas",
            texture_type: TextureType::Float,
        })
    ));

    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/webgpu_hdr/canvas.bin"
    ))
    .unwrap();
    let three: Vec<f32> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&bits| half(u16::from_le_bytes(bits)))
        .collect();
    let per_frame = (WIDTH / STEP) * (HEIGHT / STEP) * 2;

    // The script's FRAMES.
    let moves = [None, Some((400.0, 250.0)), Some((430.0, 240.0)), None];
    assert_eq!(three.len(), per_frame * moves.len());

    let mut app = webgpu_hdr::init();
    for (frame, at) in moves.into_iter().enumerate() {
        if let Some((x, y)) = at {
            webgpu_hdr::pointer_move(&mut app, x, y);
        }
        webgpu_hdr::animate(&mut app);

        let (width, height, canvas) = app.renderer.read_canvas_pixels_rgba16f().unwrap();
        assert_eq!((width as usize, height as usize), (WIDTH, HEIGHT));

        let mut reference = three[frame * per_frame..][..per_frame]
            .as_chunks::<2>()
            .0
            .iter();
        let (mut worst, mut brightest) = (0f32, 0f32);
        for y in (STEP / 2..HEIGHT).step_by(STEP) {
            for x in (STEP / 2..WIDTH).step_by(STEP) {
                let texel = &canvas[(y * WIDTH + x) * 4..][..4];
                let expected = reference.next().unwrap();
                brightest = brightest.max(texel[0]);
                for (channel, value) in texel.iter().enumerate() {
                    let expected = expected[usize::from(channel == 3)];
                    let difference = (value - expected).abs();
                    worst = worst.max(difference);
                    assert!(
                        difference <= TOLERANCE,
                        "frame {frame} at ({x}, {y}) channel {channel}: {value}, three has {expected}"
                    );
                }
            }
        }
        println!("frame {frame}: brightest {brightest}, largest difference {worst}");
        assert!(brightest > 2.0, "frame {frame} is not extended range");
    }

    // The 8-bit readback is what a standard-range display shows: white.
    let (_, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert!(pixels.iter().all(|&value| value == 255));
}
