//! cargo run --example planet [-- phase-in-radians]
//! Hosts can pass pick(ndc) to select and feed pointer events to the controls.
pub mod landscapes;

fn main() {
    landscapes::save(landscapes::scene::planet(), "planet");
}
