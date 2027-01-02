//! Port of `three.js/examples/jsm/objects/GroundedSkybox.js`.

use std::rc::Rc;

use crate::core::ObjectRef;
use crate::geometries::sphere_geometry;
use crate::materials::MeshBasicNodeMaterial;
use crate::objects::Mesh;
use crate::textures::Texture;
use crate::Error;

/// `new GroundedSkybox( map, height, radius, resolution )` — a skybox whose
/// lower half is flattened into a floor, so objects can stand on it.
pub struct GroundedSkybox;

impl GroundedSkybox {
    /// The `resolution` three.js defaults to.
    pub const DEFAULT_RESOLUTION: usize = 128;

    /// `new GroundedSkybox( map, height, radius, resolution )`, as a `Mesh`.
    ///
    /// `map` is an equirectangular texture and `height` how far above the
    /// ground its camera was; larger magnifies the floor. Raise the mesh by
    /// `height` to put the floor at `y = 0`. `radius` must be large enough to
    /// hold the scene's camera.
    ///
    /// # Errors
    ///
    /// [`Error::Addon`] unless `height`, `radius` and `resolution` are
    /// positive.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`.
    pub fn new(
        map: Texture,
        height: f64,
        radius: f64,
        resolution: usize,
    ) -> Result<ObjectRef, Error> {
        if height <= 0.0 || radius <= 0.0 || resolution == 0 {
            return Err(Error::Addon {
                name: "GroundedSkybox",
                reason: "height, radius, and resolution must be positive.".into(),
            });
        }

        let mut geometry = sphere_geometry(radius, 2 * resolution, resolution);
        geometry.scale(1.0, 1.0, -1.0);

        if let Some(position) = geometry.get_attribute_mut("position") {
            // Below `y1` the sphere is projected onto the floor.
            let y1 = -height * 3.0 / 2.0;
            for i in 0..position.count() {
                let mut vertex = position.get_vector3(i);
                if vertex.y < 0.0 {
                    // Smooth out the transition from flat floor to sphere.
                    let f = if vertex.y < y1 {
                        -height / vertex.y
                    } else {
                        1.0 - vertex.y * vertex.y / (3.0 * y1 * y1)
                    };
                    vertex.multiply_scalar(f);
                    position.set_xyz(i, vertex.x, vertex.y, vertex.z);
                }
            }
        }

        let material = MeshBasicNodeMaterial {
            map: Some(map),
            depth_write: false,
            ..MeshBasicNodeMaterial::new()
        };
        Ok(Mesh::new(Rc::new(geometry), material))
    }
}
