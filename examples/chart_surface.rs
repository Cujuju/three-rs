//! Run with `cargo run --example chart_surface -- target/chart_surface.png`.
//! Append `--top` for the orthographic view.
pub mod charts;

fn main() {
    charts::save(charts::surface::build(), "target/chart_surface.png");
}
