//! Port of `three.js/examples/jsm/csm/CSMFrustum.js`.

use crate::math::{Matrix4, Vector3};

/// `CSMFrustum.vertices`: the corners of the two end planes, each in the
/// order
///
/// ```text
/// 3 --- 0
/// |     |
/// 2 --- 1
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct CsmFrustumVertices {
    /// `vertices.near`.
    pub near: [Vector3; 4],
    /// `vertices.far`.
    pub far: [Vector3; 4],
}

/// `class CSMFrustum` — a view frustum by its eight corners, which can be
/// split along its depth.
///
/// Three's constructor data also picks WebGL's clip-space depth range. The
/// port's cameras have WebGPU's `[ 0, 1 ]` only.
#[derive(Clone, Copy, Debug, Default)]
pub struct CsmFrustum {
    /// `this.vertices`.
    pub vertices: CsmFrustumVertices,
    /// `data.reversedDepth`: the projection has a reversed depth, so `zNear`
    /// is 1 and `zFar` 0.
    pub reversed_depth: bool,
}

impl CsmFrustum {
    /// `setFromProjectionMatrix( projectionMatrix, maxFar )`: the camera's
    /// frustum in view space, its far plane brought in to `max_far`.
    pub fn set_from_projection_matrix(&mut self, projection_matrix: &Matrix4, max_far: f64) {
        let (z_near, z_far) = if self.reversed_depth {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        let is_orthographic = projection_matrix.elements[2 * 4 + 3] == 0.0;
        let mut inverse = *projection_matrix;
        inverse.invert();

        // clip space spans from [-1, 1]
        let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];
        for (i, (x, y)) in corners.into_iter().enumerate() {
            let near = &mut self.vertices.near[i];
            near.set(x, y, z_near);
            near.apply_matrix4(&inverse);

            let far = &mut self.vertices.far[i];
            far.set(x, y, z_far);
            far.apply_matrix4(&inverse);
            let scale = (max_far / far.z.abs()).min(1.0);
            if is_orthographic {
                far.z *= scale;
            } else {
                far.multiply_scalar(scale);
            }
        }
    }

    /// `split( breaks, target )`: one frustum per break, each ending at that
    /// fraction of the far distance and starting where the last one ended.
    pub fn split(&self, breaks: &[f64]) -> Vec<CsmFrustum> {
        let near = self.vertices.near[0].z;
        let far = self.vertices.far[0].z;
        let at = |value: f64| {
            let alpha = (value * far - near) / (far - near);
            std::array::from_fn(|j| {
                let mut v = Vector3::default();
                v.lerp_vectors(&self.vertices.near[j], &self.vertices.far[j], alpha);
                v
            })
        };

        (0..breaks.len())
            .map(|i| CsmFrustum {
                reversed_depth: self.reversed_depth,
                vertices: CsmFrustumVertices {
                    near: if i == 0 {
                        self.vertices.near
                    } else {
                        at(breaks[i - 1])
                    },
                    far: if i == breaks.len() - 1 {
                        self.vertices.far
                    } else {
                        at(breaks[i])
                    },
                },
            })
            .collect()
    }

    /// `toSpace( cameraMatrix, target )`: the corners through `camera_matrix`.
    pub fn to_space(&self, camera_matrix: &Matrix4) -> CsmFrustum {
        let mut target = *self;
        for v in target
            .vertices
            .near
            .iter_mut()
            .chain(&mut target.vertices.far)
        {
            v.apply_matrix4(camera_matrix);
        }
        target
    }
}
