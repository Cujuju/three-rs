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
use crate::animation::property_target::{Owner, PropertyTarget, RotationSync, SharedValues};
use crate::core::ObjectRef;
use crate::objects::Skeleton;

const NODE_ID_KEY: &str = "__three_rs_node_id_";

/// The track name of a node that may share its name with others, where three
/// has `node.uuid`.
pub(crate) fn node_id_key(id: u32) -> String {
    format!("{NODE_ID_KEY}{id}")
}

/// `node.name === nodeName || node.uuid === nodeName`.
fn is_called(node: &ObjectRef, name: &str) -> bool {
    let node = node.borrow();
    let id = name.strip_prefix(NODE_ID_KEY);
    node.name == name || id.is_some_and(|id| id.parse() == Ok(node.id))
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
}

impl SceneResolver {
    /// A resolver over `root`.
    pub fn new(root: ObjectRef) -> Self {
        Self {
            root,
            skeleton: None,
            morph_target_influences: HashMap::new(),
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
            Some(name) if is_called(&self.root, name) => return Some(self.root.clone()),
            Some(name) => name,
        };

        // `// search into skeleton bones.`
        if let Some(skeleton) = self.skeleton_of(&self.root) {
            if let Some(bone) = skeleton.borrow().get_bone_by_name(name) {
                return Some(bone);
            }
        }

        // `// search into node subtree.`
        search_node_subtree(&self.root.children(), name)
    }
}

/// `PropertyBinding.findNode`'s inner `searchNodeSubtree`. Note it does *not*
/// test the root itself, and does not look at nested skeletons.
fn search_node_subtree(children: &[ObjectRef], name: &str) -> Option<ObjectRef> {
    for child in children {
        if is_called(child, name) {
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
            // three.js leaves `material.needsUpdate` alone.
            (None, _) if name == "material" => Some(Owner::Material {
                node,
                index: None,
                access: material_accessor(parsed.property_index.as_deref()?)?,
                in_cache_key: false,
            }),
            (None, _) => self.node_owner(node, name),
            (Some("material"), index) => Some(Owner::Material {
                node,
                index: index.map(str::parse).transpose().ok()?,
                access: material_accessor(name)?,
                in_cache_key: !OUTSIDE_CACHE_KEY.contains(&name),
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
            // `materials` needs `material.materials`, which three.js has no
            // class for, so it never binds.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::Group;

    #[test]
    fn an_id_finds_the_node_whatever_its_name() {
        let root = Group::new();
        let twins = [Group::new(), Group::new()];
        for twin in &twins {
            twin.borrow_mut().name = "twin".to_string();
            root.add(twin);
        }
        let resolver = SceneResolver::new(root.clone());
        for node in twins.iter().chain([&root]) {
            let found = resolver.find_node(Some(&node_id_key(node.borrow().id)));
            assert!(ObjectRef::ptr_eq(&found.unwrap(), node));
        }
        assert!(resolver.find_node(Some(NODE_ID_KEY)).is_none());
    }
}
