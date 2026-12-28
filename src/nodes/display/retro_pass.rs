//! Port of `three.js/examples/jsm/tsl/display/RetroPassNode.js` — a scene
//! pass drawn the way a PlayStation 1 drew it: at a quarter of the canvas,
//! with nearest filtering, with every vertex snapped to that low-resolution
//! grid, with no texture mipmaps and, optionally, with affine (not
//! perspective-correct) texture mapping.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::materials::environment::PmremHandle;
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::Color;
use crate::nodes::tsl::{
    block, call, camera_projection_matrix, camera_view_matrix, cube_texture, cube_texture_level,
    custom, float, inline_fn, material_color, material_metalness_value, mix, position_world,
    reflect_vector, screen_size, texture, texture_uv, to_varying, uv, vec2, vec4_join,
};
use crate::nodes::{ContextValue, CustomNode, NodeBuilder, NodeRef, Type};
use crate::objects::Scene;
use crate::renderer::cube_render_target::{cube_for_equirectangular, render_equirectangular};
use crate::renderer::pmrem::PmremSource;
use crate::renderer::{
    CameraRef, PassNode, PassOptions, RenderObjectFunction, RenderObjectSource, Renderer, SceneRef,
};
use crate::textures::{CubeTexture, TextureFilter};

/// `retroPass( scene, camera, options )`'s options object.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct RetroPassOptions {
    /// `options.affineDistortion` — when set, every 2D texture tap of a
    /// classic material reads `mix( uv(), affineUv / w, affineDistortion )`:
    /// 0 is perspective-correct, 1 the PS1's affine mapping. `null` by
    /// default, which leaves the uv alone.
    pub affine_distortion: Option<NodeRef>,
    /// `options.filterTextures` — `false` by default, which samples every
    /// texture of a classic material at level 0 (`getTextureLevel: () =>
    /// uint( 0 )`), so no mipmaps.
    pub filter_textures: bool,
}

impl RetroPassOptions {
    /// The options with `affine_distortion` set.
    pub fn affine_distortion(mut self, node: impl Into<NodeRef>) -> Self {
        self.affine_distortion = Some(node.into());
        self
    }

    /// The options with `filter_textures` set.
    pub fn filter_textures(mut self, filter_textures: bool) -> Self {
        self.filter_textures = filter_textures;
        self
    }
}

/// `RetroPassNode`, a port of
/// `three.js/examples/jsm/tsl/display/RetroPassNode.js`: a scene pass drawn
/// the way a PlayStation 1 drew it. It renders at a quarter of the canvas,
/// with nearest filtering, with every vertex snapped to that low-resolution
/// grid, with no texture mipmaps and, optionally, with affine (not
/// perspective-correct) texture mapping.
///
/// Three subclasses `PassNode` and swaps the renderer's render-object
/// function around `super.updateBefore()`. The port wraps a [`PassNode`] and
/// gives it a render-object function (the crate-private
/// `RenderObjectFunction`). The pass installs it on the renderer for the
/// length of its own render, and the render loop asks it once per draw,
/// exactly where three calls the function.
/// [`ToonOutlinePassNode`](super::ToonOutlinePassNode) swaps the same
/// function in three; its port predates this hook and has a dedicated
/// `toon_outline` field on the renderer instead.
///
/// # Which material a draw is made with
///
/// Three derives a retro material per source material (cached on its
/// `version`): a `MeshBasicNodeMaterial` for a basic source, a
/// `MeshPhongNodeMaterial` for anything else, whose `vertexNode` is the
/// snapping `_clipSpaceRetro`, whose `colorNode` is `materialColor` and whose
/// `contextNode` carries the `getUV` / `getTextureLevel` overrides. It then
/// copies **every property of the source that the retro material also has**
/// over it (`for ( const property in material )`). A classic material
/// (`MeshStandardMaterial`, `MeshBasicMaterial`, what `GLTFLoader` makes) has
/// none of the node slots, so its maps, colours and flags come across and the
/// retro nodes stay. A node material has all of them, null ones included, so
/// its own `vertexNode`, `colorNode`, `contextNode` and the rest overwrite the
/// retro ones and it is drawn as itself, as a basic or a Phong material: the
/// smoke in `webgpu_postprocessing_retro` is neither snapped nor level-0
/// sampled in three's dump (`m05`/`m06`), and the mug is (`m03`/`m04`).
///
/// The port has one material struct for both, so "classic" is decided by the
/// node slots: a source with none of them set is a classic one. See
/// `is_node_material`.
///
/// # Reflections
///
/// A classic standard material with an environment — its own
/// [`pmrem_env`](MeshBasicNodeMaterial::pmrem_env), or else
/// [`Scene::environment`] — mixes the environment map into its colour by
/// metalness, along the reflection vector. The map is the one the PMREM is
/// generated from: an equirectangular one is converted to a cube once, before
/// the pass renders. A `scene.environment_node` graph is not read, as in
/// three.
///
/// Three wraps the map in a plain `texture()`, so for an environment that is
/// already a cube its WGSL reads a cube with a `vec2` and does not compile.
/// The port samples the cube.
///
/// # Not ported
///
/// - the background draw keeps its own material. Three's background is a
///   plain `NodeMaterial`, so its retro material is a Phong one with
///   `lights = false` and every node copied over; that draws diffuse plus a
///   black emissive, which is the background's colour unchanged (`m01`).
/// - sprite, points, fat-line, normal and shadow materials are drawn as themselves;
///   three would hand them to a Phong material, which the port's flows for
///   those kinds cannot be.
pub struct RetroPassNode {
    pass: PassNode,
    node: NodeRef,
    function: Rc<RetroFunction>,
}

/// `retroPass( scene, camera, options )`.
pub fn retro_pass(scene: SceneRef, camera: CameraRef, options: RetroPassOptions) -> RetroPassNode {
    RetroPassNode::new(scene, camera, options)
}

impl RetroPassNode {
    /// `new RetroPassNode( scene, camera, options )`: a colour pass at a
    /// resolution scale of 0.25 with `NearestFilter` on both sides.
    ///
    /// Three also sets the target's type to `UnsignedByteType`, and
    /// `PassNode.setup()` then overwrites it with the renderer's output
    /// buffer type, `HalfFloatType` — its dump binds an `rgba16float` target —
    /// so the port's pass keeps `HalfFloat`.
    pub fn new(scene: SceneRef, camera: CameraRef, options: RetroPassOptions) -> Self {
        let pass = PassNode::new_with_options(PassOptions {
            min_filter: TextureFilter::Nearest,
            mag_filter: TextureFilter::Nearest,
            ..PassOptions::default()
        });
        pass.set_scene(scene, camera);
        pass.set_resolution_scale(0.25);

        let function = Rc::new(RetroFunction {
            affine_distortion: options.affine_distortion,
            filter_textures: Cell::new(options.filter_textures),
            id: RefCell::new(Rc::new(next_id())),
            materials: RefCell::default(),
            environments: RefCell::default(),
        });
        pass.set_render_object_function(Some(function.clone()));

        let node = custom(RetroTextureNode { pass: pass.clone() });

        Self {
            pass,
            node,
            function,
        }
    }

    /// `getTextureNode()` — the pass's colour, to compose with. Its uv is the
    /// `getUV` of the [`context`](crate::nodes::tsl::context) it is built in,
    /// as a `PassTextureNode`'s is, so
    /// [`replace_default_uv`](crate::nodes::tsl::replace_default_uv) around
    /// it reads the pass where the given uv says (`webgpu_postprocessing_retro`
    /// reads it through [`barrel_uv`](super::barrel_uv)). Without one it is
    /// `uv()`.
    pub fn node(&self) -> NodeRef {
        self.node.clone()
    }

    /// The wrapped pass.
    pub fn pass(&self) -> &PassNode {
        &self.pass
    }

    /// The material a draw of `source` is made with, for
    /// `tests/nodes_display_wgsl.rs`.
    #[doc(hidden)]
    pub fn retro_material(
        &self,
        source: &MeshBasicNodeMaterial,
        scene_environment: Option<&PmremHandle>,
    ) -> MeshBasicNodeMaterial {
        self.function.material(&RenderObjectSource {
            material: source,
            material_id: source.id.get(),
            scene_environment,
            background: false,
        })
    }

    /// `retroPass.dispose()` — drops the retro nodes kept per material and
    /// the converted environment maps. Both are made again when next drawn.
    pub fn dispose(&self) {
        self.function.materials.borrow_mut().clear();
        self.function.environments.borrow_mut().clear();
        // The programs built so far hold the dropped cubes.
        *self.function.id.borrow_mut() = Rc::new(next_id());
    }

    /// `retroPass.filterTextures = value`: whether classic materials'
    /// textures keep their mipmaps. Takes effect on the next frame, without
    /// the `retro.dispose()` the page follows it with.
    pub fn set_filter_textures(&self, filter_textures: bool) {
        self.function.filter_textures.set(filter_textures);
    }

    /// `retroPass.filterTextures`.
    pub fn filter_textures(&self) -> bool {
        self.function.filter_textures.get()
    }

    /// `retroPass.affineDistortionNode`.
    pub fn affine_distortion(&self) -> Option<NodeRef> {
        self.function.affine_distortion.clone()
    }
}

impl From<&RetroPassNode> for NodeRef {
    fn from(retro: &RetroPassNode) -> NodeRef {
        retro.node()
    }
}

fn next_id() -> usize {
    thread_local! { static NEXT: Cell<usize> = const { Cell::new(0) }; }
    NEXT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// The pass's `PassTextureNode`: a tap on its colour texture whose uv is
/// `builder.context.getUV` when there is one — `TextureNode.setup()`'s
/// `if ( uvNode === null && builder.context.getUV ) uvNode =
/// builder.context.getUV( this, builder )` — and `uv()` otherwise. The texture
/// is unfilterable (`NearestFilter` on both sides), so the tap is a
/// `textureLoad`, as three's dump has it.
///
/// It holds the pass, as three's `PassTextureNode.passNode` does, so the pass
/// is rendered for as long as a graph reads it.
struct RetroTextureNode {
    pass: PassNode,
}

impl CustomNode for RetroTextureNode {
    fn type_name(&self) -> &'static str {
        "PassTextureNode"
    }

    fn node_type(&self) -> Type {
        Type::Vec4
    }

    fn setup(&self, builder: &NodeBuilder) -> NodeRef {
        let coord = builder.context("getUV").unwrap_or_else(uv);
        texture_uv(&self.pass.texture(), coord)
    }
}

/// `_affineUv`, `_w` and `_clipSpaceRetro`: module-level in three, so one
/// node per thread here.
struct ClipSpaceRetro {
    affine_uv: NodeRef,
    w: NodeRef,
    position: NodeRef,
}

fn clip_space_retro() -> Rc<ClipSpaceRetro> {
    thread_local! { static CELL: OnceCell<Rc<ClipSpaceRetro>> = const { OnceCell::new() }; }
    CELL.with(|c| {
        c.get_or_init(|| {
            // `varying( vec2() )` / `varying( float() )`.
            let affine_uv = to_varying(None, vec2(0.0, 0.0));
            let w = to_varying(None, float(0.0));

            let default_position = camera_projection_matrix()
                .mul(camera_view_matrix())
                .mul(position_world());

            let half_w = default_position.w().mul(2.0);
            let rounded_position = default_position
                .xy()
                .div(half_w.clone())
                .mul(screen_size().xy())
                .round()
                .div(screen_size().xy())
                .mul(half_w);

            let assign_affine_uv = affine_uv.assign(uv().mul(default_position.w()));
            let assign_w = w.assign(default_position.w());

            let position = block(
                vec![assign_affine_uv, assign_w],
                vec4_join(vec![rounded_position.xy(), default_position.zw()]),
            );

            Rc::new(ClipSpaceRetro {
                affine_uv,
                w,
                position,
            })
        })
        .clone()
    })
}

/// Whether `material` is what three calls a node material: one with any node
/// slot set. A classic three material has none of `NodeMaterial`'s
/// properties, so `RetroPassNode`'s property copy leaves the retro nodes in
/// place; a node material overwrites them. `GLTFLoader` sets none of these.
pub(crate) fn is_node_material(material: &MeshBasicNodeMaterial) -> bool {
    let m = material;
    [
        &m.color_node,
        &m.opacity_node,
        &m.alpha_test_node,
        &m.emissive_node,
        &m.mask_node,
        &m.mask_shadow_node,
        &m.cast_shadow_node,
        &m.cast_shadow_position_node,
        &m.received_shadow_position_node,
        &m.specular_node,
        &m.shininess_node,
        &m.ao_node,
        &m.normal_node,
        &m.position_node,
        &m.scale_node,
        &m.rotation_node,
        &m.size_node,
        &m.vertex_node,
        &m.fragment_node,
        &m.output_node,
        &m.backdrop_node,
        &m.backdrop_alpha_node,
        &m.metalness_node,
        &m.roughness_node,
        &m.retroreflectivity_node,
        &m.depth_node,
    ]
    .iter()
    .any(|slot| slot.is_some())
        || m.physical_nodes.any()
        || m.mrt_node.is_some()
        || m.context_overrides.is_some()
        || m.context_node.is_some()
        || m.lighting_model.is_some()
        || m.lights_node.is_some()
}

/// The render-object function `RetroPassNode.updateBefore()` installs.
struct RetroFunction {
    affine_distortion: Option<NodeRef>,
    filter_textures: Cell<bool>,
    /// Part of the retro programs' key, and their owner: a new one drops them.
    id: RefCell<Rc<usize>>,
    /// `this._materialCache`, on the source material's id.
    materials: RefCell<HashMap<usize, RetroMaterial>>,
    /// `CubeMapNode`'s `_cache`: the cube made of each equirectangular map,
    /// on the map's id.
    environments: RefCell<HashMap<usize, ConvertedMap>>,
}

/// An equirectangular map's cube, and whether it has been drawn into.
struct ConvertedMap {
    cube: CubeTexture,
    drawn: bool,
}

/// What `_materialCache` keeps: the nodes of a source's retro material, and
/// what they were made for. The rest is copied from the source every draw.
struct RetroMaterial {
    /// `retroMaterialData.version`.
    version: u32,
    /// Three calls `dispose()` for a change of either of these.
    filter_textures: bool,
    environment: Option<usize>,
    color_node: Option<NodeRef>,
    context: ContextValue,
}

/// `material.isMeshStandardMaterial`, without the node materials: their own
/// `colorNode` is copied back over the reflection.
fn reflects(material: &MeshBasicNodeMaterial) -> bool {
    matches!(
        material.kind,
        MaterialKind::Standard | MaterialKind::Physical
    ) && !is_node_material(material)
}

impl RetroFunction {
    /// `new CubeMapNode( texture( envMap ) )`'s cube. An equirectangular
    /// map's is made here and drawn by
    /// [`prepare`](RenderObjectFunction::prepare), so that
    /// [`PassNode::compile`] can build with it before any render.
    fn environment_cube(&self, handle: &PmremHandle) -> CubeTexture {
        match &handle.source {
            Some(PmremSource::Equirectangular(map)) => {
                let mut environments = self.environments.borrow_mut();
                let converted = environments
                    .entry(map.id())
                    .or_insert_with(|| ConvertedMap {
                        cube: cube_for_equirectangular(map),
                        drawn: false,
                    });
                converted.cube.clone()
            }
            Some(PmremSource::Cube(cube)) => cube.clone(),
            None => handle.texture.clone(),
        }
    }

    /// `CubeMapNode.updateBefore()`: convert the map once, if it needs it.
    fn convert_environment(&self, renderer: &mut Renderer, handle: &PmremHandle) {
        let Some(PmremSource::Equirectangular(map)) = &handle.source else {
            return;
        };
        let cube = self.environment_cube(handle);
        let drawn = self
            .environments
            .borrow_mut()
            .get_mut(&map.id())
            .is_some_and(|converted| std::mem::replace(&mut converted.drawn, true));
        if drawn {
            return;
        }
        render_equirectangular(&mut renderer.reset_state(), map, &cube)
            .expect("three-rs: an environment cube is a colour type");
    }

    /// `const envMap = material.envMap || scene.environment` as the cube to
    /// mix in, with the environment fields moved over to the Phong material.
    fn reflect(
        &self,
        material: &mut MeshBasicNodeMaterial,
        scene_environment: Option<&PmremHandle>,
    ) -> Option<CubeTexture> {
        let Some(own) = material.pmrem_env.take() else {
            return scene_environment.map(|handle| self.environment_cube(handle));
        };
        // The property copy hands the Phong material `envMap` as well, which
        // its `BasicEnvironmentNode` multiplies in.
        material.env_map = Some(self.environment_cube(&own));
        material.env_map.clone()
    }

    /// The `colorNode` and `contextNode` three builds for a new retro material.
    fn build(
        &self,
        source: &MeshBasicNodeMaterial,
        environment: Option<&CubeTexture>,
    ) -> RetroMaterial {
        let filter_textures = self.filter_textures.get();

        let mut context = ContextValue::new();
        if let Some(affine) = &self.affine_distortion {
            // `getUV: ( texture ) => texture.isCubeTextureNode ? reflectVector
            // : affine.mix( uv(), _affineUv.div( _w ) )`. Only 2D taps read
            // `getUV` in the port, and a cube tap's default is
            // `reflectVector` already.
            let clip = clip_space_retro();
            context = context.set(
                "getUV",
                mix(uv(), clip.affine_uv.div(clip.w.clone()), affine.clone()),
            );
        }
        if !filter_textures {
            // `getTextureLevel: () => uint( 0 )`, which the builder formats
            // as the `f32` level `textureSampleLevel` takes: `0.0` in the dump.
            context = context.set("getTextureLevel", float(0.0));
        }

        RetroMaterial {
            version: source.version,
            filter_textures,
            environment: environment.map(CubeTexture::id),
            color_node: environment
                .map(|cube| reflection_color(source, cube.clone(), filter_textures)),
            context,
        }
    }
}

/// `metalness.mix( materialColor, new CubeMapNode( texture( envMap ) ) )`. A
/// deferred `Fn`, so that the taps are made in the retro material's context.
fn reflection_color(
    source: &MeshBasicNodeMaterial,
    cube: CubeTexture,
    filter_textures: bool,
) -> NodeRef {
    let map = source.map.clone();
    let color = inline_fn(0, Type::Vec4, move |_| {
        // `materialColor`.
        let color = match &map {
            Some(map) => material_color().mul(texture(map)),
            None => vec4_join(vec![material_color(), float(1.0)]),
        };
        let reflection = if filter_textures {
            cube_texture(&cube, reflect_vector())
        } else {
            cube_texture_level(&cube, reflect_vector(), float(0.0))
        };
        mix(color, reflection, material_metalness_value())
    });
    call(&color, Vec::new())
}

impl RenderObjectFunction for RetroFunction {
    fn prepare(&self, renderer: &mut Renderer, scene: &Scene) {
        let mut handles: Vec<PmremHandle> = Vec::new();
        let mut collect = |material: &MeshBasicNodeMaterial| {
            if reflects(material) {
                handles.extend(material.pmrem_env.clone().or(scene.environment.clone()));
            }
        };
        if let Some(material) = &scene.override_material {
            collect(material);
        } else {
            scene.node.traverse(&mut |object| {
                let object = object.borrow();
                let own = object.material().into_iter();
                own.chain(object.payload.material_array())
                    .for_each(&mut collect);
            });
        }
        for handle in &handles {
            self.convert_environment(renderer, handle);
        }
    }

    fn material(&self, draw: &RenderObjectSource<'_>) -> MeshBasicNodeMaterial {
        let source = draw.material;
        let mut material = source.clone();
        let basic = match source.kind {
            MaterialKind::Basic => true,
            MaterialKind::Phong
            | MaterialKind::Lambert
            | MaterialKind::Standard
            | MaterialKind::Physical
            | MaterialKind::Toon
            | MaterialKind::Matcap => false,
            // Not ported; see the module documentation.
            _ => return material,
        };
        if draw.background {
            return material;
        }

        // `new MeshBasicNodeMaterial()` / `new MeshPhongNodeMaterial()`, with
        // the source's properties copied over. A Phong material's own
        // `specular` and `shininess` are the only ones a non-Phong source has
        // nothing to copy into.
        if !basic {
            if source.kind != MaterialKind::Phong {
                let phong = MeshBasicNodeMaterial::phong(Color::new(1.0, 1.0, 1.0));
                material.specular = phong.specular;
                material.shininess = phong.shininess;
            }
            material.kind = MaterialKind::Phong;
            material.lights = source.lights || !is_node_material(source);
        }

        if is_node_material(source) {
            // Every node slot, null ones included, was copied over the retro
            // material's: the source is drawn as itself.
            return material;
        }

        let environment = reflects(source)
            .then(|| self.reflect(&mut material, draw.scene_environment))
            .flatten();

        let mut materials = self.materials.borrow_mut();
        let retro = materials
            .entry(draw.material_id)
            .and_modify(|retro| {
                if retro.version != source.version
                    || retro.filter_textures != self.filter_textures.get()
                    || retro.environment != environment.as_ref().map(CubeTexture::id)
                {
                    *retro = self.build(source, environment.as_ref());
                }
            })
            .or_insert_with(|| self.build(source, environment.as_ref()));

        // `retroMaterial.vertexNode = material.vertexNode || _clipSpaceRetro`;
        // `colorNode = material.colorNode || materialColor`, which without a
        // reflection is the port's `color_node: None`.
        material.vertex_node = Some(clip_space_retro().position.clone());
        material.color_node = retro.color_node.clone();
        material.context_node = Some(retro.context.clone());

        material
    }

    fn variant(&self) -> u64 {
        (**self.id.borrow() as u64) << 1 | u64::from(self.filter_textures.get())
    }

    fn owner(&self) -> Weak<usize> {
        Rc::downgrade(&self.id.borrow())
    }
}
