//! Port of `three.js/examples/jsm/environments/ColorEnvironment.js`.

use std::rc::Rc;

use crate::geometries::sphere_geometry;
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::Color;
use crate::objects::{Mesh, Scene};

/// `new ColorEnvironment( color )` — a scene of one uniform colour, for
/// [`PmremGenerator::from_scene`]. three.js defaults to white.
///
/// The port returns the [`Scene`] itself, as
/// [`RoomEnvironment`](super::RoomEnvironment) does.
///
/// [`PmremGenerator::from_scene`]: crate::renderer::pmrem::PmremGenerator::from_scene
pub struct ColorEnvironment;

impl ColorEnvironment {
    /// `new ColorEnvironment( color )`.
    #[allow(clippy::new_ret_no_self)] // see the type's doc: the port returns the `Scene`
    pub fn new(color: Color) -> Scene {
        let scene = Scene::new();
        scene.node.borrow_mut().name = "ColorEnvironment".into();

        let material = MeshBasicNodeMaterial {
            color,
            side: Side::Back,
            ..MeshBasicNodeMaterial::new()
        };
        scene.add(&Mesh::new(Rc::new(sphere_geometry(1.0, 16, 16)), material));

        scene
    }
}
