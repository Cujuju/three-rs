//! `webgpu_loader_texture_ktx2`'s sixteen pictures against three.js' own.
//!
//! The page's screenshot is mostly text and shows three of its sixteen files.
//! This scrolls the port to where `tools/loader_texture_ktx2_reference.mjs`
//! scrolled the page, and compares the whole canvas with the one three.js
//! r188 left there: between them the six frames draw every file.

#[path = "../examples/webgpu_loader_texture_ktx2.rs"]
#[allow(dead_code)]
mod webgpu_loader_texture_ktx2;

use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webgpu_loader_texture_ktx2")
}

/// The PNG's pixels as RGBA, over the page's white `<body>`: three.js leaves
/// the canvas either opaque or, after the first frame, empty.
fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        assert!(pixel[3] == 255 || *pixel == [0; 4]);
        if pixel[3] == 0 {
            pixel.fill(255);
        }
    }
    (info.width, info.height, pixels)
}

#[test]
fn every_texture_is_drawn_as_three_draws_it() {
    let layout: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixtures().join("layout.json")).unwrap()).unwrap();
    let mut app = webgpu_loader_texture_ktx2::init();

    // The browser and the port run on the same kind of device, or the lists
    // would differ in the block-compressed files it can sample.
    let textures = layout["textures"].as_array().unwrap();
    let three: Vec<_> = textures
        .iter()
        .map(|t| t["file"].as_str().unwrap())
        .collect();
    let ours: Vec<_> = app.scenes.iter().map(|item| item.path).collect();
    assert_eq!(ours, three);

    let mut drawn = vec![false; textures.len()];
    for scroll in layout["scrolls"].as_array().unwrap() {
        let scroll = scroll.as_f64().unwrap();
        // The last scroll is the document's end: asking for more stops there.
        let by = scroll - app.scroll_y;
        webgpu_loader_texture_ktx2::scroll_by(&mut app, by);
        assert_eq!(app.scroll_y, scroll);
        webgpu_loader_texture_ktx2::animate(&mut app);

        let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
        let reference = read_png(&fixtures().join(format!("scroll_{scroll}.png")));
        assert_eq!((width, height), (reference.0, reference.1));

        let mut differing = 0;
        let mut worst = 0;
        let reference = reference.2.as_chunks::<4>().0;
        for (a, b) in pixels.as_chunks::<4>().0.iter().zip(reference) {
            let difference = (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap();
            differing += usize::from(difference > 0);
            worst = worst.max(difference);
        }
        println!("scroll {scroll}: {differing} pixels differ, by {worst} at most");
        // Block decoding, sRGB decoding and the MSAA resolve are the
        // hardware's, and each may round its own way.
        assert!(worst <= 2, "scroll {scroll}: a pixel is {worst} of 255 off");

        for (drawn, texture) in drawn.iter_mut().zip(textures) {
            let top = texture["top"].as_f64().unwrap() - scroll;
            *drawn |= top >= 0.0 && top + 200.0 <= f64::from(height);
        }
    }
    assert!(drawn.iter().all(|&drawn| drawn), "{drawn:?}");

    webgpu_loader_texture_ktx2::scroll_by(&mut app, 1e6);
    assert_eq!(
        app.scroll_y,
        layout["height"].as_f64().unwrap() - webgpu_loader_texture_ktx2::INNER_HEIGHT
    );
}
