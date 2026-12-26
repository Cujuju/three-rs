//! Port of `GLTFCubicSplineInterpolant` and `GLTFCubicSplineQuaternionInterpolant`
//! from `three.js/examples/jsm/loaders/GLTFLoader.js`.
//!
//! Layout of keyframe output values for glTF `CUBICSPLINE` animations:
//! `[ inTangent_0, splineVertex_0, outTangent_0, inTangent_1, splineVertex_1, ... ]`,
//! where each entry has `value_size` scalars.

use crate::math::interpolant::{Interpolant, InterpolantData, Interpolation};
use crate::math::Quaternion;

/// glTF `CUBICSPLINE` Hermite interpolation (`GLTFCubicSplineInterpolant`).
#[derive(Clone, Copy, Debug, Default)]
pub struct GltfCubicSplineInterpolation;

/// `GLTFCubicSplineInterpolant`.
pub type GltfCubicSplineInterpolant = Interpolant<GltfCubicSplineInterpolation>;

/// `new GLTFCubicSplineInterpolant( parameterPositions, sampleValues, sampleSize, resultBuffer )`.
pub fn gltf_cubic_spline_interpolant(
    parameter_positions: Vec<f64>,
    sample_values: Vec<f64>,
    sample_size: usize,
    result_buffer: Option<Vec<f64>>,
) -> GltfCubicSplineInterpolant {
    Interpolant::new(
        parameter_positions,
        sample_values,
        sample_size,
        result_buffer,
        GltfCubicSplineInterpolation,
    )
}

impl Interpolation for GltfCubicSplineInterpolation {
    fn copy_sample_value(&mut self, data: &mut InterpolantData, index: usize) {
        let value_size = data.value_size;
        let offset = index * value_size * 3 + value_size;

        for i in 0..value_size {
            data.result_buffer[i] = data.sample_values[offset + i];
        }
    }

    fn interpolate(&mut self, data: &mut InterpolantData, i1: usize, t0: f64, t: f64, t1: f64) {
        let stride = data.value_size;
        let stride2 = stride * 2;
        let stride3 = stride * 3;

        let td = t1 - t0;

        let p = (t - t0) / td;
        let pp = p * p;
        let ppp = pp * p;

        let offset1 = i1 * stride3;
        let offset0 = offset1 - stride3;

        let s2 = -2.0 * ppp + 3.0 * pp;
        let s3 = ppp - pp;
        let s0 = 1.0 - s2;
        let s1 = s3 - pp + p;

        for i in 0..stride {
            let p0 = data.sample_values[offset0 + i + stride];
            let m0 = data.sample_values[offset0 + i + stride2] * td;
            let p1 = data.sample_values[offset1 + i + stride];
            let m1 = data.sample_values[offset1 + i] * td;

            data.result_buffer[i] = s0 * p0 + s1 * m0 + s2 * p1 + s3 * m1;
        }
    }
}

/// glTF `CUBICSPLINE` quaternion interpolation (`GLTFCubicSplineQuaternionInterpolant`).
#[derive(Clone, Copy, Debug, Default)]
pub struct GltfCubicSplineQuaternionInterpolation;

/// `GLTFCubicSplineQuaternionInterpolant`.
pub type GltfCubicSplineQuaternionInterpolant = Interpolant<GltfCubicSplineQuaternionInterpolation>;

/// `new GLTFCubicSplineQuaternionInterpolant( parameterPositions, sampleValues, sampleSize, resultBuffer )`.
pub fn gltf_cubic_spline_quaternion_interpolant(
    parameter_positions: Vec<f64>,
    sample_values: Vec<f64>,
    sample_size: usize,
    result_buffer: Option<Vec<f64>>,
) -> GltfCubicSplineQuaternionInterpolant {
    Interpolant::new(
        parameter_positions,
        sample_values,
        sample_size,
        result_buffer,
        GltfCubicSplineQuaternionInterpolation,
    )
}

impl Interpolation for GltfCubicSplineQuaternionInterpolation {
    fn copy_sample_value(&mut self, data: &mut InterpolantData, index: usize) {
        GltfCubicSplineInterpolation.copy_sample_value(data, index);
    }

    fn interpolate(&mut self, data: &mut InterpolantData, i1: usize, t0: f64, t: f64, t1: f64) {
        GltfCubicSplineInterpolation.interpolate(data, i1, t0, t, t1);

        let mut quaternion = Quaternion::default();
        quaternion.from_array(&data.result_buffer, 0);
        quaternion.normalize();
        data.result_buffer[..4].copy_from_slice(&quaternion.to_array());
    }
}
