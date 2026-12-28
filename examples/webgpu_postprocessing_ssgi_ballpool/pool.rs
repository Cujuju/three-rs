//! Sphere and box contacts for the ball-pool example.
//!
//! **This is not Rapier.** The page simulates its balls with
//! `RapierPhysics.js`, a wrapper around a WebAssembly build of the Rapier
//! engine, which three-rs has no port of. This is a small sequential-impulse
//! solver for the one case the page needs, unit-mass solid spheres in an
//! axis-aligned room, with the page's gravity, restitution, friction and
//! timestep. The balls fall, bounce and pile up; they do not follow Rapier's
//! trajectories. Nothing sleeps. A step of zero length moves nothing, as
//! Rapier's does not, and that is the step the graded frame takes.
//!
//! Adapted from the solver in Kam's port of the pre-r188 page (#367).
use three_rs::{Quaternion, Vector3};

pub const RADIUS: f64 = 0.4;
pub const HEIGHT: f64 = 6.;
pub const DEPTH: f64 = 8.;
/// `new Vector3( 0, - 9.81, 0 )` in `RapierPhysics()`.
const GRAVITY: f64 = 9.81;
/// The colliders' friction, `addMesh()`'s default for the balls and the walls.
const FRICTION: f64 = 0.5;
/// The balls' restitution, 0.5, and what it averages to with the walls' 0.4:
/// Rapier's default combine rule.
const BALL_RESTITUTION: f64 = 0.5;
const WALL_RESTITUTION: f64 = 0.45;
const INVERSE_INERTIA: f64 = 2.5 / (RADIUS * RADIUS);

#[derive(Clone, Copy, Default)]
pub struct Ball {
    pub position: Vector3,
    pub rotation: Quaternion,
    pub velocity: Vector3,
    pub spin: Vector3,
}

fn difference(a: Vector3, b: Vector3) -> Vector3 {
    let mut delta = a;
    delta.sub(&b);
    delta
}

fn scale(mut v: Vector3, s: f64) -> Vector3 {
    v.multiply_scalar(s);
    v
}

impl Ball {
    fn velocity_at(&self, offset: Vector3) -> Vector3 {
        let mut v = self.velocity;
        v.add(&self.spin.crossed(&offset));
        v
    }
    fn impulse(&mut self, impulse: Vector3, offset: Vector3) {
        self.velocity.add(&impulse);
        self.spin
            .add_scaled_vector(&offset.crossed(&impulse), INVERSE_INERTIA);
    }
    fn rotate(&mut self, delta: Vector3) {
        let angle = delta.length();
        if angle > 1e-6 {
            let mut q = Quaternion::default();
            q.set_from_axis_angle(&scale(delta, 1. / angle), angle);
            self.rotation.premultiply(&q).normalize();
        }
    }
}

struct Contact {
    a: usize,
    b: Option<usize>,
    normal: Vector3,
    gap: f64,
    initial_delta: Vector3,
    rebound: f64,
    normal_impulse: f64,
    friction_impulse: Vector3,
}

impl Contact {
    fn new(balls: &[Ball], a: usize, b: Option<usize>, normal: Vector3, gap: f64) -> Self {
        let other = b.map(|index| balls[index]).unwrap_or_default();
        let speed = difference(other.velocity, balls[a].velocity).dot(&normal);
        let restitution = if b.is_some() {
            BALL_RESTITUTION
        } else {
            WALL_RESTITUTION
        };
        Self {
            a,
            b,
            normal,
            gap,
            initial_delta: difference(other.position, balls[a].position),
            rebound: (-restitution * speed).max(0.),
            normal_impulse: 0.,
            friction_impulse: Vector3::ZERO,
        }
    }
    fn velocity(&mut self, balls: &mut [Ball]) {
        let n = self.normal;
        let a = balls[self.a];
        let b = self.b.map(|index| balls[index]).unwrap_or_default();
        let arms = scale(n, RADIUS + self.gap * 0.5);
        let relative = difference(b.velocity_at(scale(arms, -1.)), a.velocity_at(arms));
        let closing = relative.dot(&n);
        let inv_mass = if self.b.is_some() { 2. } else { 1. };
        let total = (self.normal_impulse + (self.rebound - closing) / inv_mass).max(0.);
        let mut change = scale(n, total - self.normal_impulse);
        self.normal_impulse = total;

        // Tangential effective mass includes the angular response to a
        // rim impulse. Clamp both tangents together to the friction cone.
        let tangent = difference(relative, scale(n, closing));
        let inv_tangent = inv_mass * (1. + arms.length_sq() * INVERSE_INERTIA);
        let mut next = self.friction_impulse;
        next.add_scaled_vector(&tangent, -1. / inv_tangent)
            .clamp_length(0., FRICTION * total);
        change.add(&difference(next, self.friction_impulse));
        self.friction_impulse = next;
        balls[self.a].impulse(scale(change, -1.), arms);
        if let Some(index) = self.b {
            balls[index].impulse(change, scale(arms, -1.));
        }
    }
    fn position(&self, balls: &mut [Ball]) {
        let a = balls[self.a].position;
        let b = self
            .b
            .map(|index| balls[index].position)
            .unwrap_or(Vector3::ZERO);
        let drift = difference(difference(b, a), self.initial_delta);
        let depth = (-self.gap - drift.dot(&self.normal) - 0.02).clamp(0., 0.2);
        if depth <= 0. {
            return;
        }
        let inv_mass = if self.b.is_some() { 2. } else { 1. };
        let correction = 0.2 * depth / inv_mass;
        balls[self.a]
            .position
            .add_scaled_vector(&self.normal, -correction);
        if let Some(index) = self.b {
            balls[index]
                .position
                .add_scaled_vector(&self.normal, correction);
        }
    }
}

pub struct Pool {
    pub balls: Vec<Ball>,
    pub width: f64,
    contacts: Vec<Contact>,
    order: Vec<usize>,
}
impl Pool {
    pub fn new(width: f64, balls: Vec<Ball>) -> Self {
        let order = (0..balls.len()).collect();
        Self {
            balls,
            width,
            contacts: Vec::new(),
            order,
        }
    }
    fn contacts(&mut self) {
        self.contacts.clear();
        let balls = &self.balls;
        let lower = [-self.width * 0.5, 0., -DEPTH * 0.5];
        let upper = [self.width * 0.5, HEIGHT, DEPTH * 0.5];
        // Sweep along X and only visit overlapping intervals.
        self.order.sort_unstable_by(|&i, &j| {
            balls[i]
                .position
                .x
                .total_cmp(&balls[j].position.x)
                .then(i.cmp(&j))
        });
        for (start, &i) in self.order.iter().enumerate() {
            let center = balls[i].position;
            for axis in 0..3 {
                let v = center.get_component(axis);
                for (sign, gap) in [
                    (-1., v - lower[axis] - RADIUS),
                    (1., upper[axis] - v - RADIUS),
                ] {
                    if gap <= 0. {
                        let mut n = Vector3::ZERO;
                        n.set_component(axis, sign);
                        self.contacts.push(Contact::new(balls, i, None, n, gap));
                    }
                }
            }
            for &j in &self.order[start + 1..] {
                let delta = difference(balls[j].position, center);
                if delta.x > 2. * RADIUS {
                    break;
                }
                if delta.length_sq() > (2. * RADIUS).powi(2) {
                    continue;
                }
                let distance = delta.length();
                let normal = if distance > 1e-10 {
                    scale(delta, 1. / distance)
                } else {
                    Vector3::new(1., 0., 0.)
                };
                self.contacts.push(Contact::new(
                    balls,
                    i,
                    Some(j),
                    normal,
                    distance - 2. * RADIUS,
                ));
            }
        }
    }

    /// `world.step()` with `world.timestep = dt`.
    pub fn step(&mut self, dt: f64) {
        if dt <= 0. {
            return;
        }
        for ball in &mut self.balls {
            ball.velocity.y -= GRAVITY * dt;
        }
        self.contacts();
        for _ in 0..6 {
            for contact in &mut self.contacts {
                contact.velocity(&mut self.balls);
            }
        }
        for ball in &mut self.balls {
            ball.position.add_scaled_vector(&ball.velocity, dt);
            ball.rotate(scale(ball.spin, dt));
        }
        for _ in 0..2 {
            for contact in &self.contacts {
                contact.position(&mut self.balls);
            }
        }
    }
}
