//! Port of `three.js/examples/jsm/misc/RollerCoaster.js`: the track, its
//! supports and shadow, and the clouds and trees around it.

use std::f64::consts::PI;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef, Raycaster};
use crate::extras::Curve;
use crate::math::{Color, ColorSpace, Quaternion, Vector3};

const UP: Vector3 = Vector3::new(0.0, 1.0, 0.0);
/// How far either side of a point the heading is sampled, in curve length.
const BANK_DELTA: f64 = 0.01;
/// Track higher than this stands on two legs and a crossbar.
const TWO_LEG_HEIGHT: f64 = 10.0;
const CLOUDS: usize = 100;
const TREES: usize = 2000;
/// The height trees are dropped onto the landscape from.
const TREE_DROP_HEIGHT: f64 = 50.0;

/// The growing `vertices` / `normals` / `colors` arrays.
#[derive(Default)]
struct Soup {
    vertices: Vec<f32>,
    normals: Vec<f32>,
    colors: Vec<f32>,
}

fn push(array: &mut Vec<f32>, v: &Vector3) {
    array.extend(v.to_array().map(|c| c as f32));
}

/// Where a cross-section sits: `offset`, turned by `quaternion`, at `point`.
struct Pose {
    offset: Vector3,
    quaternion: Quaternion,
    point: Vector3,
}

impl Pose {
    fn vertex(&self, v: &Vector3) -> Vector3 {
        let mut vertex = *v;
        vertex
            .add(&self.offset)
            .apply_quaternion(&self.quaternion)
            .add(&self.point);
        vertex
    }

    fn normal(&self, v: &Vector3) -> Vector3 {
        let mut normal = *v;
        normal.apply_quaternion(&self.quaternion).normalize();
        normal
    }
}

impl Soup {
    /// `extrudeShape()` — the sides of a prism with `shape` as its section.
    fn extrude_shape(&mut self, shape: &[Vector3], from: &Pose, to: &Pose) {
        for (j, point1) in shape.iter().enumerate() {
            let point2 = &shape[(j + 1) % shape.len()];
            let corners = [(from, point1), (from, point2), (to, point2), (to, point1)];
            for corner in [0, 1, 3, 1, 2, 3] {
                let (pose, point) = corners[corner];
                push(&mut self.vertices, &pose.vertex(point));
                push(&mut self.normals, &pose.normal(point));
            }
        }
    }

    /// `drawShape()` — `shape` itself, facing backwards and then forwards.
    fn draw_shape(&mut self, shape: &[Vector3], pose: &Pose) {
        let front: Vec<&Vector3> = shape.iter().collect();
        let back: Vec<&Vector3> = shape.iter().rev().collect();
        for (points, facing) in [(front, -1.0), (back, 1.0)] {
            let mut normal = Vector3::new(0.0, 0.0, facing);
            normal.apply_quaternion(&pose.quaternion);
            for point in points {
                push(&mut self.vertices, &pose.vertex(point));
                push(&mut self.normals, &normal);
            }
        }
    }

    /// Colours every vertex added since the last call.
    fn paint(&mut self, color: [f32; 3]) {
        while self.colors.len() < self.vertices.len() {
            self.colors.extend(color);
        }
    }

    /// The geometry with `position` and whichever of `normal` and `color` are
    /// in `names`.
    fn into_geometry(self, names: &[&str]) -> BufferGeometry {
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(self.vertices, 3));
        for (name, array) in [("normal", self.normals), ("color", self.colors)] {
            if names.contains(&name) {
                geometry.set_attribute(name, BufferAttribute::new(array, 3));
            }
        }
        geometry
    }
}

/// A regular polygon of `sides` in the xy plane.
fn polygon(sides: usize, radius: f64) -> Vec<Vector3> {
    (0..sides)
        .map(|i| {
            let angle = (i as f64 / sides as f64) * (PI * 2.0);
            Vector3::new(angle.sin() * radius, angle.cos() * radius, 0.0)
        })
        .collect()
}

/// The roll about `axis` that leans the track into its turn at `t`.
fn banking(curve: &dyn Curve<Point = Vector3>, t: f64, axis: &Vector3) -> Quaternion {
    let before = curve.get_tangent_at(((t - BANK_DELTA) % 1.0 + 1.0) % 1.0);
    let after = curve.get_tangent_at((t + BANK_DELTA) % 1.0);
    let mut heading_change = after.x.atan2(after.z) - before.x.atan2(before.z);
    if heading_change > PI {
        heading_change -= PI * 2.0;
    }
    if heading_change < -PI {
        heading_change += PI * 2.0;
    }

    let mut roll = Quaternion::default();
    roll.set_from_axis_angle(axis, -(heading_change * 8.0).atan() * 0.5);
    roll
}

/// The rotation about `up` that turns +z to the heading of `forward`.
fn heading(up: &Vector3, forward: &Vector3) -> Quaternion {
    let mut quaternion = Quaternion::default();
    quaternion.set_from_axis_angle(up, forward.x.atan2(forward.z));
    quaternion
}

/// The orientation three.js starts the track and its shadow with.
fn initial_quaternion() -> Quaternion {
    let mut quaternion = Quaternion::default();
    quaternion.set_from_axis_angle(&UP, PI / 2.0);
    quaternion
}

/// `new RollerCoasterGeometry( curve, divisions )` — two rails, a spine and
/// the ties between them, banked into the turns. Has vertex colours.
pub fn roller_coaster_geometry(
    curve: &dyn Curve<Point = Vector3>,
    divisions: usize,
) -> BufferGeometry {
    const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
    const YELLOW: [f32; 3] = [1.0, 1.0, 0.0];
    let tie = [
        Vector3::new(-0.225, 0.0, 0.0),
        Vector3::new(0.0, -0.050, 0.0),
        Vector3::new(0.0, -0.175, 0.0),
        Vector3::new(0.0, -0.050, 0.0),
        Vector3::new(0.225, 0.0, 0.0),
        Vector3::new(0.0, -0.175, 0.0),
    ];
    let spine = polygon(5, 0.06);
    let rail = polygon(6, 0.025);
    let tubes = [
        (&spine, Vector3::new(0.0, -0.125, 0.0), YELLOW),
        (&rail, Vector3::new(0.2, 0.0, 0.0), WHITE),
        (&rail, Vector3::new(-0.2, 0.0, 0.0), WHITE),
    ];

    let mut soup = Soup::default();
    let mut prev_point = curve.get_point_at(0.0);
    let mut prev_quaternion = initial_quaternion();

    for i in 1..=divisions {
        let t = i as f64 / divisions as f64;
        let point = curve.get_point_at(t);

        let mut forward = Vector3::ZERO;
        forward.sub_vectors(&point, &prev_point).normalize();
        let mut right = UP.crossed(&forward);
        right.normalize();
        let up = forward.crossed(&right);

        let mut quaternion = heading(&up, &forward);
        quaternion.premultiply(&banking(curve, t, &forward));

        if i % 2 == 0 {
            let pose = Pose {
                offset: Vector3::ZERO,
                quaternion,
                point,
            };
            soup.draw_shape(&tie, &pose);
            soup.paint(YELLOW);
        }
        for (shape, offset, color) in &tubes {
            let from = Pose {
                offset: *offset,
                quaternion,
                point,
            };
            let to = Pose {
                offset: *offset,
                quaternion: prev_quaternion,
                point: prev_point,
            };
            soup.extrude_shape(shape, &from, &to);
            soup.paint(*color);
        }

        prev_point = point;
        prev_quaternion = quaternion;
    }

    soup.into_geometry(&["normal", "color"])
}

/// `new RollerCoasterLiftersGeometry( curve, divisions )` — the supports from
/// the track down to `y = 0`: one leg each, or two and a crossbar when high.
pub fn roller_coaster_lifters_geometry(
    curve: &dyn Curve<Point = Vector3>,
    divisions: usize,
) -> BufferGeometry {
    let crossbar = [
        Vector3::new(0.0, 0.05, -0.05),
        Vector3::new(0.0, 0.05, 0.05),
        Vector3::new(0.0, -0.05, 0.0),
    ];
    let left_leg = [
        Vector3::new(-0.05, 0.0, 0.05),
        Vector3::new(-0.05, 0.0, -0.05),
        Vector3::new(0.05, 0.0, 0.0),
    ];
    let right_leg = [
        Vector3::new(0.05, 0.0, -0.05),
        Vector3::new(0.05, 0.0, 0.05),
        Vector3::new(-0.05, 0.0, 0.0),
    ];

    let mut soup = Soup::default();
    for i in 1..=divisions {
        let t = i as f64 / divisions as f64;
        let point = curve.get_point_at(t);
        let tangent = curve.get_tangent_at(t);
        let quaternion = heading(&UP, &tangent);

        let mut extrude = |shape: &[Vector3], from: Vector3, to: Vector3| {
            let pose = |point| Pose {
                offset: Vector3::ZERO,
                quaternion,
                point,
            };
            soup.extrude_shape(shape, &pose(from), &pose(to));
        };
        let place = |x: f64, y: f64, quaternion: &Quaternion| {
            let mut v = Vector3::new(x, y, 0.0);
            v.apply_quaternion(quaternion).add(&point);
            v
        };

        if point.y > TWO_LEG_HEIGHT {
            let at = |x, y| place(x, y, &quaternion);
            extrude(&crossbar, at(-0.75, -0.35), at(0.75, -0.35));
            extrude(&left_leg, at(-0.7, -0.3), at(-0.7, -point.y));
            extrude(&right_leg, at(0.7, -0.3), at(0.7, -point.y));
        } else {
            let mut banked = quaternion;
            banked.premultiply(&banking(curve, t, &tangent));
            let from = place(0.0, -0.2, &banked);
            extrude(&right_leg, from, Vector3::new(from.x, 0.0, from.z));
        }
    }

    soup.into_geometry(&["normal"])
}

/// `new RollerCoasterShadowGeometry( curve, divisions )` — a flat ribbon under
/// the track at `y = 0`. Positions only.
pub fn roller_coaster_shadow_geometry(
    curve: &dyn Curve<Point = Vector3>,
    divisions: usize,
) -> BufferGeometry {
    let on_ground = |t| {
        let mut point = curve.get_point_at(t);
        point.y = 0.0;
        point
    };

    let mut soup = Soup::default();
    let mut prev_point = on_ground(0.0);
    let mut prev_quaternion = initial_quaternion();

    for i in 1..=divisions {
        let point = on_ground(i as f64 / divisions as f64);
        let mut forward = Vector3::ZERO;
        forward.sub_vectors(&point, &prev_point);
        let quaternion = heading(&UP, &forward);

        let edge = |x: f64, quaternion: &Quaternion, point: &Vector3| {
            let mut v = Vector3::new(x, 0.0, 0.0);
            v.apply_quaternion(quaternion).add(point);
            v
        };
        let corners = [
            edge(-0.3, &quaternion, &point),
            edge(0.3, &quaternion, &point),
            edge(0.3, &prev_quaternion, &prev_point),
            edge(-0.3, &prev_quaternion, &prev_point),
        ];
        for corner in [0, 1, 3, 1, 2, 3] {
            push(&mut soup.vertices, &corners[corner]);
        }

        prev_point = point;
        prev_quaternion = quaternion;
    }

    soup.into_geometry(&[])
}

/// `new SkyGeometry()` — 100 square clouds scattered overhead. Positions only.
///
/// `random` stands in for `Math.random`: values from 0 up to 1.
pub fn sky_geometry(mut random: impl FnMut() -> f64) -> BufferGeometry {
    let mut soup = Soup::default();
    for _ in 0..CLOUDS {
        let x = random() * 800.0 - 400.0;
        let y = random() * 50.0 + 50.0;
        let z = random() * 800.0 - 400.0;
        let size = random() * 40.0 + 20.0;

        let corners = [
            Vector3::new(x - size, y, z - size),
            Vector3::new(x + size, y, z - size),
            Vector3::new(x - size, y, z + size),
            Vector3::new(x + size, y, z + size),
        ];
        for corner in [0, 1, 2, 1, 3, 2] {
            push(&mut soup.vertices, &corners[corner]);
        }
    }
    soup.into_geometry(&[])
}

/// `new TreesGeometry( landscape )` — up to 2000 trees standing on
/// `landscape`, which must be below `y = 50` and have current world matrices.
/// Has vertex colours.
///
/// `random` stands in for `Math.random`: values from 0 up to 1.
pub fn trees_geometry(landscape: &ObjectRef, mut random: impl FnMut() -> f64) -> BufferGeometry {
    let mut soup = Soup::default();
    let mut raycaster = Raycaster::default();
    raycaster.ray.direction = Vector3::new(0.0, -1.0, 0.0);

    for _ in 0..TREES {
        let x = random() * 500.0 - 250.0;
        let z = random() * 500.0 - 250.0;
        raycaster.ray.origin = Vector3::new(x, TREE_DROP_HEIGHT, z);
        let intersections = raycaster.intersect_object(landscape, true);
        let Some(ground) = intersections.first() else {
            continue;
        };
        let y = ground.point.y;
        let height = random() * 5.0 + 0.5;
        let angle = random() * PI * 2.0;

        // Two crossed triangles.
        for angle in [angle, angle + PI / 2.0] {
            let foot = |angle: f64| Vector3::new(x + angle.sin(), y, z + angle.cos());
            push(&mut soup.vertices, &foot(angle));
            push(&mut soup.vertices, &Vector3::new(x, y + height, z));
            push(&mut soup.vertices, &foot(angle + PI));
        }

        let shade = random() * 0.1;
        let mut color = Color::new(0.0, 0.0, 0.0);
        color.set_rgb(0.2 + shade, 0.4 + shade, 0.0, ColorSpace::Srgb);
        soup.paint(color.to_array().map(|c| c as f32));
    }

    soup.into_geometry(&["color"])
}
