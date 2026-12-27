//! `webgpu_unwrap` past its graded frame, against Chrome's own pixels from
//! `tools/unwrap_page_reference.mjs`: the atlas on its 2D canvas, and the
//! views that are not the default.

#[path = "../examples/webgpu_unwrap.rs"]
#[allow(dead_code)]
mod webgpu_unwrap;

use three_rs::addons::utils::{unwrap_uvs, UnwrapUvsOptions};
use three_rs::loaders::GltfLoader;
use webgpu_unwrap::View;

/// One of the eight samples Chrome takes of a canvas's pixel, in the lightest
/// channel of the atlas's colours, `hsl( _, 65%, 60% )`.
const SAMPLE: u8 = 28;

struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// The largest channel difference of each pixel of `rect` from the fixture.
fn differences(ours: &[u8], width: u32, rect: &Rect, fixture: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/webgpu_unwrap/{fixture}",
        env!("CARGO_MANIFEST_DIR")
    );
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect(&path));
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut three = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut three).unwrap();
    assert_eq!((info.width, info.height), (rect.width, rect.height));
    // Chrome writes a screenshot without an alpha channel, a canvas with one.
    let channels = info.color_type.samples();
    assert!(channels >= 3);
    three
        .chunks_exact(channels)
        .zip((0..rect.height).flat_map(|y| (0..rect.width).map(move |x| (x, y))))
        .map(|(three, (x, y))| {
            let at = 4 * ((rect.y + y) * width + rect.x + x) as usize;
            (0..3)
                .map(|channel| ours[at + channel].abs_diff(three[channel]))
                .max()
                .unwrap()
        })
        .collect()
}

#[test]
fn the_atlas_is_drawn_as_chrome_draws_it() {
    let helmet = "examples/models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf";
    let root = GltfLoader::load(three_rs::testing::three_js_dir().join(helmet))
        .unwrap()
        .scene;
    let options = UnwrapUvsOptions {
        resolution: 2048,
        ..UnwrapUvsOptions::default()
    };
    let result = unwrap_uvs(&root, &options).unwrap();
    let canvas = webgpu_unwrap::draw_atlas(&result);
    assert_eq!((canvas.width(), canvas.height()), (2048, 2048));
    let ours = canvas.pixels();
    for (x, y) in [(0, 0), (896, 768), (640, 1664)] {
        let rect = Rect {
            x,
            y,
            width: 256,
            height: 256,
        };
        let differences = differences(&ours, 2048, &rect, &format!("atlas_{x}_{y}.png"));
        let max = *differences.iter().max().unwrap();
        // Over 2 is a sample, not the rounding of a colour. An edge that
        // passes within a rounding error of a sample can fall on either side.
        let samples = differences.iter().filter(|&&d| d > 2).count();
        println!("atlas {x} {y}: {samples} pixels a sample apart, max {max}");
        assert!(max <= SAMPLE, "atlas {x} {y}: max {max}");
        assert!(samples <= 65, "atlas {x} {y}: {samples} pixels"); // 0.1%
    }
}

#[test]
fn the_other_views_match_three() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = webgpu_unwrap::init();
    let model = Rect {
        x: 270,
        y: 90,
        width: 310,
        height: 360,
    };
    for (view, name) in [
        (View::Islands, "islands"),
        (View::Density, "density"),
        (View::Original, "original"),
    ] {
        app.params.view = view;
        webgpu_unwrap::update_materials(&mut app);
        webgpu_unwrap::animate(&mut app);
        let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
        assert_eq!((width, height), (800, 500));
        let differences = differences(&pixels, width, &model, &format!("view_{name}.png"));
        let max = *differences.iter().max().unwrap();
        let over = differences.iter().filter(|&&d| d > 2).count();
        println!("{name}: {over} pixels over 2, max {max}");
        assert!(over <= 223, "{name}: {over} pixels over 2"); // 0.2%
    }
}
