//! cargo run --example city [-- phase-in-radians]
//! Hosts can pass pick(ndc) to select and feed pointer events to the controls.
pub mod landscapes;

fn main() {
    landscapes::save([("city", landscapes::scene::city())]);
}
