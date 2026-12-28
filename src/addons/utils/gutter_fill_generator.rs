//! Port of `three.js/examples/jsm/utils/GutterFillGenerator.js`.
//!
//! Three re-points two texture nodes when the map changes (`_source.value`,
//! `_firstLevel.value`). A port texture node keeps its texture, so what reads
//! the map is kept with the map's id and built again for another one: the
//! pushes and pulls of the top level, and the resolve material.

use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::node::StorageAccess;
use crate::nodes::tsl::*;
use crate::nodes::{ComputeFlow, NodeRef, TextureSource};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureType};

/// The passes run in square workgroups of this many threads per side, one
/// thread per texel.
const WORKGROUP_SIZE: u32 = 8;

/// Keeps the average of texels without coverage from dividing by zero.
const COVERAGE_EPSILON: f64 = 1e-8;

/// A level below the map: its texture, and the push and the pull that read the
/// level above it.
struct Level {
    texture: Texture,
    push: Option<ComputeFlow>,
    pull: Option<ComputeFlow>,
}

/// What reads the map itself, for one map and one top level.
struct Top {
    source: usize,
    index: usize,
    push: ComputeFlow,
    /// `None` when the top level is also the coarsest.
    pull: Option<ComputeFlow>,
    fill: QuadMesh,
}

/// `new GutterFillGenerator( renderer )` — fills every texel outside the
/// charts of a baked map with the values of the nearest charts, so that
/// filtering and mipmaps do not draw dark outlines around them.
///
/// The coverage is the map's alpha: above zero is covered. The fill is a
/// push-pull in one chain of levels: the map is halved down to one texel,
/// averaging the covered texels, then each level's uncovered texels are filled
/// from the level below. Covered texels keep their values, filled ones have an
/// alpha of zero.
///
/// ```no_run
/// # use three_rs::addons::utils::GutterFillGenerator;
/// # fn f(renderer: &mut three_rs::Renderer, map: &three_rs::Texture) -> Result<(), three_rs::Error> {
/// let mut gutter_fill = GutterFillGenerator::new();
/// let filled = gutter_fill.generate(renderer, map, None)?;
/// # Ok(()) }
/// ```
#[derive(Default)]
pub struct GutterFillGenerator {
    /// Counted from the coarsest, so that maps of all sizes share them.
    levels: Vec<Level>,
    top: Option<Top>,
}

impl GutterFillGenerator {
    /// A generator with no levels yet. Three takes the renderer here; the port
    /// takes it in [`generate`](Self::generate).
    pub fn new() -> Self {
        Self::default()
    }

    /// `generate( source, renderTarget )` — fills the gutters of a map into
    /// `render_target`, resized to the map, or into a new half-float target.
    /// Returns that target, whose texture takes the UV channel of the map. The
    /// map must not be the target's texture.
    pub fn generate(
        &mut self,
        renderer: &mut Renderer,
        source: &Texture,
        render_target: Option<RenderTarget>,
    ) -> Result<RenderTarget, Error> {
        let (width, height) = source.size();
        self.prepare(source);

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
        render_target.texture().set_channel(source.channel());

        let mut renderer = renderer.reset_state();
        for (flow, dispatch) in self.passes() {
            renderer.compute_workgroups(flow, dispatch)?;
        }
        let top = self.top.as_ref().expect("prepare() ran");
        renderer.set_render_target(Some(render_target.clone()));
        renderer.render_quad(&top.fill);
        drop(renderer);

        Ok(render_target)
    }

    /// `_setSize( width, height )` and `_source.value = source`.
    #[doc(hidden)]
    pub fn prepare(&mut self, source: &Texture) {
        let (width, height) = source.size();

        // Level `i` is half the size of level `i + 1`, rounded down, down to
        // level 0 of one texel.
        let count = width.max(height).max(2).ilog2() as usize;
        let top = count - 1;

        for i in 0..count {
            if i == self.levels.len() {
                let texture = Texture::storage(1, 1);
                texture.set_texture_type(TextureType::HalfFloat);
                texture.set_generate_mipmaps(false);
                self.levels.push(Level {
                    texture,
                    push: None,
                    pull: None,
                });
            }
            let size = (
                (width >> (count - i)).max(1),
                (height >> (count - i)).max(1),
            );
            let texture = &self.levels[i].texture;
            // `StorageTexture.setSize()`, which disposes on a new size.
            if texture.size() != size {
                texture.set_size(size.0, size.1);
                texture.clear_gpu();
            }
        }

        for i in 0..top {
            let above = AboveNode::Level(self.level_node(i + 1));
            if self.levels[i].push.is_none() {
                self.levels[i].push = Some(self.push_pass(i, &above));
            }
            if i > 0 && self.levels[i].pull.is_none() {
                self.levels[i].pull = Some(self.pull_pass(i, &above));
            }
        }

        if self
            .top
            .as_ref()
            .is_none_or(|t| t.source != source.id() || t.index != top)
        {
            let above = AboveNode::Map(source.clone());
            self.top = Some(Top {
                source: source.id(),
                index: top,
                push: self.push_pass(top, &above),
                pull: (top > 0).then(|| self.pull_pass(top, &above)),
                fill: QuadMesh::new(fill_material(source, &self.levels[top].texture)),
            });
        }
    }

    /// `this._passes`: push from the top level to the coarsest, then pull from
    /// the second coarsest to the top, each with its `dispatchSize`.
    #[doc(hidden)]
    pub fn passes(&self) -> Vec<(&ComputeFlow, [u32; 3])> {
        let top = self.top.as_ref().expect("prepare() ran");
        let pushes = (0..top.index)
            .rev()
            .map(|i| (i, self.levels[i].push.as_ref()));
        let pulls = (1..top.index).map(|i| (i, self.levels[i].pull.as_ref()));
        std::iter::once((top.index, Some(&top.push)))
            .chain(pushes)
            .chain(pulls)
            .chain(top.pull.as_ref().map(|pull| (top.index, Some(pull))))
            .map(|(i, flow)| {
                let (width, height) = self.levels[i].texture.size();
                let dispatch = [
                    width.div_ceil(WORKGROUP_SIZE),
                    height.div_ceil(WORKGROUP_SIZE),
                    1,
                ];
                (flow.expect("prepare() made every pass"), dispatch)
            })
            .collect()
    }

    /// The `Gutter Fill / Resolve` material, for the WGSL gate.
    #[doc(hidden)]
    pub fn fill_material(&self) -> &MeshBasicNodeMaterial {
        &self.top.as_ref().expect("prepare() ran").fill.material
    }

    fn level_node(&self, index: usize) -> StorageTextureNode {
        storage_texture(&self.levels[index].texture).set_access(StorageAccess::ReadOnly)
    }

    fn push_pass(&self, index: usize, above: &AboveNode) -> ComputeFlow {
        push(above, &storage_texture(&self.levels[index].texture))
    }

    fn pull_pass(&self, index: usize, above: &AboveNode) -> ComputeFlow {
        pull(
            above,
            &self.level_node(index - 1),
            &storage_texture(&self.levels[index].texture),
        )
    }
}

/// The `texel` and `above` arguments of `average()`: the level above, or the
/// map above the top level.
enum AboveNode {
    Level(StorageTextureNode),
    Map(Texture),
}

impl AboveNode {
    fn size(&self) -> NodeRef {
        match self {
            Self::Level(node) => node.size(),
            Self::Map(map) => texture_size(TextureSource::Texture2D(map.clone()), int(0)),
        }
    }

    /// The statements that read a texel, and the texel premultiplied by its
    /// coverage. `readSource()` for the map; a level already stores that.
    fn texel(&self, coord: NodeRef) -> (Vec<NodeRef>, NodeRef) {
        match self {
            Self::Level(node) => (vec![], node.load(coord)),
            Self::Map(map) => {
                let value = to_var(None, texture_load(map, coord));
                let covered = coverage(&value);
                let texel = vec4_join(vec![value.rgb().mul(covered.clone()), covered]);
                (vec![value], texel)
            }
        }
    }
}

/// `value.a.greaterThan( 0 ).select( float( 1 ), float( 0 ) )`.
fn coverage(value: &NodeRef) -> NodeRef {
    value
        .a()
        .greater_than(float(0.0))
        .select(float(1.0), float(0.0))
}

/// `average( texel, above, size, coord )` — the average of the covered texels
/// of the level above that a texel spans, 2x2 or, after an odd size, up to
/// 3x3, with whether any of them is covered in alpha. The statements come
/// first.
fn average(above: &AboveNode, size: &NodeRef, coord: &NodeRef) -> (Vec<NodeRef>, NodeRef) {
    let start = to_var(None, coord.mul(above.size()).div(size.clone()).to_ivec2());
    let end = to_var(
        None,
        coord
            .add(1.0)
            .mul(above.size())
            .div(size.clone())
            .to_ivec2(),
    );
    let sum = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let mut statements = vec![start.clone(), end.clone(), sum.clone()];

    let add = |coord: NodeRef| {
        let (mut statements, texel) = above.texel(coord);
        statements.push(sum.add_assign(texel));
        statements
    };
    let offset = |x: i64, y: i64| start.add(ivec2(int(x), int(y)));

    statements.extend(add(start.clone()));
    statements.extend(add(offset(1, 0)));
    statements.extend(add(offset(0, 1)));
    statements.extend(add(offset(1, 1)));

    // The third texel only spans the last texel of a level after an odd size.
    let extra = [(2, 0), (2, 1), (0, 2), (1, 2), (2, 2)]
        .into_iter()
        .map(|(x, y)| {
            if_then(
                start
                    .x()
                    .add(int(x))
                    .less_than(end.x())
                    .and(start.y().add(int(y)).less_than(end.y())),
                add(offset(x, y)),
            )
        })
        .collect();
    statements.push(if_then(
        above
            .size()
            .x()
            .not_equal(size.x().mul(uint(2)))
            .or(above.size().y().not_equal(size.y().mul(uint(2)))),
        extra,
    ));

    let covered = coverage(&sum);
    let result = vec4_join(vec![
        sum.rgb()
            .div(sum.a().max(COVERAGE_EPSILON))
            .mul(covered.clone()),
        covered,
    ]);
    (statements, result)
}

/// One thread per texel of `target`: `body` for the threads inside it, skipping
/// those of the last workgroups past the edge.
fn level_kernel(
    name: &str,
    size: &NodeRef,
    body: impl FnOnce(&NodeRef) -> Vec<NodeRef>,
) -> ComputeFlow {
    let coord = to_var(None, global_id().xy());
    let mut flow = ComputeFlow::kernel(vec![
        coord.clone(),
        if_then(
            coord
                .x()
                .less_than(size.x())
                .and(coord.y().less_than(size.y())),
            body(&coord),
        ),
    ]);
    flow.workgroup_size = [WORKGROUP_SIZE, WORKGROUP_SIZE, 1];
    flow.name = Some(name.to_string());
    flow
}

/// `push( … )` — a level is the average of the covered texels above it.
fn push(above: &AboveNode, target: &StorageTextureNode) -> ComputeFlow {
    let size = target.size();
    level_kernel("Gutter Fill / Push", &size, |coord| {
        let (mut statements, average) = average(above, &size, coord);
        statements.push(texture_store(target, coord.clone(), average));
        statements
    })
}

/// `pull( … )` — the same average, or where nothing is covered the filled
/// level below, upsampled with filtering.
fn pull(above: &AboveNode, below: &StorageTextureNode, target: &StorageTextureNode) -> ComputeFlow {
    let size = target.size();
    level_kernel("Gutter Fill / Pull", &size, |coord| {
        let (mut statements, average) = average(above, &size, coord);
        let value = to_var(None, average);

        // The bilinear sample of the level below at the centre of the texel.
        let position = to_var(
            None,
            coord
                .to_vec2()
                .add(0.5)
                .mul(below.size().to_vec2().div(size.to_vec2()))
                .sub(0.5),
        );
        let base = to_var(None, position.floor().to_ivec2());
        let f = to_var(None, position.fract());
        let tap = |x: i64, y: i64| {
            below
                .load(
                    base.add(ivec2(int(x), int(y)))
                        .clamp(ivec2(int(0), int(0)), below.size().to_ivec2().sub(1.0)),
                )
                .rgb()
        };
        let sample = mix(
            mix(tap(0, 0), tap(1, 0), f.x()),
            mix(tap(0, 1), tap(1, 1), f.x()),
            f.y(),
        );
        let assign = value.assign(vec4_join(vec![sample, float(0.0)]));

        statements.extend([
            value.clone(),
            if_then(value.a().equal(float(0.0)), vec![position, base, f, assign]),
            texture_store(target, coord.clone(), value),
        ]);
        statements
    })
}

/// `createFillMaterial( source, levels )` — keeps the covered texels of the
/// map and fills the others from the filled first level.
fn fill_material(source: &Texture, first_level: &Texture) -> MeshBasicNodeMaterial {
    let coord = to_const(None, screen_coordinate().to_ivec2());
    let result = to_var(None, texture_load(source, coord.clone()));
    let size = texture_size(TextureSource::Texture2D(source.clone()), int(0));
    let uv = coord.to_vec2().add(0.5).div(size.to_vec2());
    let filled = vec4_join(vec![
        texture_level(first_level, uv, float(0.0)).rgb(),
        float(0.0),
    ]);

    let mut material = MeshBasicNodeMaterial::new();
    material.name = "Gutter Fill / Resolve";
    material.fragment_node = Some(block(
        vec![
            coord,
            result.clone(),
            if_then(
                result.a().less_than_equal(float(0.0)),
                vec![result.assign(filled)],
            ),
        ],
        result,
    ));
    material
}
