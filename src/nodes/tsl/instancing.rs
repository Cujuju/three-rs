//! `src/nodes/accessors/Instance.js`: `instance( matrices, colors )` and
//! `instancedMesh( mesh )`, the vertex statements that place one instance.
//!
//! `NodeMaterial.setupPosition()` runs the same statements for an
//! [`InstancedMesh`](crate::objects::InstancedMesh) by itself; these are for
//! a material that places instances from attributes of its own.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use super::*;
use crate::core::{ObjectRef, StorageBufferAttribute};
use crate::nodes::node::LiveAttribute;
use crate::objects::InstancedBufferAttribute;

/// Floats in one instance matrix.
const MATRIX_ITEM_SIZE: usize = 16;
/// Floats in one instance colour.
const COLOR_ITEM_SIZE: usize = 3;

/// What [`instance`] reads per instance: three's `InstancedBufferAttribute`
/// or `StorageInstancedBufferAttribute`.
#[derive(Clone)]
pub struct InstanceAttribute(Source);

#[derive(Clone)]
enum Source {
    /// Read at every draw, so writes through the handle are uploaded.
    Attribute(LiveAttribute),
    /// `isStorageInstancedBufferAttribute`: a kernel may write it.
    Storage(StorageBufferAttribute),
}

impl From<Rc<RefCell<InstancedBufferAttribute>>> for InstanceAttribute {
    fn from(attribute: Rc<RefCell<InstancedBufferAttribute>>) -> Self {
        Self(Source::Attribute(LiveAttribute::new(move || {
            attribute.borrow().snapshot()
        })))
    }
}

/// # Panics
///
/// If the attribute is not a `StorageInstancedBufferAttribute`
/// ([`StorageBufferAttribute::new_instanced`]).
impl From<StorageBufferAttribute> for InstanceAttribute {
    fn from(attribute: StorageBufferAttribute) -> Self {
        assert!(
            attribute.is_instanced(),
            "three-rs: instance() takes a StorageBufferAttribute made with new_instanced()"
        );
        Self(Source::Storage(attribute))
    }
}

impl InstanceAttribute {
    fn assert_item_size(&self, item_size: usize, what: &str) {
        let actual = match &self.0 {
            Source::Attribute(attribute) => attribute.read().item_size,
            Source::Storage(attribute) => attribute.item_size,
        };
        assert_eq!(
            actual, item_size,
            "three-rs: instance() {what} have itemSize {item_size}"
        );
    }

    /// `createInstanceMatrixNode( builder, instanceMatrix )`.
    fn matrix(&self, count: usize) -> NodeRef {
        match &self.0 {
            Source::Storage(attribute) => storage_element_of(attribute, Type::Mat4),
            Source::Attribute(attribute) => {
                instance_matrix_from(BufferSource::InstancedAttribute(attribute.clone()), count)
            }
        }
    }

    /// `getPreviousInstance( … )`: last frame's matrices. three clones a
    /// storage attribute's CPU array, so what a kernel wrote is not in it.
    fn previous_matrix(&self, count: usize) -> NodeRef {
        match &self.0 {
            Source::Storage(attribute) => {
                // Instance.js copies the CPU matrices, independently of GPU writes.
                let source = attribute.clone();
                let components = count * MATRIX_ITEM_SIZE;
                let copy = RefCell::new(InstancedBufferAttribute::new(
                    source.array()[..components].to_vec(),
                    MATRIX_ITEM_SIZE,
                ));
                let revision = std::cell::Cell::new(source.version());
                let live = LiveAttribute::new(move || {
                    let mut copy = copy.borrow_mut();
                    if revision.get() != source.version() {
                        copy.array_mut()
                            .copy_from_slice(&source.array()[..components]);
                        revision.set(source.version());
                    }
                    copy.snapshot()
                });
                instance_matrix_from(BufferSource::PreviousInstancedAttribute(live), count)
            }
            Source::Attribute(attribute) => instance_matrix_from(
                BufferSource::PreviousInstancedAttribute(attribute.clone()),
                count,
            ),
        }
    }

    /// The `vec3` of `colors`: storage, or an instanced vertex attribute
    /// whatever the count.
    fn color(&self) -> NodeRef {
        match &self.0 {
            Source::Storage(attribute) => storage_element_of(attribute, Type::Vec3),
            Source::Attribute(attribute) => {
                let buffer = Rc::new(InstanceBuffer {
                    id: crate::nodes::node::BufferId::next(),
                    source: BufferSource::InstancedAttribute(attribute.clone()),
                    count: attribute.read().count().max(1),
                    item_size: COLOR_ITEM_SIZE,
                    per_vertex: false,
                });
                instanced_attribute(&buffer, 0, Type::Vec3)
            }
        }
    }
}

/// `storage( attribute, type, count ).element( instanceIndex )`.
fn storage_element_of(attribute: &StorageBufferAttribute, ty: Type) -> NodeRef {
    storage(attribute, ty, attribute.count().max(1)).element(instance_index())
}

/// `instance( matrices, colors )`: moves `positionLocal` and `normalLocal`
/// into the instance's place and writes the `vInstanceColor` varying.
///
/// The node is a statement. Run it ahead of the position it changes, and set
/// the mesh's own instance count:
///
/// ```no_run
/// use std::{cell::RefCell, rc::Rc};
/// use three_rs::nodes::{tsl::*, Type};
/// use three_rs::materials::MeshBasicNodeMaterial;
/// use three_rs::objects::InstancedBufferAttribute;
///
/// let matrices = Rc::new(RefCell::new(InstancedBufferAttribute::new(vec![0.0; 64], 16)));
/// let colors = Rc::new(RefCell::new(InstancedBufferAttribute::new(vec![1.0; 12], 3)));
/// let mut material = MeshBasicNodeMaterial::new();
/// material.position_node = Some(block(
///     vec![instance(matrices.clone(), Some(colors.into()))],
///     position_local(),
/// ));
/// material.color_node = Some(varying_property("vInstanceColor", Type::Vec3, false));
/// // Later writes through `matrices` reach the next draw.
/// matrices.borrow_mut().array_mut()[12] = 1.0;
/// ```
///
/// Matrices are a uniform buffer up to the device's uniform binding limit and
/// four interleaved vertex attributes over it. The normal is left alone on a
/// geometry without one. Under an MRT with a `velocity` output,
/// `positionPrevious` is placed by last frame's matrices.
///
/// The element count is fixed when the node is first built: an attribute
/// must not shrink afterwards.
///
/// # Panics
///
/// If `matrices` is not of itemSize 16, or `colors` not of itemSize 3.
pub fn instance(
    matrices: impl Into<InstanceAttribute>,
    colors: Option<InstanceAttribute>,
) -> NodeRef {
    let matrices = matrices.into();
    matrices.assert_item_size(MATRIX_ITEM_SIZE, "matrices");
    if let Some(colors) = &colors {
        colors.assert_item_size(COLOR_ITEM_SIZE, "colors");
    }
    custom(InstanceNode {
        matrices,
        colors,
        matrix: OnceCell::new(),
        previous: OnceCell::new(),
        color: OnceCell::new(),
    })
}

/// `instancedMesh( mesh )`: [`instance`] over `mesh.instanceMatrix` and
/// `mesh.instanceColor`, for a material drawing something other than `mesh`.
/// The renderer already places an `InstancedMesh`'s own instances.
///
/// Whether there are colours is read here, as three reads it when it builds.
///
/// # Panics
///
/// If `mesh` is not an `InstancedMesh`, or is dropped before a draw that
/// reads it.
pub fn instanced_mesh(mesh: &ObjectRef) -> NodeRef {
    type Pick = fn(&crate::core::Object3D) -> Option<&InstancedBufferAttribute>;
    let attribute = |pick: Pick| {
        let mesh = mesh.downgrade();
        InstanceAttribute(Source::Attribute(LiveAttribute::new(move || {
            let mesh = mesh
                .upgrade()
                .expect("three-rs: instancedMesh( mesh ) outlived its mesh");
            let object = mesh.borrow();
            pick(&object)
                .expect("three-rs: instancedMesh( mesh ) lost an attribute it was built with")
                .snapshot()
        })))
    };
    let (is_instanced, has_color) = {
        let object = mesh.borrow();
        (
            object.instance_matrix().is_some(),
            object.instance_color().is_some(),
        )
    };
    assert!(
        is_instanced,
        "three-rs: instancedMesh() takes an InstancedMesh"
    );
    instance(
        attribute(|object| object.instance_matrix()),
        has_color.then(|| attribute(|object| object.instance_color())),
    )
}

/// The body of `instance`, which asks the builder about the geometry and the
/// pass. Its buffers are made once, so every build binds the same ones.
struct InstanceNode {
    matrices: InstanceAttribute,
    colors: Option<InstanceAttribute>,
    matrix: OnceCell<(NodeRef, usize)>,
    previous: OnceCell<NodeRef>,
    color: OnceCell<NodeRef>,
}

impl CustomNode for InstanceNode {
    fn type_name(&self) -> &'static str {
        "InstanceNode"
    }

    fn node_type(&self) -> Type {
        Type::Void
    }

    fn setup(&self, builder: &crate::nodes::NodeBuilder) -> NodeRef {
        // BufferAttribute.copy preserves the declaration even when its array grows.
        let (matrix, count) = self.matrix.get_or_init(|| {
            let count = match &self.matrices.0 {
                Source::Attribute(attribute) => attribute.read().count(),
                Source::Storage(attribute) => attribute.count(),
            };
            (self.matrices.matrix(count), count)
        });
        let previous = builder.needs_previous_data().then(|| {
            self.previous
                .get_or_init(|| self.matrices.previous_matrix(*count))
        });
        let mut statements = instance_transform(matrix, previous, builder.geometry_has_normal());
        if let Some(colors) = &self.colors {
            let color = self.color.get_or_init(|| colors.color());
            statements
                .push(varying_property("vInstanceColor", Type::Vec3, false).assign(color.clone()));
        }
        block(statements, expression("", Type::Void))
    }
}

/// The position, previous-position and normal statements of `instance()`.
pub(crate) fn instance_transform(
    matrix: &NodeRef,
    previous: Option<&NodeRef>,
    has_normal: bool,
) -> Vec<NodeRef> {
    let transform = |matrix: &NodeRef, position: NodeRef| {
        position.assign(
            matrix
                .mul(vec4_join(vec![position.clone(), float(1.0)]))
                .xyz(),
        )
    };
    let mut statements = vec![transform(matrix, position_local())];
    if let Some(previous) = previous {
        statements.push(transform(previous, position_previous()));
    }
    if has_normal {
        // `transformNormal( normalLocal, instanceMatrixNode )`.
        let m3 = join(
            Type::Mat3,
            (0..3)
                .map(|column| matrix.element_node(int(column)).xyz())
                .collect(),
        );
        let inverse_transpose = transpose(inverse(m3));
        statements.push(normal_local().assign(inverse_transpose.mul(normal_local()).normalize()));
    }
    statements
}
