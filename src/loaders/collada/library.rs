//! `ColladaParser`: the libraries of a file, by the ids of what is in them.

use std::collections::HashMap;
use std::rc::Rc;

use super::animation::{Animation, Clip};
use super::geometry::Mesh;
use super::kinematics::{self, KinematicsScene};
use super::material::Effect;
use super::node::Node;
use super::skin::Skin;
use super::{child, children, error, float, key, parse_id, reference, required, ColladaJoint};
use crate::error::Error;
use crate::loaders::js_object::JsObject;
use crate::loaders::xml::XmlElement;
use crate::math::{Color, ColorSpace};

/// A `<controller>`.
pub(super) struct Controller {
    /// The geometry it deforms.
    pub geometry: String,
    pub skin: Option<Skin>,
}

/// A `<material>`.
pub(super) struct MaterialReference {
    pub name: String,
    pub effect: Option<String>,
}

/// A `<camera>`. A lens without a projection is a default camera.
pub(super) struct Camera {
    pub name: String,
    pub optics: Option<Optics>,
}

#[derive(Default)]
pub(super) struct Optics {
    pub is_orthographic: bool,
    pub parameters: HashMap<String, f64>,
}

#[derive(Clone, Copy)]
pub(super) enum LightType {
    Directional,
    Point,
    Spot,
    Ambient,
}

/// A `<light>`.
pub(super) struct Light {
    pub kind: LightType,
    pub color: Option<Color>,
    pub distance: f64,
    pub falloff_angle: f64,
}

/// A child of a `<visual_scene>`.
pub(super) struct SceneChild {
    pub id: String,
    pub is_joint: bool,
}

pub(super) struct VisualScene {
    pub name: String,
    pub children: Vec<SceneChild>,
}

#[derive(Default)]
pub(super) struct Library {
    pub animations: JsObject<Animation>,
    pub clips: JsObject<Clip>,
    pub controllers: JsObject<Controller>,
    pub images: JsObject<String>,
    pub effects: JsObject<Effect>,
    pub materials: JsObject<MaterialReference>,
    pub cameras: JsObject<Camera>,
    /// `None` for one three cannot build.
    pub lights: JsObject<Option<Light>>,
    pub geometries: JsObject<Mesh>,
    pub nodes: JsObject<Node>,
    pub visual_scenes: JsObject<VisualScene>,
    pub joints: JsObject<Option<ColladaJoint>>,
    pub kinematics_models: JsObject<JsObject<Option<ColladaJoint>>>,
    pub kinematics_scenes: JsObject<KinematicsScene>,
    /// `three_default_…`: how many nodes were given an id.
    generated_ids: usize,
}

/// `parseLibrary()`'s elements.
fn entries<'a>(root: &'a XmlElement, library: &str, name: &'a str) -> Vec<&'a Rc<XmlElement>> {
    let library = child(root, library);
    library.map_or_else(Vec::new, |library| children(library, name).collect())
}

/// `element.getAttribute( 'name' ) || ''`.
fn name(element: &XmlElement) -> String {
    element.attribute("name").unwrap_or_default().to_string()
}

fn controller(element: &XmlElement) -> Result<Controller, Error> {
    let mut geometry = "undefined".to_string();
    let mut skin = None;
    for child in element.elements() {
        match &*child.name {
            "skin" => {
                geometry = reference(child, "source")?;
                skin = Some(Skin::parse(child)?);
            }
            "morph" => {
                geometry = reference(child, "source")?;
                eprintln!("THREE.ColladaLoader: Morph target animation not supported yet.");
            }
            _ => {}
        }
    }
    Ok(Controller { geometry, skin })
}

fn image(element: &XmlElement) -> Result<String, Error> {
    let file = child(element, "init_from");
    let file = file.ok_or_else(|| error("an image has no <init_from>"))?;
    Ok(file.text_content())
}

fn material(element: &XmlElement) -> Result<MaterialReference, Error> {
    let effect = children(element, "instance_effect").last();
    Ok(MaterialReference {
        name: name(element),
        effect: effect.map(|e| reference(e, "url")).transpose()?,
    })
}

fn camera(element: &XmlElement) -> Camera {
    let optics = children(element, "optics").last().map(|optics| {
        let mut out = Optics::default();
        let technique = child(optics, "technique_common");
        for projection in technique.iter().flat_map(|t| t.elements()) {
            if !matches!(&*projection.name, "perspective" | "orthographic") {
                continue;
            }
            out.is_orthographic = projection.name == "orthographic";
            let parameters = projection.elements().map(|p| (p.name.clone(), float(p)));
            out.parameters = parameters.collect();
        }
        out
    });
    Camera {
        name: name(element),
        optics,
    }
}

/// `parseLight()`: the last kind in the last `<technique_common>`.
fn light(element: &XmlElement) -> Option<Light> {
    let technique = children(element, "technique_common").last()?;
    let kinds = technique.elements().filter_map(|child| {
        let kind = match &*child.name {
            "directional" => LightType::Directional,
            "point" => LightType::Point,
            "spot" => LightType::Spot,
            "ambient" => LightType::Ambient,
            _ => return None,
        };
        Some((kind, child))
    });
    let (kind, parameters) = kinds.last()?;
    let mut light = Light {
        kind,
        color: None,
        distance: 0.0,
        falloff_angle: 0.0,
    };
    for child in parameters.elements() {
        match &*child.name {
            "color" => {
                let [r, g, b] = super::first(&super::floats(child));
                let mut color = Color::default();
                color.set_rgb(r, g, b, ColorSpace::Srgb);
                light.color = Some(color);
            }
            "falloff_angle" => light.falloff_angle = float(child),
            "quadratic_attenuation" => {
                let factor = float(child);
                let is_set = factor != 0.0 && !factor.is_nan();
                light.distance = if is_set { (1.0 / factor).sqrt() } else { 0.0 };
            }
            _ => {}
        }
    }
    Some(light)
}

impl Library {
    /// `ColladaParser.parse()`, past the document.
    pub fn parse(root: &XmlElement) -> Result<Self, Error> {
        let mut library = Self::default();
        for element in entries(root, "library_animations", "animation") {
            library.add_animation(element)?;
        }
        for element in entries(root, "library_animation_clips", "animation_clip") {
            let clip = Clip::parse(element)?;
            library.clips.set(key(element, "id"), clip);
        }
        for element in entries(root, "library_controllers", "controller") {
            let controller = controller(element)?;
            library.controllers.set(key(element, "id"), controller);
        }
        for element in entries(root, "library_images", "image") {
            library.images.set(key(element, "id"), image(element)?);
        }
        for element in entries(root, "library_effects", "effect") {
            let effect = Effect::parse(element);
            library.effects.set(key(element, "id"), effect);
        }
        for element in entries(root, "library_materials", "material") {
            let material = material(element)?;
            library.materials.set(key(element, "id"), material);
        }
        for element in entries(root, "library_cameras", "camera") {
            library.cameras.set(key(element, "id"), camera(element));
        }
        for element in entries(root, "library_lights", "light") {
            library.lights.set(key(element, "id"), light(element));
        }
        for element in entries(root, "library_geometries", "geometry") {
            // Convex meshes, splines and breps are not supported.
            if let Some(mesh) = child(element, "mesh") {
                let mesh = Mesh::parse(mesh)?;
                library.geometries.set(key(element, "id"), mesh);
            }
        }
        for element in entries(root, "library_nodes", "node") {
            library.add_node(element, false)?;
        }
        for element in entries(root, "library_visual_scenes", "visual_scene") {
            library.add_visual_scene(element)?;
        }
        for element in entries(root, "library_joints", "joint") {
            let joint = kinematics::joint(element)?;
            library.joints.set(key(element, "id"), joint);
        }
        for element in entries(root, "library_kinematics_models", "kinematics_model") {
            let model = kinematics::model(element, &library.joints)?;
            library.kinematics_models.set(key(element, "id"), model);
        }
        for element in entries(root, "scene", "instance_kinematics_scene") {
            let scene = KinematicsScene::parse(element)?;
            let id = parse_id(required(element, "url")?);
            library.kinematics_scenes.set(id, scene);
        }
        Ok(library)
    }

    /// `parseAnimation( xml )`: one that has others in it is only a folder.
    fn add_animation(&mut self, element: &XmlElement) -> Result<(), Error> {
        let animation = Animation::parse(element)?;
        let nested: Vec<_> = children(element, "animation").collect();
        for child in &nested {
            self.add_animation(child)?;
        }
        if nested.is_empty() {
            let id = element.attribute("id").filter(|id| !id.is_empty());
            // No id has a space in it.
            let generated = || format!("animation {}", self.animations.iter().count());
            let id = id.map_or_else(generated, str::to_string);
            self.animations.set(id, animation);
        }
        Ok(())
    }

    /// `parseNode( xml )`: adds a node and those below it, and returns its id.
    /// `in_scene`: whether `prepareNodes()` saw to it that all have one.
    fn add_node(&mut self, element: &XmlElement, in_scene: bool) -> Result<String, Error> {
        let id = match element.attribute("id") {
            Some(id) => id.to_string(),
            None if in_scene => {
                self.generated_ids += 1;
                format!("three_default_{}", self.generated_ids - 1)
            }
            None => "null".to_string(),
        };
        let mut node = Node::parse(element)?;
        for child in children(element, "node") {
            node.nodes.push(self.add_node(child, in_scene)?);
        }
        if self.nodes.get(&id).is_some() {
            eprintln!("THREE.ColladaLoader: There is already a node with ID {id}. Exclude current node from further processing.");
        } else {
            self.nodes.set(&*id, node);
        }
        Ok(id)
    }

    fn add_visual_scene(&mut self, element: &XmlElement) -> Result<(), Error> {
        let mut scene = VisualScene {
            name: name(element),
            children: Vec::new(),
        };
        for node in children(element, "node") {
            scene.children.push(SceneChild {
                id: self.add_node(node, true)?,
                is_joint: node.attribute("type") == Some("JOINT"),
            });
        }
        self.visual_scenes.set(key(element, "id"), scene);
        Ok(())
    }
}
