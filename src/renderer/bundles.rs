//! Render bundles: `Renderer._bundles`, `_renderBundle()` and
//! `WebGPUBackend.beginBundle()` / `finishBundle()` / `addBundle()`, for the
//! [`BundleGroup`](crate::objects::BundleGroup)s of a scene.
//!
//! A bundle group has a render list of its own per camera and output, walked
//! when the group's version changes and kept otherwise. Its draws are recorded
//! into a `wgpu::RenderBundle`, which the pass executes after its other draws.
//!
//! Three replays the bundle of an unchanged group without looking at its draws
//! again, unless one needs a refresh. The port resolves each of them on every
//! render, as it does the draws outside a bundle, and records the bundle again
//! when one comes out different. So a new program or a grown buffer below a
//! static group is picked up without `set_needs_update()`, and what a bundle
//! saves is the walk, the culling, the sort, the uploads and the encoding. The
//! draws share one render group per program, so a camera that moves is one
//! upload and not one per draw.

use std::ops::Range;

use wgpu::util::RenderEncoder;

use super::render_list::{project_bundle, BundleItem, BundleList, ProjectCamera, RenderList};
use super::{hash_of, Draw, PassTarget, Renderer};

/// `backend.get( renderBundle )`, with the list `_renderLists.get(
/// bundleGroup, camera )` keeps.
pub(super) struct RenderBundleData {
    version: u32,
    list: BundleList,
    recorded: Option<Recorded>,
    pub last_used: u64,
}

/// `renderBundleData.bundleGPU`, and what is in it.
struct Recorded {
    draws: Vec<Draw>,
    /// Each draw's index buffer: a [`Draw`] names its geometry, whose buffers
    /// can be replaced.
    indices: Vec<Option<wgpu::Buffer>>,
    gpu: wgpu::RenderBundle,
}

/// The draws of a pass that a bundle stands for.
pub(super) struct BundleRun {
    pub draws: Range<usize>,
    pub gpu: wgpu::RenderBundle,
}

impl Renderer {
    /// Fills in the list of every bundle `list` has: walked for a group that
    /// is new or has a new version, kept from the last walk otherwise.
    /// `context` is the camera and the output of this render.
    ///
    /// The kept items are the last walk's, but for their world matrices. A
    /// bundle under a `ClippingGroup` is walked every time, because the port
    /// projects the planes into view space during the walk.
    pub(super) fn resolve_bundles(
        &mut self,
        list: &mut RenderList,
        camera: &ProjectCamera,
        context: u64,
    ) {
        for bundle in &mut list.bundles {
            let (id, version, is_static) = {
                let object = bundle.group.borrow();
                let group = object
                    .payload
                    .bundle_group()
                    .expect("three-rs: the walk only pushes bundle groups");
                (object.id, group.version(), object.is_static)
            };
            let key = hash_of(&(id, context));
            let frame = self.node_frame.frame_id;

            let kept = self
                .render_bundles
                .get_mut(&key)
                .filter(|data| data.version == version);
            let recorded = kept.is_none();
            bundle.list = match kept {
                Some(data) => {
                    data.last_used = frame;
                    let clipped = data.list.items_mut().any(|item| item.clipping.is_some());
                    if clipped || bundle.clipping.is_some() {
                        project_bundle(bundle, camera, self.sort_objects)
                    } else {
                        let mut list = data.list.clone();
                        for item in list.items_mut() {
                            item.matrix_world = item.node.borrow().matrix_world;
                        }
                        list
                    }
                }
                None => {
                    let list = project_bundle(bundle, camera, self.sort_objects);
                    self.render_bundles.insert(
                        key,
                        RenderBundleData {
                            version,
                            list: list.clone(),
                            recorded: None,
                            last_used: frame,
                        },
                    );
                    list
                }
            };
            for item in bundle.list.items_mut() {
                item.bundle = Some(BundleItem {
                    key,
                    version,
                    is_static,
                    recorded,
                });
            }
        }
    }

    /// The bundle of each run of bundled draws, recorded here unless the last
    /// one was recorded from the same draws.
    ///
    /// Three kinds of draw cannot go in a bundle and leave their run to be
    /// drawn one by one: an `ArrayCamera`'s, which set a viewport, one with a
    /// stencil reference and one with a blend constant. A bundle encoder has
    /// none of these commands; three skips the last there and calls the others.
    pub(super) fn record_bundles(&mut self, draws: &[Draw], target: &PassTarget) -> Vec<BundleRun> {
        let mut runs = Vec::new();
        let mut start = 0;
        while start < draws.len() {
            let key = draws[start].bundle;
            let len = draws[start..]
                .iter()
                .take_while(|draw| draw.bundle == key)
                .count();
            let range = start..start + len;
            start += len;
            let Some(key) = key else { continue };

            let bundled = &draws[range.clone()];
            let recordable = bundled.iter().all(|draw| {
                draw.sub_cameras.is_none()
                    && draw.stencil_ref.is_none()
                    && draw.blend_constant.is_none()
            });
            if !recordable {
                bundled.iter().for_each(|draw| self.count_draw(draw));
                continue;
            }

            let indices: Vec<_> = bundled
                .iter()
                .map(|draw| {
                    self.geometries[&draw.geometry_id]
                        .gpu
                        .draw_index(draw.wireframe)
                        .map(|(buffer, _, _)| buffer.clone())
                })
                .collect();
            let kept = self
                .render_bundles
                .get(&key)
                .and_then(|data| data.recorded.as_ref())
                .filter(|recorded| recorded.draws == bundled && recorded.indices == indices)
                .map(|recorded| recorded.gpu.clone());
            let gpu = match kept {
                Some(gpu) => gpu,
                None => {
                    let gpu = self.record_bundle(bundled, target);
                    // `info.update()` is in `WebGPUBackend._draw()`, which an
                    // executed bundle does not go through.
                    bundled.iter().for_each(|draw| self.count_draw(draw));
                    if let Some(data) = self.render_bundles.get_mut(&key) {
                        data.recorded = Some(Recorded {
                            draws: bundled.to_vec(),
                            indices,
                            gpu: gpu.clone(),
                        });
                    }
                    gpu
                }
            };
            runs.push(BundleRun { draws: range, gpu });
        }
        runs
    }

    /// `WebGPUBackend.beginBundle()`, the draws, and `finishBundle()`.
    fn record_bundle(&self, draws: &[Draw], target: &PassTarget) -> wgpu::RenderBundle {
        let color_formats: Vec<_> = target
            .color
            .iter()
            .map(|_| target.color_format)
            .chain(target.extra_color_targets.iter().map(|(format, _)| *format))
            .map(Some)
            .collect();
        let mut encoder =
            self.device
                .create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("three-rs renderBundle"),
                    color_formats: &color_formats,
                    depth_stencil: target.depth_format.map(|format| {
                        wgpu::RenderBundleDepthStencil {
                            format,
                            depth_read_only: false,
                            // As the pass has it, which gives `stencil_ops`
                            // only to a stencil aspect: a browser refuses a
                            // bundle that differs, and wgpu-core works it
                            // out from the format.
                            stencil_read_only: !format.has_stencil_aspect(),
                        }
                    }),
                    sample_count: target.sample_count,
                    multiview: None,
                });
        for draw in draws {
            self.set_draw(&mut encoder, draw);
            self.issue_draw(&mut encoder, draw);
        }
        encoder.finish(&wgpu::RenderBundleDescriptor {
            label: Some("three-rs renderBundle"),
        })
    }

    /// The pipeline, the bind groups and the vertex buffers of `draw`, on a
    /// pass or a bundle.
    pub(super) fn set_draw<'a>(&'a self, pass: &mut impl RenderEncoder<'a>, draw: &'a Draw) {
        pass.set_pipeline(
            self.pipelines
                .get(&draw.pipeline)
                .expect("three-rs: the draw's pipeline is in the cache"),
        );
        for (index, group) in draw.bind_groups.iter().enumerate() {
            pass.set_bind_group(index as u32, Some(group), &[]);
        }
        for (slot, buffer) in draw.vertex_buffers.iter().enumerate() {
            pass.set_vertex_buffer(slot as u32, Some(buffer.slice(..)));
        }
    }

    /// `info.render`: one call, and the primitives it draws: the indices when
    /// the geometry is indexed, the vertices when it is not.
    ///
    /// `WebGPUBackend._draw()` calls `info.update()` itself, so an
    /// `ArrayCamera` draw counts once per sub-camera.
    pub(super) fn count_draw(&mut self, draw: &Draw) {
        let topology = draw.pipeline.state.topology;
        for _ in 0..draw.sub_cameras.as_ref().map_or(1, Vec::len) {
            match &draw.sub_draws {
                // `info.update( object, counts[ i ], instanceCount )` per
                // merged draw.
                Some(sub_draws) => {
                    for sub in sub_draws {
                        self.info
                            .record_draw(topology, sub.index_count, sub.instance_count);
                    }
                }
                // In the direct branch only: the counts of an indirect draw
                // are in a buffer the CPU has not read.
                None if draw.indirect.is_none() => {
                    self.info
                        .record_draw(topology, draw.elements, draw.instance_count);
                }
                None => {}
            }
        }
    }
}
