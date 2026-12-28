//! Ports of `VertexNormalsHelper.js` and `VertexTangentsHelper.js` from
//! `three.js/examples/jsm/helpers/`.

use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::LineBasicNodeMaterial;
use crate::math::{Color, Matrix3, Vector3};
use crate::objects::LineSegments;
use crate::Error;

/// Floats per line segment: two vertices of three components.
const SEGMENT_FLOATS: usize = 6;

/// `new VertexNormalsHelper( object, size = 1, color = 0xff0000 )` — a line
/// along the normal of every vertex of `object`, in world space.
///
/// Call [`update`](Self::update) after `object` moves or its geometry changes.
/// Morph targets and skinning are not applied. `toneMapped: false` has no
/// counterpart, as for [`GridHelper`](crate::helpers::GridHelper).
pub struct VertexNormalsHelper {
    /// The `LineSegments` itself.
    pub node: ObjectRef,
    /// `this.object`.
    pub object: ObjectRef,
    /// `this.size` — the length of the lines.
    pub size: f64,
}

impl VertexNormalsHelper {
    /// `VertexNormalsHelper.isVertexNormalsHelper`.
    pub const IS_VERTEX_NORMALS_HELPER: bool = true;

    /// `new VertexNormalsHelper( object, size, color )`.
    ///
    /// # Errors
    ///
    /// [`Error::Addon`] when `object`'s geometry has no `normal` attribute.
    pub fn new(object: &ObjectRef, size: f64, color: Color) -> Result<Self, Error> {
        let node = new_lines("VertexNormalsHelper", object, "normal", color)?;
        let helper = Self {
            node,
            object: object.clone(),
            size,
        };
        helper.update();
        Ok(helper)
    }

    /// `update()` — updates `object`'s world matrices and redraws the lines.
    /// Vertices added since the helper was made are ignored.
    pub fn update(&self) {
        self.object.update_matrix_world(true);
        let matrix_world = self.object.borrow().matrix_world;
        let mut normal_matrix = Matrix3::default();
        normal_matrix.get_normal_matrix(&matrix_world);

        write_lines(&self.node, &self.object, "normal", self.size, |normal| {
            normal.apply_matrix3(&normal_matrix).normalize();
        });
    }
}

/// `new VertexTangentsHelper( object, size = 1, color = 0x00ffff )` — a line
/// along the tangent of every vertex of `object`, in world space.
///
/// Updated as [`VertexNormalsHelper`] is.
pub struct VertexTangentsHelper {
    /// The `LineSegments` itself.
    pub node: ObjectRef,
    /// `this.object`.
    pub object: ObjectRef,
    /// `this.size` — the length of the lines.
    pub size: f64,
}

impl VertexTangentsHelper {
    /// `new VertexTangentsHelper( object, size, color )`.
    ///
    /// # Errors
    ///
    /// [`Error::Addon`] when `object`'s geometry has no `tangent` attribute.
    pub fn new(object: &ObjectRef, size: f64, color: Color) -> Result<Self, Error> {
        let node = new_lines("VertexTangentsHelper", object, "tangent", color)?;
        let helper = Self {
            node,
            object: object.clone(),
            size,
        };
        helper.update();
        Ok(helper)
    }

    /// `update()` — updates `object`'s world matrices and redraws the lines.
    /// Vertices added since the helper was made are ignored.
    pub fn update(&self) {
        self.object.update_matrix_world(true);
        let matrix_world = self.object.borrow().matrix_world;

        write_lines(&self.node, &self.object, "tangent", self.size, |tangent| {
            tangent.transform_direction(&matrix_world);
        });
    }
}

/// The helpers' constructor: one segment per `attribute` entry of `object`.
fn new_lines(
    name: &'static str,
    object: &ObjectRef,
    attribute: &str,
    color: Color,
) -> Result<ObjectRef, Error> {
    let count = object
        .borrow()
        .geometry()
        .and_then(|geometry| geometry.get_attribute(attribute))
        .map(BufferAttribute::count)
        .ok_or_else(|| Error::Addon {
            name,
            reason: format!("the object's geometry has no {attribute} attribute."),
        })?;

    let mut geometry = BufferGeometry::new();
    let positions = vec![0.0; count * SEGMENT_FLOATS];
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));

    let node = LineSegments::new(Rc::new(geometry), LineBasicNodeMaterial::line(color));
    {
        let mut object = node.borrow_mut();
        object.object_type = name;
        object.matrix_auto_update = false;
    }
    Ok(node)
}

/// The helpers' `update()`: from each vertex in world space, `size` along its
/// `attribute`, which `to_world` turns into a world-space unit vector.
fn write_lines(
    lines: &ObjectRef,
    object: &ObjectRef,
    attribute: &str,
    size: f64,
    to_world: impl Fn(&mut Vector3),
) {
    let object = object.borrow();
    let lines = lines.borrow();
    let source = object.geometry();
    let (Some(positions), Some(directions), Some(target)) = (
        source.and_then(|geometry| geometry.position()),
        source.and_then(|geometry| geometry.get_attribute(attribute)),
        lines.geometry().and_then(|geometry| geometry.position()),
    ) else {
        return;
    };

    // For simplicity, ignore the index and groups, and draw every vertex.
    let count = positions.count().min(directions.count());
    for (i, segment) in target
        .array_mut()
        .as_chunks_mut::<SEGMENT_FLOATS>()
        .0
        .iter_mut()
        .take(count)
        .enumerate()
    {
        let mut start = positions.get_vector3(i);
        start.apply_matrix4(&object.matrix_world);
        let mut end = directions.get_vector3(i);
        to_world(&mut end);
        end.multiply_scalar(size).add(&start);

        let values = start.to_array().into_iter().chain(end.to_array());
        for (float, value) in segment.iter_mut().zip(values) {
            *float = value as f32;
        }
    }
    target.set_needs_update();
}
