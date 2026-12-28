//! Grades the ports in `three_rs::addons::controls` against three.js' own
//! classes.
//!
//! `tools/controls_reference.mjs` runs each JS class under node through
//! scripted and seeded random input and writes the script, with the state
//! after every step, to `tests/fixtures/controls/<control>.json`. This file
//! makes the same calls on the port and asserts every number matches to
//! [`replay::TOLERANCE`], and every event, cursor and return value exactly.
//!
//! The fixtures are committed, so the comparison runs everywhere. Where there
//! is also a three.js checkout and node, the script runs again into a scratch
//! directory and has to write the same fixtures.

mod arcball;
mod arcball_port;
mod drag;
mod drivers;
mod replay;
mod trait_object;

use drivers::{Fly, Orbit, PointerLock, Trackball};
use replay::{assert_fixtures_are_current, assert_matches_fixture};

#[test]
fn orbit_controls_match_three_js() {
    assert_matches_fixture("orbit", |setup| Box::new(Orbit::new_orbit(setup)));
}

#[test]
fn map_controls_match_three_js() {
    assert_matches_fixture("map", |setup| Box::new(Orbit::new_map(setup)));
}

#[test]
fn trackball_controls_match_three_js() {
    assert_matches_fixture("trackball", |setup| Box::new(Trackball::new(setup)));
}

#[test]
fn drag_controls_match_three_js() {
    assert_matches_fixture("drag", |setup| Box::new(drag::Drag::new(setup)));
}

#[test]
fn pointer_lock_controls_match_three_js() {
    assert_matches_fixture("pointer_lock", |setup| Box::new(PointerLock::new(setup)));
}

#[test]
fn fly_controls_match_three_js() {
    assert_matches_fixture("fly", |setup| Box::new(Fly::new(setup)));
}

#[test]
fn arcball_controls_match_three_js() {
    assert_matches_fixture("arcball", |setup| Box::new(arcball::Arcball::new(setup)));
}

#[test]
fn fixtures_are_what_three_js_does_now() {
    assert_fixtures_are_current();
}
