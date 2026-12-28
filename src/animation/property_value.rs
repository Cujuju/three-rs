//! What a `PropertyBinding` sees once `targetObject[ propertyName ]` has been
//! looked up: a number, an array or a math type with `fromArray` / `toArray`.

use crate::animation::text_id::{text_id, text_of};
use crate::lights::LightObject;
use crate::materials::{
    BlendEquation, BlendFactor, Blending, Combine, DepthFunc, NormalMapType, Side,
};
use crate::materials::{StencilFunc, StencilOp};
use crate::math::math_utils::clamp;
use crate::math::{
    Color, Euler, Matrix3, Matrix4, Quaternion, SphericalHarmonics3, Vector2, Vector3,
};
use crate::textures::{MinFilter, TextureFilter, Wrapping};

/// Components of the widest math type, `SphericalHarmonics3`.
const MAX_COMPONENTS: usize = 27;

/// A Rust enum standing in for a numeric `three.js/src/constants.js` constant.
pub(crate) trait Constant {
    /// The constant's number in three.js.
    fn code(&self) -> f64;
    /// Take the variant numbered `code`; any other number changes nothing.
    fn set_code(&mut self, code: f64);
}

macro_rules! constants {
    ($($ty:ident { $($variant:ident = $code:literal,)* })*) => {$(
        impl Constant for $ty {
            fn code(&self) -> f64 {
                match self { $(Self::$variant => f64::from($code),)* }
            }
            fn set_code(&mut self, code: f64) {
                $(if code == f64::from($code) { *self = Self::$variant; })*
            }
        }
    )*};
}

constants! {
    Combine { Multiply = 0, Mix = 1, Add = 2, }
    NormalMapType { TangentSpace = 0, ObjectSpace = 1, }
    Side { Front = 0, Back = 1, Double = 2, }
    Blending { No = 0, Normal = 1, Additive = 2, Subtractive = 3, Multiply = 4, Custom = 5, }
    BlendEquation { Add = 100, Subtract = 101, ReverseSubtract = 102, Min = 103, Max = 104, }
    BlendFactor {
        Zero = 200, One = 201, SrcColor = 202, OneMinusSrcColor = 203, SrcAlpha = 204,
        OneMinusSrcAlpha = 205, DstAlpha = 206, OneMinusDstAlpha = 207, DstColor = 208,
        OneMinusDstColor = 209, SrcAlphaSaturate = 210, ConstantColor = 211,
        OneMinusConstantColor = 212, ConstantAlpha = 213, OneMinusConstantAlpha = 214,
    }
    DepthFunc {
        Never = 0, Always = 1, Less = 2, LessEqual = 3, Equal = 4, GreaterEqual = 5,
        Greater = 6, NotEqual = 7,
    }
    StencilFunc {
        Never = 512, Less = 513, Equal = 514, LessEqual = 515, Greater = 516, NotEqual = 517,
        GreaterEqual = 518, Always = 519,
    }
    StencilOp {
        Zero = 0, Keep = 7680, Replace = 7681, Increment = 7682, Decrement = 7683,
        IncrementWrap = 34055, DecrementWrap = 34056, Invert = 5386,
    }
    Wrapping { Repeat = 1000, ClampToEdge = 1001, MirroredRepeat = 1002, }
    TextureFilter { Nearest = 1003, Linear = 1006, }
    MinFilter {
        Nearest = 1003, NearestMipmapNearest = 1004, NearestMipmapLinear = 1005,
        Linear = 1006, LinearMipmapNearest = 1007, LinearMipmapLinear = 1008,
    }
}

/// `targetObject[ propertyName ]`, borrowed from its owner.
pub(crate) enum PropertyValue<'a> {
    /// A number.
    Number(&'a mut f64),
    /// A number the port stores as an unsigned integer.
    Unsigned(&'a mut u32),
    /// A number the port stores as a texture anisotropy level.
    Level(&'a mut u16),
    /// A count or an index.
    Count(&'a mut usize),
    /// A boolean.
    Flag(&'a mut bool),
    /// A string, read and written as its id.
    Text(&'a mut String),
    /// A numeric constant.
    Constant(&'a mut dyn Constant),
    /// `light.power`, a getter and setter over `intensity`.
    Power(&'a mut LightObject),
    /// `MeshPhysicalMaterial.reflectivity`, a getter and setter over `ior`.
    Reflectivity(&'a mut f64),
    /// A `Vector2`.
    Vector2(&'a mut Vector2),
    /// A `Vector3`.
    Vector3(&'a mut Vector3),
    /// A `Quaternion`.
    Quaternion(&'a mut Quaternion),
    /// An `Euler`; its order is not animated.
    Euler(&'a mut Euler),
    /// A `Color`.
    Color(&'a mut Color),
    /// A `Matrix3`.
    Matrix3(&'a mut Matrix3),
    /// A `Matrix4`.
    Matrix4(&'a mut Matrix4),
    /// A `SphericalHarmonics3`.
    Harmonics(&'a mut SphericalHarmonics3),
    /// An array of numbers.
    Array(&'a mut [f64]),
}

impl PropertyValue<'_> {
    /// How many numbers the whole property takes.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Number(_)
            | Self::Unsigned(_)
            | Self::Level(_)
            | Self::Count(_)
            | Self::Flag(_)
            | Self::Text(_)
            | Self::Constant(_)
            | Self::Power(_)
            | Self::Reflectivity(_) => 1,
            Self::Vector2(_) => 2,
            Self::Vector3(_) | Self::Euler(_) | Self::Color(_) => 3,
            Self::Quaternion(_) => 4,
            Self::Matrix3(_) => 9,
            Self::Matrix4(_) => 16,
            Self::Harmonics(_) => MAX_COMPONENTS,
            Self::Array(values) => values.len(),
        }
    }

    /// Whether `material.needsUpdate` rebuilds a program when this property
    /// changes from `before` to `after`: `RenderObject.getMaterialCacheKey()`
    /// records whether a number is zero, and leaves math types out.
    pub(crate) fn changes_program(&self, before: f64, after: f64) -> bool {
        match self {
            Self::Flag(_) | Self::Constant(_) => before != after,
            _ if self.len() == 1 => (before == 0.0) != (after == 0.0),
            _ => false,
        }
    }

    /// `propertyIndex` as a position in the flat value: a component name on a
    /// math type, a number on an array.
    pub(crate) fn element(&self, property_index: &str) -> Option<usize> {
        let names: &[&str] = match self {
            Self::Vector2(_) => &["x", "y"],
            Self::Vector3(_) | Self::Euler(_) => &["x", "y", "z"],
            Self::Quaternion(_) => &["x", "y", "z", "w"],
            Self::Color(_) => &["r", "g", "b"],
            Self::Array(values) => {
                let index = property_index.parse().ok()?;
                return (index < values.len()).then_some(index);
            }
            _ => return None,
        };
        names.iter().position(|name| *name == property_index)
    }

    /// `_getValue_direct` / `_getValue_array` / `_getValue_toArray`.
    pub(crate) fn read(&self, out: &mut [f64]) {
        match self {
            Self::Number(value) => out[0] = **value,
            Self::Unsigned(value) => out[0] = f64::from(**value),
            Self::Level(value) => out[0] = f64::from(**value),
            Self::Count(value) => out[0] = **value as f64,
            Self::Flag(value) => out[0] = f64::from(u8::from(**value)),
            Self::Text(value) => out[0] = text_id(value),
            Self::Constant(value) => out[0] = value.code(),
            Self::Power(light) => out[0] = light.power(),
            Self::Reflectivity(ior) => {
                out[0] = clamp(2.5 * (**ior - 1.0) / (**ior + 1.0), 0.0, 1.0);
            }
            Self::Vector2(value) => out[..2].copy_from_slice(&value.to_array()),
            Self::Vector3(value) => out[..3].copy_from_slice(&value.to_array()),
            Self::Euler(value) => out[..3].copy_from_slice(&value.to_array()),
            Self::Color(value) => out[..3].copy_from_slice(&value.to_array()),
            Self::Quaternion(value) => out[..4].copy_from_slice(&value.to_array()),
            Self::Matrix3(value) => out[..9].copy_from_slice(&value.to_array()),
            Self::Matrix4(value) => out[..16].copy_from_slice(&value.to_array()),
            Self::Harmonics(value) => value.to_array_into(out, 0),
            Self::Array(values) => out[..values.len()].copy_from_slice(values),
        }
    }

    /// `_setValue_direct` / `_setValue_array` / `_setValue_fromArray`.
    pub(crate) fn write(&mut self, values: &[f64]) {
        match self {
            Self::Number(value) => **value = values[0],
            Self::Unsigned(value) => **value = values[0] as u32,
            Self::Level(value) => **value = values[0] as u16,
            Self::Count(value) => **value = values[0] as usize,
            Self::Flag(value) => **value = values[0] != 0.0,
            Self::Text(value) => {
                if let Some(text) = text_of(values[0]) {
                    text.as_ref().clone_into(value);
                }
            }
            Self::Constant(value) => value.set_code(values[0]),
            Self::Power(light) => light.set_power(values[0]),
            Self::Reflectivity(ior) => {
                **ior = (1.0 + 0.4 * values[0]) / (1.0 - 0.4 * values[0]);
            }
            Self::Vector2(value) => {
                value.from_array(values, 0);
            }
            Self::Vector3(value) => {
                value.from_array(values, 0);
            }
            Self::Euler(value) => {
                value.set(values[0], values[1], values[2]);
            }
            Self::Color(value) => {
                value.from_array(values, 0);
            }
            Self::Quaternion(value) => {
                value.from_array(values, 0);
            }
            Self::Matrix3(value) => {
                value.from_array(values, 0);
            }
            Self::Matrix4(value) => {
                value.from_array(values, 0);
            }
            Self::Harmonics(value) => {
                value.from_array(values, 0);
            }
            Self::Array(array) => {
                let len = array.len();
                array.copy_from_slice(&values[..len]);
            }
        }
    }

    /// `_getValue_arrayElement`.
    pub(crate) fn read_element(&self, element: usize) -> f64 {
        if let Self::Array(values) = self {
            return values[element];
        }
        let mut flat = [0.0; MAX_COMPONENTS];
        self.read(&mut flat);
        flat[element]
    }

    /// `_setValue_arrayElement`.
    pub(crate) fn write_element(&mut self, element: usize, value: f64) {
        if let Self::Array(values) = self {
            values[element] = value;
            return;
        }
        let mut flat = [0.0; MAX_COMPONENTS];
        self.read(&mut flat);
        flat[element] = value;
        self.write(&flat);
    }
}
