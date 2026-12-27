//! Port of `three.js/examples/jsm/lighting/LightMapper.js`.
//!
//! `tests/addons_baking_seams.rs` compares the charts with three's own, run
//! under node by `tools/baking_reference.mjs`, and
//! `tests/baking_pipeline_wgsl.rs` the programs.

use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::OrthographicCamera;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::{BlendFactor, Blending, MeshBasicNodeMaterial, Side};
use crate::math::Color;
use crate::nodes::display::halton;
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::*;
use crate::nodes::{mrt, NodeRef};
use crate::objects::{Mesh, QuadMesh, Scene};
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureFilter, TextureType};

/// Half float sums keep their rounding error small up to this many samples.
const HALF_FLOAT_SAMPLES: u32 = 1024;
/// The weights of half float sums are scaled down by this, so that a sum of
/// [`HALF_FLOAT_SAMPLES`] samples of an irradiance of up to about 4000 stays
/// below the largest half float.
const HALF_FLOAT_WEIGHT: f64 = 1.0 / 64.0;

/// The irradiance at a world-space position and normal, and a sample index.
type IrradianceNode<'a> = &'a dyn Fn(NodeRef, NodeRef, NodeRef) -> NodeRef;

/// `new LightMapper( …, { lights, variance, guides } )`'s last argument.
#[derive(Clone, Default)]
pub struct LightMapperOptions {
    /// Direct lights to include in the diffuse bake. They stay in the scenes
    /// they are in.
    pub lights: Vec<ObjectRef>,
    /// Whether to also estimate the noise of each texel, into
    /// [`LightMapper::variance_texture`]. Needs
    /// `wgpu::Features::FLOAT32_BLENDABLE`, which the renderer asks for where
    /// the adapter has it.
    pub variance: bool,
    /// Whether to also rasterize the surface of each texel, into
    /// [`LightMapper::position_texture`] and [`LightMapper::normal_texture`].
    pub guides: bool,
}

/// `new LightMapper( renderer, size, irradianceNode, options )` — bakes
/// indirect diffuse irradiance into a light map. The irradiance is a function
/// that makes a node for a world-space position and normal.
///
/// Meshes need light map UVs in `uv1`, e.g. from
/// [`unwrap_uvs`](crate::addons::utils::unwrap_uvs). Each sample draws the
/// meshes in UV space with a sub-texel jitter and accumulates the result. The
/// function also gets the sample index, so a stochastic source can vary its
/// samples and converge as they accumulate. Call [`update`](Self::update) once
/// a frame to bake progressively, or pass a sample count to bake at once.
///
/// Samples accumulate as floats where the device can blend them
/// (`FLOAT32_BLENDABLE`), and otherwise as half floats with jittered weights,
/// up to 1024 of them; further ones are ignored.
///
/// Keep the geometry and the source of the light still while accumulating, and
/// call [`reset`](Self::reset) after a change. Charts need at least three
/// texels of padding: the resolve fills two texels around covered surfaces.
/// The alpha of the light map is its coverage, as
/// [`SeamStitchGenerator`](crate::addons::utils::SeamStitchGenerator) and
/// [`GutterFillGenerator`](crate::addons::utils::GutterFillGenerator) read it.
///
/// Values are linear irradiance in lux, without albedo, material ambient
/// occlusion or exposure, and are not divided by pi: what a material's
/// `light_map` takes.
///
/// Skinned and instanced meshes are not supported, as in three.
///
/// ```no_run
/// # use three_rs::addons::lighting::{LightMapper, LightMapperOptions};
/// # use three_rs::nodes::tsl::{float, vec3s};
/// # fn f(renderer: &mut three_rs::Renderer, meshes: &[three_rs::ObjectRef])
/// # -> Result<(), three_rs::Error> {
/// let mut light_mapper = LightMapper::new(
///     renderer,
///     512,
///     |_position, normal, _sample| vec3s(normal.y().mul(0.5).add(0.5)),
///     LightMapperOptions::default(),
/// )?;
/// light_mapper.add_objects(meshes);
/// light_mapper.update(renderer, 64);
/// let light_map = light_mapper.texture();
/// # Ok(()) }
/// ```
///
/// # What differs from three
///
/// - The renderer is an argument of `update` too. The constructor reads its
///   features, so a mapper belongs to the renderer it was made with.
/// - The port draws a light's shadow map for the scene it renders, and the
///   bake's scene has no shadow casters, so direct lights are baked without
///   shadows. Three reads the map the source scene drew.
/// - There is no `dispose()`: dropping the value frees what three's does.
pub struct LightMapper {
    size: u32,
    samples: u32,
    accumulation: RenderTarget,
    render_target: RenderTarget,
    guides: Option<Guides>,
    float_sums: bool,
    texture_nodes: HashMap<String, NodeRef>,
    scene: Scene,
    camera: OrthographicCamera,
    objects: Vec<ObjectRef>,
    /// The proxies of `objects`; `scene` has the lights too.
    proxies: Vec<ObjectRef>,
    jitter: SettableValue,
    sample: SettableValue,
    weight: SettableValue,
    front_material: MeshBasicNodeMaterial,
    back_material: MeshBasicNodeMaterial,
    quad: QuadMesh,
}

/// What the `guides` option adds.
struct Guides {
    target: RenderTarget,
    scene: Scene,
    proxies: Vec<ObjectRef>,
    front_material: MeshBasicNodeMaterial,
    back_material: MeshBasicNodeMaterial,
    /// The number of charts so far.
    charts: usize,
    need_update: bool,
}

impl LightMapper {
    /// A mapper of `size` by `size` texels. `irradiance_node` is called twice,
    /// for the meshes seen from the front and those with a `BackSide`
    /// material.
    pub fn new(
        renderer: &Renderer,
        size: u32,
        irradiance_node: impl Fn(NodeRef, NodeRef, NodeRef) -> NodeRef,
        options: LightMapperOptions,
    ) -> Result<Self, Error> {
        let float_sums = renderer
            .features()
            .contains(wgpu::Features::FLOAT32_BLENDABLE);
        Self::with_float_sums(float_sums, size, irradiance_node, options)
    }

    /// [`new`](Self::new) for a renderer that can or cannot blend floats, for
    /// the WGSL gate.
    #[doc(hidden)]
    pub fn with_float_sums(
        float_sums: bool,
        size: u32,
        irradiance_node: impl Fn(NodeRef, NodeRef, NodeRef) -> NodeRef,
        options: LightMapperOptions,
    ) -> Result<Self, Error> {
        // For the variance, the luminances of the samples and their squares
        // accumulate in a second target of float sums: half floats would
        // overflow, and the variance of a mean from half floats would be lost
        // in their rounding.
        let moments = options.variance && float_sums;

        let accumulation = RenderTarget::new_with_options(
            size,
            size,
            RenderTargetOptions {
                texture_type: if float_sums {
                    TextureType::Float
                } else {
                    TextureType::HalfFloat
                },
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
                depth_buffer: false,
                ..Default::default()
            },
        )?;
        let render_target = RenderTarget::new_with_options(
            size,
            size,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                depth_buffer: false,
                ..Default::default()
            },
        )?;
        if moments {
            for (target, name, format) in [
                (&accumulation, "moment", wgpu::TextureFormat::Rg32Float),
                (&render_target, "variance", wgpu::TextureFormat::R32Float),
            ] {
                target.set_count(2);
                target.set_texture_name(0, "output");
                target.set_texture_name(1, name);
                target.textures()[1].set_format(format);
            }
        }
        for map in render_target.textures() {
            map.set_channel(1);
        }

        let (jitter_node, jitter) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        let (sample_node, sample) = uniform_settable(Type::F32, vec![0.0]);
        let (weight_node, weight) = uniform_settable(Type::F32, vec![1.0]);

        let guides = options
            .guides
            .then(|| Guides::new(size, &jitter_node))
            .transpose()?;

        let scene = bake_scene("Light Map / Accumulate");
        // Among the children without a new parent: the renderer finds the
        // lights of a material by their place in the scene it renders, and
        // these stay in their own.
        scene
            .node
            .borrow_mut()
            .children
            .extend(options.lights.iter().cloned());

        let bake_material = |flip_normal| {
            let mut material = create_bake_material(
                &irradiance_node,
                flip_normal,
                !options.lights.is_empty(),
                moments,
                &sample_node,
                &weight_node,
            );
            material.vertex_node = Some(uv_position(&jitter_node));
            material
        };
        let front_material = bake_material(false);
        let back_material = bake_material(true);

        let mut resolve_material = MeshBasicNodeMaterial::new();
        let sums = accumulation.textures();
        let resolve = resolve(&sums[0], size);
        resolve_material.fragment_node = Some(match sums.get(1) {
            Some(moments) => output_struct(vec![
                to_const(None, resolve),
                estimate_variance(&sums[0], moments),
            ]),
            None => resolve,
        });

        Ok(Self {
            size,
            samples: 0,
            accumulation,
            render_target,
            guides,
            float_sums,
            texture_nodes: HashMap::new(),
            scene,
            camera: OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 2000.0),
            objects: Vec::new(),
            proxies: Vec::new(),
            jitter,
            sample,
            weight,
            front_material,
            back_material,
            quad: QuadMesh::new(resolve_material),
        })
    }

    /// The light map size in texels.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// The number of accumulated samples.
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// The baked light map, which uses `uv1`. Its alpha is the coverage: 1 at
    /// the texels with samples, 0 at the padding and elsewhere.
    pub fn texture(&self) -> Texture {
        self.render_target.texture()
    }

    /// The variance of the luminance of each texel of the light map, that is
    /// of the mean of its samples, in the red channel. Texels without samples
    /// are -1. `None` without the `variance` option or `FLOAT32_BLENDABLE`.
    pub fn variance_texture(&self) -> Option<Texture> {
        self.render_target.textures().get(1).cloned()
    }

    /// The world-space position of the surface of each texel, with the index
    /// of its chart + 1 in alpha, or 0 in alpha for texels without a surface.
    /// A chart is a set of triangles that are connected in the light map.
    /// `None` without the `guides` option.
    pub fn position_texture(&self) -> Option<Texture> {
        Some(self.guides.as_ref()?.target.texture())
    }

    /// The world-space normal of the surface of each texel. `None` without the
    /// `guides` option.
    pub fn normal_texture(&self) -> Option<Texture> {
        self.guides.as_ref()?.target.textures().get(1).cloned()
    }

    /// `getTexture( name )`: `"color"`, the light map, or the inputs of a
    /// denoiser: `"variance"` with the `variance` option, `"position"` and
    /// `"normal"` with the `guides` option.
    ///
    /// # Panics
    ///
    /// For another name, or one whose option is off, where three throws.
    pub fn get_texture(&self, name: &str) -> Texture {
        let (map, option) = match name {
            "color" => return self.texture(),
            "variance" => (self.variance_texture(), "variance"),
            "position" => (self.position_texture(), "guides"),
            "normal" => (self.normal_texture(), "guides"),
            _ => panic!("THREE.LightMapper: Unknown texture \"{name}\"."),
        };
        map.unwrap_or_else(|| {
            panic!("THREE.LightMapper: The \"{name}\" texture needs the {option} option.")
        })
    }

    /// `getTextureNode( name )` — [`get_texture`](Self::get_texture) as a node
    /// that samples the light map UVs, e.g. for a material's
    /// `light_map_node`. The same node for the same name.
    pub fn get_texture_node(&mut self, name: &str) -> NodeRef {
        if let Some(node) = self.texture_nodes.get(name) {
            return node.clone();
        }
        let node = texture(&self.get_texture(name));
        self.texture_nodes.insert(name.to_string(), node.clone());
        node
    }

    /// `addObjects( objects )` — adds meshes to the light map. Their
    /// geometries must have `uv1`.
    ///
    /// # Panics
    ///
    /// If an object is not a mesh.
    pub fn add_objects(&mut self, objects: &[ObjectRef]) {
        for object in objects {
            let proxy = {
                let object = object.borrow();
                let mesh = object
                    .payload
                    .mesh()
                    .expect("THREE.LightMapper: a baked object is a mesh");
                let proxy = proxy(
                    mesh,
                    mesh.geometry.clone(),
                    &self.front_material,
                    &self.back_material,
                );
                proxy.borrow_mut().receive_shadow = object.receive_shadow;
                if let Some(guides) = &mut self.guides {
                    guides.add(mesh);
                }
                proxy
            };
            self.scene.add(&proxy);
            self.proxies.push(proxy);
            self.objects.push(object.clone());
        }
    }

    /// `update( samples )` — accumulates samples into the light map.
    pub fn update(&mut self, renderer: &mut Renderer, samples: u32) {
        let mut renderer = renderer.reset_state();
        renderer.auto_clear = false;
        renderer.set_clear_color(Color::from_hex(0x000000), 0.0);

        for (i, object) in self.objects.iter().enumerate() {
            object.update_world_matrix(true, false);
            let matrix_world = object.borrow().matrix_world;
            let guide = self.guides.as_ref().map(|guides| &guides.proxies[i]);
            for proxy in [Some(&self.proxies[i]), guide].into_iter().flatten() {
                let mut proxy = proxy.borrow_mut();
                proxy.matrix = matrix_world;
                proxy.matrix_world = matrix_world;
            }
        }

        // The guides follow the jitters of the samples, all of them after a
        // reset or new objects.
        let first_guide = match &self.guides {
            Some(guides) if guides.need_update => 0,
            _ => self.samples,
        };

        renderer.set_render_target(Some(self.accumulation.clone()));
        if self.samples == 0 {
            renderer.clear(true, true);
        }
        for _ in 0..samples {
            if !self.float_sums && self.samples >= HALF_FLOAT_SAMPLES {
                eprintln!(
                    "THREE.LightMapper: Half float sums are limited to {HALF_FLOAT_SAMPLES} \
                     samples, further samples are ignored. Use a renderer with the \
                     'float32-blendable' feature for more."
                );
                break;
            }
            self.sample.set(vec![f64::from(self.samples)]);
            self.weight
                .set(vec![sample_weight(self.samples, self.float_sums)]);
            self.jitter.set(sample_jitter(self.samples, self.size));
            renderer.render(&self.scene, &mut self.camera);
            self.samples += 1;
        }

        // The texel centers come last, so the interior texels keep them.
        if let Some(guides) = &mut self.guides {
            renderer.set_render_target(Some(guides.target.clone()));
            if first_guide == 0 {
                renderer.clear(true, true);
            }
            for i in first_guide..=self.samples {
                self.jitter.set(if i < self.samples {
                    sample_jitter(i, self.size)
                } else {
                    vec![0.0, 0.0]
                });
                renderer.render(&guides.scene, &mut self.camera);
            }
            guides.need_update = false;
        }

        renderer.set_render_target(Some(self.render_target.clone()));
        renderer.render_quad(&self.quad);
    }

    /// `reset()` — discards the accumulated samples.
    pub fn reset(&mut self) {
        self.samples = 0;
        if let Some(guides) = &mut self.guides {
            guides.need_update = true;
        }
    }

    /// The front and back bake materials, those of the guides and the resolve,
    /// for the WGSL gate.
    #[doc(hidden)]
    pub fn materials(&self) -> LightMapperMaterials<'_> {
        LightMapperMaterials {
            front: &self.front_material,
            back: &self.back_material,
            guides: self
                .guides
                .as_ref()
                .map(|guides| [&guides.front_material, &guides.back_material]),
            resolve: &self.quad.material,
        }
    }
}

/// [`LightMapper::materials`].
#[doc(hidden)]
pub struct LightMapperMaterials<'a> {
    /// `_frontMaterial`.
    pub front: &'a MeshBasicNodeMaterial,
    /// `_backMaterial`.
    pub back: &'a MeshBasicNodeMaterial,
    /// `_guideMaterials`, front and back.
    pub guides: Option<[&'a MeshBasicNodeMaterial; 2]>,
    /// `_quad.material`.
    pub resolve: &'a MeshBasicNodeMaterial,
}

impl Guides {
    fn new(size: u32, jitter: &NodeRef) -> Result<Self, Error> {
        let target = RenderTarget::new_with_options(
            size,
            size,
            RenderTargetOptions {
                texture_type: TextureType::Float,
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
                depth_buffer: false,
                ..Default::default()
            },
        )?;
        target.set_count(2);
        target.set_texture_name(0, "position");
        target.set_texture_name(1, "normal");
        target.textures()[1].set_texture_type(TextureType::HalfFloat);
        for map in target.textures() {
            map.set_channel(1);
        }

        let guide_material = |flip_normal| {
            let mut material = uv_space_material(MeshBasicNodeMaterial::new());
            material.blending = Blending::No;
            material.vertex_node = Some(uv_position(jitter));
            let chart = round(attribute("lightMapChart", Type::F32)).add(1.0);
            material.fragment_node = Some(output_struct(vec![
                to_const(None, vec4_join(vec![position_world(), chart])),
                to_const(
                    None,
                    vec4_join(vec![surface_normal(flip_normal).normalize(), float(1.0)]),
                ),
            ]));
            material
        };

        Ok(Self {
            target,
            scene: bake_scene("Light Map / Guides"),
            proxies: Vec::new(),
            front_material: guide_material(false),
            back_material: guide_material(true),
            charts: 0,
            need_update: false,
        })
    }

    /// `_addGuide( object )` — a proxy that rasterizes a mesh's surface and
    /// charts.
    fn add(&mut self, mesh: &Mesh) {
        let source = &mesh.geometry;
        let mut geometry = BufferGeometry::new();
        for name in ["position", "normal", "uv1"] {
            if let Some(attribute) = source.get_attribute(name) {
                geometry.set_attribute(name, attribute.clone());
            }
        }
        geometry.index.clone_from(&source.index);
        geometry.draw_range = source.draw_range;
        geometry.groups.clone_from(&source.groups);

        let (mut chart, count) = compute_charts(source);
        for value in &mut chart {
            *value += self.charts as f32;
        }
        self.charts += count;
        geometry.set_attribute("lightMapChart", BufferAttribute::new(chart, 1));

        let proxy = proxy(
            mesh,
            Rc::new(geometry),
            &self.front_material,
            &self.back_material,
        );
        self.scene.add(&proxy);
        self.proxies.push(proxy);
        self.need_update = true;
    }
}

/// A scene whose children bring their own world matrices.
fn bake_scene(name: &str) -> Scene {
    let scene = Scene::new();
    {
        let mut node = scene.node.borrow_mut();
        node.name = name.to_string();
        node.matrix_world_auto_update = false;
    }
    scene
}

/// A mesh of `geometry` with the front or back material for each of the
/// source's materials.
fn proxy(
    source: &Mesh,
    geometry: Rc<BufferGeometry>,
    front: &MeshBasicNodeMaterial,
    back: &MeshBasicNodeMaterial,
) -> ObjectRef {
    let pick = |material: &MeshBasicNodeMaterial| match material.side {
        Side::Back => back.clone(),
        _ => front.clone(),
    };
    let proxy = if source.materials.is_empty() {
        let material = source.material.as_ref().map_or_else(|| front.clone(), pick);
        Mesh::new(geometry, material)
    } else {
        Mesh::with_materials(geometry, source.materials.iter().map(pick).collect())
    };
    {
        let mut proxy = proxy.borrow_mut();
        proxy.matrix_auto_update = false;
        proxy.matrix_world_auto_update = false;
        proxy.frustum_culled = false;
    }
    proxy
}

/// `( halton( index + 1, 2 ) - 0.5, halton( index + 1, 3 ) - 0.5 )`, times a
/// texel in clip space.
fn sample_jitter(index: u32, size: u32) -> Vec<f64> {
    let texel = 2.0 / f64::from(size);
    vec![
        (halton(index + 1, 2) - 0.5) * texel,
        (halton(index + 1, 3) - 0.5) * texel,
    ]
}

/// `_sampleWeight( index )`. Similar samples added to a half float sum round in
/// the same direction, so their weights are spread over the rounding step of
/// the sum, which grows with it. Float sums weigh all samples the same.
fn sample_weight(index: u32, float_sums: bool) -> f64 {
    if float_sums {
        return 1.0;
    }
    (1.0 + (2.0 * halton(index + 1, 5) - 1.0) * (f64::from(index) / 2048.0).min(1.0))
        * HALF_FLOAT_WEIGHT
}

/// `DoubleSide`, without depth.
fn uv_space_material(mut material: MeshBasicNodeMaterial) -> MeshBasicNodeMaterial {
    material.side = Side::Double;
    material.depth_test = false;
    material.depth_write = false;
    material
}

/// `vec4( uv( 1 ).flipY().mul( 2 ).sub( 1 ).add( this._jitter ), 0, 1 )`.
fn uv_position(jitter: &NodeRef) -> NodeRef {
    vec4_join(vec![
        uv1().flip_y().mul(2.0).sub(1.0).add(jitter.clone()),
        float(0.0),
        float(1.0),
    ])
}

/// `flipNormal ? normalWorldGeometry.negate() : normalWorldGeometry`.
fn surface_normal(flip: bool) -> NodeRef {
    if flip {
        normal_world_geometry().negate()
    } else {
        normal_world_geometry()
    }
}

/// `_createBakeMaterial( irradianceNode, flipNormal, directLights )`, without
/// its `vertexNode`.
fn create_bake_material(
    irradiance_node: IrradianceNode,
    flip_normal: bool,
    lit: bool,
    moments: bool,
    sample: &NodeRef,
    weight: &NodeRef,
) -> MeshBasicNodeMaterial {
    let mut material = uv_space_material(if lit {
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff))
    } else {
        MeshBasicNodeMaterial::new()
    });

    // Additive blending: the sum of the sample weights accumulates in alpha.
    material.blending = Blending::Custom;
    material.blend_src = BlendFactor::One;
    material.blend_dst = BlendFactor::One;

    let irradiance = irradiance_node(
        position_world(),
        surface_normal(flip_normal),
        sample.clone(),
    );

    // For the variance, the luminance of each sample and its square.
    let moment =
        |value: &NodeRef| vec2_join(vec![luminance(value.rgb()), luminance(value.rgb()).pow2()]);

    if lit {
        // Diffuse irradiance with a white albedo, leaving specular lighting
        // out. Three gives the lights alone a `positionView`; nothing else in
        // this material reads one.
        material.context_overrides = Some({
            let mut overrides = OverrideNodes::default();
            overrides.position_view = Some(to_varying(
                None,
                model_view_matrix()
                    .mul(vec4_join(vec![position_local(), float(1.0)]))
                    .xyz(),
            ));
            overrides
        });
        material.normal_node = Some(if flip_normal {
            normal_view_geometry().negate()
        } else {
            normal_view_geometry()
        });
        material.emissive_node = Some(irradiance.div(std::f64::consts::PI));
        let value = vec4_join(vec![
            output_property().rgb().mul(std::f64::consts::PI),
            float(1.0),
        ])
        .mul(weight.clone());
        if moments {
            let moment = moment(&value);
            material.mrt_node = Some(mrt(vec![("output", value.clone()), ("moment", moment)]));
        }
        material.output_node = Some(value);
    } else {
        let value = vec4_join(vec![irradiance, float(1.0)]).mul(weight.clone());
        material.fragment_node = Some(if moments {
            let value = to_const(None, value);
            let moment = to_const(None, moment(&value));
            output_struct(vec![value, moment])
        } else {
            value
        });
    }
    material
}

/// Normalizes the accumulated samples and fills the chart padding.
fn resolve(accumulation: &Texture, size: u32) -> NodeRef {
    let coord = to_const(None, screen_coordinate().to_ivec2());
    let center = to_var(None, texture_load(accumulation, coord.clone()));
    let covered = to_var(None, center.w().greater_than(0.0));
    let sum = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let max_coord = ivec2(int(i64::from(size) - 1), int(i64::from(size) - 1));

    let gather = loop_options("x", Type::I32, int(-2), int(2), "<=", |x| {
        vec![loop_options("y", Type::I32, int(-2), int(2), "<=", |y| {
            let value = texture_load(
                accumulation,
                coord
                    .add(ivec2(x.clone(), y.clone()))
                    .clamp(ivec2(int(0), int(0)), max_coord),
            );
            vec![if_then(
                value.w().greater_than(0.0),
                vec![sum.add_assign(vec4_join(vec![value.rgb().div(value.w()), float(1.0)]))],
            )]
        })]
    });
    let fill = if_then(
        center.w().equal(0.0),
        vec![gather, center.assign(sum.clone())],
    );

    // The coverage in alpha: the filled padding is not covered.
    block(
        vec![coord, center.clone(), covered.clone(), sum, fill],
        vec4_join(vec![
            center.rgb().div(center.w().max(1e-4)),
            covered.select(float(1.0), float(0.0)),
        ]),
    )
}

/// The variance of the samples over their count is the variance of their mean.
fn estimate_variance(accumulation: &Texture, moments: &Texture) -> NodeRef {
    let coord = to_const(None, screen_coordinate().to_ivec2());
    let count = texture_load(accumulation, coord.clone()).w();
    let moment = to_const(
        None,
        texture_load(moments, coord.clone())
            .xy()
            .div(count.max(1.0)),
    );
    let variance = moment
        .y()
        .sub(moment.x().pow2())
        .max(0.0)
        .div(count.sub(1.0).max(1.0));
    block(
        vec![coord],
        count.greater_than(0.0).select(variance, float(-1.0)),
    )
}

/// `computeCharts( geometry )` — the sets of triangles that share light map
/// vertices: the chart index of each vertex, and the number of charts.
#[doc(hidden)]
pub fn compute_charts(geometry: &BufferGeometry) -> (Vec<f32>, usize) {
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    fn union(parent: &mut [usize], a: usize, b: usize) {
        let (a, b) = (find(parent, a), find(parent, b));
        if a != b {
            parent[a.max(b)] = a.min(b);
        }
    }

    let uv = geometry
        .get_attribute("uv1")
        .expect("THREE.LightMapper: a baked geometry has uv1");
    let mut parent: Vec<usize> = (0..uv.count()).collect();

    // Vertices at the same light map position, and the vertices of each
    // triangle. Three's keys are strings, in which -0 is 0.
    let mut vertices = HashMap::new();
    for i in 0..uv.count() {
        let key = [uv.get_x(i) + 0.0, uv.get_y(i) + 0.0].map(f64::to_bits);
        match vertices.get(&key) {
            Some(&other) => union(&mut parent, i, other),
            None => {
                vertices.insert(key, i);
            }
        }
    }

    let index = geometry.index.as_ref();
    let count = index.map_or(uv.count(), |index| index.count());
    let vertex = |i: usize| index.map_or(i, |index| index.get_x(i));
    for i in (0..count).step_by(3).filter(|i| i + 2 < count) {
        union(&mut parent, vertex(i), vertex(i + 1));
        union(&mut parent, vertex(i), vertex(i + 2));
    }

    let mut ids = HashMap::new();
    let array = (0..uv.count())
        .map(|i| {
            let root = find(&mut parent, i);
            let next = ids.len();
            *ids.entry(root).or_insert(next) as f32
        })
        .collect();
    (array, ids.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `_sampleWeight()` and the jitter, as node evaluates them.
    #[test]
    fn samples_are_weighted_and_jittered_as_threes_are() {
        assert_eq!(sample_weight(3, true), 1.0);
        assert_eq!(sample_weight(0, false), 1.0 / 64.0);
        assert_eq!(sample_jitter(0, 200), [0.0, (1.0 / 3.0 - 0.5) * 0.01]);
        // The spread reaches the whole of a weight at 2048 samples, and stays
        // around one 64th.
        for i in 0..HALF_FLOAT_SAMPLES {
            let weight = sample_weight(i, false) * 64.0;
            assert!((weight - 1.0).abs() < f64::from(i.max(1)) / 2048.0);
        }
    }
}
