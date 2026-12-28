//! Port of `three.js/src/helpers/PlaneHelper.js`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::{LineBasicNodeMaterial, MeshBasicNodeMaterial};
use crate::math::{Color, Plane};
use crate::objects::{Line, Mesh};

/// `new PlaneHelper( plane, size = 1, hex = 0xffff00 )` — a `Line` tracing
/// the outline and one diagonal of a `size` × `size` square in the plane,
/// with a child `Mesh` filling the square at 20% opacity, both re-oriented
/// onto `plane` every `updateMatrixWorld()`.
///
/// The override is the node's
/// [`update_matrix_world_override`](crate::core::Object3D::update_matrix_world_override),
/// so the renderer's own traversal keeps the helper on the plane.
///
/// `toneMapped: false` on both materials has no counterpart, as for
/// [`GridHelper`](super::GridHelper).
pub struct PlaneHelper {
    /// The `Line` itself.
    pub node: ObjectRef,
    /// `PlaneHelper.plane`, read on every world-matrix update. Shared, as three
    /// shares the caller's `Plane`: clone the `Rc` to move it from elsewhere.
    pub plane: Rc<RefCell<Plane>>,
    /// `PlaneHelper.size`, read on every world-matrix update.
    pub size: Rc<Cell<f64>>,
}

impl PlaneHelper {
    /// `new PlaneHelper( plane, size, hex )`. Three's defaults are a size of
    /// 1 and `0xffff00`.
    pub fn new(plane: Plane, size: f64, color: Color) -> Self {
        #[rustfmt::skip]
        let positions = vec![
            1.0, -1.0, 0.0,  -1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,  1.0, 1.0, 0.0,
            -1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,  1.0, 1.0, 0.0,
        ];

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));

        // `new LineBasicMaterial( { color: color, toneMapped: false } )`.
        let node = Line::new(Rc::new(geometry), LineBasicNodeMaterial::line(color));
        node.borrow_mut().object_type = "PlaneHelper";

        #[rustfmt::skip]
        let positions2 = vec![
            1.0, 1.0, 0.0,  -1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,
            1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,
        ];

        let mut geometry2 = BufferGeometry::new();
        geometry2.set_attribute("position", BufferAttribute::new(positions2, 3));

        // `new MeshBasicMaterial( { color: color, opacity: 0.2, transparent:
        // true, depthWrite: false, toneMapped: false } )`.
        let material = MeshBasicNodeMaterial {
            color,
            opacity: 0.2,
            transparent: true,
            depth_write: false,
            ..MeshBasicNodeMaterial::new()
        };
        node.add(&Mesh::new(Rc::new(geometry2), material));

        let plane = Rc::new(RefCell::new(plane));
        let size = Rc::new(Cell::new(size));
        let (shared_plane, shared_size) = (Rc::clone(&plane), Rc::clone(&size));
        node.borrow_mut().update_matrix_world_override = Some(Rc::new(move |node, force| {
            let plane = *shared_plane.borrow();
            let half_size = 0.5 * shared_size.get();
            {
                let mut object = node.borrow_mut();
                object.position.set(0.0, 0.0, 0.0);
                object.scale.set(half_size, half_size, 1.0);
            }

            node.look_at(&plane.normal);

            node.borrow_mut().translate_z(-plane.constant);

            node.update_matrix_world_base(force);
        }));

        Self { node, plane, size }
    }

    /// `PlaneHelper.updateMatrixWorld( force )`, for a caller outside the
    /// scene's own traversal.
    pub fn update_matrix_world(&self, force: bool) {
        self.node.update_matrix_world(force);
    }
}
