//! cargo run --example landscapes [-- phase-in-radians]
//! Draw both scenes in sequence on one renderer.
#[path = "mod.rs"]
mod landscapes;

use landscapes::scene::{city, planet};

fn main() {
    landscapes::save([("city", city()), ("planet", planet())]);
}
