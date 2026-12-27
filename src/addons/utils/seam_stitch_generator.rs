//! Port of `three.js/examples/jsm/utils/SeamStitchGenerator.js`.
//!
//! Three points one texture node (`_source`) at each map. A port texture node
//! keeps its texture, so the two programs that read the map, `Initialize` and
//! `Copy`, are kept with the map's id and built again for another one.
//!
//! `tests/addons_baking_seams.rs` compares the seams and the system with
//! three's own, run under node by `tools/baking_reference.mjs`, and
//! `tests/baking_pipeline_wgsl.rs` compares the programs.

use std::collections::HashMap;
use std::rc::Rc;

use crate::cameras::OrthographicCamera;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;

use crate::math::{js_round, Box3, Matrix3, Matrix4, Vector3};
use crate::nodes::node::Type;
use crate::nodes::tsl::*;
use crate::nodes::{ComputeFlow, NodeRef};
use crate::objects::{Payload, Points, QuadMesh, Scene};
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureType};

/// The minimum cosine between the world-space normals of both sides of a seam;
/// sharper edges are not stitched. The normals of a curved surface made of flat
/// faces, or computed after its vertices were split at the seam, differ by the
/// angle between the faces, e.g. 22.5° on a cylinder of 16 segments; hard edges
/// are sharper, e.g. 45° on an octagon. 0.9 is about 26°.
const NORMAL_THRESHOLD: f64 = 0.9;

/// The number of constraints per texel of seam length.
const SAMPLES_PER_TEXEL: f64 = 2.0;

/// How strongly the covered texels and the texels outside the charts keep
/// their values, relative to the seams.
const COVERED_WEIGHT: f64 = 0.02;
const PADDING_WEIGHT: f64 = 0.002;

/// The step size of the Jacobi iterations.
const DAMPING: f64 = 0.8;

/// `setGeometry()`'s argument, kept to find the seams again.
enum Root {
    Object(ObjectRef),
    Meshes(Vec<ObjectRef>),
}

/// `new SeamStitchGenerator( renderer )` — stitches the seams of a baked map,
/// e.g. of a light map.
///
/// Where a smooth surface is cut into two charts of the UV atlas, bilinear
/// filtering on both sides of the cut reads different texels, so the map shows
/// a discontinuity. This finds the mesh edges whose two triangles meet in 3D
/// with similar normals but lie at different places of the atlas, and solves a
/// least-squares problem for the texels around them on the GPU: the bilinear
/// samples along both sides of each seam should be equal, while the texels
/// change as little as possible.
///
/// The coverage of the map is its alpha: above zero is covered. The stitched
/// map has 1 in alpha at the covered and the stitched texels and 0 elsewhere,
/// so [`GutterFillGenerator`](super::GutterFillGenerator) can fill the gutters
/// around them.
///
/// Instanced and skinned meshes are left out, as in three.
///
/// ```no_run
/// # use three_rs::addons::utils::{GutterFillGenerator, SeamStitchGenerator};
/// # fn f(renderer: &mut three_rs::Renderer, scene: &three_rs::Scene, light_map: &three_rs::Texture)
/// # -> Result<(), three_rs::Error> {
/// let mut seam_stitch = SeamStitchGenerator::new();
/// seam_stitch.set_geometry(&scene.node);
/// let stitched = seam_stitch.generate(renderer, light_map, None)?;
/// let filled = GutterFillGenerator::new().generate(renderer, &stitched.texture(), None)?;
/// # Ok(()) }
/// ```
pub struct SeamStitchGenerator {
    /// The UV channel of the atlas, like `Texture.channel`: 1, the default,
    /// for `uv1`. The seams are found again when it changes.
    pub channel: usize,
    /// The number of Jacobi iterations. 64 by default.
    pub iterations: u32,
    root: Option<Root>,
    seams: Vec<f32>,
    seam_channel: usize,
    solver: Option<Solver>,
    camera: OrthographicCamera,
}

impl Default for SeamStitchGenerator {
    fn default() -> Self {
        Self {
            channel: 1,
            iterations: 64,
            root: None,
            seams: Vec::new(),
            seam_channel: 0,
            solver: None,
            camera: OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 2000.0),
        }
    }
}

impl SeamStitchGenerator {
    /// A generator without geometry. Three takes the renderer here; the port
    /// takes it in [`generate`](Self::generate).
    pub fn new() -> Self {
        Self::default()
    }

    /// `setGeometry( scene )` with an object whose meshes share the atlas. It
    /// finds the seams, on the CPU, so call it once per atlas, and again when
    /// the meshes or their UVs change.
    pub fn set_geometry(&mut self, scene: &ObjectRef) {
        self.set_root(Root::Object(scene.clone()));
    }

    /// `setGeometry( meshes )` with the meshes themselves.
    pub fn set_geometry_meshes(&mut self, meshes: &[ObjectRef]) {
        self.set_root(Root::Meshes(meshes.to_vec()));
    }

    fn set_root(&mut self, root: Root) {
        if let Some(solver) = &mut self.solver {
            // The next `prepare()` replaces it, with a renderer at hand to
            // free its buffers.
            solver.stale = true;
        }
        let meshes = match &root {
            Root::Object(object) => {
                let mut meshes = Vec::new();
                object.traverse(&mut |object| meshes.push(object.clone()));
                collect_meshes(&meshes, self.channel)
            }
            Root::Meshes(meshes) => collect_meshes(meshes, self.channel),
        };
        self.seams = find_seams(&meshes, NORMAL_THRESHOLD, self.channel);
        self.seam_channel = self.channel;
        self.root = Some(root);
    }

    /// `generate( source, renderTarget )` — stitches the seams of a map of the
    /// atlas into `render_target`, resized to the map, or into a new half-float
    /// target, and returns that target, with the UV channel of the atlas. The
    /// map must not be the target's texture.
    ///
    /// # Panics
    ///
    /// Without a [`set_geometry`](Self::set_geometry) before it, where three
    /// throws.
    pub fn generate(
        &mut self,
        renderer: &mut Renderer,
        source: &Texture,
        render_target: Option<RenderTarget>,
    ) -> Result<RenderTarget, Error> {
        let (width, height) = source.size();
        for buffer in self.prepare(source) {
            renderer.dispose_storage_buffer(buffer.id());
        }

        let render_target = match render_target {
            Some(target) => {
                target.set_size(width, height);
                target
            }
            None => RenderTarget::new_with_options(
                width,
                height,
                RenderTargetOptions {
                    texture_type: TextureType::HalfFloat,
                    depth_buffer: false,
                    ..Default::default()
                },
            )?,
        };
        render_target.texture().set_channel(self.channel);

        let solver = self.solver.as_ref().expect("prepare() ran");
        let mut renderer = renderer.reset_state();
        if let Some(stitch) = &solver.stitch {
            renderer.compute(&solver.initialize.as_ref().expect("made with the stitch").1)?;
            renderer.compute(&stitch.limit)?;
            for _ in 0..self.iterations {
                renderer.compute(&stitch.residual)?;
                renderer.compute(&stitch.solve)?;
            }
        }

        // The map with its coverage in alpha, then the stitched texels on top.
        renderer.set_render_target(Some(render_target.clone()));
        renderer.render_quad(&solver.copy.as_ref().expect("prepare() ran").1);
        if let Some(stitch) = &solver.stitch {
            renderer.auto_clear = false;
            renderer.render(&stitch.scene, &mut self.camera);
        }
        drop(renderer);

        Ok(render_target)
    }

    /// `_setSize( width, height )` and `_source.value = source`. Returns the
    /// storage buffers of the solver it replaced, for the renderer to free.
    #[doc(hidden)]
    pub fn prepare(&mut self, source: &Texture) -> Vec<StorageArray> {
        let root = self
            .root
            .take()
            .expect("THREE.SeamStitchGenerator: Call setGeometry() before generate().");
        if self.seam_channel == self.channel {
            self.root = Some(root);
        } else {
            self.set_root(root);
        }

        let (width, height) = source.size();
        let mut disposed = Vec::new();
        if self
            .solver
            .as_ref()
            .is_none_or(|s| s.stale || s.width != width || s.height != height)
        {
            let system = SeamSystem::new(&self.seams, width, height, SAMPLES_PER_TEXEL);
            let solver = Solver::new(&system, width, height);
            if let Some(old) = self.solver.replace(solver) {
                disposed = old.stitch.map_or_else(Vec::new, |stitch| stitch.buffers);
            }
        }

        let solver = self.solver.as_mut().expect("made above");
        if solver
            .copy
            .as_ref()
            .is_none_or(|(id, _)| *id != source.id())
        {
            solver.copy = Some((source.id(), QuadMesh::new(copy_material(source))));
            solver.initialize = solver
                .stitch
                .as_ref()
                .map(|stitch| (source.id(), stitch.initialize(source)));
        }
        disposed
    }

    /// The seam edges in the atlas, eight numbers each, for the oracle.
    #[doc(hidden)]
    pub fn seams(&self) -> &[f32] {
        &self.seams
    }

    /// `createSystem()` of the seams at a map size, for the oracle.
    #[doc(hidden)]
    pub fn system(&self, width: u32, height: u32) -> SeamSystem {
        SeamSystem::new(&self.seams, width, height, SAMPLES_PER_TEXEL)
    }

    /// `solver.compute`: initialize, limit, residual and solve, for the WGSL
    /// gate. `None` when the atlas has no seams.
    #[doc(hidden)]
    pub fn passes(&self) -> Option<[&ComputeFlow; 4]> {
        let solver = self.solver.as_ref().expect("prepare() ran");
        let stitch = solver.stitch.as_ref()?;
        let initialize = &solver.initialize.as_ref()?.1;
        Some([initialize, &stitch.limit, &stitch.residual, &stitch.solve])
    }

    /// The copy material, for the WGSL gate.
    #[doc(hidden)]
    pub fn copy_material(&self) -> &MeshBasicNodeMaterial {
        let solver = self.solver.as_ref().expect("prepare() ran");
        &solver.copy.as_ref().expect("prepare() ran").1.material
    }

    /// The points that write the stitched texels, for the WGSL gate.
    #[doc(hidden)]
    pub fn points(&self) -> Option<ObjectRef> {
        let solver = self.solver.as_ref().expect("prepare() ran");
        solver.stitch.as_ref()?.scene.children().into_iter().next()
    }
}

/// `this._solver`: what stitches one map size. `initialize` and `copy` read the
/// map, whose id they carry.
struct Solver {
    width: u32,
    height: u32,
    stale: bool,
    initialize: Option<(usize, ComputeFlow)>,
    copy: Option<(usize, QuadMesh)>,
    /// `None` when there is nothing to stitch.
    stitch: Option<Stitch>,
}

struct Stitch {
    width: u32,
    unknowns: usize,
    texels: StorageArray,
    values: StorageArray,
    initial: StorageArray,
    limit: ComputeFlow,
    residual: ComputeFlow,
    solve: ComputeFlow,
    scene: Scene,
    buffers: Vec<StorageArray>,
}

impl Solver {
    fn new(system: &SeamSystem, width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            stale: false,
            initialize: None,
            copy: None,
            stitch: (!system.weights.is_empty()).then(|| Stitch::new(system, width, height)),
        }
    }
}

/// The four corners of a sample's side, as `( k & 1, k & 2 )`.
const CORNERS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// `x` or `x.oneMinus()`.
fn lerp_weight(x: NodeRef, upper: bool) -> NodeRef {
    if upper {
        x
    } else {
        x.one_minus()
    }
}

/// The two texels' bilinear samples that a seam sample compares.
struct Samples {
    corners: StorageArray,
    fractions: StorageArray,
}

impl Samples {
    /// The bilinear sample of one side of a seam sample: the statements, and
    /// the var that holds it.
    fn bilinear(
        &self,
        buffer: &StorageArray,
        sample: &NodeRef,
        side: u32,
    ) -> (Vec<NodeRef>, NodeRef) {
        let fraction = self.fractions.element(sample.clone());
        let indices = self.corners.element(sample.mul(uint(2)).add(uint(side)));
        let f = if side == 0 {
            fraction.xy()
        } else {
            fraction.zw()
        };
        let sum = to_var(None, vec3s(0.0));
        let mut statements = vec![sum.clone()];

        for (k, (right, down)) in CORNERS.into_iter().enumerate() {
            let index = match k {
                0 => indices.x(),
                1 => indices.y(),
                2 => indices.z(),
                _ => indices.w(),
            };
            let weight = lerp_weight(f.x(), right).mul(lerp_weight(f.y(), down));
            statements.push(if_then(
                index.greater_than_equal(int(0)),
                vec![sum.add_assign(buffer.element(index).rgb().mul(weight))],
            ));
        }
        (statements, sum)
    }

    /// The bilinear weight of corner `k` of a sample, negative for the second
    /// side.
    fn coefficient(&self, sample: &NodeRef, k: &NodeRef) -> NodeRef {
        let fraction = self.fractions.element(sample.clone());
        let side = to_temp(k.greater_than_equal(uint(4)));
        let f = side.select(fraction.zw(), fraction.xy());
        let bit = |bit: u32| k.bit_and(uint(bit)).equal(uint(bit));
        let x = bit(1).select(f.x(), f.x().one_minus());
        let y = bit(2).select(f.y(), f.y().one_minus());
        side.select(x.mul(y.clone()).negate(), x.mul(y))
    }
}

fn named(mut flow: ComputeFlow, name: &str) -> ComputeFlow {
    flow.name = Some(name.to_string());
    flow
}

impl Stitch {
    fn new(system: &SeamSystem, width: u32, height: u32) -> Self {
        let unknowns = system.texels.len();
        let sample_count = system.weights.len();

        // The unknown texels, the constraints of the samples that involve
        // them, and the four texels of both sides of each sample.
        let words: Vec<u32> = system.corners.iter().map(|&c| c as u32).collect();
        let texels = storage_data(&system.texels, Type::U32).to_read_only();
        let ranges = storage_data(&system.ranges, Type::UVec2).to_read_only();
        let entries = storage_data(&system.entries, Type::U32).to_read_only();
        let samples = Samples {
            corners: storage_data(&words, Type::IVec4).to_read_only(),
            fractions: storage_f32(&system.fractions, Type::Vec4).to_read_only(),
        };
        let weights = storage_f32(&system.weights, Type::F32).to_read_only();

        let values = instanced_array(unknowns, Type::Vec4);
        let initial = instanced_array(unknowns, Type::Vec4);
        let residuals = instanced_array(sample_count, Type::Vec4);
        let bounds = instanced_array(unknowns * 2, Type::Vec4);

        let range = ranges.element(instance_index());
        let each_entry = |body: &dyn Fn(&NodeRef) -> Vec<NodeRef>| {
            loop_options(
                "i",
                Type::U32,
                range.x(),
                range.x().add(range.y()),
                "<",
                |i| body(i),
            )
        };
        let low_bound = || bounds.element(instance_index().mul(uint(2)));
        let high_bound = || bounds.element(instance_index().mul(uint(2)).add(uint(1)));

        // Each texel stays within the values that its seams sample on both
        // sides, so that conflicting seams, e.g. where several charts meet, do
        // not push it to extremes.
        let limit = {
            let low = to_var(None, vec3s(1e30));
            let high = to_var(None, vec3s(0.0));
            let body = each_entry(&|i| {
                let sample = to_temp(entries.element(i.clone()).shift_right(uint(3)));
                let (mut statements, a) = samples.bilinear(&initial, &sample, 0);
                let (more, b) = samples.bilinear(&initial, &sample, 1);
                statements.extend(more);
                statements.extend([
                    low.assign(low.min(a.min(b.clone()))),
                    high.assign(high.max(a.max(b))),
                ]);
                statements
            });
            let statements = vec![
                low.clone(),
                high.clone(),
                body,
                low_bound().assign(vec4_join(vec![low.clone(), float(0.0)])),
                high_bound().assign(vec4_join(vec![high.clone(), float(0.0)])),
            ];
            named(
                ComputeFlow::new(statements, unknowns),
                "Seam Stitch / Limit",
            )
        };

        // The weighted difference of the bilinear samples on both sides, and
        // the weight.
        let residual = {
            let (mut statements, a) = samples.bilinear(&values, &instance_index(), 0);
            let (more, b) = samples.bilinear(&values, &instance_index(), 1);
            let weight = weights.element(instance_index());
            statements.extend(more);
            statements.push(
                residuals
                    .element(instance_index())
                    .assign(vec4_join(vec![a.sub(b).mul(weight.clone()), weight])),
            );
            named(
                ComputeFlow::new(statements, sample_count),
                "Seam Stitch / Residual",
            )
        };

        // A damped Jacobi step on the normal equations of the texel.
        let solve = {
            let value = to_var(None, values.element(instance_index()));
            let start = initial.element(instance_index());
            let gradient = to_var(None, value.rgb().sub(start.rgb()).mul(start.w()));
            let diagonal = to_var(None, start.w());
            let body = each_entry(&|i| {
                let entry = entries.element(i.clone());
                let sample = to_temp(entry.shift_right(uint(3)));
                let c = samples.coefficient(&sample, &to_temp(entry.bit_and(uint(7))));
                let residual = residuals.element(sample);
                vec![
                    gradient.add_assign(residual.rgb().mul(c.clone())),
                    diagonal.add_assign(c.abs().mul(residual.w()).mul(2.0)),
                ]
            });
            let result = value
                .rgb()
                .sub(gradient.mul(DAMPING).div(diagonal.clone()))
                .clamp(low_bound().rgb(), high_bound().rgb());
            let statements = vec![
                value.clone(),
                gradient,
                diagonal,
                body,
                values
                    .element(instance_index())
                    .assign(vec4_join(vec![result, value.w()])),
            ];
            named(
                ComputeFlow::new(statements, unknowns),
                "Seam Stitch / Solve",
            )
        };

        let scene = Scene::new();
        scene.add(&stitched_points(&system.texels, width, height, &values));

        Self {
            width,
            unknowns,
            buffers: vec![
                texels.clone(),
                ranges.clone(),
                entries.clone(),
                samples.corners.clone(),
                samples.fractions.clone(),
                weights,
                values.clone(),
                initial.clone(),
                residuals.clone(),
                bounds.clone(),
            ],
            texels,
            values,
            initial,
            limit,
            residual,
            solve,
            scene,
        }
    }

    /// Reads the texels of the map; covered texels keep their value more
    /// strongly.
    fn initialize(&self, source: &Texture) -> ComputeFlow {
        let texel = self.texels.element(instance_index());
        let coord = ivec2(texel.modulo(uint(self.width)), texel.div(uint(self.width)));
        let value = to_var(None, texture_load(source, coord));
        let weight = value
            .a()
            .greater_than(float(0.0))
            .select(float(COVERED_WEIGHT), float(PADDING_WEIGHT));
        let start = || vec4_join(vec![value.rgb(), weight.clone()]);
        named(
            ComputeFlow::new(
                vec![
                    value.clone(),
                    self.initial.element(instance_index()).assign(start()),
                    self.values.element(instance_index()).assign(start()),
                ],
                self.unknowns,
            ),
            "Seam Stitch / Initialize",
        )
    }
}

/// Writes the stitched texels over the map, one point per texel, with an alpha
/// of 1.
fn stitched_points(texels: &[u32], width: u32, height: u32, values: &StorageArray) -> ObjectRef {
    let (w, h) = (f64::from(width), f64::from(height));
    let positions = texels
        .iter()
        .flat_map(|&texel| {
            let (x, y) = (f64::from(texel % width), f64::from(texel / width));
            [
                ((x + 0.5) / w * 2.0 - 1.0) as f32,
                (1.0 - (y + 0.5) / h * 2.0) as f32,
                0.0,
            ]
        })
        .collect();
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));

    let mut material = MeshBasicNodeMaterial::new();
    material.depth_test = false;
    material.depth_write = false;
    material.vertex_node = Some(vec4_join(vec![
        position_geometry().xy(),
        float(0.0),
        float(1.0),
    ]));
    material.fragment_node = Some(vec4_join(vec![
        to_varying(None, values.to_read_only().element(vertex_index()).rgb()),
        float(1.0),
    ]));

    let points = Points::new(Rc::new(geometry), material);
    points.borrow_mut().frustum_culled = false;
    points
}

/// `createCopyMaterial( source )` — the map with its coverage in alpha, 1 or 0.
fn copy_material(source: &Texture) -> MeshBasicNodeMaterial {
    let value = to_var(None, texture_load(source, screen_coordinate().to_ivec2()));
    let coverage = value
        .a()
        .greater_than(float(0.0))
        .select(float(1.0), float(0.0));
    let mut material = MeshBasicNodeMaterial::new();
    material.name = "Seam Stitch / Copy";
    material.fragment_node = Some(block(
        vec![value.clone()],
        vec4_join(vec![value.rgb(), coverage]),
    ));
    material
}

/// `uvName( channel )`.
fn uv_name(channel: usize) -> String {
    if channel > 0 {
        format!("uv{channel}")
    } else {
        "uv".to_string()
    }
}

/// `collectMeshes( root, channel )` — the geometry and the world matrix of the
/// meshes with the UVs of a channel, without instanced and skinned meshes.
fn collect_meshes(objects: &[ObjectRef], channel: usize) -> Vec<(Rc<BufferGeometry>, Matrix4)> {
    let name = uv_name(channel);
    objects
        .iter()
        .filter_map(|object| {
            let geometry = match &object.borrow().payload {
                Payload::Mesh(mesh) => mesh.geometry.clone(),
                Payload::BatchedMesh(batched) => batched.mesh.geometry.clone(),
                _ => return None,
            };
            geometry.get_attribute(&name)?;
            object.update_world_matrix(true, false);
            let matrix = object.borrow().matrix_world;
            Some((geometry, matrix))
        })
        .collect()
}

/// `findSeams( objects, normalThreshold, channel )` — edges that two triangles
/// share in world space, with normals within the threshold at both ends, whose
/// ends lie at different UVs of the atlas on the two sides. The result is
/// `[ ax, ay, bx, by, cx, cy, dx, dy ]` per edge, where `a, b` and `c, d` are
/// the same two points of the mesh.
fn find_seams(
    parts: &[(Rc<BufferGeometry>, Matrix4)],
    normal_threshold: f64,
    channel: usize,
) -> Vec<f32> {
    let uv_name = uv_name(channel);

    // World positions are welded with a tolerance relative to the size of the
    // scene.
    let mut bounds = Box3::default();
    for (geometry, matrix) in parts {
        if let Some(bounding_box) = geometry.compute_bounding_box() {
            let mut part = Box3::new(bounding_box.min, bounding_box.max);
            bounds.union(part.apply_matrix4(matrix));
        }
    }
    let size = bounds.get_size();
    let tolerance = size.x.max(size.y).max(size.z).max(1e-6) * 1e-6;
    let mut welds: HashMap<[i64; 3], usize> = HashMap::new();

    struct Part<'a> {
        geometry: &'a BufferGeometry,
        uv: &'a BufferAttribute,
        weld: Vec<usize>,
        /// Kept as `f32`s, as three's `Float32Array` does.
        normals: Option<Vec<[f32; 3]>>,
    }

    impl Part<'_> {
        fn uv(&self, i: usize) -> [f64; 2] {
            [self.uv.get_x(i), self.uv.get_y(i)]
        }
    }

    let mut meshes = Vec::with_capacity(parts.len());
    for (geometry, matrix) in parts {
        let (Some(position), Some(uv)) = (
            geometry.get_attribute("position"),
            geometry.get_attribute(&uv_name),
        ) else {
            continue;
        };
        let weld = (0..position.count())
            .map(|i| {
                let mut p = position.get_vector3(i);
                p.apply_matrix4(matrix);
                let key = [p.x, p.y, p.z].map(|c| js_round(c / tolerance) as i64);
                let next = welds.len();
                *welds.entry(key).or_insert(next)
            })
            .collect();
        let mut normal_matrix = Matrix3::default();
        normal_matrix.get_normal_matrix(matrix);
        let normals = geometry.get_attribute("normal").map(|normal| {
            (0..position.count())
                .map(|i| {
                    let mut n = normal.get_vector3(i);
                    n.apply_matrix3(&normal_matrix).normalize();
                    [n.x as f32, n.y as f32, n.z as f32]
                })
                .collect()
        });
        meshes.push(Part {
            geometry,
            uv,
            weld,
            normals,
        });
    }

    // The half edges of each welded edge, as mesh, start and end vertex, in
    // the order the edges are found, as a `Map` keeps them.
    let mut edge_of: HashMap<(usize, usize), usize> = HashMap::new();
    let mut edges: Vec<Vec<(usize, usize, usize)>> = Vec::new();
    for (m, part) in meshes.iter().enumerate() {
        let index = part.geometry.index.as_ref();
        let count = index.map_or_else(|| part.weld.len(), |index| index.count());
        for i in (0..count / 3).map(|t| t * 3) {
            let vertices = [i, i + 1, i + 2].map(|j| index.map_or(j, |index| index.get_x(j)));

            // Triangles without area in the atlas, e.g. the degenerate ones of
            // unwrap_uvs(), are left out.
            let [a, b, c] = vertices.map(|v| part.uv(v));
            let (b, c) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            if (b[0] * c[1] - b[1] * c[0]).abs() < 1e-12 {
                continue;
            }

            for j in 0..3 {
                let (a, b) = (vertices[j], vertices[(j + 1) % 3]);
                let (wa, wb) = (part.weld[a], part.weld[b]);
                if wa == wb {
                    continue;
                }
                let edge = *edge_of.entry((wa.min(wb), wa.max(wb))).or_insert_with(|| {
                    edges.push(Vec::new());
                    edges.len() - 1
                });
                edges[edge].push((m, a, b));
            }
        }
    }

    // Manifold edges whose sides have different UVs and similar normals.
    let mut seams = Vec::new();
    for list in &edges {
        let [(m0, a0, b0), (m1, start, end)] = list[..] else {
            continue;
        };
        let (mesh0, mesh1) = (&meshes[m0], &meshes[m1]);
        let (a1, b1) = if mesh1.weld[start] == mesh0.weld[a0] {
            (start, end)
        } else {
            (end, start)
        };

        if mesh0.uv(a0) == mesh1.uv(a1) && mesh0.uv(b0) == mesh1.uv(b1) {
            continue;
        }
        if let (Some(normals0), Some(normals1)) = (&mesh0.normals, &mesh1.normals) {
            let vector = |n: [f32; 3]| Vector3::new(n[0].into(), n[1].into(), n[2].into());
            let apart = |v0: usize, v1: usize| {
                vector(normals0[v0]).dot(&vector(normals1[v1])) < normal_threshold
            };
            if apart(a0, a1) || apart(b0, b1) {
                continue;
            }
        }

        for [x, y] in [mesh0.uv(a0), mesh0.uv(b0), mesh1.uv(a1), mesh1.uv(b1)] {
            seams.extend([x as f32, y as f32]);
        }
    }
    seams
}

/// `Math.hypot( x, y )` as V8 computes it: scaled by the largest, with a Kahan
/// sum. The number of samples of a seam is its length rounded up, so the last
/// bit can matter.
fn js_hypot(x: f64, y: f64) -> f64 {
    let max = x.abs().max(y.abs());
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0, 0.0);
    for value in [x, y] {
        let n = value.abs() / max;
        let summand = n * n - compensation;
        let preliminary: f64 = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// What `createSystem()` returns: the sparse least-squares system of the texels
/// around the seams.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeamSystem {
    /// The unknown texels, as `y * width + x`.
    pub texels: Vec<u32>,
    /// The start and the length of each unknown's part of `entries`.
    pub ranges: Vec<u32>,
    /// The constraints of each unknown, as `sample * 8 + corner`.
    pub entries: Vec<u32>,
    /// The unknowns of the four corners of both sides of each sample, -1
    /// outside the map.
    pub corners: Vec<i32>,
    /// The bilinear fractions of both sides of each sample.
    pub fractions: Vec<f32>,
    /// The texels of seam length of each sample.
    pub weights: Vec<f32>,
}

impl SeamSystem {
    fn new(seams: &[f32], width: u32, height: u32, samples_per_texel: f64) -> Self {
        let (w, h) = (f64::from(width), f64::from(height));
        let mut system = Self::default();
        let mut unknown_of: HashMap<i64, i32> = HashMap::new();

        for seam in seams.as_chunks::<8>().0 {
            let at = |i: usize| f64::from(seam[i]);
            let [ax, ay, bx, by, cx, cy, dx, dy] = std::array::from_fn(at);
            let length =
                js_hypot((bx - ax) * w, (by - ay) * h).max(js_hypot((dx - cx) * w, (dy - cy) * h));
            let count = (length * samples_per_texel).ceil().max(1.0);

            for j in 0..count as usize {
                let t = (j as f64 + 0.5) / count;
                system.weights.push((length / count) as f32);

                for (u, v) in [
                    (ax + (bx - ax) * t, ay + (by - ay) * t),
                    (cx + (dx - cx) * t, cy + (dy - cy) * t),
                ] {
                    let (x, y) = (u * w - 0.5, v * h - 0.5);
                    let (x0, y0) = (x.floor(), y.floor());
                    system.fractions.extend([(x - x0) as f32, (y - y0) as f32]);

                    for k in 0..4 {
                        let (tx, ty) = (x0 as i64 + (k & 1), y0 as i64 + (k >> 1));
                        let inside =
                            tx >= 0 && ty >= 0 && tx < i64::from(width) && ty < i64::from(height);
                        system.corners.push(if inside {
                            let texel = ty * i64::from(width) + tx;
                            let texels = &mut system.texels;
                            *unknown_of.entry(texel).or_insert_with(|| {
                                texels.push(texel as u32);
                                texels.len() as i32 - 1
                            })
                        } else {
                            -1
                        });
                    }
                }
            }
        }

        // The constraints of each unknown texel, as sample * 8 + corner.
        let mut entries_of = vec![Vec::new(); system.texels.len()];
        for (i, &unknown) in system.corners.iter().enumerate() {
            if unknown >= 0 {
                entries_of[unknown as usize].push(i as u32);
            }
        }
        for entries in entries_of {
            system
                .ranges
                .extend([system.entries.len() as u32, entries.len() as u32]);
            system.entries.extend(entries);
        }
        system
    }
}
