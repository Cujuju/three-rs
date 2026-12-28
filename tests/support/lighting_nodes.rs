//! The materials and lights of `tools/dump-pages/lighting_nodes.html`, in the
//! page's tile order, for the WGSL and the frame gate.

use std::rc::Rc;

use three_rs::materials::lighting_model::{
    AoNode, DirectLightData, IrradianceNode, LightingBuilder, LightingModel,
};
use three_rs::nodes::tsl::{
    float, lighting_context, lights, normal_view, point_shadow, shadow, vec3,
};
use three_rs::nodes::NodeRef;
use three_rs::{Color, DirectionalLight, MeshBasicNodeMaterial, ObjectRef, PointLight};

pub const SHADOW_NEAR: f64 = 0.5;
pub const SHADOW_FAR: f64 = 25.0;
pub const SHADOW_EXTENT: f64 = 6.0;

/// The page's `DiffuseModel`.
#[derive(Debug)]
pub struct DiffuseModel;

impl LightingModel for DiffuseModel {
    fn direct(&self, data: &DirectLightData, builder: &mut LightingBuilder) {
        let facing = normal_view()
            .dot(data.light_direction.clone())
            .clamp(0.0, 1.0);
        let irradiance = facing.mul(data.light_color.clone());
        builder.push(data.reflected_light.direct_diffuse.add_assign(irradiance));
    }

    fn indirect(&self, builder: &mut LightingBuilder) {
        let light = builder
            .irradiance
            .clone()
            .mul(builder.ambient_occlusion.clone());
        let diffuse = builder.reflected_light.indirect_diffuse.clone();
        builder.push(diffuse.add_assign(light));
    }
}

fn place(light: ObjectRef) -> ObjectRef {
    {
        let mut object = light.borrow_mut();
        object.position.set(0.0, 5.0, 4.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(512.0, 512.0);
        shadow.bias = -0.0005;
        shadow.camera.set_near(SHADOW_NEAR);
        shadow.camera.set_far(SHADOW_FAR);
    }
    light.update_matrix_world(true);
    light
}

pub fn directional(intensity: f64) -> ObjectRef {
    let light = DirectionalLight::new(Color::from_hex(0xffffff), intensity);
    light
        .borrow_mut()
        .light_mut()
        .unwrap()
        .shadow
        .as_mut()
        .unwrap()
        .camera
        .set_bounds(-SHADOW_EXTENT, SHADOW_EXTENT, SHADOW_EXTENT, -SHADOW_EXTENT);
    place(light)
}

pub fn point(intensity: f64) -> ObjectRef {
    place(PointLight::new(
        Color::from_hex(0xffffff),
        intensity,
        SHADOW_FAR,
    ))
}

/// `lightingContext( lights( [ … ] ), new DiffuseModel() )`.
pub fn diffuse<'a>(of: impl IntoIterator<Item = &'a ObjectRef>) -> NodeRef {
    lighting_context(
        lights(of),
        Some(Rc::new(DiffuseModel)),
        Vec::new(),
        None,
        None,
    )
}

pub fn colored(color_node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(color_node);
    material
}

/// One of the page's `scenes`.
pub struct Tile {
    pub name: &'static str,
    pub material: MeshBasicNodeMaterial,
    pub scene_light: Option<ObjectRef>,
}

pub fn tiles() -> Vec<Tile> {
    let grey = || MeshBasicNodeMaterial::lambert(Color::from_hex(0x808080));

    let mut selective = MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    selective.lights_node = Some(lights([&directional(2.0)]));

    let mut emissive = grey();
    emissive.emissive_node = Some(diffuse([&point(5.0)]));

    let mut backdrop = grey();
    backdrop.backdrop_node = Some(diffuse([&point(5.0)]));
    backdrop.backdrop_alpha_node = Some(float(0.5));

    let with_materials = lighting_context(
        lights([&directional(0.8)]),
        Some(Rc::new(DiffuseModel)),
        vec![
            Rc::new(IrradianceNode(vec3(0.5, 0.25, 0.0))),
            Rc::new(AoNode(float(0.5))),
        ],
        Some(vec3(0.0, 0.0, 1.0)),
        Some(float(0.25)),
    );
    let no_model = lighting_context(lights([&directional(0.8)]), None, Vec::new(), None, None);

    let tile = |name, material| Tile {
        name,
        material,
        scene_light: None,
    };
    let lit = |name, material| Tile {
        scene_light: Some(directional(1.0)),
        ..tile(name, material)
    };
    vec![
        tile("ShadowNode", colored(shadow(&directional(0.8), None))),
        tile("PointShadowNode", colored(point_shadow(&point(20.0), None))),
        tile(
            "LightingContext",
            colored(diffuse([&directional(0.8), &point(5.0)])),
        ),
        tile("LightingMaterial", colored(with_materials)),
        tile(
            "LightsNoModel",
            colored(no_model.add(vec3(0.25, 0.25, 0.25))),
        ),
        tile("LightsSelective", selective),
        lit("LightingEmissive", emissive),
        lit("LightingBackdrop", backdrop),
    ]
}
