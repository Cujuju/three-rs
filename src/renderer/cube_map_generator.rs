//! Port of `three.js/src/renderers/common/extras/CubeMapGenerator.js`.
//!
//! Renders node materials into the faces of cube render targets and copies
//! equirectangular or cube textures into them. It is what
//! [`PmremGenerator`](super::pmrem::PmremGenerator) and the renderer's
//! background blur ([`background_blur`](super::background_blur)) share.
//!
//! **What this port does differently.** Three renders into a cube face at a mip
//! level directly; [`Renderer`](super::Renderer) has no layered colour
//! attachment, so each face is drawn into a 2-D render target of the level's
//! size and copied into its (layer, level) — the same exact, same-format copy
//! `CubeRenderTarget.fromEquirectangularTexture` uses here, recorded in
//! `docs/nodes.md` §13.

use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::core::BufferGeometry;
use crate::error::Error;
use crate::geometries::box_geometry;
use crate::materials::{Blending, MeshBasicNodeMaterial, Side};
use crate::math::Vector3;
use crate::nodes::tsl::{
    block, cube_texture_level, dpdx, dpdy, equirect_uv, float, position_world_direction,
    texture_level, to_const, vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::{Mesh, Scene};
use crate::textures::{CubeTexture, Texture, TextureFilter, TextureOwner, TextureType};

use super::cube_render_target::{FACES, FOV};
use super::render_target::{RenderTarget, RenderTargetOptions};

/// `new CubeCamera( 1, 10, null )`.
const CUBE_NEAR: f64 = 1.0;
const CUBE_FAR: f64 = 10.0;

/// The environment a generator reads. Three branches on `texture.mapping`; the
/// port makes the two cases a type, because a `CubeTexture` and a `Texture` are
/// different types here.
#[derive(Clone, Debug)]
pub(crate) enum CubeMapSource {
    /// `CubeReflectionMapping` / `CubeRefractionMapping`.
    Cube(CubeTexture),
    /// `EquirectangularReflectionMapping` — a 2-D longitude/latitude map.
    Equirectangular(Texture),
}

impl CubeMapSource {
    /// `texture.id`.
    pub fn id(&self) -> usize {
        match self {
            CubeMapSource::Cube(cube) => cube.id(),
            CubeMapSource::Equirectangular(texture) => texture.id(),
        }
    }

    /// The texture's liveness, without a handle on it.
    pub fn owner(&self) -> TextureOwner {
        match self {
            CubeMapSource::Cube(cube) => cube.owner(),
            CubeMapSource::Equirectangular(texture) => texture.owner(),
        }
    }

    /// `texture.pmremVersion`, which is what three's prefilters compare. A
    /// 2-D [`Texture`] has only `version` in the port, so new texels count
    /// there without the separate `needsPMREMUpdate` three asks for.
    pub fn version(&self) -> u32 {
        match self {
            CubeMapSource::Cube(cube) => cube.pmrem_version(),
            CubeMapSource::Equirectangular(texture) => texture.version(),
        }
    }

    /// Whether the image has arrived: `image.length === 6` for a cube,
    /// `image.height > 0` for an equirectangular map.
    pub fn is_ready(&self) -> bool {
        match self {
            CubeMapSource::Cube(cube) => {
                let cube = cube.borrow();
                cube.images.len() == 6 && cube.images.iter().all(|image| image.height > 0)
            }
            CubeMapSource::Equirectangular(texture) => texture.size().1 > 0,
        }
    }
}

/// `new CubeMapGenerator( renderer, name )`.
///
/// The renderer is not held: every entry point takes it, because a `Renderer`
/// in this port is a `&mut` owner rather than a JS object reference.
pub(crate) struct CubeMapGenerator {
    /// `name + ' / Cube Map'` and `name + ' / Equirect'`; a material's name is
    /// a `&'static str` here, so the caller concatenates.
    names: (&'static str, &'static str),
    /// `this._boxMesh.geometry` — `new BoxGeometry( 5, 5, 5 )`.
    box_geometry: Rc<BufferGeometry>,
    /// The 2-D targets faces are drawn into before the copy, one per (size,
    /// depth buffer).
    face_targets: HashMap<(u32, bool), RenderTarget>,
    /// The copy material on its box and the id of the texture it reads. Three
    /// keeps one material per mapping and repoints its `envMap` uniform; the
    /// port bakes the texture into the node, so another texture is another
    /// material.
    copy: Option<(usize, Scene)>,
}

impl CubeMapGenerator {
    pub fn new(cubemap_name: &'static str, equirect_name: &'static str) -> Self {
        Self {
            names: (cubemap_name, equirect_name),
            box_geometry: Rc::new(box_geometry(5.0, 5.0, 5.0, 1, 1, 1)),
            face_targets: HashMap::new(),
            copy: None,
        }
    }

    /// `fromTexture( texture, renderTarget )` — the source into level 0 of
    /// `target`, and that target's mip chain if it has one
    /// (`generateMipmaps`).
    #[allow(clippy::wrong_self_convention)] // three's `fromTexture`, kept by name
    pub fn from_texture(
        &mut self,
        renderer: &mut super::Renderer,
        source: &CubeMapSource,
        target: &CubeTexture,
    ) -> Result<(), Error> {
        let id = source.id();
        if self.copy.as_ref().map(|(id, _)| *id) != Some(id) {
            let material = match source {
                CubeMapSource::Cube(cube) => cubemap_material(self.names.0, cube),
                CubeMapSource::Equirectangular(map) => equirect_material(self.names.1, map),
            };
            self.copy = Some((id, self.box_scene(material)));
        }
        let (id, mut scene) = self
            .copy
            .take()
            .expect("three-rs: the copy material was just built");
        let rendered = self.render(renderer, target, 0, &mut scene);
        self.copy = Some((id, scene));
        rendered?;
        if target.borrow().generate_mipmaps {
            renderer.generate_cube_mipmaps(target);
        }
        Ok(())
    }

    /// Drop the copy material and with it the generator's handle on the last
    /// source. Three's holds the texture in a uniform until the next copy,
    /// which costs nothing when `dispose()` is what frees a texture; here the
    /// last handle is.
    pub fn release_source(&mut self) {
        self.copy = None;
    }

    /// `this._boxMesh` with `material` on it, for [`render`](Self::render).
    ///
    /// Three has one mesh and assigns it each material in turn. A material is
    /// a value here and assigning one is a new material to the renderer's
    /// program cache, so each material keeps a mesh of its own, and whoever
    /// holds the result renders with it again without building anything.
    pub fn box_scene(&self, material: MeshBasicNodeMaterial) -> Scene {
        let scene = Scene::new();
        scene.add(&Mesh::new(self.box_geometry.clone(), material));
        scene
    }

    /// `render( target, lod, material )` — the box, from inside. `scene` is
    /// the material's [`box_scene`](Self::box_scene).
    pub fn render(
        &mut self,
        renderer: &mut super::Renderer,
        target: &CubeTexture,
        lod: u32,
        scene: &mut Scene,
    ) -> Result<(), Error> {
        self.render_faces(
            renderer,
            scene,
            target,
            lod,
            CUBE_NEAR,
            CUBE_FAR,
            Vector3::ZERO,
            false,
        )
    }

    fn face_target(&mut self, size: u32, depth_buffer: bool) -> Result<RenderTarget, Error> {
        if let Some(target) = self.face_targets.get(&(size, depth_buffer)) {
            return Ok(target.clone());
        }
        let target = RenderTarget::new_with_options(
            size,
            size,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )?;
        self.face_targets
            .insert((size, depth_buffer), target.clone());
        Ok(target)
    }

    /// `CubeCamera.update( renderer, scene )` into level `lod` of `target`:
    /// six renders with the WebGPU face table, each copied into its layer.
    #[allow(clippy::too_many_arguments)]
    pub fn render_faces(
        &mut self,
        renderer: &mut super::Renderer,
        scene: &mut Scene,
        target: &CubeTexture,
        lod: u32,
        near: f64,
        far: f64,
        position: Vector3,
        depth_buffer: bool,
    ) -> Result<(), Error> {
        let size = target.size().0 >> lod;
        let face_target = self.face_target(size, depth_buffer)?;

        // `CubeCamera.update()` renders with the MRT the frame had; the
        // generators' passes are one attachment, so it is cleared for them the
        // way `fromEquirectangularTexture` clears it.
        let mut renderer = renderer.save_state();
        renderer.set_mrt(None);
        renderer.set_render_target(Some(face_target.clone()));

        let mut camera = PerspectiveCamera::new(FOV, 1.0, near, far);
        for (layer, (up, look_at)) in FACES.iter().enumerate() {
            {
                let mut object = camera.node.borrow_mut();
                object.position.set(position.x, position.y, position.z);
                object.up = Vector3::new(up[0], up[1], up[2]);
            }
            camera.look_at(&Vector3::new(
                position.x + look_at[0],
                position.y + look_at[1],
                position.z + look_at[2],
            ));
            renderer.render(scene, &mut camera);
            renderer.copy_to_cube_layer(&face_target, target, layer as u32, lod);
        }

        Ok(())
    }
}

/// `createCubeMaterial( name, uniforms, fragmentNode )` — `BackSide`,
/// `NoBlending`, no depth test or write.
pub(crate) fn cube_material(name: &'static str, fragment_node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = name;
    material.side = Side::Back;
    material.blending = Blending::No;
    material.depth_test = false;
    material.depth_write = false;
    material.fragment_node = Some(fragment_node);
    material
}

/// `_getCubemapMaterial( name )` — `envMap.sample( positionWorldDirection
/// ).level( 0 )`.
pub(crate) fn cubemap_material(name: &'static str, cubemap: &CubeTexture) -> MeshBasicNodeMaterial {
    cube_material(
        name,
        cube_texture_level(cubemap, position_world_direction(), float(0.0)),
    )
}

/// `_getEquirectMaterial( name )` — four taps of the equirect map a quarter of
/// a pixel's footprint apart, averaged, so the minified map is box-filtered
/// rather than point-sampled at level 0.
pub(crate) fn equirect_material(name: &'static str, map: &Texture) -> MeshBasicNodeMaterial {
    let direction = position_world_direction();
    let dx = to_const(None, dpdx(direction.clone()).mul(float(0.25)));
    let dy = to_const(None, dpdy(direction.clone()).mul(float(0.25)));
    // Each normalised direction is read three times by `equirectUV`; three's
    // builder caches it as a `let`, the port's would make it a var, so the
    // `let` is asked for here.
    let taps: Vec<NodeRef> = [
        direction.sub(dx.clone()).sub(dy.clone()),
        direction.add(dx.clone()).sub(dy.clone()),
        direction.sub(dx.clone()).add(dy.clone()),
        direction.add(dx.clone()).add(dy.clone()),
    ]
    .into_iter()
    .map(|d| to_const(None, d.normalize()))
    .collect();
    let tap = |d: &NodeRef| texture_level(map, equirect_uv(d.clone()), float(0.0)).xyz();
    let color = tap(&taps[0])
        .add(tap(&taps[1]))
        .add(tap(&taps[2]))
        .add(tap(&taps[3]));
    cube_material(
        name,
        block(
            vec![dx, dy],
            vec4_join(vec![color.mul(float(0.25)), float(1.0)]),
        ),
    )
}
