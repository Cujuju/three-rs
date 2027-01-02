//! Prims that are not meshes of their own: shapes, cameras and lights.

use super::stage::Attributes;
use super::transform::{components, radians};
use super::value::Value;
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::geometries::{
    box_geometry, capsule_geometry, cone_geometry, cylinder_geometry, sphere_geometry,
};
use crate::lights::{DirectionalLight, PointLight, RectAreaLight, SpotLight};
use crate::math::Color;

/// Around a round shape.
const RADIAL_SEGMENTS: usize = 32;
/// From a sphere's top to its bottom, and over a capsule's cap.
const HEIGHT_SEGMENTS: usize = 16;

/// `_parseNumber( value, fallback )`.
fn number(attributes: &Attributes, name: &str, fallback: f64) -> f64 {
    let value = attributes.get(name).map_or(f64::NAN, Value::number);
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

/// `_buildGeomPrimitive()`'s geometry.
pub(super) fn geometry(type_name: &str, attributes: &Attributes) -> BufferGeometry {
    let size = |name: &str, default: f64| {
        let value = attributes.get(name).filter(|value| value.is_truthy());
        value.map_or(default, Value::number)
    };
    let mut geometry = match type_name {
        "Cube" => {
            let size = size("size", 2.0);
            box_geometry(size, size, size, 1, 1, 1)
        }
        "Sphere" => sphere_geometry(size("radius", 1.0), RADIAL_SEGMENTS, HEIGHT_SEGMENTS),
        "Cylinder" => {
            let radius = size("radius", 1.0);
            cylinder_geometry(radius, radius, size("height", 2.0), RADIAL_SEGMENTS)
        }
        "Cone" => cone_geometry(size("radius", 1.0), size("height", 2.0), RADIAL_SEGMENTS, 1),
        _ => {
            let (radius, height) = (size("radius", 0.5), size("height", 1.0));
            capsule_geometry(radius, height, HEIGHT_SEGMENTS, RADIAL_SEGMENTS, 1)
        }
    };
    let axis = attributes.get("axis").filter(|axis| axis.is_truthy());
    match axis.map_or(Some("Z"), Value::text) {
        Some("X") => {
            geometry.rotate_z(-std::f64::consts::FRAC_PI_2);
        }
        Some("Z") => {
            geometry.rotate_x(std::f64::consts::FRAC_PI_2);
        }
        _ => {}
    }
    geometry
}

pub(super) enum Camera {
    Perspective(Box<PerspectiveCamera>),
    Orthographic(ObjectRef, Box<OrthographicCamera>),
}

/// `_buildCamera( path )`, whose defaults are `UsdGeomCamera`'s.
pub(super) fn camera(attributes: &Attributes) -> Camera {
    const NEAR: f64 = 1.0;
    const FAR: f64 = 1_000_000.0;
    /// An orthographic camera's apertures are in tenths of a unit.
    const APERTURES_IN_UNIT: f64 = 10.0;
    let number = |name: &str, fallback: f64| number(attributes, name, fallback);
    let projection = attributes.get("projection").and_then(Value::text);
    let projection = projection.unwrap_or("perspective").to_lowercase();
    let range = attributes.get("clippingRange");
    let range = range.filter(|range| range.is_truthy());
    let [near, far] = range.map_or([NEAR, FAR], components);
    let near = if near.is_finite() { near } else { NEAR }.max(f64::EPSILON);
    let far = if far.is_finite() { far } else { FAR }.max(near + f64::EPSILON);
    let width = number("horizontalAperture", 20.955);
    let height = number("verticalAperture", 15.2908);
    let offset_x = number("horizontalApertureOffset", 0.0);
    let offset_y = number("verticalApertureOffset", 0.0);

    let mut user_data = serde_json::Map::new();
    let camera = if projection == "orthographic" {
        let [width, height, x, y] =
            [width, height, offset_x, offset_y].map(|length| length / APERTURES_IN_UNIT);
        let node = Object3D {
            object_type: "OrthographicCamera",
            ..Default::default()
        };
        let camera = OrthographicCamera::new(
            x - width * 0.5,
            x + width * 0.5,
            y + height * 0.5,
            y - height * 0.5,
            near,
            far,
        );
        Camera::Orthographic(node.into_node(), Box::new(camera))
    } else {
        let safe_height = height.max(f64::EPSILON);
        let focal_length = number("focalLength", 50.0).max(f64::EPSILON);
        let fov = 2.0 * (safe_height / (2.0 * focal_length)).atan() * 180.0;
        let fov = fov / std::f64::consts::PI;
        let mut camera = PerspectiveCamera::new(fov, width / safe_height, near, far);
        camera.film_gauge = width.max(height);
        camera.film_offset = offset_x;
        camera.focus = number("focusDistance", 0.0);
        camera.set_focal_length(focal_length);
        if offset_y != 0.0 {
            user_data.insert("verticalApertureOffset".into(), offset_y.into());
        }
        Camera::Perspective(Box::new(camera))
    };
    user_data.insert("fStop".into(), number("fStop", 0.0).into());
    user_data.insert("usdProjection".into(), projection.into());
    let node = match &camera {
        Camera::Perspective(camera) => &camera.node,
        Camera::Orthographic(node, _) => node,
    };
    node.borrow_mut().user_data = user_data;
    camera
}

/// `_buildLight( path, typeName )`.
pub(super) fn light(type_name: &str, attributes: &Attributes) -> ObjectRef {
    let number = |name: &str, fallback: f64| number(attributes, name, fallback);
    let intensity = number("inputs:intensity", 1.0);
    let color = attributes.get("inputs:color");
    let color = color.filter(|color| color.is_truthy());
    let [mut r, mut g, mut b] = color.map_or([1.0; 3], components);
    let is_tempered = attributes.get("inputs:enableColorTemperature");
    if matches!(is_tempered, Some(Value::Bool(true))) {
        let temperature = color_temperature(number("inputs:colorTemperature", 6500.0));
        r *= temperature[0];
        g *= temperature[1];
        b *= temperature[2];
    }
    let color = Color::new(r, g, b);
    let node = match type_name {
        "DistantLight" => DirectionalLight::new(color, intensity),
        "SphereLight" => {
            let angle = number("inputs:shaping:cone:angle", 0.0);
            if angle > 0.0 {
                let node = SpotLight::new(color, intensity);
                if let Some(light) = node.borrow_mut().light_mut() {
                    light.angle = radians(angle);
                    light.penumbra = number("inputs:shaping:cone:softness", 0.0);
                }
                node
            } else {
                PointLight::new(color, intensity, 0.0)
            }
        }
        "RectLight" => {
            let (width, height) = (number("inputs:width", 1.0), number("inputs:height", 1.0));
            RectAreaLight::new(color, intensity, width, height)
        }
        _ => {
            let side = number("inputs:radius", 0.5) * 2.0;
            RectAreaLight::new(color, intensity, side, side)
        }
    };
    // It shines down its own -Z.
    let target = node.borrow().light().and_then(|light| light.target.clone());
    if let Some(target) = target {
        target.borrow_mut().position.set(0.0, 0.0, -1.0);
        node.add(&target);
    }
    node.borrow_mut().position.set(0.0, 0.0, 0.0);
    node
}

/// `_colorTemperature( kelvin )`.
fn color_temperature(kelvin: f64) -> [f64; 3] {
    let temperature = kelvin / 100.0;
    let [r, g] = if temperature <= 66.0 {
        let green = 0.390_081_578_769_019_6 * temperature.ln() - 0.631_841_443_788_627_5;
        [1.0, green]
    } else {
        let above = temperature - 60.0;
        [
            1.292_936_186_062_745 * above.powf(-0.133_204_759_2),
            1.129_890_860_895_294 * above.powf(-0.075_514_849_2),
        ]
    };
    let b = if temperature >= 66.0 {
        1.0
    } else if temperature <= 19.0 {
        0.0
    } else {
        0.543_206_789_110_196_1 * (temperature - 10.0).ln() - 1.196_254_089_14
    };
    [r, g, b].map(|channel: f64| channel.clamp(0.0, 1.0))
}
