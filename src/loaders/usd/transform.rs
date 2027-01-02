//! `applyTransform()`: a prim's `xformOp`s.

use super::stage::Attributes;
use super::value::{at, Fields, Value};
use crate::core::ObjectRef;
use crate::loaders::collada::set_matrix;
use crate::math::{Euler, EulerOrder, Matrix4, Quaternion};

const INVERSE: &str = "!invert!";
pub(super) const MATRIX_VALUES: usize = 16;

/// Three's `degrees * Math.PI / 180`, which its `degToRad()` rounds otherwise.
pub(super) fn radians(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

/// The first values of an array; NaN for those it does not have.
pub(super) fn components<const N: usize>(value: &Value) -> [f64; N] {
    let values = value.numbers().unwrap_or_default();
    std::array::from_fn(|i| at(&values, i as f64))
}

/// A value of so many numbers.
pub(super) fn sized<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let values = value.numbers()?;
    <[f64; N]>::try_from(&*values).ok()
}

/// A matrix whose vectors are rows, so that its rows are three's columns.
pub(super) fn matrix4(values: &[f64; MATRIX_VALUES]) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix.from_array(values, 0);
    matrix
}

/// The turn of a `rotateXYZ`, or of another order of axes, given its angles in
/// degrees. Three's orders are the other way around.
pub(super) fn euler(order: EulerOrder, angles: [f64; 3]) -> Euler {
    let [x, y, z] = angles.map(radians);
    Euler::new_with_order(x, y, z, order)
}

/// The order of an op that turns around all the axes.
fn rotation_order(op: &str) -> Option<EulerOrder> {
    Some(match op.strip_prefix("xformOp:rotate")? {
        "XYZ" => EulerOrder::ZYX,
        "XZY" => EulerOrder::YZX,
        "YXZ" => EulerOrder::ZXY,
        "YZX" => EulerOrder::XZY,
        "ZXY" => EulerOrder::YXZ,
        "ZYX" => EulerOrder::XYZ,
        _ => return None,
    })
}

/// The scale of each axis: an array's, or a number for all of them.
fn scale(value: &Value) -> [f64; 3] {
    match value {
        Value::Numbers(_) | Value::List(_) => components(value),
        _ => [value.number(); 3],
    }
}

struct Transform<'a> {
    fields: &'a Fields,
    attributes: &'a Attributes,
}

impl Transform<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.attributes.get(name).or_else(|| self.fields.get(name))
    }

    /// The value, if JavaScript takes it for true.
    fn truthy(&self, name: &str) -> Option<&Value> {
        self.get(name).filter(|value| value.is_truthy())
    }

    /// The matrix of an op; `None` for one without a value, or not known.
    fn matrix(&self, op: &str) -> Option<Matrix4> {
        let mut matrix = Matrix4::identity();
        match op {
            "xformOp:transform" => {
                let values: [f64; MATRIX_VALUES] = sized(self.truthy(op)?)?;
                matrix = matrix4(&values);
            }
            "xformOp:translate" | "xformOp:translate:pivot" => {
                let [x, y, z] = components(self.truthy(op)?);
                matrix.make_translation(x, y, z);
            }
            "xformOp:scale" => {
                let [x, y, z] = scale(self.truthy(op)?);
                matrix.make_scale(x, y, z);
            }
            "xformOp:rotateX" => {
                matrix.make_rotation_x(radians(self.get(op)?.number()));
            }
            "xformOp:rotateY" => {
                matrix.make_rotation_y(radians(self.get(op)?.number()));
            }
            "xformOp:rotateZ" => {
                matrix.make_rotation_z(radians(self.get(op)?.number()));
            }
            "xformOp:orient" => {
                let [x, y, z, w] = sized(self.truthy(op)?)?;
                matrix.make_rotation_from_quaternion(&Quaternion::new(x, y, z, w));
            }
            _ => {
                let order = rotation_order(op)?;
                let angles = components(self.truthy(op)?);
                matrix.make_rotation_from_euler(&euler(order, angles));
            }
        }
        Some(matrix)
    }

    /// The ops in their order.
    fn apply_order(&self, object: &ObjectRef, order: &[&str]) {
        let mut matrix = Matrix4::identity();
        let mut scales = None;
        for op in order {
            let inverse = op.strip_prefix(INVERSE);
            let name = inverse.unwrap_or(op);
            let Some(mut step) = self.matrix(name) else {
                continue;
            };
            if name == "xformOp:scale" {
                scales = self.get(name).map(scale);
            }
            if inverse.is_some() {
                step.invert();
            }
            matrix.multiply(&step);
        }
        set_matrix(object, &matrix);
        // `decompose()` turns two of three negative scales into a rotation.
        if let Some([x, y, z]) = scales.filter(|scales| scales.iter().all(|&s| s < 0.0)) {
            let object = &mut *object.borrow_mut();
            object.scale.set(x, y, z);
            let Quaternion { x, y, z, w } = object.quaternion;
            object.quaternion.set(x, -y, z, -w);
            object.sync_rotation_from_quaternion();
        }
    }

    /// Those there are, when no order is given.
    fn apply_each(&self, object: &ObjectRef) {
        let object = &mut *object.borrow_mut();
        if let Some(translation) = self.truthy("xformOp:translate") {
            let [x, y, z] = components(translation);
            object.position.set(x, y, z);
        }
        if let Some(value) = self.truthy("xformOp:scale") {
            let [x, y, z] = scale(value);
            object.scale.set(x, y, z);
        }
        if let Some(angles) = self.truthy("xformOp:rotateXYZ") {
            // Not in the order the ops have, as in three.
            let [x, y, z] = components(angles).map(radians);
            object.set_rotation(x, y, z);
        }
        let orientation = self.truthy("xformOp:orient").and_then(sized);
        if let Some([x, y, z, w]) = orientation {
            object.quaternion.set(x, y, z, w);
            object.sync_rotation_from_quaternion();
        }
        if let Some(pivot) = self.truthy("xformOp:translate:pivot") {
            let [x, y, z] = components(pivot);
            // `position + pivot - M * pivot`, as `updateMatrix()` has it.
            let mut matrix = Matrix4::identity();
            matrix.compose(&Default::default(), &object.quaternion, &object.scale);
            let e = &matrix.elements;
            let moved = |i: usize| e[i] * x + e[i + 4] * y + e[i + 8] * z;
            object.position.x += x - moved(0);
            object.position.y += y - moved(1);
            object.position.z += z - moved(2);
        }
    }
}

/// `applyTransform( obj, fields, attrs )`.
pub(super) fn apply(object: &ObjectRef, fields: &Fields, attributes: &Attributes) {
    let transform = Transform { fields, attributes };
    let order = transform.get("xformOpOrder").map(Value::strings);
    match order.filter(|order| !order.is_empty()) {
        Some(order) => transform.apply_order(object, &order),
        None => transform.apply_each(object),
    }
}
