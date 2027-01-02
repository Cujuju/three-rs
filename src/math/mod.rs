//! Ports of `three.js/src/math`.

pub(crate) mod arc_trig;
mod box2;
mod box3;
mod color;
mod color_management;
mod color_style;
mod cylindrical;
mod euler;
mod frustum;
pub(crate) mod frustum_array;
pub(crate) mod interpolant;
pub(crate) mod interpolants;
mod line3;
pub mod math_utils;
mod matrix2;
mod matrix3;
mod matrix4;
mod plane;
mod quaternion;
mod ray;
mod sphere;
mod spherical;
mod spherical_harmonics3;
mod triangle;
mod vector2;
mod vector3;
mod vector4;

pub use box2::Box2;
pub use box3::Box3;
pub(crate) use color::srgb_to_linear;
pub use color::{Color, Hsl};
pub(crate) use color_management::Transfer;
pub use color_management::{
    linear_display_p3_to_xyz, linear_rec2020_to_xyz, linear_rec709_to_xyz,
    xyz_to_linear_display_p3, xyz_to_linear_rec2020, xyz_to_linear_rec709, ColorManagement,
    ColorSpace, D65_WHITE_POINT, P3_LUMINANCE_COEFFICIENTS, P3_PRIMARIES,
    REC2020_LUMINANCE_COEFFICIENTS, REC2020_PRIMARIES, REC709_LUMINANCE_COEFFICIENTS,
    REC709_PRIMARIES,
};
pub use cylindrical::Cylindrical;
pub use euler::{Euler, EulerOrder};
pub use frustum::Frustum;
pub use frustum_array::FrustumArray;
pub use interpolant::{Ending, Interpolant, InterpolantData, InterpolantSettings, Interpolation};
pub use interpolants::{
    bezier_interpolant, cubic_interpolant, discrete_interpolant, gltf_cubic_spline_interpolant,
    gltf_cubic_spline_quaternion_interpolant, linear_interpolant, quaternion_linear_interpolant,
    BezierHandles, BezierInterpolant, CubicInterpolant, DiscreteInterpolant,
    GltfCubicSplineInterpolant, GltfCubicSplineQuaternionInterpolant, LinearInterpolant,
    QuaternionLinearInterpolant,
};
pub use line3::Line3;
pub use math_utils::{DEG2RAD, RAD2DEG};
pub use matrix2::Matrix2;
pub use matrix3::Matrix3;
pub use matrix4::{CoordinateSystem, Matrix4};
pub use plane::Plane;
pub use quaternion::Quaternion;
pub use ray::Ray;
pub use sphere::Sphere;
pub use spherical::Spherical;
pub use spherical_harmonics3::SphericalHarmonics3;
pub use triangle::Triangle;
pub use vector2::Vector2;
pub(crate) use vector3::js_round;
pub use vector3::Vector3;
pub use vector4::Vector4;
