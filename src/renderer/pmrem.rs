//! Port of `three.js/src/renderers/common/extras/PMREMGenerator.js`.
//!
//! A PMREM is a *P*refiltered, *M*ipmapped *R*adiance *E*nvironment *M*ap. Since
//! three.js 2f80402 it is a real cube render target: `rgba16float`, one mip
//! level per prefiltered roughness, `log2( size ) - LOD_MIN + 1` levels in all
//! (six for the usual 256² cube, down to 8²), read with a single
//! `textureSampleLevel` at `nodes::pmrem_utils::roughness_to_mip`. Level `lod` holds the
//! environment convolved with the GGX lobe at [`lod_to_roughness`]`( lod )`.
//!
//! Every level is filled the same way, `_renderCube( target, lod, material )`:
//! a 5×5×5 box seen from inside by a cube camera, one render per face. The
//! source of the convolution is a second cube, the *source target*, which holds
//! the environment at full resolution with a generated mip chain. So a PMREM is
//!
//! 1. the environment into the source target — a one-tap cube or 4-tap
//!    equirect material, or the scene itself for `fromScene` — then its mips;
//! 2. for `fromScene` with `sigma > 0`, a spherical Gaussian blur from the
//!    source into level 0 of the PMREM and back;
//! 3. level by level, `PMREM / GGX` (filtered importance sampling of the
//!    source's mips) or, for the last `INTEGRATION_LEVELS`, `PMREM / Integration`
//!    (every texel of the source's 16² level, weighted).
//!
//! The cube camera, the box and the copy of the environment into the source
//! target are [`CubeMapGenerator`]'s, which the background blur shares.

use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Vector3;
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::pmrem_utils;
use crate::nodes::tsl::{position_world_direction, uniform_settable, uniform_value};
use crate::objects::{Background, Scene};
use crate::textures::{CubeTexture, Texture};

use super::cube_map_generator::{self, cube_material, CubeMapGenerator, CubeMapSource};

/// `MIN_SIZE` — the smallest cube a PMREM is generated at, whatever the source.
pub(crate) const MIN_SIZE: u32 = 256;
/// `LOD_MIN` — the smallest level is `2 ^ LOD_MIN` = 8² a face.
pub(crate) const LOD_MIN: u32 = 3;
/// `BLUR_SAMPLES` — taps of the spherical Gaussian.
pub(crate) const BLUR_SAMPLES: usize = 20;
/// `GGX_SAMPLES` — importance samples per texel of a `PMREM / GGX` level.
pub(crate) const GGX_SAMPLES: usize = 256;
/// `INTEGRATION_SIZE` — the face size of the source level `PMREM / Integration`
/// sums over.
#[doc(hidden)]
pub const INTEGRATION_SIZE: u32 = 16;
/// `INTEGRATION_LEVELS` — how many of the roughest levels use
/// `PMREM / Integration` rather than `PMREM / GGX`.
pub(crate) const INTEGRATION_LEVELS: u32 = 3;
/// `fromScene`'s defaults.
pub(crate) const SCENE_SIZE: u32 = 256;
pub(crate) const SCENE_NEAR: f64 = 0.1;
pub(crate) const SCENE_FAR: f64 = 100.0;
/// `new CubeMapGenerator( renderer, 'PMREM' )`'s two material names.
const CUBE_MAP: &str = "PMREM / Cube Map";
const EQUIRECT: &str = "PMREM / Equirect";

impl CubeMapSource {
    /// `_fromTexture()`'s argument to `_setSize`: a cube is sized from face 0
    /// (an empty one falls back to `MIN_SIZE`), an equirect map from **a
    /// quarter of its width**.
    pub fn requested_size(&self) -> u32 {
        match self {
            CubeMapSource::Cube(cube) => match cube.size().0 {
                0 => MIN_SIZE,
                width => width,
            },
            CubeMapSource::Equirectangular(texture) => texture.size().0 / 4,
        }
    }
}

/// `_setSize( cubeSize )` — `max( MIN_SIZE, floorPowerOfTwo( cubeSize ) )`.
#[doc(hidden)]
pub fn cube_size_for(requested: u32) -> u32 {
    let floor_pow2 = if requested == 0 {
        0
    } else {
        1u32 << (31 - requested.leading_zeros())
    };
    MIN_SIZE.max(floor_pow2)
}

/// `_allocateTarget()`'s `maxLod = log2( size ) - LOD_MIN`.
#[doc(hidden)]
pub fn max_lod_for(size: u32) -> u32 {
    size.trailing_zeros().saturating_sub(LOD_MIN)
}

/// `PMREMGenerator.lodToRoughness( lod, maxLod )` —
/// `maxLod > 0 ? 1 - sqrt( 1 - lod / maxLod ) : 0`.
pub fn lod_to_roughness(lod: u32, max_lod: u32) -> f64 {
    if max_lod > 0 {
        1.0 - (1.0 - lod as f64 / max_lod as f64).sqrt()
    } else {
        0.0
    }
}

/// `_applyPMREM()`'s `lodBias`: `log2( size ) + 0.5 * log2( 6 / ( GGX_SAMPLES
/// * roughness^4 ) ) + 0.5`, zero at roughness 0. It is the source mip whose
/// texel solid angle matches one importance sample of the lobe, before the
/// per-sample `log2( alpha2 * invQ )` term.
#[doc(hidden)]
pub fn lod_bias(size: u32, roughness: f64) -> f64 {
    if roughness > 0.0 {
        (size as f64).log2() + 0.5 * (6.0 / (GGX_SAMPLES as f64 * roughness.powi(4))).log2() + 0.5
    } else {
        0.0
    }
}

/// Which material fills level `lod` of a PMREM with `max_lod + 1` levels:
/// `lod > maxLod - INTEGRATION_LEVELS` takes `PMREM / Integration`.
#[doc(hidden)]
pub fn uses_integration(lod: u32, max_lod: u32) -> bool {
    lod as i64 > max_lod as i64 - INTEGRATION_LEVELS as i64
}

/// `_allocateTarget()` — the PMREM cube for a (already `_setSize`d) `size`.
pub(crate) fn allocate_target(size: u32) -> CubeTexture {
    CubeTexture::pmrem_render_target(size, Some(max_lod_for(size) + 1))
}

struct GgxMaterial {
    material: MeshBasicNodeMaterial,
    roughness: SettableValue,
    lod_bias: SettableValue,
}

struct IntegrationMaterial {
    material: MeshBasicNodeMaterial,
    roughness: SettableValue,
    source_lod: SettableValue,
}

/// `new PMREMGenerator( renderer )`.
///
/// The renderer is not held: every entry point takes it, because a `Renderer`
/// in this port is a `&mut` owner rather than a JS object reference.
///
/// Three keeps one material per kind and repoints its `envMap` uniform
/// through `_uniformsMap`; the port bakes the texture into the node, so the
/// GGX and integration materials are rebuilt when the source target is, and
/// the two blur passes (source → PMREM, PMREM → source) are two materials.
pub struct PmremGenerator {
    /// `this._cubeSize`.
    cube_size: u32,
    /// `this._sourceTarget`, and whether it was allocated with a depth buffer.
    source: Option<(CubeTexture, bool)>,
    /// `this._cubeMapGenerator`.
    cube_maps: CubeMapGenerator,
    /// Each with its material's box, [`CubeMapGenerator::box_scene`].
    ggx: Option<(Scene, GgxMaterial)>,
    integration: Option<(Scene, IntegrationMaterial)>,
}

impl Default for PmremGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl PmremGenerator {
    /// `new PMREMGenerator( renderer )`.
    pub fn new() -> Self {
        Self {
            cube_size: 0,
            source: None,
            cube_maps: CubeMapGenerator::new(CUBE_MAP, EQUIRECT),
            ggx: None,
            integration: None,
        }
    }

    /// `_setSize( cubeSize )`.
    fn set_size(&mut self, requested: u32) {
        self.cube_size = cube_size_for(requested);
    }

    /// `_getSourceTarget( depthBuffer )` — a full-chain cube of the current
    /// size, reallocated when the size changes or a depth buffer is newly
    /// needed. The GGX and integration materials read it, so they go with it.
    fn source_target(&mut self, depth_buffer: bool) -> CubeTexture {
        let size = self.cube_size;
        let fresh = match &self.source {
            None => true,
            Some((source, depth)) => source.size().0 != size || (depth_buffer && !depth),
        };
        if fresh {
            self.source = Some((CubeTexture::pmrem_render_target(size, None), depth_buffer));
            self.ggx = None;
            self.integration = None;
        }
        self.source
            .as_ref()
            .expect("three-rs: the source target was just allocated")
            .0
            .clone()
    }

    /// `fromScene( scene, sigma )` — the PMREM of a rendered scene, with
    /// three's remaining defaults (`near = 0.1`, `far = 100`, `size = 256`,
    /// the cube camera at the origin).
    ///
    /// `sigma` is the blur radius **in radians**. `webgpu_furnace_test` passes
    /// 0, which skips the blur; every `RoomEnvironment` page passes `0.04`.
    ///
    /// `scene` is `&mut` because three assigns `scene.background =
    /// renderer.getClearColor()` for the capture when the scene has none, and
    /// puts it back afterwards; the port does the same to the same field.
    pub fn from_scene(
        &mut self,
        renderer: &mut super::Renderer,
        scene: &mut Scene,
        sigma: f64,
        render_target: Option<CubeTexture>,
    ) -> Result<CubeTexture, Error> {
        self.set_size(SCENE_SIZE);

        let pmrem = render_target.unwrap_or_else(|| allocate_target(self.cube_size));
        let source = self.source_target(true);

        let mut capture = renderer.save_state();
        capture.auto_clear = true;
        capture.auto_clear_color = true;
        capture.auto_clear_depth = true;

        let background = scene.background.clone();
        if background.is_none() {
            scene.background = Some(Background::Color(capture.clear_color()));
        }

        let result = self.cube_maps.render_faces(
            &mut capture,
            scene,
            &source,
            0,
            SCENE_NEAR,
            SCENE_FAR,
            Vector3::ZERO,
            true,
        );

        drop(capture);
        scene.background = background;
        result?;

        // `sourceTarget.texture.mipmapsAutoUpdate = false` for the capture when
        // there is a blur to come: the mips are generated from the blurred
        // level 0 instead, at the end of `_blur`.
        if sigma > 0.0 {
            self.blur(renderer, &pmrem, sigma)?;
        } else {
            renderer.generate_cube_mipmaps(&source);
        }

        self.apply_pmrem(renderer, &pmrem)?;
        Ok(pmrem)
    }

    /// `fromCubemap( cubemap )` — the PMREM of a cube texture.
    pub fn from_cubemap(
        &mut self,
        renderer: &mut super::Renderer,
        cubemap: &CubeTexture,
        render_target: Option<CubeTexture>,
    ) -> Result<CubeTexture, Error> {
        self.from_texture(
            renderer,
            &CubeMapSource::Cube(cubemap.clone()),
            render_target,
        )
    }

    /// `fromEquirectangular( equirectangular )` — the PMREM of a 2-D
    /// longitude/latitude map, which is what an `.hdr` decodes to.
    pub fn from_equirectangular(
        &mut self,
        renderer: &mut super::Renderer,
        equirectangular: &Texture,
        render_target: Option<CubeTexture>,
    ) -> Result<CubeTexture, Error> {
        self.from_texture(
            renderer,
            &CubeMapSource::Equirectangular(equirectangular.clone()),
            render_target,
        )
    }

    /// `_fromTexture( texture, renderTarget )`.
    #[allow(clippy::wrong_self_convention)] // three's `_fromTexture`, kept by name
    pub(crate) fn from_texture(
        &mut self,
        renderer: &mut super::Renderer,
        source: &CubeMapSource,
        render_target: Option<CubeTexture>,
    ) -> Result<CubeTexture, Error> {
        self.set_size(source.requested_size());
        let pmrem = render_target.unwrap_or_else(|| allocate_target(self.cube_size));
        let source_target = self.source_target(false);
        self.cube_maps
            .from_texture(renderer, source, &source_target)?;
        self.apply_pmrem(renderer, &pmrem)?;
        Ok(pmrem)
    }

    /// `_applyPMREM( pmremTarget )` — every level of the PMREM from the source
    /// target: `PMREM / GGX` for the sharp levels, `PMREM / Integration` for the
    /// last [`INTEGRATION_LEVELS`].
    fn apply_pmrem(
        &mut self,
        renderer: &mut super::Renderer,
        pmrem: &CubeTexture,
    ) -> Result<(), Error> {
        let size = self.cube_size;
        let source = self.source_target(false);
        if self.ggx.is_none() {
            let ggx = ggx_material(&source);
            let scene = self.cube_maps.box_scene(ggx.material.clone());
            self.ggx = Some((scene, ggx));
            let integration = integration_material(&source);
            let scene = self.cube_maps.box_scene(integration.material.clone());
            self.integration = Some((scene, integration));
        }
        let max_lod = pmrem.mip_level_count() - 1;

        let (ggx_scene, ggx) = self.ggx.as_mut().expect("three-rs: built above");
        let (integration_scene, integration) =
            self.integration.as_mut().expect("three-rs: built above");
        integration
            .source_lod
            .set(vec![(size as f64 / INTEGRATION_SIZE as f64).log2()]);

        for lod in 0..=max_lod {
            let roughness = lod_to_roughness(lod, max_lod);
            if uses_integration(lod, max_lod) {
                integration.roughness.set(vec![roughness]);
                self.cube_maps
                    .render(renderer, pmrem, lod, integration_scene)?;
            } else {
                ggx.roughness.set(vec![roughness]);
                ggx.lod_bias.set(vec![lod_bias(size, roughness)]);
                self.cube_maps.render(renderer, pmrem, lod, ggx_scene)?;
            }
        }
        Ok(())
    }

    /// `_blur( pmremTarget, sigma )` — the spherical Gaussian, source into
    /// level 0 of the PMREM and back, after which the source's mips are
    /// generated from the blurred level.
    ///
    /// "Two passes of sigma / sqrt( 2 ) compose to a blur of sigma", and
    /// sigmas past PI are clamped to keep the shader math finite.
    fn blur(
        &mut self,
        renderer: &mut super::Renderer,
        pmrem: &CubeTexture,
        sigma: f64,
    ) -> Result<(), Error> {
        let source = self.source_target(false);
        let sigma = sigma.min(std::f64::consts::PI) / std::f64::consts::SQRT_2;

        let (forward, forward_sigma) = blur_material(&source);
        forward_sigma.set(vec![sigma]);
        let mut forward = self.cube_maps.box_scene(forward);
        self.cube_maps.render(renderer, pmrem, 0, &mut forward)?;

        let (back, back_sigma) = blur_material(pmrem);
        back_sigma.set(vec![sigma]);
        let mut back = self.cube_maps.box_scene(back);
        self.cube_maps.render(renderer, &source, 0, &mut back)?;
        renderer.generate_cube_mipmaps(&source);
        Ok(())
    }
}

/// `CubeMapGenerator`'s cube copy, for `examples/dump_wgsl.rs`.
#[doc(hidden)]
pub fn cubemap_material(cubemap: &CubeTexture) -> MeshBasicNodeMaterial {
    cube_map_generator::cubemap_material(CUBE_MAP, cubemap)
}

/// `CubeMapGenerator`'s equirectangular copy, for `examples/dump_wgsl.rs`.
#[doc(hidden)]
pub fn equirect_material(map: &Texture) -> MeshBasicNodeMaterial {
    cube_map_generator::equirect_material(EQUIRECT, map)
}

/// `_getGGXMaterial()`, reading `source`.
fn ggx_material(source: &CubeTexture) -> GgxMaterial {
    let (roughness, roughness_cell) = uniform_settable(Type::F32, vec![0.0]);
    let (lod_bias, lod_bias_cell) = uniform_settable(Type::F32, vec![0.0]);
    GgxMaterial {
        material: cube_material(
            "PMREM / GGX",
            pmrem_utils::ggx_convolution(
                roughness,
                lod_bias,
                source,
                position_world_direction(),
                GGX_SAMPLES,
            ),
        ),
        roughness: roughness_cell,
        lod_bias: lod_bias_cell,
    }
}

/// `_getIntegrationMaterial()`, reading `source`. `sourceSize` is an `int`
/// uniform "so the loops aren't unrolled".
fn integration_material(source: &CubeTexture) -> IntegrationMaterial {
    let (roughness, roughness_cell) = uniform_settable(Type::F32, vec![0.0]);
    let (source_lod, source_lod_cell) = uniform_settable(Type::F32, vec![0.0]);
    let source_size = uniform_value(Type::I32, vec![INTEGRATION_SIZE as f64]);
    IntegrationMaterial {
        material: cube_material(
            "PMREM / Integration",
            pmrem_utils::ggx_integration(
                roughness,
                source_lod,
                source_size,
                source,
                position_world_direction(),
            ),
        ),
        roughness: roughness_cell,
        source_lod: source_lod_cell,
    }
}

/// `_getBlurMaterial()`, reading `env_map`.
fn blur_material(env_map: &CubeTexture) -> (MeshBasicNodeMaterial, SettableValue) {
    let (sigma, sigma_cell) = uniform_settable(Type::F32, vec![0.0]);
    (
        cube_material(
            "PMREM / Blur",
            pmrem_utils::spherical_gaussian_blur(
                BLUR_SAMPLES,
                sigma,
                position_world_direction(),
                env_map,
            ),
        ),
        sigma_cell,
    )
}

/// The three generator materials over placeholder textures, for
/// `examples/dump_wgsl.rs` to diff against three's `PMREM / *` modules.
#[doc(hidden)]
pub fn dump_materials() -> Vec<(&'static str, MeshBasicNodeMaterial)> {
    let source = CubeTexture::pmrem_render_target(MIN_SIZE, None);
    vec![
        ("pmrem_ggx", ggx_material(&source).material),
        ("pmrem_integration", integration_material(&source).material),
        ("pmrem_blur", blur_material(&source).0),
    ]
}
