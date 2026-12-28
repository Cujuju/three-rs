//! `MeshPhysicalMaterial.iridescenceThicknessRange`, which three.js r187 kept
//! as an accessor over `iridescenceThicknessMinimum` and
//! `iridescenceThicknessMaximum`.

#![allow(deprecated)]

use three_rs::materials::MeshBasicNodeMaterial;

#[test]
fn the_range_reads_and_writes_the_two_ends() {
    let mut material = MeshBasicNodeMaterial::default();
    assert_eq!(material.iridescence_thickness_range(), [100.0, 400.0]);

    material.set_iridescence_thickness_range([200.0, 800.0]);
    assert_eq!(material.iridescence_thickness_minimum, 200.0);
    assert_eq!(material.iridescence_thickness_maximum, 800.0);
}
