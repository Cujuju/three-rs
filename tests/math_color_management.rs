//! Port of `three.js/test/unit/src/math/ColorManagement.tests.js`.

use three_rs::math::ColorManagement;

// PROPERTIES
#[test]
fn enabled() {
    assert!(
        ColorManagement::default().enabled,
        "ColorManagement.enabled is true by default."
    );
}

// The port's own: `NoColorSpace` sits in the same enum as the defined spaces,
// and `convert()` treats it as three.js treats the falsy `''`.
#[test]
fn no_color_space_converts_nothing() {
    use three_rs::math::{Color, ColorSpace};

    let cm = ColorManagement::default();
    let mut c = Color::new(0.5, 0.25, 0.125);
    cm.convert(&mut c, ColorSpace::Srgb, ColorSpace::NoColorSpace);
    cm.convert(&mut c, ColorSpace::NoColorSpace, ColorSpace::LinearSrgb);
    assert_eq!(c, Color::new(0.5, 0.25, 0.125));

    cm.convert(&mut c, ColorSpace::LinearSrgb, ColorSpace::Srgb);
    assert!(c.r > 0.5, "linear to sRGB encodes: {c:?}");
    cm.convert(&mut c, ColorSpace::Srgb, ColorSpace::LinearSrgb);
    // Three's curves use truncated constants (`0.41666`), so the round trip
    // is close, not exact.
    assert!((c.r - 0.5).abs() < 1e-4, "and decodes back: {c:?}");
}

#[test]
fn get_transfer() {
    use three_rs::math::ColorSpace;

    let cm = ColorManagement::default();
    let linear = cm.get_transfer(ColorSpace::LinearSrgb);
    assert_eq!(cm.get_transfer(ColorSpace::NoColorSpace), linear);
    assert_ne!(cm.get_transfer(ColorSpace::Srgb), linear);
}

#[test]
fn display_p3_and_rec2020_color_spaces_round_trip() {
    use three_rs::math::{
        Color, ColorManagement, ColorSpace, P3_LUMINANCE_COEFFICIENTS, P3_PRIMARIES,
        REC2020_LUMINANCE_COEFFICIENTS, REC2020_PRIMARIES,
    };

    let cm = ColorManagement::default();
    assert_eq!(cm.get_primaries(ColorSpace::DisplayP3), P3_PRIMARIES);
    assert_eq!(cm.get_primaries(ColorSpace::LinearDisplayP3), P3_PRIMARIES);
    assert_eq!(
        cm.get_primaries(ColorSpace::LinearRec2020),
        REC2020_PRIMARIES
    );
    assert_eq!(
        cm.get_luminance_coefficients(Some(ColorSpace::DisplayP3)),
        P3_LUMINANCE_COEFFICIENTS
    );
    assert_eq!(
        cm.get_luminance_coefficients(Some(ColorSpace::LinearRec2020)),
        REC2020_LUMINANCE_COEFFICIENTS
    );

    // Pure Display P3 red converts outside sRGB gamut (r > 1, g < 0, b < 0)
    // and round-trips back to (1, 0, 0).
    let mut c = Color::new(1.0, 0.0, 0.0);
    cm.convert(&mut c, ColorSpace::DisplayP3, ColorSpace::LinearSrgb);
    assert!(c.r > 1.0 && c.g < 0.0 && c.b < 0.0);
    cm.convert(&mut c, ColorSpace::LinearSrgb, ColorSpace::DisplayP3);
    assert!((c.r - 1.0).abs() < 1e-4);
    assert!(c.g.abs() < 1e-4);
    assert!(c.b.abs() < 1e-4);

    // LinearRec2020 -> LinearSrgb -> LinearRec2020 round-trip.
    let mut r = Color::new(0.5, 0.25, 0.75);
    cm.convert(&mut r, ColorSpace::LinearRec2020, ColorSpace::LinearSrgb);
    cm.convert(&mut r, ColorSpace::LinearSrgb, ColorSpace::LinearRec2020);
    assert!((r.r - 0.5).abs() < 1e-5);
    assert!((r.g - 0.25).abs() < 1e-5);
    assert!((r.b - 0.75).abs() < 1e-5);
}
