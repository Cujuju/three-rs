//! The corner of the browser's 2D canvas that `webgpu_unwrap` draws on:
//! straight-edged paths, filled and stroked in opaque colours.
//!
//! Chrome draws a canvas on the GPU with eight samples to a pixel, at Vulkan's
//! standard positions, so this does the same on the CPU.
//! `tests/unwrap_page.rs` compares the two.

/// `VK_SAMPLE_COUNT_8_BIT`'s standard positions, in sixteenths of a pixel from
/// its top left corner.
const SAMPLES: [(f64, f64); 8] = [
    (9.0, 5.0),
    (7.0, 11.0),
    (13.0, 9.0),
    (5.0, 3.0),
    (3.0, 13.0),
    (1.0, 7.0),
    (11.0, 15.0),
    (15.0, 1.0),
];

/// A `Path2D` of straight lines.
#[derive(Clone, Debug, Default)]
pub struct Path2d {
    contours: Vec<Contour>,
}

#[derive(Clone, Debug, Default)]
struct Contour {
    points: Vec<[f64; 2]>,
    closed: bool,
}

impl Path2d {
    /// `new Path2D()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `path.moveTo( x, y )`.
    pub fn move_to(&mut self, x: f64, y: f64) {
        self.contours.push(Contour {
            points: vec![[x, y]],
            closed: false,
        });
    }

    /// `path.lineTo( x, y )`. As on the canvas, the first point of a path is a
    /// `moveTo()` whatever it was called, and after a [`Path2d::close_path`]
    /// the next contour starts where the closed one did.
    pub fn line_to(&mut self, x: f64, y: f64) {
        match self.contours.last_mut() {
            Some(contour) if !contour.closed => contour.points.push([x, y]),
            Some(contour) => {
                let start = contour.points[0];
                self.contours.push(Contour {
                    points: vec![start, [x, y]],
                    closed: false,
                });
            }
            None => self.move_to(x, y),
        }
    }

    /// `path.closePath()`.
    pub fn close_path(&mut self) {
        if let Some(contour) = self.contours.last_mut() {
            contour.closed = true;
        }
    }
}

enum Shape {
    Fill(Path2d),
    Stroke(Path2d, f64),
}

/// A 2D canvas: what was drawn on it, in order, until [`Canvas2d::pixels`]
/// rasterises it.
pub struct Canvas2d {
    width: u32,
    height: u32,
    shapes: Vec<(Shape, [u8; 3])>,
}

impl Canvas2d {
    /// A canvas `width` by `height`, transparent black.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            shapes: Vec::new(),
        }
    }

    /// `canvas.width`.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// `canvas.height`.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// `context.fillRect( x, y, width, height )` in the sRGB colour `color`.
    pub fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: [u8; 3]) {
        let mut path = Path2d::new();
        path.move_to(x, y);
        path.line_to(x + width, y);
        path.line_to(x + width, y + height);
        path.line_to(x, y + height);
        path.close_path();
        self.fill(&path, color);
    }

    /// `context.fill( path )`, by the default `nonzero` rule.
    pub fn fill(&mut self, path: &Path2d, color: [u8; 3]) {
        self.shapes.push((Shape::Fill(path.clone()), color));
    }

    /// `context.stroke( path )` with `lineJoin = 'round'` and the default
    /// `lineCap`, `butt`.
    pub fn stroke(&mut self, path: &Path2d, line_width: f64, color: [u8; 3]) {
        self.shapes
            .push((Shape::Stroke(path.clone(), line_width), color));
    }

    /// The canvas' RGBA pixels, the top row first, not premultiplied: an edge
    /// over nothing keeps its colour and has an alpha.
    pub fn pixels(&self) -> Vec<u8> {
        let (width, height) = (self.width as usize, self.height as usize);
        // Sums over the samples: red, green, blue and how many were drawn on.
        let mut sums = vec![[0u16; 4]; width * height];
        for (x, y) in SAMPLES {
            let mut plane = Plane {
                width,
                height,
                x: x / 16.0,
                y: y / 16.0,
                pixels: vec![[0; 4]; width * height],
            };
            for (shape, [r, g, b]) in &self.shapes {
                let color = [*r, *g, *b, 1];
                match shape {
                    Shape::Fill(path) => plane.fill(path, color),
                    Shape::Stroke(path, line_width) => plane.stroke(path, line_width / 2.0, color),
                }
            }
            for (sum, pixel) in sums.iter_mut().zip(&plane.pixels) {
                for (sum, &channel) in sum.iter_mut().zip(pixel) {
                    *sum += u16::from(channel);
                }
            }
        }

        let mut out = Vec::with_capacity(sums.len() * 4);
        for [r, g, b, drawn] in sums {
            // The GPU's resolve rounds a half down.
            let mean = |sum: u16| ((sum + drawn.saturating_sub(1) / 2) / drawn.max(1)) as u8;
            let alpha = (drawn * 255 + 3) / SAMPLES.len() as u16;
            out.extend([mean(r), mean(g), mean(b), alpha as u8]);
        }
        out
    }
}

/// One sample of every pixel. A sample is drawn on or not.
struct Plane {
    width: usize,
    height: usize,
    /// Where the sample is in its pixel.
    x: f64,
    y: f64,
    pixels: Vec<[u8; 4]>,
}

impl Plane {
    /// The rows whose samples are in `[top, bottom)`.
    fn rows(&self, top: f64, bottom: f64) -> std::ops::Range<usize> {
        let row = |y: f64| (y - self.y).ceil().clamp(0.0, self.height as f64) as usize;
        row(top)..row(bottom)
    }

    /// The samples of row `y` in `[left, right)`.
    fn span(&mut self, y: usize, left: f64, right: f64, color: [u8; 4]) {
        let column = |x: f64| (x - self.x).ceil().clamp(0.0, self.width as f64) as usize;
        let (left, right) = (column(left), column(right));
        if left < right {
            self.pixels[y * self.width + left..y * self.width + right].fill(color);
        }
    }

    fn fill(&mut self, path: &Path2d, color: [u8; 4]) {
        // The edges that cross each row, from the row they start on.
        struct Edge {
            end: usize,
            top: [f64; 2],
            slope: f64,
            winding: i32,
        }
        let mut starts: Vec<(usize, Edge)> = Vec::new();
        for contour in &path.contours {
            let points = &contour.points;
            for (i, &a) in points.iter().enumerate() {
                // A fill closes every contour.
                let b = points[(i + 1) % points.len()];
                let (top, bottom, winding) = if a[1] < b[1] { (a, b, 1) } else { (b, a, -1) };
                let rows = self.rows(top[1], bottom[1]);
                if !rows.is_empty() {
                    let slope = (bottom[0] - top[0]) / (bottom[1] - top[1]);
                    let edge = Edge {
                        end: rows.end,
                        top,
                        slope,
                        winding,
                    };
                    starts.push((rows.start, edge));
                }
            }
        }
        starts.sort_by_key(|(start, _)| *start);

        let mut starts = starts.into_iter().peekable();
        let mut active: Vec<Edge> = Vec::new();
        let mut crossings = Vec::new();
        let mut y = 0;
        loop {
            if active.is_empty() {
                match starts.peek() {
                    Some((start, _)) => y = *start,
                    None => break,
                }
            }
            while let Some((_, edge)) = starts.next_if(|(start, _)| *start == y) {
                active.push(edge);
            }

            let sample = y as f64 + self.y;
            crossings.clear();
            crossings.extend(active.iter().map(|edge| {
                let x = edge.top[0] + (sample - edge.top[1]) * edge.slope;
                (x, edge.winding)
            }));
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut winding, mut left) = (0, 0.0);
            for &(x, by) in &crossings {
                if winding == 0 {
                    left = x;
                }
                winding += by;
                if winding == 0 {
                    self.span(y, left, x, color);
                }
            }

            y += 1;
            active.retain(|edge| edge.end > y);
        }
    }

    fn stroke(&mut self, path: &Path2d, radius: f64, color: [u8; 4]) {
        for contour in &path.contours {
            // A segment without a length has no direction and draws nothing.
            let mut points = contour.points.clone();
            points.dedup();
            if contour.closed && points.len() > 1 && points.first() == points.last() {
                points.pop();
            }
            let count = points.len();
            if count < 2 {
                continue;
            }
            let segments = if contour.closed { count } else { count - 1 };
            for i in 0..segments {
                let (a, b) = (points[i], points[(i + 1) % count]);
                let n = normal(a, b, radius);
                self.convex(
                    &[
                        [a[0] + n[0], a[1] + n[1]],
                        [b[0] + n[0], b[1] + n[1]],
                        [b[0] - n[0], b[1] - n[1]],
                        [a[0] - n[0], a[1] - n[1]],
                    ],
                    color,
                );
                if contour.closed || i + 1 < segments {
                    let next = normal(b, points[(i + 2) % count], radius);
                    self.round_join(b, n, next, radius, color);
                }
            }
        }
    }

    /// The outside of the turn at `center` between two segments with the
    /// normals `from` and `to`. Skia flattens the arc into equal chords, as few
    /// as keep it within a quarter of a pixel.
    fn round_join(
        &mut self,
        center: [f64; 2],
        from: [f64; 2],
        to: [f64; 2],
        radius: f64,
        color: [u8; 4],
    ) {
        let turn = (from[0] * to[1] - from[1] * to[0]).atan2(from[0] * to[0] + from[1] * to[1]);
        let chord = 2.0 * (1.0 - 0.25 / radius).max(-1.0).acos();
        let chords = (turn.abs() / chord).ceil().max(1.0);
        // The normals point to the inside of a turn that goes their way.
        let side = if turn > 0.0 { -1.0 } else { 1.0 };
        let mut fan = vec![center];
        for i in 0..=chords as usize {
            let (sin, cos) = (turn * i as f64 / chords).sin_cos();
            fan.push([
                center[0] + side * (from[0] * cos - from[1] * sin),
                center[1] + side * (from[0] * sin + from[1] * cos),
            ]);
        }
        self.convex(&fan, color);
    }

    fn convex(&mut self, corners: &[[f64; 2]], color: [u8; 4]) {
        let top = corners.iter().fold(f64::INFINITY, |y, c| y.min(c[1]));
        let bottom = corners.iter().fold(f64::NEG_INFINITY, |y, c| y.max(c[1]));
        for row in self.rows(top, bottom) {
            let y = row as f64 + self.y;
            let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
            for (i, p) in corners.iter().enumerate() {
                let q = corners[(i + 1) % corners.len()];
                if (p[1] <= y) != (q[1] <= y) {
                    let x = p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
                    left = left.min(x);
                    right = right.max(x);
                }
            }
            self.span(row, left, right, color);
        }
    }
}

/// The normal of a segment, `length` long.
fn normal(a: [f64; 2], b: [f64; 2], length: f64) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let scale = length / dx.hypot(dy);
    [-dy * scale, dx * scale]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [255, 0, 0];

    fn alphas(canvas: &Canvas2d) -> Vec<u8> {
        canvas.pixels().iter().skip(3).step_by(4).copied().collect()
    }

    #[test]
    fn an_edge_covers_its_samples() {
        let mut canvas = Canvas2d::new(4, 1);
        canvas.fill_rect(0.5, 0.0, 2.0, 1.0, RED);
        assert_eq!(alphas(&canvas), [127, 255, 127, 0]);
        assert_eq!(canvas.pixels()[..4], [255, 0, 0, 127]);

        // Over an opaque colour the edge is a mixture.
        let mut canvas = Canvas2d::new(1, 1);
        canvas.fill_rect(0.0, 0.0, 1.0, 1.0, [0; 3]);
        canvas.fill_rect(0.5, 0.0, 2.0, 1.0, RED);
        assert_eq!(canvas.pixels(), [127, 0, 0, 255]);
    }

    #[test]
    fn a_fill_is_nonzero() {
        // Two overlapping squares wound the same way have no hole; wound
        // against each other they do.
        let square = |path: &mut Path2d, x: f64, flip: bool| {
            let mut corners = [[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 2.0], [x, 2.0]];
            if flip {
                corners.reverse();
            }
            path.move_to(corners[0][0], corners[0][1]);
            for [x, y] in &corners[1..] {
                path.line_to(*x, *y);
            }
        };
        for (flip, middle) in [(false, 255), (true, 0)] {
            let mut path = Path2d::new();
            square(&mut path, 0.0, false);
            square(&mut path, 2.0, flip);
            let mut canvas = Canvas2d::new(6, 1);
            canvas.fill(&path, RED);
            assert_eq!(alphas(&canvas), [255, 255, middle, middle, 255, 255]);
        }
    }

    #[test]
    fn a_stroke_has_round_joins_and_butt_ends() {
        let mut path = Path2d::new();
        path.line_to(4.0, 8.0);
        path.line_to(12.0, 8.0);
        path.line_to(12.0, 16.0);
        let mut canvas = Canvas2d::new(16, 16);
        canvas.stroke(&path, 6.0, RED);
        let pixels = alphas(&canvas);
        let at = |x: usize, y: usize| pixels[y * 16 + x];
        // Three to each side, and nothing past the end.
        assert_eq!((at(8, 4), at(8, 5), at(8, 10), at(8, 11)), (0, 255, 255, 0));
        assert_eq!((at(3, 8), at(4, 8)), (0, 255));
        // The corner of a mitre would reach (15, 5).
        assert_eq!(at(14, 5), 0);
        assert_eq!(at(13, 6), 255);
    }

    #[test]
    fn a_closed_path_goes_on_from_its_start() {
        let mut path = Path2d::new();
        path.close_path();
        path.move_to(1.0, 1.0);
        path.line_to(5.0, 1.0);
        path.close_path();
        path.line_to(1.0, 5.0);
        assert_eq!(path.contours[1].points, [[1.0, 1.0], [1.0, 5.0]]);
        // Off the canvas on every side.
        let mut canvas = Canvas2d::new(2, 2);
        canvas.stroke(&path, 40.0, RED);
        assert_eq!(alphas(&canvas), [255; 4]);
    }
}
