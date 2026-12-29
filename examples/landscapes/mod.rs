pub mod scene;

use three_rs::{testing, Renderer, RendererParameters};

pub fn save(mut app: scene::App, name: &str) {
    let phase = std::env::args()
        .nth(1)
        .map_or(0.0, |s| s.parse().expect("phase in radians"));
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    println!("adapter: {:?}", renderer.adapter_info());
    app.resize(&mut renderer, 960.0, 720.0);
    app.update(phase);
    let labels = app.render(&mut renderer, 0.0);
    let (width, height, mut pixels) = renderer.read_canvas_pixels().unwrap();
    for label in labels.iter().filter(|label| label.visible) {
        testing::draw_label(
            &mut pixels,
            width,
            label.position.x,
            label.position.y,
            &label.object.borrow().name,
        );
    }
    let path = format!("target/{name}.png");
    testing::write_png(&path, width, height, &pixels);
    println!(
        "wrote {path}, centre pick: {:?}",
        app.pick(three_rs::Vector2::ZERO)
    );
    drop(labels);
    app.dispose(&mut renderer);
}
