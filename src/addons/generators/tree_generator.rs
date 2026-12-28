//! Port of `three.js/examples/jsm/generators/TreeGenerator.js`.
//!
//! The arithmetic is `f64`, like JavaScript's, and only the finished vertices
//! are `f32`, like its `Float32Array`s.

use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use super::create_random;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::MeshStandardNodeMaterial;
use crate::math::math_utils::SeededRandom;
use crate::math::{Color, Vector3};
use crate::nodes::materialx::mx_fractal_noise_float;
use crate::nodes::tsl::{color, float, position_local, vec3};
use crate::nodes::NodeRef;
use crate::objects::Mesh;

const UP: Vector3 = Vector3 {
    x: 0.0,
    y: 1.0,
    z: 0.0,
};

/// `TreeGenerator.defaults`.
///
/// Three sets these one by one through `setSeed()`, `setLevels()` and so on;
/// here they are fields. The per-level lists repeat their last entry for every
/// deeper level.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeGeneratorParameters {
    /// The tree's random stream; 0 reads as 1.
    pub seed: u32,
    /// Recursion depth: trunk, branch, twig, sub-twig.
    pub levels: usize,
    /// Sub-branches of each branch, per level.
    pub children: Vec<usize>,
    /// Degrees a child tilts off its parent's axis, per level.
    pub branch_angle: Vec<f64>,
    /// Degrees of random jitter on the branch angle.
    pub angle_variance: f64,
    /// Child length over parent length.
    pub length_ratio: f64,
    /// Fractional variation in child length.
    pub length_variance: f64,
    /// How much shorter children get toward the tip of their parent.
    pub branch_length_falloff: f64,
    /// Trunk length in world units, which sets the tree's height.
    pub trunk_length: f64,
    /// Base radius of the trunk.
    pub trunk_radius: f64,
    /// A branch thins to `1 - taper` of its base radius along its length.
    pub taper: f64,
    /// Below 1 keeps the bole full before it tapers; 1 is a straight cone.
    pub taper_curve: f64,
    /// How much the trunk swells at the very base.
    pub root_flare: f64,
    /// Fraction of the trunk over which the flare acts.
    pub flare_frac: f64,
    /// Da Vinci's pipe model: a child's base radius is its parent's times
    /// `( 1 / children )^( 1 / radius_exponent )`.
    pub radius_exponent: f64,
    /// The thinnest a twig's base gets.
    pub min_radius: f64,
    /// Branches shorter than this grow no children.
    pub min_length: f64,
    /// Gravity's sag per branch; the trunk stays upright.
    pub droop: f64,
    /// Phototropism: 0 leaves a bare spread cone, 1 points every child up.
    pub up_pull: f64,
    /// Random wobble of each tube segment, per level.
    pub gnarl: Vec<f64>,
    /// Ring vertices around the trunk; one fewer per level, and at least 3.
    pub radial_segments: usize,
    /// World units per tube segment.
    pub section_length: f64,
    /// Fraction up a sub-branch before its children appear.
    pub child_start: f64,
    /// Fraction of the trunk kept bare below the crown.
    pub trunk_clear: f64,
}

impl Default for TreeGeneratorParameters {
    fn default() -> Self {
        Self {
            seed: 1,
            levels: 4,
            children: vec![3, 12, 8],
            branch_angle: vec![38.0, 50.0, 58.0],
            angle_variance: 14.0,
            length_ratio: 0.62,
            length_variance: 0.0,
            branch_length_falloff: 0.0,
            trunk_length: 9.0,
            trunk_radius: 0.42,
            taper: 0.55,
            taper_curve: 0.7,
            root_flare: 0.6,
            flare_frac: 0.18,
            radius_exponent: 2.3,
            min_radius: 0.05,
            min_length: 0.6,
            droop: 0.05,
            up_pull: 0.3,
            gnarl: vec![0.05, 0.16, 0.26, 0.32],
            radial_segments: 6,
            section_length: 1.3,
            child_start: 0.12,
            trunk_clear: 0.25,
        }
    }
}

/// Grows a tree's trunk, branches and twigs as tapered tubes, in one indexed
/// geometry of positions and normals. There are no leaves.
///
/// The same parameters grow the same tree. Each [`build`](Self::build) returns
/// a mesh of its own, so one generator can grow a varied stand:
///
/// ```no_run
/// # use three_rs::addons::generators::*;
/// let mut generator = TreeGenerator::new(None);
/// let oak = generator.build();
/// generator.parameters.seed = 2;
/// generator.parameters.levels = 5;
/// let pine = generator.build();
/// ```
#[derive(Default)]
pub struct TreeGenerator {
    /// The material of every tree; `None` is [`create_tree_material`]'s.
    pub material: Option<MeshStandardNodeMaterial>,
    /// Read by the next [`build`](Self::build).
    pub parameters: TreeGeneratorParameters,
}

impl TreeGenerator {
    /// `new TreeGenerator( material )`.
    pub fn new(material: Option<MeshStandardNodeMaterial>) -> Self {
        Self {
            material,
            parameters: TreeGeneratorParameters::default(),
        }
    }

    /// `generator.build()`: a mesh named `Tree`.
    pub fn build(&self) -> ObjectRef {
        let material = self
            .material
            .clone()
            .unwrap_or_else(|| create_tree_material(None, None));
        let mesh = Mesh::new(Rc::new(self.build_geometry()), material);
        mesh.borrow_mut().name = "Tree".into();
        mesh
    }

    /// The geometry [`build`](Self::build) puts in its mesh, for a page that
    /// instances it: `generator.build().geometry`.
    pub fn build_geometry(&self) -> BufferGeometry {
        let p = &self.parameters;
        let mut tubes = Vec::new();
        grow_branch(
            &mut tubes,
            Branch {
                base: Vector3::ZERO,
                direction: UP,
                length: p.trunk_length,
                radius: p.trunk_radius,
                level: 0,
            },
            p,
            &mut create_random(p.seed),
        );
        create_geometry(&tubes)
    }
}

/// `growBranch()`'s arguments: where a branch starts and how it sets out.
struct Branch {
    base: Vector3,
    direction: Vector3,
    length: f64,
    radius: f64,
    level: usize,
}

/// A cross-section of a tube, or a point between two of them.
#[derive(Clone, Copy)]
struct Ring {
    position: Vector3,
    tangent: Vector3,
    normal: Vector3,
    radius: f64,
}

struct Tube {
    rings: Vec<Ring>,
    radial: usize,
}

/// The entry of a per-level list, whose last one serves every deeper level.
fn at_level<T: Copy>(list: &[T], level: usize) -> T {
    list[level.min(list.len() - 1)]
}

/// `growBranch( tubes, base, dir, length, baseRadius, level, p, random )`: one
/// branch as a gently curved, tapered tube, and then its children.
///
/// The frame is carried from ring to ring by the rotation that bends the
/// tangent, so the tube never twists.
fn grow_branch(
    tubes: &mut Vec<Tube>,
    branch: Branch,
    p: &TreeGeneratorParameters,
    random: &mut SeededRandom,
) {
    let Branch {
        base,
        direction,
        length,
        radius: base_radius,
        level,
    } = branch;
    let sections = (length / p.section_length).round().clamp(3.0, 24.0);
    let radial = p.radial_segments.saturating_sub(level).max(3);
    let step = length / sections;
    let gnarl = at_level(&p.gnarl, level);
    let start = if level == 0 {
        p.trunk_clear
    } else {
        p.child_start
    };

    let mut tangent = direction.normalized();
    let mut normal = perpendicular(&tangent);
    let mut position = base;
    let mut rings = Vec::with_capacity(sections as usize + 1);
    for s in 0..=sections as usize {
        let t = s as f64 / sections;
        let mut radius = base_radius * ((1.0 - p.taper) + p.taper * (1.0 - t).powf(p.taper_curve));
        if level == 0 && p.root_flare > 0.0 {
            // A sharp knee, confined to the base.
            let flare = ((p.flare_frac - t) / p.flare_frac).max(0.0);
            radius *= 1.0 + p.root_flare * flare * flare * flare;
        }
        rings.push(Ring {
            position,
            tangent,
            normal,
            radius,
        });

        if s < sections as usize {
            let mut next = tangent;
            next.x += (random.draw() * 2.0 - 1.0) * gnarl;
            next.y += (random.draw() * 2.0 - 1.0) * gnarl;
            next.z += (random.draw() * 2.0 - 1.0) * gnarl;
            if level > 0 {
                next.y -= p.droop * step;
            }
            next.normalize();
            transport(&tangent, &next, &mut normal);
            position.add_scaled_vector(&next, step);
            tangent = next;
        }
    }

    if level + 1 < p.levels && length >= p.min_length {
        let n = at_level(&p.children, level);
        let angle = at_level(&p.branch_angle, level);
        let pipe_drop = (1.0 / n as f64).powf(1.0 / p.radius_exponent);
        // The golden angle, so that siblings never line up.
        let golden_angle = PI * (3.0 - 5.0_f64.sqrt());

        // The tube goes in before its children's.
        let parent = tubes.len();
        tubes.push(Tube { rings, radial });
        for i in 0..n {
            let i = i as f64;
            let t = start + (i + 0.5 + (random.draw() - 0.5) * 0.6) / n as f64 * (1.0 - start);
            let ring = ring_at(&tubes[parent].rings, t);
            let tilt = (angle + (random.draw() * 2.0 - 1.0) * p.angle_variance) * (PI / 180.0);
            let roll = i * golden_angle + (random.draw() * 2.0 - 1.0) * 0.4;

            // Tilted first, then rolled about the parent, then pulled up. The
            // other way round half the children would aim down.
            let mut direction = ring.tangent;
            direction
                .apply_axis_angle(&ring.normal, tilt)
                .apply_axis_angle(&ring.tangent, roll);
            if p.up_pull > 0.0 {
                direction.lerp(&UP, p.up_pull).normalize();
            }

            let radius = (base_radius * pipe_drop).min(ring.radius).max(p.min_radius);
            let mut child_length = length * p.length_ratio * (1.0 - p.branch_length_falloff * t);
            if p.length_variance > 0.0 {
                child_length *= 1.0 + (random.draw() * 2.0 - 1.0) * p.length_variance;
            }
            grow_branch(
                tubes,
                Branch {
                    base: ring.position,
                    direction,
                    length: child_length,
                    radius,
                    level: level + 1,
                },
                p,
                random,
            );
        }
    } else {
        tubes.push(Tube { rings, radial });
    }
}

/// `perpendicular( v )`: a unit vector at right angles to `v`, from whichever
/// of x and y is less aligned with it.
fn perpendicular(v: &Vector3) -> Vector3 {
    let axis = if v.x.abs() < 0.9 {
        Vector3::new(1.0, 0.0, 0.0)
    } else {
        UP
    };
    v.crossed(&axis).normalized()
}

/// `transport( t0, t1, n )`: turns `n` as `t0` turns onto `t1`.
fn transport(t0: &Vector3, t1: &Vector3, n: &mut Vector3) {
    let mut axis = t0.crossed(t1);
    let sin = axis.length();
    if sin < 1e-6 {
        return;
    }
    axis.divide_scalar(sin);
    n.apply_axis_angle(&axis, sin.atan2(t0.dot(t1)));
}

/// `ringAt( rings, t )`: the branch's frame at fraction `t` of its length.
fn ring_at(rings: &[Ring], t: f64) -> Ring {
    let f = t.clamp(0.0, 0.999) * (rings.len() - 1) as f64;
    let i = f.floor() as usize;
    let fraction = f - f.floor();
    let (mut ring, next) = (rings[i], &rings[i + 1]);
    ring.position.lerp(&next.position, fraction);
    ring.tangent.lerp(&next.tangent, fraction).normalize();
    ring.normal.lerp(&next.normal, fraction).normalize();
    ring.radius += (next.radius - ring.radius) * fraction;
    ring
}

/// `createGeometry( tubes )`: every ring's vertices once, and indexed
/// triangles between adjacent rings.
fn create_geometry(tubes: &[Tube]) -> BufferGeometry {
    let vertices: usize = tubes.iter().map(|t| t.rings.len() * t.radial).sum();
    let mut positions = Vec::with_capacity(vertices * 3);
    let mut normals = Vec::with_capacity(vertices * 3);
    let mut indices = Vec::new();
    for Tube { rings, radial } in tubes {
        let first = (positions.len() / 3) as u32;
        for ring in rings {
            let binormal = ring.tangent.crossed(&ring.normal);
            for j in 0..*radial {
                let (s, c) = (j as f64 / *radial as f64 * TAU).sin_cos();
                let n = [
                    c * ring.normal.x + s * binormal.x,
                    c * ring.normal.y + s * binormal.y,
                    c * ring.normal.z + s * binormal.z,
                ];
                let position = ring.position.to_array();
                positions.extend((0..3).map(|k| (position[k] + n[k] * ring.radius) as f32));
                normals.extend(n.map(|n| n as f32));
            }
        }
        let radial = *radial as u32;
        for r in 0..rings.len() as u32 - 1 {
            let a = first + r * radial;
            let b = a + radial;
            for j in 0..radial {
                // The seam wraps to the ring's first vertex.
                let next = (j + 1) % radial;
                indices.extend([a + j, b + next, b + j, a + j, a + next, b + next]);
            }
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_index(&indices);
    geometry
}

/// `createTreeMaterial( { barkColor, barkScale } )`: bark with a faint grain,
/// stretched along the trunk. The defaults are a brown, `color( 0x4b3a2b )`,
/// and `( 2.5, 0.4, 2.5 )`.
pub fn create_tree_material(
    bark_color: Option<NodeRef>,
    bark_scale: Option<Vector3>,
) -> MeshStandardNodeMaterial {
    let bark_color = bark_color.unwrap_or_else(|| color(0x4b3a2b));
    let scale = bark_scale.unwrap_or(Vector3::new(2.5, 0.4, 2.5));

    let mut material = MeshStandardNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
    let grain = mx_fractal_noise_float(
        position_local().mul(vec3(scale.x, scale.y, scale.z)),
        3,
        2.0,
        0.5,
        1.0,
    )
    .mul(0.18);
    material.color_node = Some(bark_color.mul(grain.add(0.9)));
    material.roughness_node = Some(float(0.95));
    material.metalness_node = Some(float(0.0));
    material
}
