//! Port of `three.js/src/helpers/Box3Helper.js`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::LineBasicNodeMaterial;
use crate::math::{Box3, Color};
use crate::objects::LineSegments;

/// `new Box3Helper( box, color = 0xffff00 )` — a `LineSegments` of the
/// twelve edges of the cube from -1 to 1, placed and scaled onto `box` every
/// `updateMatrixWorld()`.
///
/// The override is the node's
/// [`update_matrix_world_override`](crate::core::Object3D::update_matrix_world_override),
/// so the renderer's own traversal keeps the helper on the box. An empty box
/// leaves the helper's matrices untouched.
///
/// `toneMapped: false` has no counterpart, as for
/// [`GridHelper`](super::GridHelper).
pub struct Box3Helper {
    /// The `LineSegments` itself.
    pub node: ObjectRef,
    /// `Box3Helper.box`, read on every world-matrix update. Shared, as three
    /// shares the caller's `Box3`: clone the `Rc` to move the box from elsewhere.
    pub box3: Rc<RefCell<Box3>>,
}

impl Box3Helper {
    /// `new Box3Helper( box, color )`. Three's default colour is `0xffff00`.
    pub fn new(box3: Box3, color: Color) -> Self {
        #[rustfmt::skip]
        let indices = [
            0, 1, 1, 2, 2, 3, 3, 0,
            4, 5, 5, 6, 6, 7, 7, 4,
            0, 4, 1, 5, 2, 6, 3, 7,
        ];

        #[rustfmt::skip]
        let positions = vec![
            1.0, 1.0, 1.0,  -1.0, 1.0, 1.0,  -1.0, -1.0, 1.0,  1.0, -1.0, 1.0,
            1.0, 1.0, -1.0,  -1.0, 1.0, -1.0,  -1.0, -1.0, -1.0,  1.0, -1.0, -1.0,
        ];

        let mut geometry = BufferGeometry::new();
        geometry.set_index(&indices);
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));
        // `this.geometry.computeBoundingSphere()`: the port computes bounds on
        // demand.

        // `new LineBasicMaterial( { color: color, toneMapped: false } )`.
        let node = LineSegments::new(Rc::new(geometry), LineBasicNodeMaterial::line(color));
        node.borrow_mut().object_type = "Box3Helper";

        let box3 = Rc::new(RefCell::new(box3));
        let shared = Rc::clone(&box3);
        node.borrow_mut().update_matrix_world_override = Some(Rc::new(move |node, force| {
            let bounds = *shared.borrow();

            if bounds.is_empty() {
                return;
            }

            {
                let mut object = node.borrow_mut();
                object.position = bounds.get_center();
                object.scale = bounds.get_size();
                object.scale.multiply_scalar(0.5);
            }

            node.update_matrix_world_base(force);
        }));

        Self { node, box3 }
    }

    /// `Box3Helper.updateMatrixWorld( force )`, for a caller outside the
    /// scene's own traversal.
    pub fn update_matrix_world(&self, force: bool) {
        self.node.update_matrix_world(force);
    }
}
