//! Port of `three.js/examples/jsm/environments/DebugEnvironment.js`.

use std::rc::Rc;

use crate::geometries::box_geometry_default;
use crate::lights::PointLight;
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::Color;
use crate::objects::{Mesh, Scene};

/// `new DebugEnvironment()` — a white room with a red, a green and a blue
/// panel on three of its sides, for [`PmremGenerator::from_scene`]: a
/// reflection shows at a glance which way it faces.
///
/// The port returns the [`Scene`] itself, as
/// [`RoomEnvironment`](super::RoomEnvironment) does.
///
/// [`PmremGenerator::from_scene`]: crate::renderer::pmrem::PmremGenerator::from_scene
pub struct DebugEnvironment;

/// The panels: colour, position and scale.
const PANELS: [(u32, [f64; 3], [f64; 3]); 3] = [
    (0xff0000, [-5.0, 2.0, 0.0], [0.1, 1.0, 1.0]),
    (0x00ff00, [0.0, 5.0, 0.0], [1.0, 0.1, 1.0]),
    (0x0000ff, [2.0, 1.0, 5.0], [1.5, 2.0, 0.1]),
];

impl DebugEnvironment {
    /// `new DebugEnvironment()`.
    #[allow(clippy::new_ret_no_self)] // see the type's doc: the port returns the `Scene`
    pub fn new() -> Scene {
        let scene = Scene::new();

        let mut geometry = box_geometry_default();
        geometry.delete_attribute("uv");
        let geometry = Rc::new(geometry);

        let room_material = MeshBasicNodeMaterial {
            side: Side::Back,
            ..MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0)
        };
        let room = Mesh::new(geometry.clone(), room_material);
        room.borrow_mut().scale.set_scalar(10.0);
        scene.add(&room);

        scene.add(&PointLight::new(Color::from_hex(0xffffff), 50.0, 0.0));

        for (color, position, scale) in PANELS {
            let material = MeshBasicNodeMaterial {
                emissive: Color::from_hex(0xffffff),
                emissive_intensity: 10.0,
                ..MeshBasicNodeMaterial::lambert(Color::from_hex(color))
            };
            let panel = Mesh::new(geometry.clone(), material);
            {
                let mut panel = panel.borrow_mut();
                panel.position.from_array(&position, 0);
                panel.scale.from_array(&scale, 0);
            }
            scene.add(&panel);
        }

        scene
    }
}
