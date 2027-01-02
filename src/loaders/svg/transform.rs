//! `SVGLoader`'s transforms, and what they do to a path's curves.

use super::numbers::parse_floats;
use super::path::Segment;
use super::trim;
use crate::extras::EllipseCurve;
use crate::math::arc_trig::join_sin;
use crate::math::{Matrix3, Vector2, Vector3};

fn from_elements(set: impl FnOnce(&mut Matrix3)) -> Matrix3 {
    let mut m = Matrix3::identity();
    set(&mut m);
    m
}

/// `transform.premultiply( m )` for each function of a `transform` attribute,
/// last to first.
pub(super) fn parse_transform(text: &str, transform: &mut Matrix3) -> Result<(), String> {
    let functions: Vec<&str> = text.split(')').collect();
    for (i, function) in functions.into_iter().enumerate().rev() {
        let Some((name, arguments)) = trim(function).split_once('(') else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        // A comma may separate two functions, and whitespace may precede the
        // parenthesis.
        let separated = name.strip_prefix(',').filter(|_| i > 0);
        let name = trim(separated.unwrap_or(name));
        let array = parse_floats(arguments, None)?;
        let skew = |angle: f64| (angle * std::f64::consts::PI / 180.0).tan();
        let m = from_elements(|m| match (name, array.as_slice()) {
            ("translate", &[x, ref rest @ ..]) => {
                m.make_translation(x, rest.first().copied().unwrap_or(0.0));
            }
            ("rotate", &[angle, ref rest @ ..]) => {
                let (cx, cy) = match *rest {
                    [cx, cy, ..] => (cx, cy),
                    _ => (0.0, 0.0),
                };
                let rotation = from_elements(|m| {
                    // One ulp can flip the signed area at a stroke join.
                    let radians = angle * std::f64::consts::PI / 180.0;
                    let (s, c) = (join_sin(radians), radians.cos());
                    m.set(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0);
                });
                // Around the centre.
                m.make_translation(-cx, -cy)
                    .premultiply(&rotation)
                    .premultiply(&from_elements(|m| {
                        m.make_translation(cx, cy);
                    }));
            }
            ("scale", &[x, ref rest @ ..]) => {
                m.make_scale(x, rest.first().copied().unwrap_or(x));
            }
            ("skewX", &[angle]) => {
                m.set(1.0, skew(angle), 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
            }
            ("skewY", &[angle]) => {
                m.set(1.0, 0.0, 0.0, skew(angle), 1.0, 0.0, 0.0, 0.0, 1.0);
            }
            ("matrix", &[a, b, c, d, e, f]) => {
                m.set(a, c, e, b, d, f, 0.0, 0.0, 1.0);
            }
            _ => {}
        });
        transform.premultiply(&m);
    }
    Ok(())
}

/// The lengths of the matrix's first two basis vectors.
fn scales(m: &Matrix3) -> (f64, f64) {
    let te = &m.elements;
    (
        (te[0] * te[0] + te[1] * te[1]).sqrt(),
        (te[3] * te[3] + te[4] * te[4]).sqrt(),
    )
}

/// `getTransformScale( m )`: the scale of a stroke's width.
pub(super) fn transform_scale(m: &Matrix3) -> f64 {
    let te = &m.elements;
    (te[0] * te[4] - te[1] * te[3]).abs().sqrt()
}

/// `isTransformFlipped( m )`.
fn is_flipped(m: &Matrix3) -> bool {
    let te = &m.elements;
    te[0] * te[4] - te[1] * te[3] < 0.0
}

/// `isTransformSkewed( m )`.
fn is_skewed(m: &Matrix3) -> bool {
    let te = &m.elements;
    let basis_dot = te[0] * te[3] + te[1] * te[4];
    // Shortcut for trivial rotations and transformations
    if basis_dot == 0.0 {
        return false;
    }
    let (sx, sy) = scales(m);
    (basis_dot / (sx * sy)).abs() > f64::EPSILON
}

/// The eigensystem of `[ A B; B C ]`, `rt1 >= rt2`.
struct Eigen {
    rt1: f64,
    rt2: f64,
    cs: f64,
    sn: f64,
}

/// `eigenDecomposition( A, B, C )`.
fn eigen_decomposition(a: f64, b: f64, c: f64) -> Eigen {
    let sm = a + c;
    let df = a - c;
    let rt = (df * df + 4.0 * b * b).sqrt();
    let (rt1, rt2) = if sm > 0.0 {
        let rt1 = 0.5 * (sm + rt);
        let t = 1.0 / rt1;
        (rt1, a * t * c - b * t * b)
    } else if sm < 0.0 {
        // Left out by three; no ellipse gives a negative trace.
        (f64::NAN, 0.5 * (sm - rt))
    } else {
        (0.5 * rt, -0.5 * rt)
    };

    let mut cs = if df > 0.0 { df + rt } else { df - rt };
    let mut sn;
    if cs.abs() > 2.0 * b.abs() {
        let t = -2.0 * b / cs;
        sn = 1.0 / (1.0 + t * t).sqrt();
        cs = t * sn;
    } else if b == 0.0 {
        cs = 1.0;
        sn = 0.0;
    } else {
        let t = -0.5 * cs / b;
        cs = 1.0 / (1.0 + t * t).sqrt();
        sn = t * cs;
    }
    if df > 0.0 {
        (cs, sn) = (-sn, cs);
    }
    Eigen { rt1, rt2, cs, sn }
}

/// `transfEllipseGeneric( curve )`. For the math see
/// <https://math.stackexchange.com/questions/4544164>.
fn transform_skewed_ellipse(curve: &mut EllipseCurve, m: &Matrix3) {
    let (sin, cos) = curve.a_rotation.sin_cos();
    let (a, b) = (curve.x_radius, curve.y_radius);
    let mut f1 = Vector3::new(a * cos, a * sin, 0.0);
    let mut f2 = Vector3::new(-b * sin, b * cos, 0.0);
    f1.apply_matrix3(m);
    f2.apply_matrix3(m);

    let mf = from_elements(|m| {
        m.set(f1.x, f2.x, 0.0, f1.y, f2.y, 0.0, 0.0, 0.0, 1.0);
    });
    let mut inverse = mf;
    inverse.invert();
    let mut q = inverse;
    q.transpose().multiply(&inverse);

    let ed = eigen_decomposition(q.elements[0], q.elements[1], q.elements[4]);
    let (rt1, rt2) = (ed.rt1.sqrt(), ed.rt2.sqrt());
    curve.x_radius = 1.0 / rt1;
    curve.y_radius = 1.0 / rt2;
    curve.a_rotation = ed.sn.atan2(ed.cs);

    // A full ellipse keeps its angles: transformed, they would meet, and
    // the curve be gone.
    let turn = 2.0 * std::f64::consts::PI;
    if (curve.a_end_angle - curve.a_start_angle) % turn < f64::EPSILON {
        return;
    }
    let mut mdrf = from_elements(|m| {
        m.set(rt1, 0.0, 0.0, 0.0, rt2, 0.0, 0.0, 0.0, 1.0);
    });
    mdrf.multiply(&from_elements(|m| {
        m.set(ed.cs, ed.sn, 0.0, -ed.sn, ed.cs, 0.0, 0.0, 0.0, 1.0);
    }))
    .multiply(&mf);
    let transform_angle = |phi: f64| {
        let mut v = Vector3::new(phi.cos(), phi.sin(), 0.0);
        v.apply_matrix3(&mdrf);
        v.y.atan2(v.x)
    };
    curve.a_start_angle = transform_angle(curve.a_start_angle);
    curve.a_end_angle = transform_angle(curve.a_end_angle);
    if is_flipped(m) {
        curve.a_clockwise = !curve.a_clockwise;
    }
}

/// `transfEllipseNoSkew( curve )`.
fn transform_ellipse(curve: &mut EllipseCurve, m: &Matrix3) {
    let (sx, sy) = scales(m);
    curve.x_radius *= sx;
    curve.y_radius *= sy;
    // The rotation in `| cosθ sx  -sinθ sy; sinθ sx  cosθ sy |`, where either
    // scale may be zero.
    let te = &m.elements;
    curve.a_rotation += if sx > f64::EPSILON {
        te[1].atan2(te[0])
    } else {
        (-te[3]).atan2(te[4])
    };
    if is_flipped(m) {
        curve.a_start_angle *= -1.0;
        curve.a_end_angle *= -1.0;
        curve.a_clockwise = !curve.a_clockwise;
    }
}

/// `transformPath( path, m )`, for one curve.
pub(super) fn transform_segment(segment: &mut Segment, m: &Matrix3) {
    let transform = |points: &mut [&mut Vector2]| {
        for point in points {
            point.apply_matrix3(m);
        }
    };
    match segment {
        Segment::Line(c) => transform(&mut [&mut c.v1, &mut c.v2]),
        Segment::Cubic(c) => transform(&mut [&mut c.v0, &mut c.v1, &mut c.v2, &mut c.v3]),
        Segment::Quadratic(c) => transform(&mut [&mut c.v0, &mut c.v1, &mut c.v2]),
        Segment::Ellipse(c) => {
            let mut center = Vector2::new(c.a_x, c.a_y);
            center.apply_matrix3(m);
            (c.a_x, c.a_y) = (center.x, center.y);
            if is_skewed(m) {
                transform_skewed_ellipse(c, m);
            } else {
                transform_ellipse(c, m);
            }
        }
    }
}
