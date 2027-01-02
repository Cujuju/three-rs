//! `SVGLoader.pointsToStroke()`: the outline of a stroked polyline.

use crate::core::{BufferAttribute, BufferGeometry};
use crate::extras::shape_utils;
use crate::math::Vector2;

/// `stroke-linejoin`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeLineJoin {
    /// `miter`: a point, or a bevel past the miter limit.
    #[default]
    Miter,
    /// `miter-clip`: a point, cut off at the miter limit.
    MiterClip,
    /// `round`: an arc.
    Round,
    /// `bevel`: the corner cut off.
    Bevel,
}

/// `stroke-linecap`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeLineCap {
    /// `butt`: the stroke ends at the point.
    #[default]
    Butt,
    /// `round`: a half disc.
    Round,
    /// `square`: half the width further on.
    Square,
}

/// What [`points_to_stroke`] draws, as `SVGLoader.getStrokeStyle()` returns
/// it. Its `strokeColor` is not read by the algorithm and is left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeStyle {
    /// `strokeWidth`.
    pub width: f64,
    /// `strokeLineJoin`.
    pub line_join: StrokeLineJoin,
    /// `strokeLineCap`.
    pub line_cap: StrokeLineCap,
    /// `strokeMiterLimit`: the longest miter, in half widths.
    pub miter_limit: f64,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            width: 1.0,
            line_join: StrokeLineJoin::Miter,
            line_cap: StrokeLineCap::Butt,
            miter_limit: 4.0,
        }
    }
}

/// `pointsToStroke()`'s default `arcDivisions`: the segments of a round join
/// or cap.
pub const DEFAULT_ARC_DIVISIONS: usize = 12;
/// `pointsToStroke()`'s default `minDistance`: closer points are merged.
pub const DEFAULT_MIN_DISTANCE: f64 = 0.001;

/// The arrays [`points_to_stroke_with_buffers`] writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrokeBuffers {
    /// Positions, three to a vertex.
    pub vertices: Vec<f64>,
    /// Normals, three to a vertex.
    pub normals: Vec<f64>,
    /// Texture coordinates, two to a vertex: `u` along the path, `v` across.
    pub uvs: Vec<f64>,
}

/// `SVGLoader.pointsToStroke( points, style, arcDivisions, minDistance )`:
/// the triangles of a stroke along `points`, which is closed when it ends
/// where it starts. `None` when there is nothing to draw.
pub fn points_to_stroke(
    points: &[Vector2],
    style: &StrokeStyle,
    arc_divisions: usize,
    min_distance: f64,
) -> Option<BufferGeometry> {
    let mut buffers = StrokeBuffers::default();
    let count = points_to_stroke_with_buffers(
        points,
        style,
        arc_divisions,
        min_distance,
        Some(&mut buffers),
        0,
    );
    if count == 0 {
        return None;
    }
    let attribute = |array: &[f64], item_size| {
        BufferAttribute::new(array.iter().map(|&v| v as f32).collect(), item_size)
    };
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", attribute(&buffers.vertices, 3));
    geometry.set_attribute("normal", attribute(&buffers.normals, 3));
    geometry.set_attribute("uv", attribute(&buffers.uvs, 2));
    Some(geometry)
}

/// `SVGLoader.pointsToStrokeWithBuffers( … )`: writes from vertex
/// `vertex_offset` on, growing the arrays as needed. Returns three's vertex
/// count, which is three times the vertices written; without `buffers` it
/// only counts.
pub fn points_to_stroke_with_buffers(
    points: &[Vector2],
    style: &StrokeStyle,
    arc_divisions: usize,
    min_distance: f64,
    buffers: Option<&mut StrokeBuffers>,
    vertex_offset: usize,
) -> usize {
    // First ensure there are no duplicated points
    let mut points = remove_duplicated_points(points, min_distance);
    // A subpath without a length is a dot with these caps, along the x axis.
    let has_no_length = match *points {
        [_] => true,
        [a, b] => a.distance_to(&b) < min_distance,
        _ => false,
    };
    if has_no_length && matches!(style.line_cap, StrokeLineCap::Round | StrokeLineCap::Square) {
        let start = points[0];
        points = vec![start, Vector2::new(start.x + min_distance, start.y)];
    }
    if points.len() < 2 {
        return 0;
    }
    Stroker::new(style, arc_divisions, buffers, vertex_offset).run(&points)
}

fn normal(p1: &Vector2, p2: &Vector2) -> Vector2 {
    let mut result = Vector2::new(-(p2.y - p1.y), p2.x - p1.x);
    result.normalize();
    result
}

fn add(a: &Vector2, b: &Vector2) -> Vector2 {
    Vector2::new(a.x + b.x, a.y + b.y)
}

fn sub(a: &Vector2, b: &Vector2) -> Vector2 {
    Vector2::new(a.x - b.x, a.y - b.y)
}

fn scaled(v: &Vector2, s: f64) -> Vector2 {
    Vector2::new(v.x * s, v.y * s)
}

/// `removeDuplicatedPoints( points )`. The first and last points stay, even
/// where they are the same.
fn remove_duplicated_points(points: &[Vector2], min_distance: f64) -> Vec<Vector2> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let is_duplicate = |pair: &[Vector2]| pair[0].distance_to(&pair[1]) < min_distance;
    if points.len() < 3 || !points[1..].windows(2).any(is_duplicate) {
        return points.to_vec();
    }
    let mut kept = vec![first];
    kept.extend(
        points[1..]
            .windows(2)
            .filter(|pair| !is_duplicate(pair))
            .map(|pair| pair[0]),
    );
    kept.push(last);
    kept
}

/// Either side of the stroke at a point.
#[derive(Clone, Copy, Default)]
struct Sides {
    l: Vector2,
    r: Vector2,
}

impl Sides {
    fn around(point: &Vector2, offset: &Vector2) -> Self {
        Self {
            l: sub(point, offset),
            r: add(point, offset),
        }
    }
}

/// The state `pointsToStrokeWithBuffers()` shares with its inner functions.
struct Stroker<'a> {
    style: &'a StrokeStyle,
    arc_divisions: usize,
    buffers: Option<&'a mut StrokeBuffers>,
    vertex_offset: usize,
    /// The next vertex to write.
    vertex: usize,
    count: usize,
    u0: f64,
    u1: f64,
    last: Sides,
    current: Sides,
    next: Sides,
    current_point: Vector2,
    inner_point: Vector2,
    outer_point: Vector2,
}

impl<'a> Stroker<'a> {
    fn new(
        style: &'a StrokeStyle,
        arc_divisions: usize,
        buffers: Option<&'a mut StrokeBuffers>,
        vertex_offset: usize,
    ) -> Self {
        Self {
            style,
            arc_divisions,
            buffers,
            vertex_offset,
            vertex: vertex_offset,
            count: 0,
            u0: 0.0,
            u1: 0.0,
            last: Sides::default(),
            current: Sides::default(),
            next: Sides::default(),
            current_point: Vector2::default(),
            inner_point: Vector2::default(),
            outer_point: Vector2::default(),
        }
    }

    fn run(mut self, points: &[Vector2]) -> usize {
        let num_points = points.len();
        let is_closed = points[0].equals(&points[num_points - 1]);
        let half_width = self.style.width / 2.0;
        let delta_u = 1.0 / (num_points - 1) as f64;

        let mut is_miter = false;
        let mut inner_side_modified = false;
        let mut join_is_on_left = false;
        let mut initial_join_is_on_left = false;

        // Get initial left and right stroke points
        let offset = scaled(&normal(&points[0], &points[1]), half_width);
        self.last = Sides::around(&points[0], &offset);
        let start = self.last;
        let mut previous_point = points[0];

        for i in 1..num_points {
            self.current_point = points[i];
            let next_point = if i < num_points - 1 {
                Some(points[i + 1])
            } else {
                // Skip duplicated initial point
                is_closed.then(|| points[1])
            };
            let normal1 = normal(&previous_point, &self.current_point);
            self.current = Sides::around(&self.current_point, &scaled(&normal1, half_width));
            self.u1 = self.u0 + delta_u;
            inner_side_modified = false;

            if let Some(next_point) = next_point {
                let normal2 = normal(&self.current_point, &next_point);
                self.next = Sides::around(&self.current_point, &scaled(&normal2, half_width));
                let turn = normal1.dot(&sub(&next_point, &previous_point));
                join_is_on_left = turn >= 0.0 || turn.is_nan();
                if i == 1 {
                    initial_join_is_on_left = join_is_on_left;
                }

                let mut direction = sub(&next_point, &self.current_point);
                direction.normalize();
                let dot = normal1.dot(&direction).abs();
                // If path is straight, don't create join
                if dot > f64::EPSILON {
                    let miter_side = half_width / dot;
                    let mut to_current = sub(&self.current_point, &previous_point);
                    let mut miter = to_current;
                    miter
                        .set_length(miter_side)
                        .add(&scaled(&direction, -miter_side));
                    self.inner_point = scaled(&miter, -1.0);
                    let miter_length = miter.length();
                    let length_previous = to_current.length();
                    to_current.divide_scalar(length_previous);
                    let mut to_next = sub(&next_point, &self.current_point);
                    let length_next = to_next.length();
                    to_next.divide_scalar(length_next);
                    // Check that previous and next segments doesn't overlap
                    // with the inner point of intersection
                    inner_side_modified = -to_current.dot(&self.inner_point) < length_previous
                        && to_next.dot(&self.inner_point) < length_next;

                    self.outer_point = add(&miter, &self.current_point);
                    self.inner_point.add(&self.current_point);
                    if inner_side_modified {
                        self.unfold_inner_point(join_is_on_left);
                        let inner = self.inner_point;
                        if join_is_on_left {
                            (self.next.r, self.current.r) = (inner, inner);
                        } else {
                            (self.next.l, self.current.l) = (inner, inner);
                        }
                    } else {
                        self.segment_triangles();
                    }
                    is_miter = self.join(join_is_on_left, inner_side_modified, miter_length);
                } else {
                    // The segment triangles are generated here when two
                    // consecutive points are collinear
                    self.segment_triangles();
                }
            } else {
                // The segment triangles are generated here if it is the
                // ending segment
                self.segment_triangles();
            }

            if !is_closed && i == num_points - 1 {
                self.start_cap(&points[0], &start, join_is_on_left);
            }

            self.u0 = self.u1;
            previous_point = self.current_point;
            self.last = self.next;
        }

        if !is_closed {
            self.end_cap();
        } else if inner_side_modified {
            self.close(join_is_on_left, initial_join_is_on_left, is_miter);
        }
        self.collapse_flipped_triangles();
        self.count
    }

    /// The in-loop fold detection of three's #25326: when the second
    /// triangle's signed area would flip, the inner point snaps to the
    /// previous inner-side vertex.
    fn unfold_inner_point(&mut self, join_is_on_left: bool) {
        let reference = if join_is_on_left {
            self.last.r
        } else {
            self.last.l
        };
        let fold = sub(&self.outer_point, &reference).cross(&sub(&self.inner_point, &reference));
        if (join_is_on_left && fold < 0.0) || (!join_is_on_left && fold > 0.0) {
            self.inner_point = reference;
        }
    }

    /// The join at the current point. Returns whether it is a miter.
    fn join(&mut self, left: bool, inner_side_modified: bool, miter_length: f64) -> bool {
        let (current, next, center, u1) = (self.current, self.next, self.current_point, self.u1);
        match self.style.line_join {
            StrokeLineJoin::Bevel => self.bevel_join(left, inner_side_modified),
            StrokeLineJoin::Round => {
                self.segment_with_middle_section(left, inner_side_modified);
                if left {
                    self.circular_sector(&center, &current.l, &next.l, u1, 0.0);
                } else {
                    self.circular_sector(&center, &next.r, &current.r, u1, 1.0);
                }
            }
            StrokeLineJoin::Miter | StrokeLineJoin::MiterClip => {
                let fraction = self.style.width / 2.0 * self.style.miter_limit / miter_length;
                if fraction >= 1.0 || fraction.is_nan() {
                    self.miter_join(left, inner_side_modified);
                    return true;
                }
                // The join miter length exceeds the miter limit
                if self.style.line_join == StrokeLineJoin::Miter {
                    self.bevel_join(left, inner_side_modified);
                    return false;
                }
                self.segment_with_middle_section(left, inner_side_modified);
                let (from, to) = if left {
                    (current.l, next.l)
                } else {
                    (current.r, next.r)
                };
                let toward_outer =
                    |side: &Vector2| add(&scaled(&sub(&self.outer_point, side), fraction), side);
                let (a, b) = (toward_outer(&from), toward_outer(&to));
                if left {
                    self.triangle([(from, u1, 0.0), (a, u1, 0.0), (center, u1, 0.5)]);
                    self.triangle([(center, u1, 0.5), (a, u1, 0.0), (b, u1, 0.0)]);
                    self.triangle([(center, u1, 0.5), (b, u1, 0.0), (to, u1, 0.0)]);
                } else {
                    self.triangle([(from, u1, 1.0), (center, u1, 0.5), (a, u1, 1.0)]);
                    self.triangle([(center, u1, 0.5), (b, u1, 1.0), (a, u1, 1.0)]);
                    self.triangle([(center, u1, 0.5), (to, u1, 1.0), (b, u1, 1.0)]);
                }
            }
        }
        false
    }

    fn miter_join(&mut self, left: bool, inner_side_modified: bool) {
        let (last, u0, u1) = (self.last, self.u0, self.u1);
        let (inner, outer, center) = (self.inner_point, self.outer_point, self.current_point);
        if inner_side_modified {
            // Optimized segment + join triangles
            if left {
                self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (outer, u1, 0.0)]);
                self.triangle([(last.r, u0, 1.0), (outer, u1, 0.0), (inner, u1, 1.0)]);
                self.next.l = outer;
            } else {
                self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (outer, u1, 1.0)]);
                self.triangle([(last.l, u0, 0.0), (inner, u1, 0.0), (outer, u1, 1.0)]);
                self.next.r = outer;
            }
            return;
        }
        // Add extra miter join triangles
        let (current, next) = (self.current, self.next);
        if left {
            self.triangle([(current.l, u1, 0.0), (outer, u1, 0.0), (center, u1, 0.5)]);
            self.triangle([(center, u1, 0.5), (outer, u1, 0.0), (next.l, u1, 0.0)]);
        } else {
            self.triangle([(current.r, u1, 1.0), (center, u1, 0.5), (outer, u1, 1.0)]);
            self.triangle([(center, u1, 0.5), (next.r, u1, 1.0), (outer, u1, 1.0)]);
        }
    }

    /// `makeSegmentWithBevelJoin( joinIsOnLeftSide, innerSideModified, u )`.
    fn bevel_join(&mut self, left: bool, inner_side_modified: bool) {
        let (last, current, next) = (self.last, self.current, self.next);
        let (u0, u1, inner, center) = (self.u0, self.u1, self.inner_point, self.current_point);
        match (inner_side_modified, left) {
            // Optimized segment + bevel triangles
            (true, true) => {
                self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (current.l, u1, 0.0)]);
                self.triangle([(last.r, u0, 1.0), (current.l, u1, 0.0), (inner, u1, 1.0)]);
                self.triangle([(current.l, u1, 0.0), (next.l, u1, 0.0), (inner, u1, 0.5)]);
            }
            (true, false) => {
                self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (current.r, u1, 1.0)]);
                self.triangle([(last.l, u0, 0.0), (inner, u1, 0.0), (current.r, u1, 1.0)]);
                self.triangle([(current.r, u1, 1.0), (inner, u1, 0.0), (next.r, u1, 1.0)]);
            }
            // The segment triangles are done in the main loop
            (false, true) => {
                self.triangle([(current.l, u1, 0.0), (next.l, u1, 0.0), (center, u1, 0.5)]);
            }
            (false, false) => {
                self.triangle([(current.r, u1, 1.0), (center, u1, 0.5), (next.r, u1, 1.0)]);
            }
        }
    }

    /// `createSegmentTrianglesWithMiddleSection( … )`.
    fn segment_with_middle_section(&mut self, left: bool, inner_side_modified: bool) {
        if !inner_side_modified {
            return;
        }
        let (last, current, next) = (self.last, self.current, self.next);
        let (u0, u1, inner, center) = (self.u0, self.u1, self.inner_point, self.current_point);
        if left {
            self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (current.l, u1, 0.0)]);
            self.triangle([(last.r, u0, 1.0), (current.l, u1, 0.0), (inner, u1, 1.0)]);
            self.triangle([(current.l, u0, 0.0), (center, u1, 0.5), (inner, u1, 1.0)]);
            self.triangle([(center, u1, 0.5), (next.l, u0, 0.0), (inner, u1, 1.0)]);
        } else {
            self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (current.r, u1, 1.0)]);
            self.triangle([(last.l, u0, 0.0), (inner, u1, 0.0), (current.r, u1, 1.0)]);
            self.triangle([(current.r, u0, 1.0), (inner, u1, 0.0), (center, u1, 0.5)]);
            self.triangle([(center, u1, 0.5), (inner, u1, 0.0), (next.r, u0, 1.0)]);
        }
    }

    /// `makeSegmentTriangles()`.
    fn segment_triangles(&mut self) {
        let (last, current, u0, u1) = (self.last, self.current, self.u0, self.u1);
        self.triangle([(last.r, u0, 1.0), (last.l, u0, 0.0), (current.l, u1, 0.0)]);
        self.triangle([
            (last.r, u0, 1.0),
            (current.l, u1, 0.0),
            (current.r, u1, 1.0),
        ]);
    }

    /// `makeCircularSector( center, p1, p2, u, v )`: `p1` to `p2` clockwise.
    fn circular_sector(&mut self, center: &Vector2, p1: &Vector2, p2: &Vector2, u: f64, v: f64) {
        let mut from = sub(p1, center);
        let mut to = sub(p2, center);
        let dot = from.normalize().dot(to.normalize());
        let angle = if dot.abs() < 1.0 {
            dot.acos().abs()
        } else {
            std::f64::consts::PI
        } / self.arc_divisions as f64;

        let mut at = *p1;
        for _ in 1..self.arc_divisions {
            let mut next = at;
            next.rotate_around(center, angle);
            self.triangle([(at, u, v), (next, u, v), (*center, u, 0.5)]);
            at = next;
        }
        self.triangle([(at, u, v), (*p2, u, v), (*center, u, 0.5)]);
    }

    /// The points a square cap ends at, `side` being the one it starts from.
    fn square_cap(center: &Vector2, side: &Vector2) -> (Vector2, Vector2) {
        let across = sub(side, center);
        let along = Vector2::new(across.y, -across.x);
        (
            add(&add(&across, &along), center),
            add(&sub(&along, &across), center),
        )
    }

    /// `addCapGeometry( …, start = true, … )`.
    fn start_cap(&mut self, center: &Vector2, sides: &Sides, join_is_on_left: bool) {
        match self.style.line_cap {
            StrokeLineCap::Butt => {}
            StrokeLineCap::Round => {
                self.circular_sector(center, &sides.r, &sides.l, self.u0, 0.5);
            }
            StrokeLineCap::Square => {
                let (a, b) = Self::square_cap(center, &sides.l);
                // Modify already existing vertices
                self.move_vertex(0, &b);
                self.move_vertex(1, &a);
                let is_on_right =
                    |buffers: &StrokeBuffers| buffers.uvs.get(3 * 2 + 1) == Some(&1.0);
                let is_right = join_is_on_left || self.buffers.as_deref().is_some_and(is_on_right);
                self.move_vertex(3, if is_right { &b } else { &a });
            }
        }
    }

    /// `addCapGeometry( …, start = false, … )`.
    fn end_cap(&mut self) {
        let (center, sides, u1) = (self.current_point, self.current, self.u1);
        match self.style.line_cap {
            StrokeLineCap::Butt => {}
            StrokeLineCap::Round => {
                self.circular_sector(&center, &sides.l, &sides.r, u1, 0.5);
            }
            StrokeLineCap::Square => {
                let (a, b) = Self::square_cap(&center, &sides.r);
                let length = self.buffers.as_deref().map_or(0, |b| b.vertices.len() / 3);
                if length >= 4 {
                    self.move_vertex(length - 1, &a);
                    self.move_vertex(length - 2, &b);
                    self.move_vertex(length - 4, &b);
                }
            }
        }
    }

    /// Modify path first segment vertices to adjust to the segments inner and
    /// outer intersections
    fn close(&mut self, join_is_on_left: bool, initial_join_is_on_left: bool, is_miter: bool) {
        let (mut outer, mut inner) = (self.outer_point, self.inner_point);
        if initial_join_is_on_left != join_is_on_left {
            (outer, inner) = (inner, outer);
        }
        if !is_miter && initial_join_is_on_left != join_is_on_left {
            return;
        }
        let (inner_vertex, outer_vertex) = if join_is_on_left { (0, 1) } else { (1, 0) };
        self.move_vertex(inner_vertex, &inner);
        self.move_vertex(3, &inner);
        if is_miter {
            self.move_vertex(outer_vertex, &outer);
        }
    }

    /// The second fix of three's #25326: the remaining flipped triangles are
    /// collapsed, their area being covered by their neighbours.
    fn collapse_flipped_triangles(&mut self) {
        let written = self.vertex_offset * 3..self.vertex * 3;
        let Some(buffers) = &mut self.buffers else {
            return;
        };
        for t in buffers.vertices[written].as_chunks_mut::<9>().0 {
            let triangle = [0, 3, 6].map(|i| Vector2::new(t[i], t[i + 1]));
            if shape_utils::area(&triangle) < 0.0 {
                (t[3], t[4]) = (t[0], t[1]);
            }
        }
    }

    /// `position.toArray( vertices, index * 3 )`.
    fn move_vertex(&mut self, index: usize, to: &Vector2) {
        let Some(buffers) = &mut self.buffers else {
            return;
        };
        if let Some([x, y, ..]) = buffers.vertices.get_mut(index * 3..) {
            (*x, *y) = (to.x, to.y);
        }
    }

    /// Three `addVertex( position, u, v )`.
    fn triangle(&mut self, vertices: [(Vector2, f64, f64); 3]) {
        for (position, u, v) in vertices {
            self.count += 3;
            let Some(buffers) = &mut self.buffers else {
                continue;
            };
            let at = self.vertex;
            self.vertex += 1;
            let write = |array: &mut Vec<f64>, values: &[f64]| {
                let end = (at + 1) * values.len();
                if array.len() < end {
                    array.resize(end, 0.0);
                }
                array[end - values.len()..end].copy_from_slice(values);
            };
            write(&mut buffers.vertices, &[position.x, position.y, 0.0]);
            write(&mut buffers.normals, &[0.0, 0.0, 1.0]);
            write(&mut buffers.uvs, &[u, v]);
        }
    }
}
