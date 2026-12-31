//! cargo run --example rig_crowd [-- phase-in-radians]
//! Set THREE_JS_DIR to the r187 checkout for the Basis texture.
pub mod rigs;

use three_rs::{loaders::Ktx2Loader, testing, Renderer, RendererParameters};

fn main() {
    let phase = std::env::args()
        .nth(1)
        .map_or(0.0, |s| s.parse().expect("phase in radians"));
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let detected = Ktx2Loader::new().detect_support(&renderer);
    for (name, loader) in [
        ("rig_crowd", detected),
        ("rig_crowd_rgba", Ktx2Loader::new()),
    ] {
        let mut app = rigs::App::new(&loader);
        app.resize(&mut renderer, 960.0, 720.0);
        app.update(phase);
        app.render(&mut renderer);
        let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
        let path = format!("target/{name}.png");
        testing::write_png(&path, width, height, &pixels);
        println!("wrote {path} ({:?})", app.groups[0].map.format());
    }
}
