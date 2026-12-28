use super::{array, boolean, integer, invalid, number, reject, string, GltfCamera};
use crate::cameras::{OrthographicCamera, PerspectiveCamera};
use crate::core::{Object3D, ObjectRef};
use crate::lights::{
    AmbientLight, DirectionalLight, HemisphereLight, PointLight, RectAreaLight, ShadowCamera,
    SpotLight,
};
use crate::loaders::material_loader::rotation;
use crate::math::{Color, Quaternion, Vector2};
use crate::objects::{Fog, FogExp2, Scene};
use crate::Error;
use serde_json::Value;
use std::collections::HashSet;

fn name(data: &Value) -> Result<String, Error> {
    data.get("name").map_or(Ok(String::new()), |v| {
        v.as_str().map(str::to_owned).ok_or_else(|| invalid("name"))
    })
}

fn color(data: &Value, key: &str) -> Result<Color, Error> {
    let hex = integer(data, key, 0xffffff)?;
    if hex > 0xffffff {
        return Err(invalid(key));
    }
    Ok(Color::from_hex(hex))
}

pub(super) fn scene(data: &Value) -> Result<Scene, Error> {
    reject(data, &["environment"])?;
    let mut scene = Scene::new();
    if data.get("background").is_some() {
        scene.set_background(color(data, "background")?);
    }
    if let Some(fog) = data.get("fog") {
        let c = color(fog, "color")?;
        scene.fog = Some(match string(fog, "type")? {
            "Fog" => {
                let mut f = Fog::new(c, number(fog, "near", 1.)?, number(fog, "far", 1000.)?);
                f.name = name(fog)?;
                f.into()
            }
            "FogExp2" => {
                let mut f = FogExp2::new(c, number(fog, "density", 0.00025)?);
                f.name = name(fog)?;
                f.into()
            }
            _ => return Err(invalid("fog")),
        });
    }
    scene.background_blurriness = number(data, "backgroundBlurriness", 0.)?;
    scene.background_intensity = number(data, "backgroundIntensity", 1.)?;
    scene.environment_intensity = number(data, "environmentIntensity", 1.)?;
    if let Some(v) = data.get("environmentRotation") {
        scene.environment_rotation = rotation(v).ok_or_else(|| invalid("environmentRotation"))?;
    }
    if let Some(v) = data.get("backgroundRotation") {
        if rotation(v)
            .ok_or_else(|| invalid("backgroundRotation"))?
            .to_array()
            != [0.; 3]
        {
            return Err(invalid("backgroundRotation"));
        }
    }
    Ok(scene)
}

pub(super) fn properties(o: &mut Object3D, d: &Value) -> Result<(), Error> {
    reject(
        d,
        &[
            "pivot",
            "animations",
            "morphTargetDictionary",
            "morphTargetInfluences",
        ],
    )?;
    if boolean(d, "static", false)? {
        return Err(invalid("static"));
    }
    o.name = name(d)?;
    if d.get("matrix").is_some() {
        o.matrix.from_array(&array::<16>(d, "matrix")?, 0);
        o.matrix_auto_update = boolean(d, "matrixAutoUpdate", true)?;
        if o.matrix_auto_update {
            let mut q = Quaternion::default();
            o.matrix.decompose(&mut o.position, &mut q, &mut o.scale);
            o.set_rotation_from_quaternion(&q);
        }
    } else {
        if d.get("position").is_some() {
            o.position.from_array(&array::<3>(d, "position")?, 0);
        }
        if let Some(v) = d.get("rotation") {
            o.rotation = rotation(v).ok_or_else(|| invalid("rotation"))?;
            o.quaternion.set_from_euler(&o.rotation);
        }
        if d.get("quaternion").is_some() {
            let [x, y, z, w] = array(d, "quaternion")?;
            o.set_rotation_from_quaternion(&Quaternion::new(x, y, z, w));
        }
        if d.get("scale").is_some() {
            o.scale.from_array(&array::<3>(d, "scale")?, 0);
        }
    }
    if d.get("up").is_some() {
        o.up.from_array(&array::<3>(d, "up")?, 0);
    }
    o.visible = boolean(d, "visible", true)?;
    o.frustum_culled = boolean(d, "frustumCulled", true)?;
    o.cast_shadow = boolean(d, "castShadow", false)?;
    o.receive_shadow = boolean(d, "receiveShadow", false)?;
    o.render_order = number(d, "renderOrder", 0.)?;
    // Layers.set uses unsigned shift, enable and enableAll use signed bitwise operations.
    if let Some(v) = d.get("layers") {
        let mask = v.as_i64().ok_or_else(|| invalid("layers"))?;
        if !(i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(&mask) {
            return Err(invalid("layers"));
        }
        o.layers.mask = mask as u32;
    }
    if let Some(v) = d.get("userData") {
        o.user_data = v.as_object().ok_or_else(|| invalid("userData"))?.clone();
    }
    let cast = o.cast_shadow;
    if let Some(light) = o.light_mut() {
        light.cast_shadow = cast;
    }
    Ok(())
}

pub(super) fn camera(d: &Value) -> Result<GltfCamera, Error> {
    reject(d, &["view"])?;
    let near = number(d, "near", 0.1)?;
    let far = number(d, "far", 2000.)?;
    let zoom = number(d, "zoom", 1.)?;
    if near < 0. || far <= near || zoom <= 0. {
        return Err(invalid("camera frustum"));
    }
    match string(d, "type")? {
        "PerspectiveCamera" => {
            let fov = number(d, "fov", 50.)?;
            let aspect = number(d, "aspect", 1.)?;
            if near == 0. || fov <= 0. || fov >= 180. || aspect <= 0. {
                return Err(invalid("perspective frustum"));
            }
            let mut c = PerspectiveCamera::new(fov, aspect, near, far);
            c.focus = number(d, "focus", c.focus)?;
            c.zoom = zoom;
            c.film_gauge = number(d, "filmGauge", c.film_gauge)?;
            if c.get_film_width() <= 0. {
                return Err(invalid("filmGauge"));
            }
            c.film_offset = number(d, "filmOffset", c.film_offset)?;
            c.update_projection_matrix();
            if !c.projection_matrix.elements.iter().all(|v| v.is_finite()) {
                return Err(invalid("perspective projection"));
            }
            Ok(GltfCamera::Perspective(c))
        }
        "OrthographicCamera" => {
            let left = number(d, "left", -1.)?;
            let right = number(d, "right", 1.)?;
            let top = number(d, "top", 1.)?;
            let bottom = number(d, "bottom", -1.)?;
            if left == right || top == bottom {
                return Err(invalid("orthographic frustum"));
            }
            let mut c = OrthographicCamera::new(left, right, top, bottom, near, far);
            c.zoom = zoom;
            c.update_projection_matrix();
            Ok(GltfCamera::Orthographic(c))
        }
        _ => Err(invalid("camera type")),
    }
}

pub(super) fn light(kind: &str, d: &Value) -> Result<ObjectRef, Error> {
    let c = color(d, "color")?;
    let intensity = number(d, "intensity", 1.)?;
    let node = match kind {
        "AmbientLight" => AmbientLight::new(c, intensity),
        "DirectionalLight" => DirectionalLight::new(c, intensity),
        "PointLight" => PointLight::new(c, intensity, number(d, "distance", 0.)?),
        "SpotLight" => SpotLight::new(c, intensity),
        "HemisphereLight" => HemisphereLight::new(c, color(d, "groundColor")?, intensity),
        "RectAreaLight" => RectAreaLight::new(
            c,
            intensity,
            number(d, "width", 10.)?,
            number(d, "height", 10.)?,
        ),
        _ => return Err(invalid(format!("object type {kind}"))),
    };
    reject(d, &["map"])?;
    {
        let mut object = node.borrow_mut();
        let light = object.light_mut().ok_or_else(|| invalid(kind))?;
        light.distance = number(d, "distance", light.distance)?;
        light.decay = number(d, "decay", light.decay)?;
        light.angle = number(d, "angle", light.angle)?;
        light.penumbra = number(d, "penumbra", light.penumbra)?;
        if let Some(s) = d.get("shadow") {
            if !s.is_object() {
                return Err(invalid("shadow"));
            }
            let shadow = light.shadow.as_mut().ok_or_else(|| invalid("shadow"))?;
            shadow.bias = number(s, "bias", shadow.bias)?;
            shadow.normal_bias = number(s, "normalBias", shadow.normal_bias)?;
            shadow.intensity = number(s, "intensity", shadow.intensity)?;
            shadow.radius = number(s, "radius", shadow.radius)?;
            shadow.focus = number(s, "focus", shadow.focus)?;
            shadow.aspect = number(s, "aspect", shadow.aspect)?;
            shadow.blur_samples = integer(s, "blurSamples", shadow.blur_samples as u32)? as usize;
            if s.get("mapSize").is_some() {
                let [x, y] = array(s, "mapSize")?;
                if x <= 0. || y <= 0. {
                    return Err(invalid("mapSize"));
                }
                shadow.map_size = Vector2::new(x, y);
            }
            if let Some(v) = s.get("camera") {
                reject(v, &["children"])?;
                let cam = camera(v)?;
                properties(&mut cam.node().borrow_mut(), v)?;
                shadow.camera = match cam {
                    GltfCamera::Perspective(c) => ShadowCamera::Perspective(c),
                    GltfCamera::Orthographic(c) => ShadowCamera::Orthographic(c),
                };
            }
        }
    }
    Ok(node)
}

// Both children and light targets are strong references.
pub(super) fn bind_target(node: &ObjectRef, target: &ObjectRef) -> Result<(), Error> {
    let mut pending = vec![target.clone()];
    let mut seen = HashSet::new();
    while let Some(next) = pending.pop() {
        if ObjectRef::ptr_eq(node, &next) {
            return Err(invalid("cyclic light target"));
        }
        let obj = next.borrow();
        if seen.insert(obj.id) {
            pending.extend(obj.children.iter().cloned());
            pending.extend(obj.light().and_then(|l| l.target.clone()));
        }
    }
    node.borrow_mut()
        .light_mut()
        .ok_or_else(|| invalid("target"))?
        .target = Some(target.clone());
    Ok(())
}
