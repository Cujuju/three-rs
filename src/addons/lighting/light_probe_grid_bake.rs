//! `LightProbeGrid.bake()`, the second half of
//! `three.js/examples/jsm/lighting/LightProbeGrid.js`: the scene is rendered
//! around each probe into the faces of a cube, eight probes to a pass; every
//! texel is projected onto the nine L2 spherical harmonics, one row of a batch
//! target per probe; and the rows are packed into the grid's atlas.
//!
//! What differs from three.js:
//!
//! * The render targets, the materials and the capture camera are module
//!   globals there, shared by every grid. Here each grid has its own, since
//!   what they hold on the GPU belongs to a renderer's device, as the grid's
//!   atlas does.
//! * three swaps each `SunLight` for a directional light during a bake. This
//!   port has no `SunLight`.

use crate::cameras::{ArrayCamera, PerspectiveCamera};
use crate::core::ObjectRef;
use crate::error::Error;
use crate::lights::ATLAS_PADDING;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Vector3, Vector4};
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::{
    abs, array, atan, block, float, int, ivec2, loop_n, screen_coordinate, sqrt, texture_load,
    to_temp, to_var, uniform_settable, vec3, vec3s, vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::{QuadMesh, Scene};
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureFilter, TextureType};

use super::LightProbeGrid;

/// Probes captured in one render pass.
const PROBES_PER_BATCH: u32 = 8;
/// Row blocks per cube face, so that no fragment integrates a whole face.
const FACE_BLOCKS: u32 = 4;
/// How many `vec4`s the nine coefficients of a probe are packed into.
const SLOTS: u32 = 7;
/// Nine coefficients, each over six faces of [`FACE_BLOCKS`] blocks.
const BATCH_WIDTH: u32 = 9 * 6 * FACE_BLOCKS;

const FACE_FORWARD: [[f64; 3]; 6] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];
const FACE_RIGHT: [[f64; 3]; 6] = [
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
    [-1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
];
const FACE_UP: [[f64; 3]; 6] = [
    [0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, -1.0],
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];

/// The options of [`LightProbeGrid::bake`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct LightProbeGridBakeOptions {
    /// `cubemapSize`: the resolution of each cube face, a multiple of 4.
    pub cubemap_size: u32,
    /// `near`: the near plane of the captures.
    pub near: f64,
    /// `far`: the far plane of the captures.
    pub far: f64,
    /// `bounces`: how many passes follow the first, each capturing the light
    /// of the one before. Only for a bake of the whole grid.
    pub bounces: u32,
    /// `start`: the index of the first probe to bake.
    pub start: u32,
    /// `count`: how many probes to bake; `None` is all that remain.
    pub count: Option<u32>,
    /// `pass`: the first pass. 0 captures direct light, a later one the light
    /// of the pass before it.
    pub pass: u32,
}

impl Default for LightProbeGridBakeOptions {
    fn default() -> Self {
        Self {
            cubemap_size: 8,
            near: 0.1,
            far: 100.0,
            bounces: 0,
            start: 0,
            count: None,
            pass: 0,
        }
    }
}

/// What a grid keeps from one bake to the next: `_bounceGrid`, `_bouncePass`,
/// and the targets and materials three.js pools in module globals.
#[derive(Default)]
pub(super) struct BakeResources {
    /// The copy of the atlas an indirect pass is lit by, while the pass
    /// writes the atlas itself.
    bounce_grid: Option<LightProbeGrid>,
    /// The pass [`Self::bounce_grid`] was copied for; `None` is three's `-1`.
    bounce_pass: Option<u32>,
    capture: Option<Capture>,
    batch: Option<Batch>,
}

/// What depends on the size of a cube face.
struct Capture {
    cubemap_size: u32,
    camera: ArrayCamera,
    faces: RenderTarget,
    project: QuadMesh,
    batch_start: SettableValue,
}

/// What depends on the number of probes.
struct Batch {
    target: RenderTarget,
    pack: Vec<QuadMesh>,
    slice_z: SettableValue,
}

fn quad(name: &'static str, output: NodeRef) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.name = name;
    material.depth_test = false;
    material.depth_write = false;
    material.fragment_node = Some(output);
    QuadMesh::new(material)
}

/// `projectSHNode()`: each fragment of a batch row integrates one coefficient
/// over one row block of a captured cube face, weighting every texel by its
/// exact solid angle. Columns are ordered `( coefficient * 6 + face ) *
/// FACE_BLOCKS + block`; the pack pass sums them.
fn project_output(faces: &Texture, size: u32, batch_start: &NodeRef) -> NodeRef {
    let rows = size / FACE_BLOCKS;
    let size_node = || int(size.into());
    let blocks = || int(FACE_BLOCKS.into());
    let axis = |axes: &[[f64; 3]; 6], face: &NodeRef| {
        let axes = axes.iter().map(|[x, y, z]| vec3(*x, *y, *z)).collect();
        to_var(None, array(axes).element_node(face.clone()))
    };

    let coordinate = screen_coordinate();
    let column = to_temp(coordinate.x().to(Type::I32));
    let coef_index = to_var(None, column.div(int((6 * FACE_BLOCKS).into())));
    let face = to_var(None, column.div(blocks()).modulo(int(6)));
    let slot = coordinate.y().to(Type::I32).sub(batch_start.clone());
    let row_start = to_var(None, column.modulo(blocks()).mul(int(rows.into())));

    let forward = axis(&FACE_FORWARD, &face);
    let right = axis(&FACE_RIGHT, &face);
    let up = axis(&FACE_UP, &face);

    let origin = to_var(
        None,
        ivec2(
            face.mul(size_node()),
            slot.mul(size_node()).add(row_start.clone()),
        ),
    );
    let texel_size = 2.0 / f64::from(size);
    let accum = to_var(None, vec3s(0.0));

    // The signed area of the projected face region from its center to (x, y).
    let area = |x: &NodeRef, y: &NodeRef| {
        atan(
            x.mul(y.clone())
                .div(sqrt(x.mul(x.clone()).add(y.mul(y.clone())).add(float(1.0)))),
        )
    };

    let texel = |i: &NodeRef, j: &NodeRef| {
        // Rows run top to bottom, so NDC y decreases with j.
        let x0 = to_temp(i.to_float().mul(texel_size).sub(1.0));
        let x1 = to_temp(x0.add(texel_size));
        let y0 = to_temp(float(1.0).sub(j.add(row_start.clone()).to_float().mul(texel_size)));
        let y1 = to_temp(y0.sub(texel_size));

        let solid_angle = abs(area(&x0, &y0)
            .sub(area(&x0, &y1))
            .sub(area(&x1, &y0))
            .add(area(&x1, &y1)));

        let x = x0.add(texel_size * 0.5);
        let y = y0.sub(texel_size * 0.5);
        let dir = to_var(None, forward.add(right.mul(x)).add(up.mul(y)).normalize());
        let radiance = texture_load(faces, origin.add(ivec2(i.clone(), j.clone()))).rgb();

        // The L2 SH basis function for this fragment's coefficient.
        let (dx, dy, dz) = (dir.x(), dir.y(), dir.z());
        let basis = array(vec![
            float(0.282095),
            dy.mul(0.488603),
            dz.mul(0.488603),
            dx.mul(0.488603),
            dx.mul(dy.clone()).mul(1.092548),
            dy.mul(dz.clone()).mul(1.092548),
            dz.mul(dz.clone()).mul(3.0).sub(1.0).mul(0.315392),
            dx.mul(dz).mul(1.092548),
            dx.mul(dx.clone()).sub(dy.mul(dy.clone())).mul(0.546274),
        ])
        .element_node(coef_index.clone());

        vec![dir, accum.add_assign(radiance.mul(basis.mul(solid_angle)))]
    };
    let texels = loop_n("i", size_node(), |i| {
        vec![loop_n("j", int(rows.into()), |j| texel(i, j))]
    });

    block(
        vec![
            coef_index.clone(),
            face.clone(),
            row_start.clone(),
            forward.clone(),
            right.clone(),
            up.clone(),
            origin.clone(),
            accum.clone(),
            texels,
        ],
        vec4_join(vec![accum.clone(), float(1.0)]),
    )
}

/// `repackNode()`: one of the seven vectors of a probe, from the sums of its
/// coefficients over the faces' blocks.
fn pack_output(batch: &Texture, slot: u32, resolution: &NodeRef, slice_z: &NodeRef) -> NodeRef {
    let coordinate = screen_coordinate();
    let ix = coordinate.x().to(Type::I32);
    let iy = coordinate.y().to(Type::I32);

    // Batch rows follow the bake order (X, then Z, then Y).
    let nx = to_temp(resolution.x().to(Type::I32));
    let nz = resolution.z().to(Type::I32);
    let probe_index = to_var(
        None,
        ix.add(slice_z.mul(nx.clone())).add(iy.mul(nx).mul(nz)),
    );

    let coefficient = |c: u32| {
        (0..6 * FACE_BLOCKS)
            .map(|k| {
                let column = float(f64::from(c * 6 * FACE_BLOCKS + k)).to(Type::I32);
                texture_load(batch, ivec2(column, probe_index.clone()))
            })
            .reduce(|sum, load| sum.add(load))
            .expect("three-rs: a coefficient is summed over at least one block")
    };
    let packed = match slot {
        0 => vec![coefficient(0).xyz(), coefficient(1).x()],
        1 => vec![coefficient(1).swizzle("yz"), coefficient(2).xy()],
        2 => vec![coefficient(2).z(), coefficient(3).xyz()],
        3 => vec![coefficient(4).xyz(), coefficient(5).x()],
        4 => vec![coefficient(5).swizzle("yz"), coefficient(6).xy()],
        5 => vec![coefficient(6).z(), coefficient(7).xyz()],
        _ => vec![coefficient(8).xyz(), float(0.0)],
    };
    block(vec![probe_index.clone()], vec4_join(packed))
}

impl Capture {
    /// `ensureCaptureCamera()`, and the parts of `ensureBakeTargets()` and
    /// `ensureBakeMaterials()` that depend on the size of a face: six 90°
    /// cameras per probe of a batch, each drawing its own tile of the atlas.
    fn new(cubemap_size: u32) -> Result<Self, Error> {
        let cameras = (0..PROBES_PER_BATCH * 6)
            .map(|i| {
                let mut camera = PerspectiveCamera::new(90.0, 1.0, 0.1, 100.0);
                let [x, y, z] = FACE_UP[(i % 6) as usize];
                camera.node.borrow_mut().up = Vector3::new(x, y, z);
                let size = f64::from(cubemap_size);
                camera.viewport = Some(Vector4::new(
                    f64::from(i % 6) * size,
                    f64::from(i / 6) * size,
                    size,
                    size,
                ));
                camera
            })
            .collect();
        let mut camera = ArrayCamera::new(cameras);
        camera.per_camera_frustum_culled = true;

        let faces = RenderTarget::new_with_options(
            6 * cubemap_size,
            PROBES_PER_BATCH * cubemap_size,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer: true,
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
            },
        )?;
        let (start, batch_start) = uniform_settable(Type::I32, vec![0.0]);
        let project = quad(
            "Light Probe Grid / Project SH",
            project_output(&faces.texture(), cubemap_size, &start),
        );
        Ok(Self {
            cubemap_size,
            camera,
            faces,
            project,
            batch_start,
        })
    }

    fn set_planes(&mut self, near: f64, far: f64) {
        for camera in &mut self.camera.cameras {
            if camera.near != near || camera.far != far {
                camera.near = near;
                camera.far = far;
                camera.update_projection_matrix();
            }
        }
    }
}

impl Batch {
    /// The parts of `ensureBakeTargets()` and `ensureBakeMaterials()` that
    /// depend on the number of probes: a target of one row per probe, and
    /// what packs it.
    fn new((nx, ny, nz): (u32, u32, u32)) -> Result<Self, Error> {
        let target = RenderTarget::new_with_options(
            BATCH_WIDTH,
            nx * ny * nz,
            RenderTargetOptions {
                texture_type: TextureType::Float,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
            },
        )?;
        let resolution = uniform_settable(Type::Vec3, vec![nx.into(), ny.into(), nz.into()]).0;
        let (slice, slice_z) = uniform_settable(Type::I32, vec![0.0]);
        let pack = (0..SLOTS)
            .map(|slot| {
                quad(
                    "Light Probe Grid / Pack Atlas",
                    pack_output(&target.texture(), slot, &resolution, &slice),
                )
            })
            .collect();
        Ok(Self {
            target,
            pack,
            slice_z,
        })
    }
}

/// The materials a bake draws with, for the tests that compare their WGSL with
/// three.js': `Project SH` for faces of `cubemap_size` texels, then the seven
/// of `Pack Atlas`.
#[doc(hidden)]
pub fn light_probe_grid_bake_materials(
    cubemap_size: u32,
    resolution: (u32, u32, u32),
) -> Result<Vec<MeshBasicNodeMaterial>, Error> {
    let capture = Capture::new(cubemap_size)?;
    let batch = Batch::new(resolution)?;
    let mut quads = vec![capture.project];
    quads.extend(batch.pack);
    Ok(quads.into_iter().map(|quad| quad.material).collect())
}

/// `shadow.autoUpdate = false; shadow.needsUpdate = true` for every light that
/// casts a shadow, so each map is rendered once rather than in every capture.
/// Dropping it puts `autoUpdate` back.
struct FrozenShadows(Vec<(ObjectRef, bool)>);

impl FrozenShadows {
    fn new(scene: &Scene) -> Self {
        let mut shadows = Vec::new();
        scene.node.traverse(&mut |node: &ObjectRef| {
            let mut object = node.borrow_mut();
            if !object.cast_shadow {
                return;
            }
            if let Some(shadow) = object.light_mut().and_then(|l| l.shadow.as_mut()) {
                shadows.push((node.clone(), shadow.auto_update));
                shadow.auto_update = false;
                shadow.needs_update = true;
            }
        });
        Self(shadows)
    }
}

impl Drop for FrozenShadows {
    fn drop(&mut self) {
        for (node, auto_update) in &self.0 {
            let mut object = node.borrow_mut();
            if let Some(shadow) = object.light_mut().and_then(|l| l.shadow.as_mut()) {
                shadow.auto_update = *auto_update;
            }
        }
    }
}

fn invalid(reason: &'static str) -> Error {
    Error::LightProbeGrid { reason }
}

/// Which probes of a grid of `total` are baked, checked as three.js does.
fn probe_range(
    options: &LightProbeGridBakeOptions,
    total: u32,
    bounce_pass: Option<u32>,
) -> Result<(u32, u32), Error> {
    let start = options.start;
    let end = match options.count {
        Some(count) => start.checked_add(count),
        None => Some(total),
    };
    let end = end
        .filter(|end| start <= *end && *end <= total)
        .ok_or_else(|| invalid("Invalid probe range."))?;
    if options.bounces > 0 && end - start != total {
        return Err(invalid("For ranged baking, use pass instead of bounces."));
    }
    if end > start && options.pass > 0 && start > 0 && bounce_pass != Some(options.pass) {
        return Err(invalid("Start each indirect pass at probe 0."));
    }
    Ok((start, end))
}

impl LightProbeGrid {
    /// `bake( renderer, scene, options )`: bakes the probes from what the
    /// scene looks like around each. Every pass after the first is lit by the
    /// one before, which adds one bounce of indirect light.
    ///
    /// `start` and `count` bake a range, which lights the scene at once.
    /// Indices advance along X, then Z, then Y, filling horizontal layers from
    /// the bottom to the top. For indirect light bake the whole grid with
    /// `pass: 0`, then again with `pass: 1`, and so on: the range that starts
    /// at probe 0 takes the snapshot the rest of its pass is lit by.
    ///
    /// # Errors
    ///
    /// If the range is not one of the grid's, `bounces` is asked of a part of
    /// the grid, or an indirect pass starts anywhere but at probe 0. Also if
    /// `cubemap_size` is not a multiple of 4, which three.js documents but
    /// does not check, or is too large for a render target.
    pub fn bake(
        &self,
        renderer: &mut Renderer,
        scene: &Scene,
        options: &LightProbeGridBakeOptions,
    ) -> Result<(), Error> {
        let mut resources = self.0.bake.borrow_mut();
        let (nx, ny, nz) = self.resolution();
        let (start, end) = probe_range(options, nx * ny * nz, resources.bounce_pass)?;
        if start == end {
            return Ok(());
        }
        if options.cubemap_size == 0 || !options.cubemap_size.is_multiple_of(FACE_BLOCKS) {
            return Err(invalid("cubemapSize must be a multiple of 4."));
        }
        self.update_bounding_box();

        if resources.bounce_grid.is_none() {
            let size = self.size();
            resources.bounce_grid = Some(Self::with_resolution(
                size.x,
                size.y,
                size.z,
                self.resolution(),
            )?);
        }
        let mut capture = match resources.capture.take() {
            Some(capture) if capture.cubemap_size == options.cubemap_size => capture,
            _ => Capture::new(options.cubemap_size)?,
        };
        capture.set_planes(options.near, options.far);
        let batch = match resources.batch.take() {
            Some(batch) => batch,
            None => Batch::new(self.resolution())?,
        };

        let mut renderer = renderer.save_state();
        let auto_clear = renderer.auto_clear;
        let atlas = self.render_target();
        let viewport = atlas.viewport();
        let visible = std::mem::replace(&mut self.object().borrow_mut().visible, false);
        scene.node.update_matrix_world(true);
        let shadows = FrozenShadows::new(scene);

        for pass in options.pass..=options.pass + options.bounces {
            self.update_bounce_grid(&mut renderer, scene, &mut resources, pass, start);
            self.capture_probes(&mut renderer, scene, &mut capture, &batch, start..end);
            self.repack_probes(&mut renderer, &batch, start, end);
        }

        drop(shadows);
        atlas.set_viewport(viewport.x, viewport.y, viewport.z, viewport.w);
        renderer.auto_clear = auto_clear;
        self.object().borrow_mut().visible = visible;
        if let Some(bounce_grid) = &resources.bounce_grid {
            bounce_grid.object().remove_from_parent();
        }
        resources.capture = Some(capture);
        resources.batch = Some(batch);
        Ok(())
    }

    /// `_updateBounceGrid()`: snapshots the atlas for an indirect pass before
    /// its first range overwrites it.
    fn update_bounce_grid(
        &self,
        renderer: &mut Renderer,
        scene: &Scene,
        resources: &mut BakeResources,
        pass: u32,
        start: u32,
    ) {
        let bounce_grid = resources
            .bounce_grid
            .as_ref()
            .expect("three-rs: bake() makes the bounce grid before its first pass");
        if start == 0 {
            if pass == 0 {
                resources.bounce_pass = None;
            } else {
                renderer.copy_render_target_3d(self.render_target(), bounce_grid.render_target());
                resources.bounce_pass = Some(pass);
            }
        }

        bounce_grid.0.state.bounding_box.set(self.bounding_box());
        bounce_grid.set_priority(self.priority());
        // The direct pass adds the grid unlit, so all passes share the lights
        // and their shaders.
        let intensity = match pass {
            0 => 0.0,
            _ => light_intensity(&self.object()),
        };
        let object = bounce_grid.object();
        if let Some(light) = object.borrow_mut().light_mut() {
            light.light.intensity = intensity;
        }
        scene.add(&object);
    }

    /// `_captureProbes()`: renders the cube faces of each batch of probes in
    /// one pass and projects them onto one row of the batch target per probe.
    fn capture_probes(
        &self,
        renderer: &mut Renderer,
        scene: &Scene,
        capture: &mut Capture,
        batch: &Batch,
        probes: std::ops::Range<u32>,
    ) {
        let (nx, _, nz) = self.resolution();
        for batch_start in probes.clone().step_by(PROBES_PER_BATCH as usize) {
            let batch_count = PROBES_PER_BATCH.min(probes.end - batch_start);

            let slots = capture.camera.cameras.as_chunks_mut::<6>().0.iter_mut();
            for (probe_index, cameras) in (batch_start..).zip(slots) {
                // Unused slots draw nothing, keeping the camera count fixed.
                if probe_index >= probes.end {
                    for camera in cameras {
                        camera.node.borrow_mut().layers.disable_all();
                    }
                    continue;
                }
                let position = self.get_probe_position(
                    probe_index % nx,
                    probe_index / (nx * nz),
                    (probe_index / nx) % nz,
                );
                for (camera, [x, y, z]) in cameras.iter_mut().zip(FACE_FORWARD) {
                    {
                        let mut object = camera.node.borrow_mut();
                        object.layers.set(0);
                        object.position = position;
                    }
                    camera.look_at(&Vector3::new(
                        x + position.x,
                        y + position.y,
                        z + position.z,
                    ));
                    camera.update_matrix_world();
                }
            }

            renderer.auto_clear = true;
            renderer.set_render_target(Some(capture.faces.clone()));
            renderer.render(scene, &mut capture.camera);

            renderer.auto_clear = false;
            capture.batch_start.set(vec![batch_start.into()]);
            batch.target.set_viewport(
                0.0,
                batch_start.into(),
                BATCH_WIDTH.into(),
                batch_count.into(),
            );
            renderer.set_render_target(Some(batch.target.clone()));
            renderer.render_quad(&capture.project);
        }
    }

    /// `_repackProbes()`: packs a range of probes into the atlas, and the
    /// outermost slices into its padding too.
    fn repack_probes(&self, renderer: &mut Renderer, batch: &Batch, start: u32, end: u32) {
        let nz = self.resolution().2;
        let atlas = self.render_target();
        for iz in 0..nz {
            for (x, y, width, height) in slice_rectangles(self.resolution(), iz, start, end) {
                atlas.set_viewport(x.into(), y.into(), width.into(), height.into());
                batch.slice_z.set(vec![iz.into()]);
                for (quad, slot) in batch.pack.iter().zip(0..) {
                    let base = slot * (nz + 2 * ATLAS_PADDING);
                    let mut slices = vec![base + ATLAS_PADDING + iz];
                    if iz == 0 {
                        slices.push(base);
                    }
                    if iz == nz - 1 {
                        slices.push(base + ATLAS_PADDING + nz);
                    }
                    for slice in slices {
                        renderer.set_render_target_layer(Some(atlas.clone()), slice);
                        renderer.render_quad(quad);
                    }
                }
            }
        }
    }
}

fn light_intensity(object: &ObjectRef) -> f64 {
    object
        .borrow()
        .light()
        .map_or(1.0, |light| light.light.intensity)
}

/// The `(x, y, width, height)` rectangles of slice `iz` that the probes
/// `start..end` fill, complete rows coalesced into one.
fn slice_rectangles(
    (nx, _, nz): (u32, u32, u32),
    iz: u32,
    start: u32,
    end: u32,
) -> Vec<(u32, u32, u32, u32)> {
    let probes_per_layer = nx * nz;
    // How many probes of this slice come before `probe` in bake order.
    let before = |probe: u32| {
        (probe / probes_per_layer) * nx + (probe % probes_per_layer).saturating_sub(iz * nx).min(nx)
    };
    let slice_end = before(end);
    let mut probe_index = before(start);
    let mut rectangles = Vec::new();
    while probe_index < slice_end {
        let ix = probe_index % nx;
        let remaining = slice_end - probe_index;
        let width = (nx - ix).min(remaining);
        let height = if width == nx { remaining / nx } else { 1 };
        rectangles.push((ix, probe_index / nx, width, height));
        probe_index += width * height;
    }
    rectangles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(
        start: u32,
        count: Option<u32>,
        pass: u32,
        bounces: u32,
    ) -> LightProbeGridBakeOptions {
        LightProbeGridBakeOptions {
            start,
            count,
            pass,
            bounces,
            ..Default::default()
        }
    }

    /// Every probe of a range is packed once, wherever the range starts and
    /// ends.
    #[test]
    fn rectangles_cover_a_range_once() {
        let resolution = (3, 4, 2);
        let (nx, ny, nz) = resolution;
        let total = nx * ny * nz;
        for start in 0..total {
            for end in start..=total {
                let mut packed = Vec::new();
                for iz in 0..nz {
                    for (x, y, width, height) in slice_rectangles(resolution, iz, start, end) {
                        for iy in y..y + height {
                            for ix in x..x + width {
                                packed.push(iy * nx * nz + iz * nx + ix);
                            }
                        }
                    }
                }
                packed.sort_unstable();
                assert_eq!(packed, (start..end).collect::<Vec<_>>(), "{start}..{end}");
            }
        }
        assert_eq!(slice_rectangles(resolution, 0, 0, total), [(0, 0, 3, 4)]);
    }

    #[test]
    fn a_range_is_checked_as_three_checks_it() {
        let range = |options, bounce_pass| {
            probe_range(&options, 24, bounce_pass).map_err(|error| error.to_string())
        };
        assert_eq!(range(options(0, None, 0, 3), None), Ok((0, 24)));
        assert_eq!(range(options(20, None, 0, 0), None), Ok((20, 24)));
        assert_eq!(range(options(24, None, 0, 0), None), Ok((24, 24)));
        for bad in [options(25, None, 0, 0), options(20, Some(5), 0, 0)] {
            assert_eq!(
                range(bad, None).unwrap_err(),
                "THREE.LightProbeGrid: Invalid probe range."
            );
        }
        assert_eq!(
            range(options(0, Some(8), 0, 1), None).unwrap_err(),
            "THREE.LightProbeGrid: For ranged baking, use pass instead of bounces."
        );
        assert_eq!(
            range(options(8, Some(8), 1, 0), None).unwrap_err(),
            "THREE.LightProbeGrid: Start each indirect pass at probe 0."
        );
        assert_eq!(range(options(8, Some(8), 1, 0), Some(1)), Ok((8, 16)));
    }
}
