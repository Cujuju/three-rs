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

/// `( 0.2, 0.5, 0.8 )` through every pair of spaces, against the output of
/// three's `convert()` with `examples/jsm/math/ColorSpaces.js` defined.
#[test]
fn convert_between_every_space() {
    use three_rs::math::Color;
    use three_rs::math::ColorSpace::{DisplayP3, LinearDisplayP3, LinearRec2020, LinearSrgb, Srgb};

    let cm = ColorManagement::default();
    #[rustfmt::skip]
    let cases = [
        (Srgb, LinearSrgb, [0.033104766565152086, 0.2140411404715882, 0.6038273388475408]),
        (Srgb, DisplayP3, [0.2832782661205468, 0.49346291493801836, 0.7771769302562997]),
        (Srgb, LinearDisplayP3, [0.06522783410435645, 0.2080351062647952, 0.5658583815755877]),
        (Srgb, LinearRec2020, [0.11740376879430606, 0.2059677502147174, 0.5601660312782342]),
        (LinearSrgb, Srgb, [0.4845349934378071, 0.7353606352856508, 0.9063331834449994]),
        (LinearSrgb, DisplayP3, [0.5403104295871798, 0.7287634021046616, 0.8901362389288677]),
        (LinearSrgb, LinearDisplayP3, [0.25326135904223496, 0.490041762381613, 0.7680311948935741]),
        (LinearSrgb, LinearRec2020, [0.324772705129432, 0.48267943674902797, 0.7637611920695031]),
        (DisplayP3, Srgb, [-0.09812863737394686, 0.5081434185622457, 0.8242168805791653]),
        (DisplayP3, LinearSrgb, [-0.0075950957719773116, 0.22165077723984583, 0.6456861930830997]),
        (DisplayP3, LinearDisplayP3, [0.033104766565152086, 0.2140411404715882, 0.6038273388475408]),
        (DisplayP3, LinearRec2020, [0.09618729758444858, 0.2106284585380047, 0.5976572202590651]),
        (LinearDisplayP3, Srgb, [0.3995057542317625, 0.7436101944597767, 0.9238209136140195]),
        (LinearDisplayP3, LinearSrgb, [0.13251791052572903, 0.5126171042908652, 0.835373362636887]),
        (LinearDisplayP3, DisplayP3, [0.4845349934378071, 0.7353606352856508, 0.9063331834449994]),
        (LinearDisplayP3, LinearRec2020, [0.288120956158306, 0.4900204225968701, 0.795445726106981]),
        (LinearRec2020, Srgb, [-0.25842980690859313, 0.7578700231555853, 0.9265936951533932]),
        (LinearRec2020, LinearSrgb, [-0.020002307036268818, 0.534860354695008, 0.8410641440500799]),
        (LinearRec2020, DisplayP3, [0.31043056088036514, 0.7460876902094246, 0.9084261045644823]),
        (LinearRec2020, LinearDisplayP3, [0.07850694726450108, 0.5164421079066159, 0.804186476550885]),
    ];
    for (source, target, want) in cases {
        let mut c = Color::new(0.2, 0.5, 0.8);
        cm.convert(&mut c, source, target);
        let near = [c.r, c.g, c.b]
            .iter()
            .zip(want)
            .all(|(g, w)| (g - w).abs() < 1e-12);
        assert!(near, "{source:?} to {target:?}: got {c:?}, want {want:?}");
    }
}

/// Port of `three.js/test/unit/addons/math/ColorSpaces.tests.js`. The numbers
/// are from <https://apps.colorjs.io/convert/>.
#[test]
fn addon_color_spaces() {
    use three_rs::math::{Color, ColorSpace};

    let cases = [
        (
            ColorSpace::DisplayP3,
            ["0.614", "0.731", "0.843"],
            ["1.177", "0.181", "-0.036"],
            "color(display-p3 1.000 0.500 0.010)",
        ),
        (
            ColorSpace::LinearDisplayP3,
            ["0.336", "0.493", "0.679"],
            ["1.112", "0.479", "-0.048"],
            "color(display-p3-linear 1.000 0.500 0.010)",
        ),
        (
            ColorSpace::LinearRec2020,
            ["0.383", "0.488", "0.676"],
            ["1.366", "0.442", "-0.057"],
            "color(rec2020-linear 1.000 0.500 0.010)",
        ),
    ];
    for (space, in_gamut, out_of_gamut, style) in cases {
        let digits = |c: &Color| c.to_array().map(|channel| format!("{channel:.3}"));

        let mut color = Color::new(0.3, 0.5, 0.7);
        ColorManagement::default().convert(&mut color, ColorSpace::LinearSrgb, space);
        assert_eq!(digits(&color), in_gamut, "{space:?}, in gamut");

        color.set_rgb(1.0, 0.5, 0.01, space);
        assert_eq!(digits(&color), out_of_gamut, "srgb-linear from {space:?}");
        assert_eq!(color.get_style_in(space), style);
    }
}
