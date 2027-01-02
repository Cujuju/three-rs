//! Grades the ports in `three_rs::addons::controls` against three.js' own
//! classes.
//!
//! `tools/controls_reference.mjs` runs a JS class under node through scripted
//! and seeded random input, and prints the script with the state after every
//! step. This file makes the same calls on the port and asserts every number
//! matches to [`replay::TOLERANCE`], and every event, cursor and return value
//! exactly.

mod arcball;
mod drag;
mod orbit;
mod pointer_lock;
mod replay;
mod trackball;
