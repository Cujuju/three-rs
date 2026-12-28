//! Port of `three.js/src/extras/curves/EllipseCurve.js` and `ArcCurve.js`.

use super::curve::Curve;
use crate::math::arc_trig::join_sin;
use crate::math::Vector2;

/// `EllipseCurve`: a 2D ellipse, or an arc of one.
///
/// three.js' `ArcCurve` is a subclass that only fixes `xRadius = yRadius` and
/// changes `type`; here it is the same struct built by [`EllipseCurve::arc`],
/// with `is_arc` carrying the brand.
#[derive(Clone, Debug, PartialEq)]
pub struct EllipseCurve {
    /// The X center of the ellipse.
    pub a_x: f64,
    /// The Y center of the ellipse.
    pub a_y: f64,
    /// The radius of the ellipse in the x direction.
    pub x_radius: f64,
    /// The radius of the ellipse in the y direction.
    pub y_radius: f64,
    /// The start angle of the curve in radians starting from the positive X axis.
    pub a_start_angle: f64,
    /// The end angle of the curve in radians starting from the positive X axis.
    pub a_end_angle: f64,
    /// Whether the ellipse is drawn clockwise or not.
    pub a_clockwise: bool,
    /// The rotation angle of the ellipse in radians, counterclockwise from the
    /// positive X axis.
    pub a_rotation: f64,
    /// `isArcCurve`: built by [`EllipseCurve::arc`].
    pub is_arc: bool,
}

impl Default for EllipseCurve {
    /// `new EllipseCurve()`: the unit circle, counterclockwise from angle 0.
    fn default() -> Self {
        Self::new(
            0.0,
            0.0,
            1.0,
            1.0,
            0.0,
            std::f64::consts::PI * 2.0,
            false,
            0.0,
        )
    }
}

impl EllipseCurve {
    /// `new EllipseCurve( aX, aY, xRadius, yRadius, aStartAngle, aEndAngle,
    /// aClockwise, aRotation )`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        a_x: f64,
        a_y: f64,
        x_radius: f64,
        y_radius: f64,
        a_start_angle: f64,
        a_end_angle: f64,
        a_clockwise: bool,
        a_rotation: f64,
    ) -> Self {
        Self {
            a_x,
            a_y,
            x_radius,
            y_radius,
            a_start_angle,
            a_end_angle,
            a_clockwise,
            a_rotation,
            is_arc: false,
        }
    }

    /// `new ArcCurve( aX, aY, aRadius, aStartAngle, aEndAngle, aClockwise )`.
    pub fn arc(
        a_x: f64,
        a_y: f64,
        a_radius: f64,
        a_start_angle: f64,
        a_end_angle: f64,
        a_clockwise: bool,
    ) -> Self {
        Self {
            is_arc: true,
            ..Self::new(
                a_x,
                a_y,
                a_radius,
                a_radius,
                a_start_angle,
                a_end_angle,
                a_clockwise,
                0.0,
            )
        }
    }
}

impl Curve for EllipseCurve {
    type Point = Vector2;

    fn type_name(&self) -> &'static str {
        if self.is_arc {
            "ArcCurve"
        } else {
            "EllipseCurve"
        }
    }

    /// `isEllipseCurve` (true for an `ArcCurve` too): twice the divisions.
    fn curve_path_resolution(&self, divisions: usize) -> usize {
        divisions * 2
    }

    fn get_point(&self, t: f64) -> Vector2 {
        let sweep = self.sweep();
        if sweep == 0.0 || t == 0.0 || t == 1.0 {
            self.sampler::<true>(sweep)(t)
        } else {
            self.sampler::<false>(sweep)(t)
        }
    }

    fn get_points(&self, divisions: usize) -> Vec<Vector2> {
        if divisions == 0 {
            // Preserve the default sampler's single 0/0 parameter.
            return vec![self.get_point(0.0 / divisions as f64)];
        }
        let sweep = self.sweep();
        let endpoint = self.sampler::<true>(sweep);
        if sweep == 0.0 {
            return vec![endpoint(0.0); divisions + 1];
        }
        let mut points = Vec::with_capacity(divisions + 1);
        points.push(endpoint(0.0));
        if divisions > 1 {
            let interior = self.sampler::<false>(sweep);
            for d in 1..divisions {
                points.push(interior(d as f64 / divisions as f64));
            }
        }
        points.push(endpoint(1.0));
        points
    }
}

impl EllipseCurve {
    fn sweep(&self) -> f64 {
        let two_pi = std::f64::consts::PI * 2.0;
        let mut delta_angle = self.a_end_angle - self.a_start_angle;
        let same_points = delta_angle.abs() < f64::EPSILON;

        // ensures that deltaAngle is 0 .. 2 PI
        while delta_angle < 0.0 {
            delta_angle += two_pi;
        }
        while delta_angle > two_pi {
            delta_angle -= two_pi;
        }

        if delta_angle < f64::EPSILON {
            if same_points {
                delta_angle = 0.0;
            } else {
                delta_angle = two_pi;
            }
        }

        if self.a_clockwise && !same_points {
            if delta_angle == two_pi {
                delta_angle = -two_pi;
            } else {
                delta_angle -= two_pi;
            }
        }

        delta_angle
    }

    // Endpoints use extra precision for exact joins. Each sampler shares its rotation for one call.
    fn sampler<const ENDPOINT: bool>(&self, sweep: f64) -> impl Fn(f64) -> Vector2 + '_ {
        let sine = |a: f64| if ENDPOINT { join_sin(a) } else { a.sin() };
        let rotation =
            (self.a_rotation != 0.0).then(|| (self.a_rotation.cos(), sine(self.a_rotation)));
        move |t| {
            let angle = self.a_start_angle + t * sweep;
            let x = self.a_x + self.x_radius * angle.cos();
            let y = self.a_y + self.y_radius * sine(angle);
            if let Some((cos, sin)) = rotation {
                let tx = x - self.a_x;
                let ty = y - self.a_y;
                Vector2::new(
                    tx * cos - ty * sin + self.a_x,
                    tx * sin + ty * cos + self.a_y,
                )
            } else {
                Vector2::new(x, y)
            }
        }
    }
}
