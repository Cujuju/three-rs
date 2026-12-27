//! Port of `three.js/src/nodes/accessors/Morph.js` — `getEntry()`, which packs
//! a geometry's morph attributes into one `DataArrayTexture`, and
//! `morphReference()`, the vertex-stage blend loop `NodeMaterial.setupPosition()`
//! runs before everything else, with `morphColor()`, which
//! `NodeMaterial.setupDiffuseColor()` applies to the vertex colour.
//!
//! An `InstancedMesh` reads its influences, base included, from the row of
//! `morphTexture` its instance has ([`InstancedMesh::set_morph_at`]).
//!
//! [`InstancedMesh::set_morph_at`]: crate::objects::InstancedMesh::set_morph_at

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::core::BufferGeometry;
use crate::nodes::node::{Type, UniformSource};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;
use crate::textures::{DataArrayTexture, Texture};

/// `@TODO: Use 'capabilities.maxTextureSize'`.
const MAX_TEXTURE_SIZE: usize = 4096;

/// The `_morphTextures` entry, `{ count, texture, stride, size }`, with what
/// `morphReference()` reads off the geometry and the builder beside it.
///
/// `Hash` — the texture by identity, the rest by value — is the entry's share
/// of the render object's cache key.
#[derive(Clone, Debug)]
pub struct MorphEntry {
    /// The packed morph-attribute data, one row per target.
    pub texture: DataArrayTexture,
    /// `vertexDataCount`, in texels per vertex: 1 for positions, 2 with
    /// normals, 3 with colours. A slot the geometry leaves out stays zero.
    pub stride: usize,
    /// The texture's width, in texels.
    pub width: usize,
    /// The texture's height, in texels.
    pub height: usize,
    /// The number of morph targets.
    pub count: usize,
    /// `geometry.morphAttributes.position !== undefined`.
    pub position: bool,
    /// The geometry has a `normal` attribute and normal targets.
    pub normal: bool,
    /// `geometry.morphAttributes.color[ 0 ].itemSize`, when there are colour
    /// targets.
    pub color_size: Option<usize>,
    /// `builder.needsPreviousData()` — `positionPrevious` is morphed too, with
    /// last frame's influences. A property of the pass: the renderer sets it
    /// on the entry [`get_entry`] returns.
    pub previous: bool,
    /// `mesh.morphTexture`, for an `InstancedMesh` that has one. A property of
    /// the object, not the geometry: the renderer sets it on the entry
    /// [`get_entry`] returns.
    pub morph_texture: Option<Texture>,
    /// `getPreviousMorphTexture( mesh )`, set with
    /// [`morph_texture`](Self::morph_texture) in a pass that needs it.
    pub previous_morph_texture: Option<Texture>,
}

impl std::hash::Hash for MorphEntry {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.texture.id().hash(state);
        self.stride.hash(state);
        self.width.hash(state);
        self.height.hash(state);
        self.count.hash(state);
        self.position.hash(state);
        self.normal.hash(state);
        self.color_size.hash(state);
        self.previous.hash(state);
        self.morph_texture.as_ref().map(Texture::id).hash(state);
        self.previous_morph_texture
            .as_ref()
            .map(Texture::id)
            .hash(state);
    }
}

thread_local! {
    /// `const _morphTextures = new WeakMap()` — keyed on the geometry, so the
    /// same geometry rendered twice reuses one texture.
    ///
    /// The key is `BufferGeometry.id`, not the geometry's address: an address
    /// is reused as soon as the geometry is dropped, and the next geometry at
    /// it would be handed this one's morph texture (issue #58). Three's
    /// `WeakMap` also *releases* the entry when the geometry goes, which the
    /// `Weak` beside each entry reproduces — swept on the next `get_entry()`,
    /// since a thread-local has no frame to hang a sweep off.
    static MORPH_TEXTURES: RefCell<HashMap<usize, (Weak<BufferGeometry>, MorphEntry)>> =
        RefCell::new(HashMap::new());
}

/// `getEntry( geometry )`. `None` when the geometry has no morph attributes.
#[doc(hidden)]
pub fn get_entry(geometry: &Rc<BufferGeometry>) -> Option<MorphEntry> {
    let positions = geometry.get_morph_attribute("position");
    let normals = geometry.get_morph_attribute("normal");
    let colors = geometry.get_morph_attribute("color");

    let morph_targets_count = positions.or(normals).or(colors)?.len();
    if morph_targets_count == 0 {
        return None;
    }

    let key = geometry.id();
    if let Some(entry) = MORPH_TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.retain(|_, (owner, _)| owner.strong_count() > 0);
        cache
            .get(&key)
            .map(|(_, entry)| entry)
            .filter(|entry| entry.count == morph_targets_count)
            .cloned()
    }) {
        return Some(entry);
    }

    let vertex_data_count = match (colors, normals) {
        (Some(_), _) => 3,
        (None, Some(_)) => 2,
        (None, None) => 1,
    };

    let mut width = geometry
        .get_attribute("position")
        .expect("three-rs: a morphing geometry has a position attribute")
        .count()
        * vertex_data_count;
    let mut height = 1;

    if width > MAX_TEXTURE_SIZE {
        height = width.div_ceil(MAX_TEXTURE_SIZE);
        width = MAX_TEXTURE_SIZE;
    }

    let mut buffer = vec![0.0f32; width * height * 4 * morph_targets_count];

    let vertex_data_stride = vertex_data_count * 4;

    // One texel per attribute, at a fixed slot: position 0, normal 1, colour 2.
    let slots = [(positions, 0.0), (normals, 0.0), (colors, 1.0)];
    for (slot, (targets, w)) in slots.into_iter().enumerate() {
        for (i, target) in targets.into_iter().flatten().enumerate() {
            let layer = width * height * 4 * i;

            for j in 0..target.count() {
                let texel = layer + j * vertex_data_stride + slot * 4;
                let vector = target.get_vector3(j);

                buffer[texel] = vector.x as f32;
                buffer[texel + 1] = vector.y as f32;
                buffer[texel + 2] = vector.z as f32;
                buffer[texel + 3] = match slot == 2 && target.item_size == 4 {
                    true => target.get_w(j) as f32,
                    false => w,
                };
            }
        }
    }

    let entry = MorphEntry {
        texture: DataArrayTexture::new(
            buffer,
            width as u32,
            height as u32,
            morph_targets_count as u32,
        ),
        stride: vertex_data_count,
        width,
        height,
        count: morph_targets_count,
        position: positions.is_some(),
        normal: normals.is_some() && geometry.has_attribute("normal"),
        color_size: colors.and_then(|targets| Some(targets.first()?.item_size)),
        previous: false,
        morph_texture: None,
        previous_morph_texture: None,
    };

    MORPH_TEXTURES.with(|cache| {
        cache
            .borrow_mut()
            .insert(key, (Rc::downgrade(geometry), entry.clone()))
    });

    Some(entry)
}

/// `getMorph( { bufferMap, influence, stride, width, depth, offset } )` — an
/// unlayouted `Fn`, so it inlines at each call site. `offset` is the
/// attribute's texel within the vertex's `stride`.
fn get_morph(entry: &MorphEntry, influence: NodeRef, depth: NodeRef, offset: i64) -> NodeRef {
    let texel_index = vertex_index()
        .to(Type::I32)
        .mul(int(entry.stride as i64))
        .add(int(offset));

    let y = texel_index.div(int(entry.width as i64));
    let x = texel_index.sub(y.mul(int(entry.width as i64)));

    // Three's `ivec2( x, y )` lands in a temp of its own: `TextureNode`
    // builds its uv twice during the analyze stage, so the join's usage count
    // passes `TempNode`'s threshold. Our builder counts one usage, so the var is
    // requested here instead — see `docs/nodes.md` §8.
    let coord = to_var(None, join(Type::IVec2, vec![x, y]));

    texture_load_array(&entry.texture, coord, depth).mul(influence)
}

/// `textureLoad( morphTexture, ivec2( column, int( instanceIndex ) ) ).r`.
fn instance_influence(morph_texture: &Texture, column: NodeRef) -> NodeRef {
    let row = instance_index().to(Type::I32);
    texture_load(morph_texture, join(Type::IVec2, vec![column, row])).x()
}

/// `property( 'float', 'morphBase' )` — `1` for relative targets, otherwise
/// `1 - Σ influences`.
fn morph_base() -> NodeRef {
    property("morphBase", Type::F32)
}

/// `property( 'vec4', 'morphColorSum' )` — the weighted sum of the colour
/// targets.
fn morph_color_sum() -> NodeRef {
    property("morphColorSum", Type::Vec4)
}

/// `morphColor( color )` — the colour targets applied to `color`, a `vec4`
/// that must be available in the vertex stage, where the result is computed.
/// `None` when the geometry has no colour targets.
///
/// Three-component targets leave the alpha alone.
pub(crate) fn morph_color(entry: &MorphEntry, color: NodeRef) -> Option<NodeRef> {
    let morphed = match entry.color_size? {
        4 => color.mul(morph_base()).add(morph_color_sum()),
        _ => vec4_join(vec![
            color.xyz().mul(morph_base()).add(morph_color_sum().xyz()),
            color.w(),
        ]),
    };
    Some(to_varying(None, morphed))
}

/// `morphReference( mesh )` — the statements it pushes into the vertex flow.
/// `vertex_colors` is `material.vertexColors`: without it the colour targets
/// are not read.
pub fn morph_reference(entry: &MorphEntry, vertex_colors: bool) -> Vec<NodeRef> {
    let color_size = entry.color_size.filter(|_| vertex_colors);
    let previous = entry.position && entry.previous;

    // `ivec2( 0, … )` converts a float constant, in three's WGSL too.
    let base = |morph_texture: &Option<Texture>, source| match morph_texture {
        Some(texture) => instance_influence(texture, float(0.0).to(Type::I32)),
        None => morph_base_uniform(source),
    };

    let mut statements =
        vec![morph_base().assign(base(&entry.morph_texture, UniformSource::MorphBase))];

    if previous {
        statements.push(position_previous().mul_assign(base(
            &entry.previous_morph_texture,
            UniformSource::PreviousMorphBase,
        )));
    }
    if entry.position {
        statements.push(position_local().mul_assign(morph_base()));
    }
    if entry.normal {
        statements.push(normal_local().mul_assign(morph_base()));
    }
    if color_size.is_some() {
        statements.push(morph_color_sum().assign(float(0.0).to(Type::Vec4)));
    }

    let i = loop_index();
    let influence = to_var(None, float(0.0));

    let mut blend = Vec::new();
    if entry.position {
        let morph = get_morph(entry, influence.clone(), i.clone(), 0);
        blend.push(position_local().add_assign(morph.xyz()));
    }
    if entry.normal {
        let morph = get_morph(entry, influence.clone(), i.clone(), 1);
        blend.push(normal_local().add_assign(morph.xyz()));
    }
    if let Some(item_size) = color_size {
        let morph = get_morph(entry, influence.clone(), i.clone(), 2);
        blend.push(match item_size {
            4 => morph_color_sum().add_assign(morph),
            _ => morph_color_sum().xyz().add_assign(morph.xyz()),
        });
    }

    let current = match &entry.morph_texture {
        Some(texture) => instance_influence(texture, i.add(int(1))),
        None => to_var(None, morph_influences(entry.count, i.clone()).x()),
    };
    let mut body = vec![
        influence.assign(current),
        if_statement(influence.not_equal(float(0.0)), blend),
    ];

    if previous {
        let influence = to_var(None, float(0.0));
        body.push(influence.assign(match &entry.previous_morph_texture {
            Some(texture) => instance_influence(texture, i.add(int(1))),
            None => previous_morph_influences(entry.count, i.clone()).x(),
        }));
        body.push(if_statement(
            influence.not_equal(float(0.0)),
            vec![position_previous()
                .add_assign(get_morph(entry, influence.clone(), i.clone(), 0).xyz())],
        ));
    }

    statements.push(loop_statement(entry.count, i, body));

    statements
}
