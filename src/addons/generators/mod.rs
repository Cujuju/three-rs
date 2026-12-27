//! Ports of `three.js/examples/jsm/generators/`: procedural geometry with the
//! node material that shades it.

mod forest_generator;
mod terrain_generator;
mod tree_generator;

pub use forest_generator::{
    create_forest_material, ForestGenerator, ForestGeneratorParameters, ForestTerrain,
};
pub use terrain_generator::{TerrainGenerator, TerrainGeneratorParameters};
pub use tree_generator::{create_tree_material, TreeGenerator, TreeGeneratorParameters};

use crate::math::math_utils::SeededRandom;
use crate::nodes::tsl::{dpdx, dpdy, normal_view, position_view, sign};
use crate::nodes::NodeRef;

/// `createRandom( seed )`, which every generator carries its own copy of: the
/// `MathUtils.seededRandom` stream, with a zero seed read as 1.
fn create_random(seed: u32) -> SeededRandom {
    SeededRandom::new(if seed == 0 { 1 } else { seed })
}

/// `bumpNormal( height, strength )`: Mikkelsen's surface-gradient bump from the
/// height's own screen-space derivatives, as a view-space normal. The forest's
/// copy takes no strength, which is `None` here.
fn bump_normal(height: NodeRef, strength: Option<NodeRef>) -> NodeRef {
    let dp_dx = dpdx(position_view());
    let dp_dy = dpdy(position_view());
    let r1 = dp_dy.cross(normal_view());
    let r2 = normal_view().cross(&dp_dx);
    let det = dp_dx.dot(&r1);
    let grad = sign(&det).mul(dpdx(&height).mul(r1).add(dpdy(&height).mul(r2)));
    let grad = match strength {
        Some(strength) => grad.mul(strength),
        None => grad,
    };
    det.abs().mul(normal_view()).sub(grad).normalize()
}
