//! `generateTransform()`: a model's local matrix from its FBX properties.
//! See the FBX SDK's "Computing transformation matrices".

use super::tree::{Node, Property};
use crate::error::Error;
use crate::math::math_utils::deg_to_rad;
use crate::math::{Euler, EulerOrder, Matrix4, Vector3};

/// What a model's order defaults to, and what pre and post rotations have.
pub(super) const DEFAULT_ORDER: EulerOrder = EulerOrder::ZYX;

/// `getEulerOrder( order )`: `None` for a number FBX does not define.
fn euler_order(property: &Property) -> Option<EulerOrder> {
    const SPHERIC_XYZ: f64 = 6.0;
    let order = property.number();
    if order == SPHERIC_XYZ {
        eprintln!("THREE.FBXLoader: unsupported Euler Order: Spherical XYZ. Animations and rotations may be incorrect.");
        return Some(DEFAULT_ORDER);
    }
    // three's orders are intrinsic, FBX's extrinsic: each is the reverse.
    let orders = [
        EulerOrder::ZYX,
        EulerOrder::YZX,
        EulerOrder::XZY,
        EulerOrder::ZXY,
        EulerOrder::YXZ,
        EulerOrder::XYZ,
    ];
    let index = if order.is_nan() { 0.0 } else { order };
    let found = orders.iter().enumerate().find(|(i, _)| *i as f64 == index);
    found.map(|(_, &order)| order)
}

/// `transformData`; what is absent does not take part.
#[derive(Clone, Debug, Default)]
pub(super) struct TransformData {
    pub inherit_type: f64,
    pub euler_order: Option<EulerOrder>,
    pub translation: Option<[f64; 3]>,
    pub pre_rotation: Option<[f64; 3]>,
    pub rotation: Option<[f64; 3]>,
    pub post_rotation: Option<[f64; 3]>,
    pub scale: Option<[f64; 3]>,
    pub scaling_offset: Option<[f64; 3]>,
    pub scaling_pivot: Option<[f64; 3]>,
    pub rotation_offset: Option<[f64; 3]>,
    pub rotation_pivot: Option<[f64; 3]>,
}

/// `node[ key ].value` of a vector, if the node has it.
pub(super) fn vector(node: &Node, key: &str) -> Result<Option<[f64; 3]>, Error> {
    node.property(key).map(Property::vector).transpose()
}

fn inherit_type(node: &Node) -> f64 {
    let kind = node.property("InheritType");
    kind.map_or(0.0, |kind| kind.parse_float().trunc())
}

impl TransformData {
    /// `getTransformData( model, modelNode )`.
    pub fn of_model(node: &Node) -> Result<Self, Error> {
        let order = node.property("RotationOrder");
        Ok(Self {
            inherit_type: inherit_type(node),
            euler_order: order.map_or(Some(DEFAULT_ORDER), euler_order),
            translation: vector(node, "Lcl_Translation")?,
            pre_rotation: vector(node, "PreRotation")?,
            rotation: vector(node, "Lcl_Rotation")?,
            post_rotation: vector(node, "PostRotation")?,
            scale: vector(node, "Lcl_Scaling")?,
            scaling_offset: vector(node, "ScalingOffset")?,
            scaling_pivot: vector(node, "ScalingPivot")?,
            rotation_offset: vector(node, "RotationOffset")?,
            rotation_pivot: vector(node, "RotationPivot")?,
        })
    }

    /// The transform a model gives its geometry and nothing below it.
    pub fn of_geometry(node: &Node) -> Result<Self, Error> {
        Ok(Self {
            inherit_type: inherit_type(node),
            euler_order: node.property("RotationOrder").and_then(euler_order),
            translation: vector(node, "GeometricTranslation")?,
            rotation: vector(node, "GeometricRotation")?,
            scale: vector(node, "GeometricScaling")?,
            ..Self::default()
        })
    }

    /// `generateTransform( transformData )`, under a parent's `matrix` and
    /// `matrixWorld`.
    pub fn matrix(&self, parent: Option<(Matrix4, Matrix4)>) -> Matrix4 {
        let translation = position(self.translation);
        let pre_rotation = rotation(self.pre_rotation, DEFAULT_ORDER);
        let own_rotation = rotation(self.rotation, self.euler_order.unwrap_or(DEFAULT_ORDER));
        let post_rotation = inverse(rotation(self.post_rotation, DEFAULT_ORDER));
        let mut scaling = Matrix4::identity();
        if let Some([x, y, z]) = self.scale {
            scaling.scale(&Vector3::new(x, y, z));
        }
        let scaling_offset = position(self.scaling_offset);
        let scaling_pivot = position(self.scaling_pivot);
        let rotation_offset = position(self.rotation_offset);
        let rotation_pivot = position(self.rotation_pivot);
        let identity = Matrix4::identity();
        let (parent_local, parent_global) = parent.unwrap_or((identity, identity));

        let local_rotation = product(&[pre_rotation, own_rotation, post_rotation]);
        let mut parent_rotation = identity;
        parent_rotation.extract_rotation(&parent_global);
        let parent_translation = position_of(&parent_global);
        // The parent's shear and scale, its rotation and translation undone.
        let parent_rotation_scale = product(&[inverse(parent_translation), parent_global]);
        let parent_scale = product(&[inverse(parent_rotation), parent_rotation_scale]);

        let global_rotation_scale = if self.inherit_type == 0.0 || self.inherit_type.is_nan() {
            product(&[parent_rotation, local_rotation, parent_scale, scaling])
        } else if self.inherit_type == 1.0 {
            product(&[parent_rotation, parent_scale, local_rotation, scaling])
        } else {
            let mut scale = Vector3::default();
            scale.set_from_matrix_scale(&parent_local);
            let mut local = identity;
            local.scale(&scale);
            let parent_scale = product(&[parent_scale, inverse(local)]);
            product(&[parent_rotation, local_rotation, parent_scale, scaling])
        };

        let transform = product(&[
            translation,
            rotation_offset,
            rotation_pivot,
            pre_rotation,
            own_rotation,
            post_rotation,
            inverse(rotation_pivot),
            scaling_offset,
            scaling_pivot,
            scaling,
            inverse(scaling_pivot),
        ]);
        let global = product(&[parent_global, position_of(&transform)]);
        let global = product(&[position_of(&global), global_rotation_scale]);
        product(&[inverse(parent_global), global])
    }
}

fn position(vector: Option<[f64; 3]>) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    if let Some([x, y, z]) = vector {
        matrix.set_position(x, y, z);
    }
    matrix
}

fn position_of(matrix: &Matrix4) -> Matrix4 {
    let mut position = Matrix4::identity();
    position.copy_position(matrix);
    position
}

/// Angles in degrees.
pub(super) fn euler(degrees: [f64; 3], order: EulerOrder) -> Euler {
    let [x, y, z] = degrees.map(deg_to_rad);
    Euler::new_with_order(x, y, z, order)
}

fn rotation(degrees: Option<[f64; 3]>, order: EulerOrder) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    if let Some(degrees) = degrees {
        matrix.make_rotation_from_euler(&euler(degrees, order));
    }
    matrix
}

fn inverse(mut matrix: Matrix4) -> Matrix4 {
    matrix.invert();
    matrix
}

/// The matrices multiplied left to right.
fn product(matrices: &[Matrix4]) -> Matrix4 {
    let mut product = matrices[0];
    for matrix in &matrices[1..] {
        product.multiply(matrix);
    }
    product
}
