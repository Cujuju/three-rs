//! Port of `three.js/examples/jsm/geometries/ParametricFunctions.js`:
//! surfaces for [`parametric_geometry`](super::parametric_geometry).

use std::f64::consts::PI;

use crate::math::Vector3;

/// `klein( v, u, target )` — the Klein bottle. three.js names the first
/// parameter `v`.
pub fn klein(v: f64, u: f64) -> Vector3 {
    let u = u * PI * 2.0;
    let v = v * (2.0 * PI);

    let (x, z) = if u < PI {
        (
            3.0 * u.cos() * (1.0 + u.sin()) + (2.0 * (1.0 - u.cos() / 2.0)) * u.cos() * v.cos(),
            -8.0 * u.sin() - 2.0 * (1.0 - u.cos() / 2.0) * u.sin() * v.cos(),
        )
    } else {
        (
            3.0 * u.cos() * (1.0 + u.sin()) + (2.0 * (1.0 - u.cos() / 2.0)) * (v + PI).cos(),
            -8.0 * u.sin(),
        )
    };
    let y = -2.0 * (1.0 - u.cos() / 2.0) * v.sin();

    Vector3::new(x, y, z)
}

/// `plane( u, v, target )` — the unit square in the xz plane.
pub fn plane(u: f64, v: f64) -> Vector3 {
    Vector3::new(u, 0.0, v)
}

/// `mobius( u, t, target )` — a flat Möbius strip.
pub fn mobius(u: f64, t: f64) -> Vector3 {
    const MAJOR: f64 = 2.0;
    let u = u - 0.5;
    let v = 2.0 * PI * t;

    Vector3::new(
        v.cos() * (MAJOR + u * (v / 2.0).cos()),
        v.sin() * (MAJOR + u * (v / 2.0).cos()),
        u * (v / 2.0).sin(),
    )
}

/// `mobius3d( u, t, target )` — a volumetric Möbius strip.
pub fn mobius3d(u: f64, t: f64) -> Vector3 {
    const MAJOR: f64 = 2.25;
    const A: f64 = 0.125;
    const B: f64 = 0.65;
    let u = u * PI * 2.0;
    let t = t * (2.0 * PI);
    let phi = u / 2.0;

    let x = A * t.cos() * phi.cos() - B * t.sin() * phi.sin();
    let z = A * t.cos() * phi.sin() + B * t.sin() * phi.cos();
    Vector3::new((MAJOR + x) * u.cos(), (MAJOR + x) * u.sin(), z)
}
