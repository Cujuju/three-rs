//! The getter / setter half of `three.js/src/animation/PropertyBinding.js`:
//! one resolved property, with the `needsUpdate` / `matrixWorldNeedsUpdate`
//! its owner wants after a write.

use std::cell::RefCell;
use std::rc::Rc;

use crate::animation::binding_target::BindingTarget;
use crate::animation::property_access::Accessor;
use crate::animation::property_value::PropertyValue;
use crate::core::{Object3D, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::objects::Payload;
use crate::textures::{Texture, TextureInner};

/// An animated array owned outside the tree.
pub(crate) type SharedValues = Rc<RefCell<Vec<f64>>>;

/// What `Quaternion._onChangeCallback` and `Euler._onChangeCallback` do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RotationSync {
    /// Neither orientation property was written.
    None,
    /// `rotation` follows `quaternion`.
    FromQuaternion,
    /// `quaternion` follows `rotation`.
    FromEuler,
}

/// How a material write can invalidate its shader.
#[derive(Clone, Copy)]
pub(crate) enum MaterialUpdate {
    None,
    CacheKey,
    PositiveThreshold,
}

/// `targetObject` and `resolvedProperty`.
pub(crate) enum Owner {
    /// A property of the node or of its payload.
    Node {
        /// The node.
        node: ObjectRef,
        /// The property.
        access: Accessor<Object3D>,
        /// Which orientation property to refresh.
        sync: RotationSync,
    },
    /// A property of the node's material.
    Material {
        /// The node.
        node: ObjectRef,
        /// `objectIndex` into an array of materials.
        index: Option<usize>,
        /// The property.
        access: Accessor<MeshBasicNodeMaterial>,
        /// Whether three.js can rebuild the program after this write.
        update: MaterialUpdate,
        /// Whether three.js counts the write as one to the node.
        marks_node: bool,
    },
    /// A property of a texture.
    Texture {
        /// The texture.
        map: Texture,
        /// The property.
        access: Accessor<TextureInner>,
        /// Whether `texture.matrix` is built from the property.
        moves_uv: bool,
    },
    /// `morphTargetInfluences`.
    Morph {
        /// The node.
        node: ObjectRef,
        /// The array registered for the node, kept equal to the mesh's own.
        shared: Option<SharedValues>,
    },
    /// An array registered under a property name.
    Shared(SharedValues),
}

/// One bound property, whole or a single element of it.
pub(crate) struct PropertyTarget {
    owner: Owner,
    element: Option<usize>,
}

impl PropertyTarget {
    /// Binds `owner`, or the element `property_index` names. `None` when the
    /// owner lacks the property or the element.
    pub(crate) fn new(owner: Owner, property_index: Option<&str>) -> Option<Self> {
        let mut target = Self {
            owner,
            element: None,
        };
        target.element = match property_index {
            None => {
                target.with_value(|_| ())?;
                None
            }
            Some(index) => {
                let by_name = target.morph_index(index);
                Some(match by_name {
                    Some(element) => element,
                    None => target.with_value(|value| value.element(index))??,
                })
            }
        };
        Some(target)
    }

    /// `targetObject.morphTargetDictionary[ propertyIndex ]`.
    fn morph_index(&self, name: &str) -> Option<usize> {
        let Owner::Morph { node, .. } = &self.owner else {
            return None;
        };
        let object = node.borrow();
        let dictionary = match &object.payload {
            Payload::SkinnedMesh(skin) => &skin.morph_target_dictionary,
            payload => &payload.mesh()?.morph_target_dictionary,
        };
        let count = self.with_value(|value| value.len())?;
        dictionary
            .iter()
            .rfind(|(key, _)| key == name)
            .map(|&(_, index)| index)
            .filter(|&index| index < count)
    }

    /// Runs `f` on the property, or returns `None` if it is gone.
    fn with_value<R>(&self, f: impl FnOnce(&mut PropertyValue<'_>) -> R) -> Option<R> {
        match &self.owner {
            Owner::Node { node, access, .. } => {
                let mut object = node.borrow_mut();
                access(&mut object).map(|mut value| f(&mut value))
            }
            Owner::Material {
                node,
                index,
                access,
                ..
            } => {
                let mut object = node.borrow_mut();
                let material = object.payload.material_at_mut(*index)?;
                access(material).map(|mut value| f(&mut value))
            }
            Owner::Texture { map, access, .. } => {
                let mut inner = map.borrow_mut_inner();
                access(&mut inner).map(|mut value| f(&mut value))
            }
            Owner::Morph { node, shared } => {
                let mut influences = morph_influences(node, shared.as_ref())?;
                Some(f(&mut PropertyValue::Array(&mut influences)))
            }
            Owner::Shared(values) => Some(f(&mut PropertyValue::Array(&mut values.borrow_mut()))),
        }
    }

    fn write(&self, value: &mut PropertyValue<'_>, source: &[f64]) {
        match self.element {
            Some(element) => value.write_element(element, source[0]),
            None => value.write(source),
        }
    }
}

/// `node.morphTargetInfluences`, or `None` for a node that has none.
fn morph_influences(node: &ObjectRef, shared: Option<&SharedValues>) -> Option<Vec<f64>> {
    let own = node.borrow().payload.morph_target_influences();
    match shared {
        Some(shared) if shared.borrow().len() != own.len() => Some(shared.borrow().clone()),
        _ => (!own.is_empty()).then_some(own),
    }
}

/// `node.morphTargetInfluences = influences`, on the mesh and the shared array.
fn set_morph_influences(node: &ObjectRef, shared: Option<&SharedValues>, influences: &[f64]) {
    if let Some(shared) = shared {
        shared.borrow_mut().copy_from_slice(influences);
    }
    let mut object = node.borrow_mut();
    let own = match &mut object.payload {
        Payload::SkinnedMesh(skin) => &mut *skin.morph_target_influences.borrow_mut(),
        payload => match payload.mesh_mut() {
            Some(mesh) => &mut mesh.morph_target_influences,
            None => return,
        },
    };
    own.clear();
    own.extend_from_slice(influences);
}

impl BindingTarget for PropertyTarget {
    fn get_value(&self, buffer: &mut [f64], offset: usize) {
        let out = &mut buffer[offset..];
        self.with_value(|value| match self.element {
            Some(element) => out[0] = value.read_element(element),
            None => value.read(out),
        });
    }

    fn set_value(&mut self, buffer: &[f64], offset: usize) {
        let source = &buffer[offset..];
        match &self.owner {
            Owner::Node { node, sync, .. } => {
                self.with_value(|value| self.write(value, source));
                let mut object = node.borrow_mut();
                match sync {
                    RotationSync::None => {}
                    RotationSync::FromQuaternion => object.sync_rotation_from_quaternion(),
                    RotationSync::FromEuler => {
                        let rotation = object.rotation;
                        object.quaternion.set_from_euler(&rotation);
                    }
                }
                object.matrix_world_needs_update = true;
            }
            Owner::Material {
                node,
                index,
                update,
                marks_node,
                ..
            } => {
                let rebuild = self.with_value(|value| {
                    if value.len() != 1 {
                        self.write(value, source);
                        return false;
                    }
                    let before = value.read_element(0);
                    self.write(value, source);
                    let after = value.read_element(0);
                    match update {
                        MaterialUpdate::None => false,
                        MaterialUpdate::CacheKey => value.changes_program(before, after),
                        MaterialUpdate::PositiveThreshold => (before > 0.0) != (after > 0.0),
                    }
                });
                let mut object = node.borrow_mut();
                object.matrix_world_needs_update |= *marks_node;
                if rebuild == Some(true) {
                    if let Some(material) = object.payload.material_at_mut(*index) {
                        material.set_needs_update();
                    }
                }
            }
            Owner::Texture { map, moves_uv, .. } => {
                self.with_value(|value| self.write(value, source));
                if *moves_uv {
                    map.update_matrix();
                }
            }
            Owner::Morph { node, shared } => {
                let influences = self.with_value(|value| {
                    self.write(value, source);
                    let mut influences = vec![0.0; value.len()];
                    value.read(&mut influences);
                    influences
                });
                if let Some(influences) = influences {
                    set_morph_influences(node, shared.as_ref(), &influences);
                    node.borrow_mut().matrix_world_needs_update = true;
                }
            }
            Owner::Shared(_) => {
                self.with_value(|value| self.write(value, source));
            }
        }
    }

    fn value_size(&self) -> usize {
        match self.element {
            Some(_) => 1,
            None => self.with_value(|value| value.len()).unwrap_or(0),
        }
    }

    fn is_text(&self) -> bool {
        self.with_value(|value| matches!(value, PropertyValue::Text(_))) == Some(true)
    }
}
