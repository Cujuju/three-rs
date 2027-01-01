//! cargo run --example grove [-- phase-in-radians]
#[path = "grove/mod.rs"]
pub mod grove;

fn main() {
    let phase = std::env::args()
        .nth(1)
        .map_or(0.0, |arg| arg.parse().expect("phase in radians"));
    let mut renderer = three_rs::Renderer::new(Default::default()).unwrap();
    let mut app = grove::App::new();
    app.resize(&mut renderer, 960.0, 720.0);
    app.update(&mut renderer, phase);
    app.render(&mut renderer);
    let (width, height, rgba) = renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png("target/grove.png", width, height, &rgba);
    app.dispose(&mut renderer);
}
