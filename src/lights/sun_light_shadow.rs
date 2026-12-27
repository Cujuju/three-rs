//! Port of `three.js/examples/jsm/lights/SunLightShadow.js`: the cascades of
//! a `SunLight`'s shadow, fitted to the view camera every frame and packed
//! side by side in one depth atlas.
//!
//! Upstream these live outside the core because the core lights know nothing
//! of cascades; here the renderer's shadow pass has to name the type, so the
//! file sits with the other shadows and `addons::lights` is where the light is
//! exported from.

use super::LightShadow;
use crate::cameras::{OrthographicCamera, RenderCamera};
use crate::math::{CoordinateSystem, Matrix4, Vector2, Vector3, Vector4};

/// `_cascadeCount`.
pub(crate) const CASCADE_COUNT: usize = 2;
/// `_cascadeFade` — the fraction of each cascade's depth range that blends
/// into the next cascade.
const CASCADE_FADE: f64 = 0.1;

/// What `class SunLightShadow` adds to `LightShadow`: a camera, a matrix, a
/// viewport and a depth range per cascade.
#[derive(Clone)]
pub struct SunCascades {
    /// `this._cameras`.
    cameras: [OrthographicCamera; CASCADE_COUNT],
    /// `this._matrices`.
    matrices: [Matrix4; CASCADE_COUNT],
    /// `this._cascadeData` — `( begin, end, fade start )` view depths.
    cascade_data: [Vector4; CASCADE_COUNT],
    /// `this._viewports`, in tiles.
    viewports: [Vector4; CASCADE_COUNT],
}

impl SunCascades {
    fn new() -> Self {
        // `new OrthographicCamera()` — three's constructor defaults.
        let camera = || OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 2000.0);
        Self {
            cameras: [camera(), camera()],
            matrices: [Matrix4::identity(); CASCADE_COUNT],
            cascade_data: [Vector4::new(0.0, 0.0, 0.0, 0.0); CASCADE_COUNT],
            viewports: [Vector4::new(0.0, 0.0, 0.0, 0.0); CASCADE_COUNT],
        }
    }

    /// `this._frameExtents` — the atlas, in tiles.
    pub(crate) fn frame_extents() -> Vector2 {
        Vector2::new(CASCADE_COUNT as f64, 1.0)
    }

    /// `shadow.getCamera( cascadeIndex )`.
    pub fn camera(&self, cascade: usize) -> &OrthographicCamera {
        &self.cameras[cascade]
    }

    /// `shadow.getMatrix( cascadeIndex )` — world space to the cascade's tile
    /// of the atlas.
    pub fn matrix(&self, cascade: usize) -> &Matrix4 {
        &self.matrices[cascade]
    }

    /// `shadow._cascadeData[ cascadeIndex ]` — the view depths the cascade
    /// begins, ends and starts to fade at, in `x`, `y` and `z`.
    pub fn cascade_data(&self, cascade: usize) -> Vector4 {
        self.cascade_data[cascade]
    }

    /// `shadow.getViewport( cascadeIndex )`, in tiles, measured bottom-up.
    pub fn viewport(&self, cascade: usize) -> Vector4 {
        self.viewports[cascade]
    }
}

/// `Math.round( x )`, which takes a half towards positive infinity where
/// `f64::round` takes it away from zero.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

impl LightShadow {
    /// `new SunLightShadow()` — a directional light's camera, whose `near` and
    /// `far` bound the cascades, and a 1024² tile for each of the two.
    pub fn sun() -> Self {
        let mut shadow = Self::directional();
        shadow.map_size = Vector2::new(1024.0, 1024.0);
        shadow.cascades = Some(SunCascades::new());
        shadow
    }

    /// `SunLightShadow.updateMatrices( light, viewCamera )`: split the view
    /// frustum in depth and fit an orthographic camera around each slice.
    ///
    /// `light_position_world` is `light.matrixWorld`'s translation; the light
    /// shines from there towards the origin, whatever its distance. Does
    /// nothing on a shadow that is not a [`LightShadow::sun`].
    pub fn update_sun_matrices(
        &mut self,
        light_position_world: Vector3,
        view_camera: &dyn RenderCamera,
    ) {
        let Some(cascades) = self.cascades.as_mut() else {
            return;
        };

        // Inset the viewports so filtering cannot read across atlas tiles.
        let inset_x = f64::min(0.25, (self.radius.ceil() + 1.0) / self.map_size.x);
        let inset_y = f64::min(0.25, (self.radius.ceil() + 1.0) / self.map_size.y);
        for (i, viewport) in cascades.viewports.iter_mut().enumerate() {
            *viewport = Vector4::new(
                i as f64 + inset_x,
                inset_y,
                1.0 - 2.0 * inset_x,
                1.0 - 2.0 * inset_y,
            );
        }

        let resolution_x = self.map_size.x * (1.0 - 2.0 * inset_x);
        let resolution_y = self.map_size.y * (1.0 - 2.0 * inset_y);
        let resolution = resolution_x.min(resolution_y);

        let camera_near = view_camera.near();
        let camera_far = f64::max(camera_near + 1e-6, self.camera.far().min(view_camera.far()));

        // The practical split scheme: the average of uniform and logarithmic.
        let mut splits = [0.0; CASCADE_COUNT + 1];
        splits[0] = camera_near;
        for (i, split) in splits.iter_mut().enumerate().take(CASCADE_COUNT).skip(1) {
            let amount = i as f64 / CASCADE_COUNT as f64;
            let uniform = camera_near + (camera_far - camera_near) * amount;
            let logarithmic = if camera_near > 0.0 {
                camera_near * (camera_far / camera_near).powf(amount)
            } else {
                uniform
            };
            *split = (uniform + logarithmic) * 0.5;
        }
        splits[CASCADE_COUNT] = camera_far;

        let mut light_direction = light_position_world;
        light_direction.negate().normalize();
        let mut up = Vector3::new(0.0, 1.0, 0.0);
        if up.dot(&light_direction).abs() > 0.99 {
            up.set(0.0, 0.0, 1.0);
        }

        let mut light_orientation = Matrix4::identity();
        light_orientation.look_at(&Vector3::new(0.0, 0.0, 0.0), &light_direction, &up);
        let mut view_to_light = light_orientation;
        view_to_light
            .transpose()
            .multiply(&view_camera.matrix_world());

        // The view frustum's corners in light space. The rotation preserves
        // distances, so the cascades are fitted and snapped in this space.
        let z_near = match view_camera.coordinate_system() {
            _ if view_camera.reversed_depth() => 1.0,
            CoordinateSystem::WebGpu => 0.0,
            CoordinateSystem::WebGl => -1.0,
        };
        let inverse_projection = view_camera.projection_matrix_inverse();
        let mut near_corners = [Vector3::new(0.0, 0.0, 0.0); 4];
        let mut far_corners = near_corners;
        let mut global_max_z = f64::NEG_INFINITY;
        for i in 0..4 {
            let x = if i == 0 || i == 1 { 1.0 } else { -1.0 };
            let y = if i == 0 || i == 3 { 1.0 } else { -1.0 };

            let near_corner = &mut near_corners[i];
            near_corner.set(x, y, z_near);
            near_corner.apply_matrix4(&inverse_projection);
            let far_corner = &mut far_corners[i];
            if view_camera.is_perspective_camera() {
                *far_corner = *near_corner;
                far_corner.multiply_scalar(camera_far / camera_near);
            } else {
                far_corner.set(near_corner.x, near_corner.y, -camera_far);
            }

            near_corner.apply_matrix4(&view_to_light);
            far_corner.apply_matrix4(&view_to_light);
            global_max_z = global_max_z.max(near_corner.z).max(far_corner.z);
        }

        // Raise the ceiling one shadow range towards the light, so casters
        // outside the view frustum still cast into it.
        global_max_z += camera_far;

        let shadow_near = self.camera.near();
        for i in 0..CASCADE_COUNT {
            // Each cascade covers the fade band of the one before, so both can
            // be sampled while blending.
            let cascade_near = if i == 0 {
                splits[0]
            } else {
                cascades.cascade_data[i - 1].z
            };
            let cascade_far = splits[i + 1];
            let fade_start = cascade_far - CASCADE_FADE * (cascade_far - splits[i]);
            cascades.cascade_data[i] = Vector4::new(
                if i == 0 { -1e10 } else { cascade_near },
                cascade_far,
                fade_start,
                0.0,
            );

            // A bounding sphere of the slice, for a rotation-stable projection.
            let near_alpha = (cascade_near - camera_near) / (camera_far - camera_near);
            let far_alpha = (cascade_far - camera_near) / (camera_far - camera_near);
            let mut center = Vector3::new(0.0, 0.0, 0.0);
            let mut corners = [Vector3::new(0.0, 0.0, 0.0); 8];
            for j in 0..4 {
                corners[j * 2].lerp_vectors(&near_corners[j], &far_corners[j], near_alpha);
                corners[j * 2 + 1].lerp_vectors(&near_corners[j], &far_corners[j], far_alpha);
                center.add(&corners[j * 2]).add(&corners[j * 2 + 1]);
            }
            center.multiply_scalar(1.0 / 8.0);

            let mut radius_sq = 0.0_f64;
            let mut min_z = f64::INFINITY;
            for corner in &corners {
                radius_sq = radius_sq.max(corner.distance_to_squared(&center));
                min_z = min_z.min(corner.z);
            }
            let mut radius = radius_sq.sqrt();

            // Snap to the texel grid, so the shadow does not shimmer when the
            // view camera moves.
            if resolution > 1.0 {
                // Padded by half a texel so snapping cannot clip a corner.
                radius /= 1.0 - 1.0 / resolution;
                let texel_size_x = 2.0 * radius / resolution_x;
                let texel_size_y = 2.0 * radius / resolution_y;
                center.x = js_round(center.x / texel_size_x) * texel_size_x;
                center.y = js_round(center.y / texel_size_y) * texel_size_y;
            }

            // The near plane goes at the caster ceiling.
            center.z = global_max_z + shadow_near;
            center.apply_matrix4(&light_orientation);

            let camera = &mut cascades.cameras[i];
            camera.object.position = center;
            camera.object.set_rotation_from_matrix(&light_orientation);
            camera.left = -radius;
            camera.right = radius;
            camera.top = radius;
            camera.bottom = -radius;
            camera.near = shadow_near;
            camera.far = global_max_z - min_z + 2.0 * shadow_near;
            camera.reversed_depth = view_camera.reversed_depth();
            camera.update_projection_matrix();
            camera.update_matrix_world();

            cascades.matrices[i] = shadow_matrix(
                &camera.projection_matrix,
                &camera.matrix_world_inverse,
                &cascades.viewports[i],
                &SunCascades::frame_extents(),
            );
        }
    }
}

/// `LightShadow._updateMatrix( camera, matrix, frustum, viewport )` for a
/// `viewport` of an atlas of `frame_extents` tiles.
fn shadow_matrix(
    projection: &Matrix4,
    view: &Matrix4,
    viewport: &Vector4,
    frame_extents: &Vector2,
) -> Matrix4 {
    let scale_x = viewport.z / frame_extents.x;
    let scale_y = viewport.w / frame_extents.y;
    let offset_x = viewport.x / frame_extents.x;
    let offset_y = viewport.y / frame_extents.y;

    let mut proj_screen = *projection;
    proj_screen.multiply(view);

    let mut matrix = Matrix4::identity();
    matrix.set(
        0.5 * scale_x,
        0.0,
        0.0,
        0.5 * scale_x + offset_x, //
        0.0,
        0.5 * scale_y,
        0.0,
        0.5 * scale_y + offset_y, //
        0.0,
        0.0,
        1.0,
        0.0, //
        0.0,
        0.0,
        0.0,
        1.0,
    );
    matrix.multiply(&proj_screen);
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_rounds_up_as_in_javascript() {
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert_eq!(js_round(-2.6), -3.0);
    }
}
