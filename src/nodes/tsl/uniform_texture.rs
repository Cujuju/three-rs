//! `uniformTexture()`, `uniformCubeTexture()`, `cubeTextureBase()`,
//! `sampler()` and `samplerComparison()`: the `TextureNode` factories that are
//! about the binding rather than the read.

use std::rc::Rc;

use super::{
    call, cube_texture, default_uv, float, inline_fn, reflect_vector, refract_vector, texture,
    texture_node, texture_type_for, uniform, uv, vec3_join,
};
use crate::math::Matrix3;
use crate::nodes::node::{
    LiveValue, NodeRef, SampleMode, TextureSlot, TextureSource, Type, UniformGroup, UniformSource,
};
use crate::textures::{CubeTexture, DepthTexture, Mapping, Texture};

/// `texture.matrix`, as a `mat3` uniform's value.
fn matrix_value(matrix: Matrix3) -> Vec<f64> {
    matrix
        .to_padded_f32_array()
        .iter()
        .map(|&v| f64::from(v))
        .collect()
}

/// `uniformTexture( texture )` — a texture node with a binding of its own,
/// whose texture [`set_value`](Self::set_value) swaps without a new shader.
#[derive(Clone, Debug)]
pub struct UniformTextureNode {
    slot: Rc<TextureSlot<Texture>>,
    matrix: NodeRef,
}

/// `uniformTexture( texture )`. A pass or `rtt()` that draws the texture is
/// not kept alive by the node: hold on to it.
pub fn uniform_texture(map: &Texture) -> UniformTextureNode {
    let slot = Rc::new(TextureSlot::new(map.clone()));
    // `TextureNode.update()`: the uv matrix of the texture held at the draw.
    let live = {
        let slot = slot.clone();
        LiveValue::new(move || matrix_value(slot.get().matrix()))
    };
    let matrix = uniform(
        UniformSource::Live(live),
        Type::Mat3,
        UniformGroup::Object,
        None,
    );
    UniformTextureNode { slot, matrix }
}

impl UniformTextureNode {
    /// The texture at its default uv.
    pub fn node(&self) -> NodeRef {
        self.sample(default_uv(&self.slot.get()))
    }

    /// `textureNode.sample( uv )`, through the texture's uv matrix.
    pub fn sample(&self, uv: impl Into<NodeRef>) -> NodeRef {
        let map = self.slot.get();
        let uv = self.matrix.mul(vec3_join(vec![uv.into(), float(1.0)])).xy();
        texture_node(
            TextureSource::Uniform2D(self.slot.clone()),
            uv,
            SampleMode::Sample,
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
    /// is an array or read without a sampler (`NearestFilter` both ways), the
    /// channel counts differ, or float32 fallback could change the load or wrapping.
    pub fn set_value(&self, map: &Texture) {
        let shape = |t: &Texture| {
            let nearest = t.is_unfilterable();
            let may_load = nearest || crate::textures::is_float32_format(t.format());
            (
                t.is_array(),
                nearest,
                may_load.then(|| t.wrapping()),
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

impl From<&UniformTextureNode> for NodeRef {
    fn from(node: &UniformTextureNode) -> Self {
        node.node()
    }
}

/// `CubeTextureNode.getDefaultUV()`: `reflectVector`, or `refractVector` for a
/// `CubeRefractionMapping` texture, of the material that reads the node.
fn default_cube_uv(mapping: Mapping) -> NodeRef {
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

/// `uniformCubeTexture( texture )` — [`UniformTextureNode`] for a cube
/// texture.
#[derive(Clone, Debug)]
pub struct UniformCubeTextureNode {
    slot: Rc<TextureSlot<CubeTexture>>,
}

/// `uniformCubeTexture( texture )`.
pub fn uniform_cube_texture(map: &CubeTexture) -> UniformCubeTextureNode {
    UniformCubeTextureNode {
        slot: Rc::new(TextureSlot::new(map.clone())),
    }
}

impl UniformCubeTextureNode {
    /// The texture at its default uv, as [`cube_texture_base`] reads it.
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

    /// `textureNode.value = texture`, from the next draw on. The default uv
    /// keeps the mapping of the texture the node was made with.
    pub fn set_value(&self, map: &CubeTexture) {
        self.slot.set(map.clone());
    }
}

impl From<&UniformCubeTextureNode> for NodeRef {
    fn from(node: &UniformCubeTextureNode) -> Self {
        node.node()
    }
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
