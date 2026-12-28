//! Port of `three.js/examples/jsm/helpers/OctreeHelper.js`.

use std::rc::Rc;

use crate::addons::geometry_access::push_vector3;
use crate::addons::math::Octree;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::LineBasicNodeMaterial;
use crate::math::{Box3, Color, Vector3};
use crate::objects::{LineSegments, Payload};

/// `new OctreeHelper( octree, color )` — a `LineSegments` of the box of every
/// cell of an [`Octree`].
///
/// three.js holds the octree. Here [`update`](Self::update) takes it, so the
/// tree stays free to change. `toneMapped: false` has no counterpart, as for
/// [`GridHelper`](crate::helpers::GridHelper).
pub struct OctreeHelper {
    /// The `LineSegments` itself.
    pub node: ObjectRef,
}

impl OctreeHelper {
    /// `new OctreeHelper( octree, color )`. Three's default colour is
    /// `0xffff00`.
    pub fn new(octree: &Octree, color: Color) -> Self {
        let node = LineSegments::new(
            Rc::new(cells_geometry(octree)),
            LineBasicNodeMaterial::line(color),
        );
        node.borrow_mut().object_type = "OctreeHelper";
        Self { node }
    }

    /// `OctreeHelper.update()` — redraws the cells after `octree` was rebuilt.
    pub fn update(&self, octree: &Octree) {
        if let Payload::Line(line) = &mut self.node.borrow_mut().payload {
            line.geometry = Rc::new(cells_geometry(octree));
        }
    }
}

fn cells_geometry(octree: &Octree) -> BufferGeometry {
    let mut vertices = Vec::new();
    push_cells(octree.sub_trees(), &mut vertices);

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry
}

fn push_cells(tree: &[Octree], vertices: &mut Vec<f32>) {
    for cell in tree {
        if let Some(box3) = &cell.box3 {
            push_box(box3, vertices);
        }
        push_cells(cell.sub_trees(), vertices);
    }
}

fn push_box(Box3 { min, max }: &Box3, vertices: &mut Vec<f32>) {
    #[rustfmt::skip]
    const EDGES: [usize; 24] = [
        0, 1, 1, 2, 2, 3, 3, 0,
        4, 5, 5, 6, 6, 7, 7, 4,
        0, 4, 1, 5, 2, 6, 3, 7,
    ];
    let corners = [
        Vector3::new(max.x, max.y, max.z),
        Vector3::new(min.x, max.y, max.z),
        Vector3::new(min.x, min.y, max.z),
        Vector3::new(max.x, min.y, max.z),
        Vector3::new(max.x, max.y, min.z),
        Vector3::new(min.x, max.y, min.z),
        Vector3::new(min.x, min.y, min.z),
        Vector3::new(max.x, min.y, min.z),
    ];
    for corner in EDGES {
        push_vector3(vertices, &corners[corner]);
    }
}
