//! Run with `cargo run --example chart_bars -- target/chart_bars.png`.
//! Append `--top` for the orthographic view.
pub mod charts;

fn main() {
    charts::save(charts::bars::build(), "target/chart_bars.png");
}
