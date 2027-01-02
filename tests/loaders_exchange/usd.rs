use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{Loader, Usd, UsdLoader};
use three_rs::materials::MeshBasicNodeMaterial;

use crate::check;
use crate::describe::{clip, materials, number, numbers, object};
use crate::materials::Requests;
use crate::nodes::{light, skin};

/// `surface( m )`.
fn surface(m: &MeshBasicNodeMaterial, requests: &Requests) -> Value {
    let mut out = requests.material(m);
    let maps = [
        &m.map,
        &m.ao_map,
        &m.normal_map,
        &m.emissive_map,
        &m.roughness_map,
        &m.metalness_map,
        &m.specular_color_map,
    ];
    let more = maps[4..].iter();
    out["physical"] = numbers(&[
        m.ior,
        m.specular_intensity,
        m.clearcoat,
        m.clearcoat_roughness,
        m.transmission,
        m.thickness,
        m.attenuation_distance,
        m.iridescence,
        m.iridescence_ior,
        m.iridescence_thickness_minimum,
        m.iridescence_thickness_maximum,
        m.anisotropy,
        m.alpha_test,
    ]);
    let colors = [&m.specular_color, &m.attenuation_color];
    out["colors"] = json!(colors.map(|c| numbers(&[c.r, c.g, c.b])));
    out["normalScale"] = numbers(&[m.normal_scale.x, m.normal_scale.y]);
    out["more_maps"] = more.map(|map| requests.describe(map.as_ref())).collect();
    out["coordinates"] = json!(maps.map(|map| {
        let map = map.as_ref()?;
        Some(json!([map.channel(), number(map.borrow().rotation)]))
    }));
    out
}

/// `details( o )`.
fn details(node: &ObjectRef, usd: &Usd, requests: &Requests) -> Value {
    let o = node.borrow();
    let mut out = json!({});
    let extra = |name: &str| o.user_data.get(name).and_then(Value::as_f64);
    let mut perspective = usd.cameras.iter();
    if let Some(c) = perspective.find(|c| ObjectRef::ptr_eq(&c.node, node)) {
        out["camera"] = numbers(&[
            c.fov,
            c.aspect,
            c.near,
            c.far,
            c.film_gauge,
            c.film_offset,
            c.focus,
            extra("verticalApertureOffset").unwrap_or(0.0),
        ]);
    }
    let mut orthographic = usd.orthographic_cameras.iter();
    if let Some((_, c)) = orthographic.find(|(own, _)| ObjectRef::ptr_eq(own, node)) {
        out["camera"] = numbers(&[c.left, c.right, c.top, c.bottom, c.near, c.far]);
    }
    if let Some(projection) = o.user_data.get("usdProjection") {
        out["aperture"] = json!([extra("fStop"), projection]);
    }
    if let Some(light) = light(&o) {
        out["light"] = light;
    }
    if let Some(light) = o.light().filter(|_| o.object_type == "RectAreaLight") {
        out["size"] = numbers(&[light.width, light.height]);
    }
    if o.geometry().is_some() {
        out["materials"] = materials(&o).map(|m| surface(m, requests)).collect();
    }
    if let Some(mesh) = o.skinned_mesh().filter(|mesh| mesh.skeleton.is_some()) {
        out["skin"] = skin(mesh);
    }
    out
}

#[test]
fn usd_matches_three() {
    check("usd", |bytes, options, _| {
        let requests = Requests::default();
        let loader = UsdLoader::with_manager(requests.manager());
        let usd = loader.parse(bytes, options["path"].as_str().unwrap())?;
        let mut nodes = Vec::new();
        usd.scene
            .traverse(&mut |node| nodes.push(details(node, &usd, &requests)));
        Ok(json!({
            "scene": object(&usd.scene),
            "nodes": nodes,
            "animations": usd.animations.iter().map(clip).collect::<Vec<_>>(),
            "skeleton": usd.skeleton.is_some(),
        }))
    });
}
