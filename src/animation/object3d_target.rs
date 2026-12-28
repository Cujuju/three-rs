//! The tree half of `three.js/src/animation/PropertyBinding.js`: `findNode`
//! and the `objectName` / `propertyName` lookups of `bind()`.
//!
//! [`SceneResolver`] is the [`TargetResolver`] the mixer wants:
//! `mixer.clipAction( clip, root ).play(); mixer.update( 0 )` writes into the
//! node, its material, its texture or its bones. The properties each of them
//! has are in `property_access`; the reads and writes are in
//! `property_target`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::animation::binding_target::{BindingTarget, TargetResolver};
use crate::animation::property_access::{material_accessor, node_accessor, texture_accessor};
use crate::animation::property_binding::ParsedTrackName;
use crate::animation::property_target::{
    MaterialUpdate, Owner, PropertyTarget, RotationSync, SharedValues,
};
use crate::core::ObjectRef;
use crate::objects::Skeleton;

/// Prefix used for synthetic track-binding keys on unnamed nodes, standing in
/// for three.js' `node.uuid` fallback (`GLTFLoader._createAnimationTracks`).
const UNNAMED_NODE_KEY_PREFIX: &str = "__three_rs_node_id_";

/// Unique track-binding key for an unnamed [`ObjectRef`], without assigning a
/// visible `Object3D::name`.
pub(crate) fn unnamed_node_key(id: u32) -> String {
    format!("{UNNAMED_NODE_KEY_PREFIX}{id}")
}

/// `PropertyBinding`'s tree side: an `Object3D` root plus the values this
/// crate keeps beside the node rather than on it.
///
/// A track may name any numeric, boolean or math-typed property of a node, its
/// `.material` (or `.material[ i ]`), its `.map`, one of its `.bones[ name ]`
/// or its `.children[ i ]`, whole or by element, under its three.js name. A
/// string track can animate a node's `.name`.
pub struct SceneResolver {
    root: ObjectRef,
    /// `root.skeleton`, searched by `findNode` before the subtree.
    skeleton: Option<Rc<RefCell<Skeleton>>>,
    /// `node.id` to that node's `morphTargetInfluences`.
    morph_target_influences: HashMap<u32, SharedValues>,
    /// `node.id` and property name to a value the caller owns.
    properties: HashMap<(u32, String), SharedValues>,
    /// `node.id` to the ids of that node's clones in other scenes, which the
    /// node's id key also names.
    clones: HashMap<u32, Vec<u32>>,
}

impl SceneResolver {
    /// A resolver over `root`.
    pub fn new(root: ObjectRef) -> Self {
        Self {
            root,
            skeleton: None,
            morph_target_influences: HashMap::new(),
            clones: HashMap::new(),
            properties: HashMap::new(),
        }
    }

    /// `root.skeleton`, so `findNode` can reach a bone that is not under the
    /// root (Three searches the skeleton first).
    pub fn with_skeleton(mut self, skeleton: Rc<RefCell<Skeleton>>) -> Self {
        self.skeleton = Some(skeleton);
        self
    }

    /// Register a node's `morphTargetInfluences`, so a
    /// `<node>.morphTargetInfluences` track can resolve.
    pub fn add_morph_target_influences(
        &mut self,
        node: &ObjectRef,
        influences: Rc<RefCell<Vec<f64>>>,
    ) -> &mut Self {
        self.morph_target_influences
            .insert(node.borrow().id, influences);
        self
    }

    /// Let the id key of `source` find `clone` under a root without `source`.
    pub(crate) fn add_clone(&mut self, source: u32, clone: u32) {
        self.clones.entry(source).or_default().push(clone);
    }

    /// Bind `<node>.<name>` tracks to `values`, for a property that does not
    /// live on the node: `camera.fov`, `scene.backgroundIntensity`, or one the
    /// application invents. Copy the values back after `mixer.update()`.
    pub fn add_property(
        &mut self,
        node: &ObjectRef,
        name: &str,
        values: Rc<RefCell<Vec<f64>>>,
    ) -> &mut Self {
        self.properties
            .insert((node.borrow().id, name.to_string()), values);
        self
    }

    /// `node.skeleton`.
    fn skeleton_of(&self, node: &ObjectRef) -> Option<Rc<RefCell<Skeleton>>> {
        let own = node
            .borrow()
            .skinned_mesh()
            .and_then(|skin| skin.skeleton.clone());
        own.or_else(|| {
            self.skeleton
                .clone()
                .filter(|_| ObjectRef::ptr_eq(node, &self.root))
        })
    }

    /// `PropertyBinding.findNode( root, nodeName )`.
    pub fn find_node(&self, node_name: Option<&str>) -> Option<ObjectRef> {
        let name = match node_name {
            // `nodeName === undefined || nodeName === '' || nodeName === '.' ||
            //  nodeName === - 1 || nodeName === root.name`
            None | Some("") | Some(".") | Some("-1") => return Some(self.root.clone()),
            Some(name) if name == self.root.borrow().name => return Some(self.root.clone()),
            Some(name) => name,
        };

        // `// search into skeleton bones.`
        if let Some(skeleton) = self.skeleton_of(&self.root) {
            if let Some(bone) = skeleton.borrow().get_bone_by_name(name) {
                return Some(bone);
            }
        }

        // `// search into node subtree.`
        if let Some(found) = search_node_subtree(&self.root.children(), name) {
            return Some(found);
        }

        // Fallback for unnamed nodes bound by their unique `Object3D::id` key
        // (three.js falls back to `node.uuid`).
        if let Some(id) = name
            .strip_prefix(UNNAMED_NODE_KEY_PREFIX)
            .and_then(|s| s.parse::<u32>().ok())
        {
            let clones = self.clones.get(&id).into_iter().flatten().copied();
            return std::iter::once(id).chain(clones).find_map(|id| {
                if self.root.borrow().id == id {
                    return Some(self.root.clone());
                }
                search_node_subtree_by_id(&self.root.children(), id)
            });
        }

        None
    }
}

fn search_node_subtree_by_id(children: &[ObjectRef], id: u32) -> Option<ObjectRef> {
    for child in children {
        if child.borrow().id == id {
            return Some(child.clone());
        }
        if let Some(result) = search_node_subtree_by_id(&child.children(), id) {
            return Some(result);
        }
    }
    None
}

/// `PropertyBinding.findNode`'s inner `searchNodeSubtree`. Note it does *not*
/// test the root itself, and does not look at nested skeletons.
fn search_node_subtree(children: &[ObjectRef], name: &str) -> Option<ObjectRef> {
    for child in children {
        if child.borrow().name == name {
            return Some(child.clone());
        }

        if let Some(result) = search_node_subtree(&child.children(), name) {
            return Some(result);
        }
    }

    None
}

/// Properties `RenderObject.getMaterialCacheKey()` skips.
const OUTSIDE_CACHE_KEY: [&str; 2] = ["visible", "opacity"];

/// Properties whose own setter raises `material.version`, however written.
const VERSIONED_SETTERS: [&str; 9] = [
    "alphaTest",
    "anisotropy",
    "clearcoat",
    "diffuseRoughness",
    "dispersion",
    "iridescence",
    "retroreflectivity",
    "sheen",
    "transmission",
];

fn material_update(name: &str, bracket: bool) -> MaterialUpdate {
    if VERSIONED_SETTERS.contains(&name) {
        MaterialUpdate::PositiveThreshold
    } else if bracket || OUTSIDE_CACHE_KEY.contains(&name) {
        MaterialUpdate::None
    } else {
        MaterialUpdate::CacheKey
    }
}

/// Properties `Texture.updateMatrix()` reads.
const UV_TRANSFORM: [&str; 4] = ["offset", "repeat", "center", "rotation"];

impl SceneResolver {
    /// `node[ propertyName ]`.
    fn node_owner(&self, node: ObjectRef, name: &str) -> Option<Owner> {
        let id = node.borrow().id;
        if let Some(values) = self.properties.get(&(id, name.to_string())) {
            return Some(Owner::Shared(values.clone()));
        }
        if name == "morphTargetInfluences" {
            let shared = self.morph_target_influences.get(&id).cloned();
            return Some(Owner::Morph { node, shared });
        }
        Some(Owner::Node {
            node,
            access: node_accessor(name)?,
            sync: match name {
                "quaternion" => RotationSync::FromQuaternion,
                "rotation" => RotationSync::FromEuler,
                _ => RotationSync::None,
            },
        })
    }

    /// The `switch ( objectName )` of `bind()`, then `propertyName` on the
    /// object it lands on.
    fn owner(&self, node: ObjectRef, parsed: &ParsedTrackName) -> Option<Owner> {
        let name = parsed.property_name.as_str();
        let index = parsed.object_index.as_deref();

        match (parsed.object_name.as_deref(), index) {
            // `.material[opacity]` is an element of `node.material`, so
            // three.js marks the node and leaves `material.needsUpdate` alone.
            (None, _) if name == "material" => {
                let element = parsed.property_index.as_deref()?;
                Some(Owner::Material {
                    node,
                    index: None,
                    access: material_accessor(element)?,
                    update: material_update(element, true),
                    marks_node: true,
                })
            }
            (None, _) => self.node_owner(node, name),
            (Some("material"), index) => Some(Owner::Material {
                node,
                index: index.map(str::parse).transpose().ok()?,
                access: material_accessor(name)?,
                update: material_update(name, false),
                marks_node: false,
            }),
            (Some("map"), None) => {
                let map = node.borrow().material()?.map.clone()?;
                Some(Owner::Texture {
                    map,
                    access: texture_accessor(name)?,
                    moves_uv: UV_TRANSFORM.contains(&name),
                })
            }
            (Some("bones"), Some(index)) => {
                let skeleton = self.skeleton_of(&node)?;
                let skeleton = skeleton.borrow();
                let bone = skeleton
                    .get_bone_by_name(index)
                    .or_else(|| skeleton.bones.get(index.parse::<usize>().ok()?).cloned())?;
                self.node_owner(bone, name)
            }
            (Some("children"), Some(index)) => {
                let child = node.children().get(index.parse::<usize>().ok()?).cloned()?;
                self.node_owner(child, name)
            }
            // `materials` needs `material.materials`, which r187 has no
            // class for, so three.js never binds it either.
            _ => None,
        }
    }
}

impl TargetResolver for SceneResolver {
    fn resolve(&mut self, parsed: &ParsedTrackName) -> Option<Box<dyn BindingTarget>> {
        let node = self.find_node(parsed.node_name.as_deref())?;
        let owner = self.owner(node, parsed)?;
        let whole_value = parsed.object_name.is_none() && parsed.property_name == "material";
        let element = parsed.property_index.as_deref().filter(|_| !whole_value);
        let target = PropertyTarget::new(owner, element)?;
        // Only primitives can be written as an element.
        (!whole_value || target.value_size() == 1).then(|| Box::new(target) as _)
    }
}
