//! `SVGLoader`'s shapes: path data and the basic shapes, as curves that a
//! transform can still change.

use std::rc::Rc;

use super::numbers::{parse_floats, Flags};
use super::transform::transform_segment;
use super::trim;
use crate::extras::{
    CubicBezierCurve, Curve, EllipseCurve, LineCurve, Path, QuadraticBezierCurve, ShapePath,
};
use crate::math::arc_trig::arc_acos;
use crate::math::math_utils::{js_max, js_min};
use crate::math::{Matrix3, Vector2};

const TURN: f64 = std::f64::consts::PI * 2.0;

/// The curves a path is made of.
#[derive(Clone, Debug)]
pub(super) enum Segment {
    Line(LineCurve<Vector2>),
    Quadratic(QuadraticBezierCurve<Vector2>),
    Cubic(CubicBezierCurve<Vector2>),
    Ellipse(EllipseCurve),
}

#[derive(Clone, Debug, Default)]
struct SubPath {
    segments: Vec<Segment>,
    current_point: Vector2,
    auto_close: bool,
}

/// A `ShapePath` under construction.
#[derive(Clone, Debug, Default)]
pub(super) struct Outline {
    sub_paths: Vec<SubPath>,
}

impl Outline {
    /// `path.currentPath`, which three reads without looking.
    fn current(&mut self) -> Result<&mut SubPath, String> {
        self.sub_paths
            .last_mut()
            .ok_or_else(|| "A path draws before it moves".into())
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.sub_paths.push(SubPath {
            current_point: Vector2::new(x, y),
            ..SubPath::default()
        });
    }

    fn line_to(&mut self, x: f64, y: f64) -> Result<(), String> {
        let path = self.current()?;
        let to = Vector2::new(x, y);
        let line = LineCurve::new(path.current_point, to);
        path.segments.push(Segment::Line(line));
        path.current_point = to;
        Ok(())
    }

    fn quadratic_to(&mut self, control: Vector2, to: Vector2) -> Result<(), String> {
        let path = self.current()?;
        let curve = QuadraticBezierCurve::new(path.current_point, control, to);
        path.segments.push(Segment::Quadratic(curve));
        path.current_point = to;
        Ok(())
    }

    fn cubic_to(&mut self, c1: Vector2, c2: Vector2, to: Vector2) -> Result<(), String> {
        let path = self.current()?;
        let curve = CubicBezierCurve::new(path.current_point, c1, c2, to);
        path.segments.push(Segment::Cubic(curve));
        path.current_point = to;
        Ok(())
    }

    /// `path.currentPath.absellipse( … )`.
    fn ellipse(&mut self, curve: EllipseCurve) -> Result<(), String> {
        let start = curve.get_point(0.0);
        let path = self.current()?;
        if !path.segments.is_empty() && !start.equals(&path.current_point) {
            self.line_to(start.x, start.y)?;
        }
        let path = self.current()?;
        path.current_point = curve.get_point(1.0);
        path.segments.push(Segment::Ellipse(curve));
        Ok(())
    }

    /// The finished path under `transform`.
    pub(super) fn into_shape_path(self, transform: &Matrix3) -> ShapePath {
        let mut shape_path = ShapePath::new();
        for sub_path in self.sub_paths {
            let mut path = Path::new();
            path.current_point = sub_path.current_point;
            path.auto_close = sub_path.auto_close;
            for mut segment in sub_path.segments {
                transform_segment(&mut segment, transform);
                path.curves.push(match segment {
                    Segment::Line(curve) => Rc::new(curve),
                    Segment::Quadratic(curve) => Rc::new(curve),
                    Segment::Cubic(curve) => Rc::new(curve),
                    Segment::Ellipse(curve) => Rc::new(curve),
                });
            }
            shape_path.sub_paths.push(path);
        }
        shape_path
    }

    /// `parseRectNode( node )`, its attributes read; `None` without an area.
    pub(super) fn rect([x, y, rx, ry, w, h]: [f64; 6]) -> Result<Option<Self>, String> {
        // Ellipse arc to Bezier approximation coefficient, inverted. See
        // https://spencermortensen.com/articles/bezier-circle/
        const BCI: f64 = 1.0 - 0.551915024494;
        if w <= 0.0 || h <= 0.0 {
            return Ok(None);
        }
        let (rx, ry) = (js_min(rx, w / 2.0), js_min(ry, h / 2.0));
        let is_round = rx != 0.0 || ry != 0.0;
        let mut path = Self::default();
        let corner = |path: &mut Self, points: [f64; 6]| {
            let [ax, ay, bx, by, x, y] = points;
            if !is_round {
                return Ok(());
            }
            path.cubic_to(
                Vector2::new(ax, ay),
                Vector2::new(bx, by),
                Vector2::new(x, y),
            )
        };
        path.move_to(x + rx, y);
        path.line_to(x + w - rx, y)?;
        corner(
            &mut path,
            [x + w - rx * BCI, y, x + w, y + ry * BCI, x + w, y + ry],
        )?;
        path.line_to(x + w, y + h - ry)?;
        corner(
            &mut path,
            [
                x + w,
                y + h - ry * BCI,
                x + w - rx * BCI,
                y + h,
                x + w - rx,
                y + h,
            ],
        )?;
        path.line_to(x + rx, y + h)?;
        corner(
            &mut path,
            [x + rx * BCI, y + h, x, y + h - ry * BCI, x, y + h - ry],
        )?;
        path.line_to(x, y + ry)?;
        corner(&mut path, [x, y + ry * BCI, x + rx * BCI, y, x + rx, y])?;
        Ok(Some(path))
    }

    /// `parsePolygonNode( node )` and `parsePolylineNode( node )`.
    pub(super) fn polyline(points: &[(f64, f64)], auto_close: bool) -> Result<Self, String> {
        let mut path = Self::default();
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y)?;
            }
        }
        path.current()?.auto_close = auto_close;
        Ok(path)
    }

    /// `parseCircleNode( node )` and `parseEllipseNode( node )`; `None`
    /// without a radius.
    pub(super) fn full_ellipse(x: f64, y: f64, rx: f64, ry: f64) -> Option<Self> {
        if rx == 0.0 || ry == 0.0 {
            return None;
        }
        let curve = EllipseCurve::new(x, y, rx, ry, 0.0, TURN, false, 0.0);
        Some(Self {
            sub_paths: vec![SubPath {
                current_point: curve.get_point(1.0),
                segments: vec![Segment::Ellipse(curve)],
                auto_close: false,
            }],
        })
    }

    /// `parsePathNode( node )`; `None` when `d` draws nothing.
    pub(super) fn path_data(d: &str) -> Result<Option<Self>, String> {
        if d.is_empty() || d == "none" {
            return Ok(None);
        }
        let is_command = |c: char| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E');
        let start = d.find(is_command).ok_or("A path has no commands")?;
        let mut rest = &d[start..];
        let mut pen = Pen::default();
        while let Some(letter) = rest.chars().next() {
            let end = rest[1..].find(is_command).map_or(rest.len(), |i| i + 1);
            pen.command(letter, &rest[1..end])?;
            rest = &rest[end..];
        }
        Ok(Some(pen.path))
    }
}

/// The state `parsePathNode()` carries from one command to the next.
#[derive(Default)]
struct Pen {
    path: Outline,
    point: Vector2,
    control: Vector2,
    /// Where `z` returns to.
    first_point: Vector2,
    /// The command before was a `z` that closed something.
    is_path_closed: bool,
}

/// `getReflection( a, b )`, by component.
fn reflection(a: &Vector2, b: &Vector2) -> Vector2 {
    Vector2::new(a.x - (b.x - a.x), a.y - (b.y - a.y))
}

impl Pen {
    fn command(&mut self, letter: char, data: &str) -> Result<(), String> {
        let kind = letter.to_ascii_uppercase();
        // What follows a `z` without a move starts where the `z` returned to.
        if std::mem::take(&mut self.is_path_closed) && !matches!(kind, 'M' | 'Z') {
            self.path.move_to(self.first_point.x, self.first_point.y);
        }
        let is_relative = letter.is_ascii_lowercase();
        const ARC: Flags = Flags {
            positions: [3, 4],
            stride: 7,
        };
        let (stride, flags) = match kind {
            'H' | 'V' => (1, None),
            'M' | 'L' | 'T' => (2, None),
            'S' | 'Q' => (4, None),
            'C' => (6, None),
            'A' => (ARC.stride, Some(&ARC)),
            'Z' => return self.close(),
            _ => return Ok(()), // Not a command: three warns.
        };
        let numbers = parse_floats(trim(data), flags)?;
        for (j, group) in numbers.chunks(stride).enumerate() {
            // Vector2 defaults an omitted absolute coordinate to zero.
            // Adding an omitted relative coordinate yields NaN.
            let missing = if is_relative { f64::NAN } else { 0.0 };
            let n = |i: usize| group.get(i).copied().unwrap_or(missing);
            let base = if is_relative {
                self.point
            } else {
                Vector2::default()
            };
            let at = |i: usize| Vector2::new(base.x + n(i), base.y + n(i + 1));
            match kind {
                'M' => {
                    self.point = at(0);
                    self.control = self.point;
                    if j == 0 {
                        self.path.move_to(self.point.x, self.point.y);
                        self.first_point = self.point;
                    } else {
                        self.path.line_to(self.point.x, self.point.y)?;
                    }
                }
                'H' | 'V' | 'L' => {
                    match kind {
                        'H' => self.point.x = base.x + n(0),
                        'V' => self.point.y = base.y + n(0),
                        _ => self.point = at(0),
                    }
                    self.control = self.point;
                    self.path.line_to(self.point.x, self.point.y)?;
                }
                'C' => {
                    self.path.cubic_to(at(0), at(2), at(4))?;
                    self.control = at(2);
                    self.point = at(4);
                }
                'S' => {
                    let first = reflection(&self.point, &self.control);
                    self.path.cubic_to(first, at(0), at(2))?;
                    self.control = at(0);
                    self.point = at(2);
                }
                'Q' => {
                    self.path.quadratic_to(at(0), at(2))?;
                    self.control = at(0);
                    self.point = at(2);
                }
                'T' => {
                    let control = reflection(&self.point, &self.control);
                    self.path.quadratic_to(control, at(0))?;
                    self.control = control;
                    self.point = at(0);
                }
                _ => {
                    let start = self.point;
                    let end = at(5);
                    // The command is skipped where it would not move.
                    let stays = if is_relative {
                        n(5) == 0.0 && n(6) == 0.0
                    } else {
                        end.equals(&start)
                    };
                    if stays {
                        continue;
                    }
                    self.point = end;
                    self.control = end;
                    self.arc([n(0), n(1), n(2), n(3), n(4)], &start)?;
                }
            }
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        let path = self.path.current()?;
        path.auto_close = true;
        if !path.segments.is_empty() {
            path.current_point = self.first_point;
            self.point = self.first_point;
            self.is_path_closed = true;
        }
        Ok(())
    }

    /// `parseArcCommand( … )`, to `self.point`: endpoint to centre, as in
    /// <https://www.w3.org/TR/SVG/implnote.html#ArcImplementationNotes>.
    fn arc(
        &mut self,
        [rx, ry, rotation, large_arc, sweep]: [f64; 5],
        start: &Vector2,
    ) -> Result<(), String> {
        let end = self.point;
        if rx == 0.0 || ry == 0.0 {
            return self.path.line_to(end.x, end.y);
        }
        let rotation = rotation * std::f64::consts::PI / 180.0;
        let (sin, cos) = rotation.sin_cos();
        let (mut rx, mut ry) = (rx.abs(), ry.abs());

        // Compute (x1', y1')
        let dx2 = (start.x - end.x) / 2.0;
        let dy2 = (start.y - end.y) / 2.0;
        let x1p = cos * dx2 + sin * dy2;
        let y1p = -sin * dx2 + cos * dy2;
        let (x1ps, y1ps) = (x1p * x1p, y1p * y1p);

        // Ensure radii are large enough
        let cr = x1ps / (rx * rx) + y1ps / (ry * ry);
        if cr > 1.0 {
            rx *= cr.sqrt();
            ry *= cr.sqrt();
        }
        let (rxs, rys) = (rx * rx, ry * ry);

        // Compute (cx', cy')
        let dq = rxs * y1ps + rys * x1ps;
        let mut q = js_max(0.0, (rxs * rys - dq) / dq).sqrt();
        if large_arc == sweep {
            q = -q;
        }
        let cxp = q * rx * y1p / ry;
        let cyp = -q * ry * x1p / rx;

        // Compute (cx, cy) from (cx', cy')
        let cx = cos * cxp - sin * cyp + (start.x + end.x) / 2.0;
        let cy = sin * cxp + cos * cyp + (start.y + end.y) / 2.0;

        // Compute θ1 and Δθ
        let from = Vector2::new((x1p - cxp) / rx, (y1p - cyp) / ry);
        let to = Vector2::new((-x1p - cxp) / rx, (-y1p - cyp) / ry);
        let theta = svg_angle(&Vector2::new(1.0, 0.0), &from);
        let delta = svg_angle(&from, &to) % TURN;
        self.path.ellipse(EllipseCurve::new(
            cx,
            cy,
            rx,
            ry,
            theta,
            theta + delta,
            sweep == 0.0,
            rotation,
        ))
    }
}

/// `svgAngle( ux, uy, vx, vy )`.
fn svg_angle(u: &Vector2, v: &Vector2) -> f64 {
    let length = (u.x * u.x + u.y * u.y).sqrt() * (v.x * v.x + v.y * v.y).sqrt();
    // The rounded quotient can pass 1.
    let cosine = js_max(-1.0, js_min(1.0, u.dot(v) / length));
    let angle = arc_acos(cosine);
    if u.cross(v) < 0.0 {
        -angle
    } else {
        angle
    }
}
