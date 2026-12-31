//! cargo run --example terrain [-- seconds]
#[path = "mod.rs"]
pub mod terrain;

use three_rs::{testing, Renderer, RendererParameters};

fn main() {
    let seconds = std::env::args()
        .nth(1)
        .map_or(1.0, |s| s.parse().expect("seconds"));
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    let mut app = terrain::App::new(&mut renderer, 960.0, 720.0);

    app.warm_up(&mut renderer);
    app.render(&mut renderer, 0.0);

    app.mesher.grow(&renderer);
    app.east.borrow_mut().visible = true;
    // The eastern material uploads its snow mask on its first draw.
    app.render(&mut renderer, 0.0);
    app.remesh(&renderer, 1.8);
    app.ground.expose_rock(&renderer, 0.12);
    app.ground.snow_patch(&renderer);
    app.render(&mut renderer, seconds);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    testing::write_png("target/terrain.png", width, height, &pixels);
    println!("wrote target/terrain.png");
}
