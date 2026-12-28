//! Port of `three.js/src/nodes/accessors/Skinning.js` — `skinning()`, the
//! statements `NodeMaterial.setupPosition()` runs after morphing and before
//! `positionNode`, and `computeSkinning()`.
//!
//! The bone matrices are always read from the skeleton's bone texture. Three
//! used a uniform buffer for a skeleton that fitted one until r188.

use crate::nodes::node::{TextureSource, Type, UniformGroup, UniformSource};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

/// What `skinning()` reads off the builder at setup time, and so belongs in
/// the render object's cache key. The bone count is not here: the texture's
/// size is read in the shader.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct SkinEntry {
    /// `builder.needsPreviousData()`: the renderer's MRT has a `velocity`
    /// output, so `positionPrevious` is skinned with last frame's bones as
    /// well. Part of the key, because it adds a binding.
    pub previous: bool,
}

/// One `getBoneTextureMatrices( boneTexture ).element( i )`: the four texels
/// that are a bone's matrix, and the `toConst()`s that find them.
struct Bone {
    /// `size`, `j`, `y`, `x`, in declaration order.
    consts: [NodeRef; 4],
    matrix: NodeRef,
}

fn bone(texture: &TextureSource, index: NodeRef) -> Bone {
    let size = to_const(
        None,
        texture_size(texture.clone(), int(0)).x().to(Type::I32),
    );
    let j = to_const(None, index.to(Type::I32).mul(int(4)));
    let y = to_const(None, j.div(size.clone()));
    let x = to_const(None, j.sub(y.mul(size.clone())));
    let column =
        |x: NodeRef| texture_load_float_texel(texture, join(Type::IVec2, vec![x, y.clone()]));
    let matrix = join(
        Type::Mat4,
        vec![
            column(x.clone()),
            column(x.add(int(1))),
            column(x.add(int(2))),
            column(x.add(int(3))),
        ],
    );
    Bone {
        consts: [size, j, y, x],
        matrix,
    }
}

fn bones(texture: &TextureSource, skin_index: &NodeRef) -> [Bone; 4] {
    [
        bone(texture, skin_index.x()),
        bone(texture, skin_index.y()),
        bone(texture, skin_index.z()),
        bone(texture, skin_index.w()),
    ]
}

fn weights(skin_weight: &NodeRef) -> [NodeRef; 4] {
    [
        skin_weight.x(),
        skin_weight.y(),
        skin_weight.z(),
        skin_weight.w(),
    ]
}

fn add_all(terms: impl Iterator<Item = NodeRef>) -> NodeRef {
    terms
        .reduce(|a, b| a.add(b))
        .expect("three-rs: four bone terms")
}

/// `getSkinnedPosition()`. The bones' consts are stack statements in three, so
/// they come back beside the value for the caller to push ahead of it.
fn skinned_position(
    texture: &TextureSource,
    position: NodeRef,
    bind_matrix: &NodeRef,
    bind_matrix_inverse: &NodeRef,
    skin_index: &NodeRef,
    skin_weight: &NodeRef,
) -> (Vec<NodeRef>, NodeRef) {
    let bones = bones(texture, skin_index);
    // `bindMatrix.mul( position )` — a `mat4` times a `vec3` is the `vec4`
    // `NodeBuilder.format()` pads with 1.0.
    let skin_vertex = bind_matrix.mul(vec4_join(vec![position, float(1.0)]));
    // The matrix comes first in the source and second in the generated WGSL:
    // `OperatorNode.generate()` swaps a matrix-times-float round. See
    // `builder.rs`' `Node::Op`.
    let skinned = add_all(
        bones
            .iter()
            .zip(weights(skin_weight))
            .map(|(bone, weight)| bone.matrix.mul(weight).mul(skin_vertex.clone())),
    );
    let consts = bones.into_iter().flat_map(|bone| bone.consts).collect();
    (consts, bind_matrix_inverse.mul(skinned).xyz())
}

/// `skinning( skinnedMesh )` — the vertex statements, in Three's order.
/// `has_normal` and `has_tangent` are `builder.hasGeometryAttribute()`.
pub fn skinning(entry: &SkinEntry, has_normal: bool, has_tangent: bool) -> Vec<NodeRef> {
    let skin_index = attribute("skinIndex", Type::UVec4);
    let skin_weight = attribute("skinWeight", Type::Vec4);
    // `reference( 'bindMatrix', 'mat4' )`: a plain object-group uniform here,
    // because the port's renderer resolves uniforms by source rather than by
    // walking a property path off the object.
    let object_mat4 =
        |source: UniformSource| uniform(source, Type::Mat4, UniformGroup::Object, None);
    let bind_matrix = object_mat4(UniformSource::BindMatrix);
    let bind_matrix_inverse = object_mat4(UniformSource::BindMatrixInverse);

    let mut statements = Vec::new();

    // `positionPrevious.assign( previousSkinnedPosition )`, ahead of the
    // current skinning.
    if entry.previous {
        // An attached mesh's `bindMatrixInverse` follows its `matrixWorld`, so
        // last frame's bones go with last frame's inverse. `bindMatrix` is
        // fixed when the skeleton is bound; three uses the current one.
        let (consts, previous) = skinned_position(
            &TextureSource::PreviousBones,
            position_previous(),
            &bind_matrix,
            &object_mat4(UniformSource::PreviousBindMatrixInverse),
            &skin_index,
            &skin_weight,
        );
        statements.extend(consts);
        statements.push(position_previous().assign(previous));
    }

    let (consts, position) = skinned_position(
        &TextureSource::Bones,
        position_local(),
        &bind_matrix,
        &bind_matrix_inverse,
        &skin_index,
        &skin_weight,
    );
    statements.extend(consts);
    statements.push(position_local().assign(position));

    // --- getSkinnedNormalAndTangent()
    //
    // `skinWeight.x.mul( boneMatX )` — the same product the other way round,
    // which is the form that generates without enclosing parentheses. Three
    // reads the bones a second time here rather than reusing the position's,
    // and then re-emits the whole `mat4` once per column of the `mat3`; both
    // are reproduced so the statement matches the dump.
    if has_normal {
        let skin_matrix = add_all(
            bones(&TextureSource::Bones, &skin_index)
                .into_iter()
                .zip(weights(&skin_weight))
                .map(|(bone, weight)| weight.mul(bone.matrix)),
        );
        let skin_matrix = bind_matrix_inverse.mul(skin_matrix).mul(bind_matrix);
        let skin_matrix3 = join(
            Type::Mat3,
            vec![
                skin_matrix.element(0).xyz(),
                skin_matrix.element(1).xyz(),
                skin_matrix.element(2).xyz(),
            ],
        );
        statements.push(normal_local().assign(skin_matrix3.mul(normal_local())));
        if has_tangent {
            statements.push(tangent_local().assign(skin_matrix3.mul(tangent_local())));
        }
    }

    statements
}

/// `computeSkinning( skinnedMesh, toPosition = null )` — `SkinningNode` in
/// compute mode: `getSkinnedPosition()` over storage copies of the geometry's
/// `position`, `skinIndex` and `skinWeight` rather than vertex attributes,
/// indexed by `instanceIndex`. The value is the skinned position in the
/// mesh's local space (a `vec3`), for a kernel to write where it likes.
///
/// Three builds each storage buffer as `new InstancedBufferAttribute( array,
/// itemSize )` over the geometry attribute's own array, so every
/// `computeSkinning()` call gets its own GPU copies — `webgpu_skinning_points`
/// calls it twice per mesh (the per-frame kernel and its `onInit`) and the
/// dump has two sets of bindings. The same here.
///
/// `bindMatrix` / `bindMatrixInverse` are read off the mesh whenever the
/// kernel's object buffer is written, and the bone matrices come from the
/// bone texture of the mesh's skeleton, updated once per frame by the renderer
/// (`SkinningNode.update()`'s `skeleton.update()`), since the mesh itself is
/// usually hidden and never reaches the render list.
///
/// # Panics
///
/// If `mesh` is not a skinned mesh with a skeleton and skin attributes.
pub fn compute_skinning(mesh: &crate::core::ObjectRef) -> NodeRef {
    use crate::nodes::node::{LiveValue, SkeletonRef};
    use crate::objects::Payload;

    let (geometry, skeleton) = match &mesh.borrow().payload {
        Payload::SkinnedMesh(skinned) => (
            skinned.mesh.geometry.clone(),
            skinned
                .skeleton
                .clone()
                .expect("three-rs: computeSkinning() on a SkinnedMesh with no skeleton"),
        ),
        _ => panic!("three-rs: computeSkinning() needs a SkinnedMesh"),
    };
    let attribute = |name: &str| {
        geometry
            .get_attribute(name)
            .unwrap_or_else(|| panic!("three-rs: computeSkinning() needs `{name}`"))
    };
    // `storage( attribute, 'vec3' / 'vec4' )` reads floats; the port hands
    // the values over as floats whatever the array (a normalized `Uint16Array`
    // skinWeight from `BufferGeometryLoader`, an interleaved position), which
    // is what three's typed `getX()` would read.
    let position = storage_f32(&attribute("position").to_f32_items(), Type::Vec3).to_read_only();
    // `skinIndex` is a `Uint16Array` in three (a `Uint32Array` from the
    // port's glTF loader, a `Float32Array` from hand-built geometry);
    // `storage( …, 'uvec4' )` over it is a `u32` array on the GPU.
    let indices: Vec<u32> = {
        let data = attribute("skinIndex").data();
        (0..data.len()).map(|i| data.get(i) as u32).collect()
    };
    let skin_index = storage_data(&indices, Type::UVec4).to_read_only();
    let skin_weight =
        storage_f32(&attribute("skinWeight").to_f32_items(), Type::Vec4).to_read_only();

    let skinned = |read: fn(&crate::objects::SkinnedMesh) -> Vec<f64>| {
        let mesh = mesh.downgrade();
        uniform(
            UniformSource::Live(LiveValue::new(move || {
                let mesh = mesh
                    .upgrade()
                    .expect("three-rs: computeSkinning() outlived its mesh");
                let node = mesh.borrow();
                match &node.payload {
                    Payload::SkinnedMesh(skinned) => read(skinned),
                    _ => unreachable!("three-rs: checked above"),
                }
            })),
            Type::Mat4,
            UniformGroup::Object,
            None,
        )
    };
    let bind_matrix = skinned(|m| m.bind_matrix.elements.to_vec());
    let bind_matrix_inverse = skinned(|m| m.bind_matrix_inverse.elements.to_vec());

    let bone_texture = TextureSource::SkeletonBones(SkeletonRef::new(skeleton));

    let index = to_var(None, skin_index.element(instance_index()));
    let weight = to_var(None, skin_weight.element(instance_index()));
    let position = to_var(None, position.element(instance_index()));

    // `computeSkinning()` pushes the bones' consts too, but its value is all a
    // kernel gets here, and they are declared where it first reads them.
    skinned_position(
        &bone_texture,
        position,
        &bind_matrix,
        &bind_matrix_inverse,
        &index,
        &weight,
    )
    .1
}
