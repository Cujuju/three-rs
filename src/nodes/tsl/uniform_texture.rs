//! `uniformTexture()`, `uniformCubeTexture()`, `cubeTextureBase()`,
//! `sampler()` and `samplerComparison()`: the `TextureNode` factories that are
//! about the binding rather than the read.

use std::rc::Rc;

use super::{
    call, cube_texture, float, inline_fn, reflect_vector, refract_vector, sample_mode_for, texture,
    texture_in_context, texture_node, texture_type_for, uniform, uv, vec3_join,
};
use crate::nodes::node::{
    LiveValue, NodeRef, SampleMode, TextureSlot, TextureSource, Type, UniformGroup, UniformSource,
};
use crate::textures::{CubeTexture, DepthTexture, Mapping, Texture};

/// `uniformTexture( texture )` — a texture node with a binding of its own,
/// never shared with another node that reads the same map (`mergeable =
/// false`), whose texture [`set_value`](Self::set_value) swaps without a new
/// shader.
#[derive(Clone, Debug)]
pub struct UniformTexture {
    slot: Rc<TextureSlot<Texture>>,
    matrix: NodeRef,
}

impl UniformTexture {
    /// A pass or `rtt()` that draws `map` is not kept alive by the node: hold
    /// on to it.
    pub fn new(map: &Texture) -> Self {
        let slot = Rc::new(TextureSlot::new(map.clone()));
        // `textureMatrix( node )`: the matrix of the texture held at the draw.
        let live = {
            let slot = slot.clone();
            LiveValue::new(move || slot.get().matrix_reader()())
        };
        let matrix = uniform(
            UniformSource::Live(live),
            Type::Mat3,
            UniformGroup::Object,
            None,
        );
        Self { slot, matrix }
    }

    /// The texture at its default uv, through its uv matrix.
    pub fn node(&self) -> NodeRef {
        let source = TextureSource::Uniform2D(self.slot.clone());
        texture_in_context(&self.slot.get(), source, None, self.matrix.clone())
    }

    /// `textureNode.sample( uv )`, which the uv matrix does not apply to.
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        let map = self.slot.get();
        texture_node(
            TextureSource::Uniform2D(self.slot.clone()),
            uv.into(),
            sample_mode_for(&map),
            texture_type_for(&map),
        )
    }

    /// `textureNode.value`.
    pub fn value(&self) -> Texture {
        self.slot.get()
    }

    /// `textureNode.value = texture`, from the next draw on.
    ///
    /// # Panics
    ///
    /// If the shader would have to read the new texture differently: only one
    /// is an array or read without a sampler (`NearestFilter` both ways), two
    /// read without one wrap differently, or the channel counts differ.
    pub fn set_value(&self, map: &Texture) {
        let shape = |t: &Texture| {
            (
                t.is_array(),
                // With no sampler the wrapping is in the shader.
                t.is_unfilterable().then(|| t.wrapping()),
                texture_type_for(t),
            )
        };
        assert_eq!(
            shape(&self.slot.get()),
            shape(map),
            "three-rs: uniformTexture: the new texture needs a different shader"
        );
        self.slot.set(map.clone());
    }
}

/// `uniformTexture( map )` — [`texture`] with a binding of its own. Every call
/// is a new node; [`UniformTexture`] is the handle that swaps its texture.
pub fn uniform_texture(map: &Texture) -> NodeRef {
    UniformTexture::new(map).node()
}

/// `CubeTextureNode.getDefaultUV()`: `reflectVector`, or `refractVector` for a
/// `CubeRefractionMapping` texture, of the material that reads the node.
pub(crate) fn default_cube_uv(mapping: Mapping) -> NodeRef {
    let def = inline_fn(0, Type::Vec3, move |_| match mapping {
        Mapping::CubeReflection => reflect_vector(),
        Mapping::CubeRefraction => refract_vector(),
    });
    call(&def, Vec::new())
}

/// `cubeTextureBase( texture )` — a cube texture read along the material's
/// reflection, or refraction, vector. [`cube_texture`] takes a direction.
pub fn cube_texture_base(map: &CubeTexture) -> NodeRef {
    cube_texture(map, default_cube_uv(map.mapping()))
}

/// `uniformCubeTexture( texture )` — [`UniformTexture`] for a cube texture.
#[derive(Clone, Debug)]
pub struct UniformCubeTexture {
    slot: Rc<TextureSlot<CubeTexture>>,
}

impl UniformCubeTexture {
    /// A cube texture node whose texture can be swapped.
    pub fn new(map: &CubeTexture) -> Self {
        Self {
            slot: Rc::new(TextureSlot::new(map.clone())),
        }
    }

    /// The texture along the vector [`cube_texture_base`] reads it along.
    pub fn node(&self) -> NodeRef {
        self.sample(default_cube_uv(self.slot.get().mapping()))
    }

    /// `textureNode.sample( direction )`.
    pub fn sample(&self, direction: impl Into<NodeRef>) -> NodeRef {
        let direction = direction.into();
        texture_node(
            TextureSource::UniformCube(self.slot.clone()),
            vec3_join(vec![direction.x().negate(), direction.yz()]),
            SampleMode::Sample,
            Type::Vec4,
        )
    }

    /// `textureNode.value`.
    pub fn value(&self) -> CubeTexture {
        self.slot.get()
    }

    /// `textureNode.value = texture`, from the next draw on. The default
    /// vector keeps the mapping of the texture the node was made with.
    pub fn set_value(&self, map: &CubeTexture) {
        self.slot.set(map.clone());
    }
}

/// `uniformCubeTexture( texture )`, along the vector [`cube_texture_base`]
/// reads it along. [`UniformCubeTexture`] is the handle that swaps its texture.
pub fn uniform_cube_texture(map: &CubeTexture) -> NodeRef {
    UniformCubeTexture::new(map).node()
}

/// `sampler( texture )` — the texture's sampler, for a `wgslFn` parameter
/// declared `sampler`. It is a texture node: the declared type of a `wgslFn`
/// parameter picks the binding's texture or its sampler, so the same node can
/// be passed for both.
pub fn sampler(map: &Texture) -> NodeRef {
    texture(map)
}

/// `samplerComparison( depthTexture )` — [`sampler`] for a parameter declared
/// `sampler_comparison`. Pass this node for the `texture_depth_2d` too.
pub fn sampler_comparison(map: &DepthTexture) -> NodeRef {
    texture_node(
        TextureSource::ShadowMap(map.clone()),
        uv(),
        SampleMode::Compare(float(0.0)),
        Type::F32,
    )
}
