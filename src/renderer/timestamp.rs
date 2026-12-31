//! WebGPUTimestampQueryPool. The host supplies display ticks independently of
//! NodeFrame's render clock. Queue order permits reuse immediately after submit.

mod completion;
mod pool;

use super::Renderer;
use completion::{Completion, Driver};
pub(super) use pool::Pair;
use pool::Pool;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

/// The two independent pass pools in three.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampQuery {
    /// Scene and quad passes, including nested renders.
    Render,
    /// Direct and indirect compute passes.
    Compute,
}

/// Identity of a timed call. Render contexts use the scene or quad material
/// and destination texture (None for screen). Compute uses the flow key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TimestampContext {
    /// Scene object ID and destination texture ID.
    Scene(u32, Option<usize>),
    /// Quad material ID and destination texture ID.
    Quad(usize, Option<usize>),
    /// Compute flow cache key.
    Compute(u64),
    /// Clear destination texture ID.
    Clear(Option<usize>),
    /// Light ID and optional point-light cube face.
    Shadow(u32, Option<usize>),
    /// Light ID and blur direction.
    VsmVertical(u32),
    /// Horizontal variance shadow map blur for a light.
    VsmHorizontal(u32),
    /// Canvas output transform.
    Output,
    /// Viewer surface blit, reported separately from the render total.
    Present,
}

/// Typed counterpart of the backend timestamp UID. A call may encode several passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimestampId {
    /// Display tick assigned by [Renderer::begin_timestamp_frame].
    pub frame: u64,
    /// One-based call number within this display tick and query kind.
    pub call: u64,
    /// Source and destination for pass labeling.
    pub context: TimestampContext,
    /// Zero-based physical pass within the call.
    pub pass: u64,
}

/// GPU duration of one physical pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassTimestamp {
    /// Unique within a renderer and query kind.
    pub id: TimestampId,
    /// Time between the beginning and end of the pass.
    pub duration: Duration,
}

/// The last frame's total and individual timings across the resolved batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timestamp {
    /// Display tick assigned by [Renderer::begin_timestamp_frame].
    pub frame: u64,
    /// Increases on each successful resolve, even within the same frame.
    pub sequence: u64,
    /// Last non-presentation frame's render or compute time, excluding presentation and mip generation.
    /// A presentation-only batch reports its last frame with zero duration.
    /// Without [Renderer::begin_timestamp_frame] this totals all frames since the last resolve.
    pub duration: Duration,
    /// Number of oldest passes evicted from this batch when the pool filled.
    pub skipped_passes: u64,
    /// Reversed or unrepresentable timestamp pairs omitted from this batch.
    pub invalid_passes: usize,
    /// All valid retained passes in submission order, including presentation.
    pub passes: Arc<[PassTimestamp]>,
}

impl Timestamp {
    /// Last measured frame total in three.js timestamp units.
    pub fn milliseconds(&self) -> f64 {
        self.duration.as_secs_f64() * 1_000.0
    }

    /// Distinct measured frames in order, as in getTimestampFrames().
    pub fn frames(&self) -> impl Iterator<Item = u64> + '_ {
        self.passes
            .chunk_by(|a, b| a.id.frame == b.id.frame)
            .map(|group| group[0].id.frame)
    }

    /// getTimestamp(uid) for one pass in this batch.
    pub fn get_timestamp(&self, id: TimestampId) -> Option<Duration> {
        self.passes
            .iter()
            .find(|pass| pass.id == id)
            .map(|pass| pass.duration)
    }
}

#[derive(Default)]
struct Tracking {
    pools: [Option<Pool>; 2],
    driver: Driver,
    frame: u64,
    calls: [u64; 2],
    render: Option<TimestampId>,
}

pub(super) struct Timestamps {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) requested: bool,
    active: Option<Box<Tracking>>,
}

impl Timestamps {
    pub(super) fn new(requested: bool, device: &wgpu::Device) -> Self {
        let enabled = requested && device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            requested,
            active: enabled.then(Box::default),
        }
    }

    pub(super) fn restore(&mut self, previous: Option<TimestampId>) {
        if let Some(active) = &mut self.active {
            active.render = previous;
        }
    }
}

impl Renderer {
    /// Whether the device exposes a named WebGPU feature, e.g. `timestamp-query`.
    pub fn has_feature(&self, name: &str) -> bool {
        name.parse::<wgpu::Features>()
            .is_ok_and(|feature| self.features().contains(feature))
    }

    /// True when tracking was requested and the device supports it.
    pub fn track_timestamp(&self) -> bool {
        self.timestamps
            .active
            .as_ref()
            .is_some_and(|t| !t.driver.failed())
    }

    /// Call once before the first compute or render of each display tick.
    /// Returns the new timing frame. Without markers all passes belong to frame
    /// zero and each resolve totals the work since the preceding resolve.
    pub fn begin_timestamp_frame(&mut self) -> u64 {
        let Some(t) = &mut self.timestamps.active else {
            return 0;
        };
        t.frame += 1;
        t.calls = [0; 2];
        t.frame
    }

    /// Number of calls begun in the current timing frame, for labeling passes.
    pub fn timestamp_frame_calls(&self, kind: TimestampQuery) -> u64 {
        self.timestamps
            .active
            .as_ref()
            .map_or(0, |t| t.calls[kind as usize])
    }

    pub(super) fn begin_timed_render(
        &mut self,
        context: impl FnOnce(Option<usize>) -> TimestampContext,
    ) -> Option<TimestampId> {
        let t = self.timestamps.active.as_mut()?;
        let target = self.render_target.as_ref().map(|r| r.texture().id());
        let calls = &mut t.calls[TimestampQuery::Render as usize];
        *calls += 1;
        t.render.replace(TimestampId {
            frame: t.frame,
            call: *calls,
            context: context(target),
            pass: 0,
        })
    }

    pub(super) fn reserve_compute(&mut self, key: u64) -> Option<TimestampId> {
        let t = self.timestamps.active.as_mut()?;
        let calls = &mut t.calls[TimestampQuery::Compute as usize];
        *calls += 1;
        Some(TimestampId {
            frame: t.frame,
            call: *calls,
            context: TimestampContext::Compute(key),
            pass: 0,
        })
    }

    pub(super) fn timestamp_pair(&mut self, compute: Option<TimestampId>) -> Option<Pair> {
        let t = self.timestamps.active.as_mut()?;
        if t.driver.failed() {
            return None;
        }
        let (kind, id) = if let Some(id) = compute {
            (TimestampQuery::Compute, id)
        } else {
            let current = t.render.as_mut()?;
            let id = *current;
            current.pass += 1;
            (TimestampQuery::Render, id)
        };
        Some(
            t.pools[kind as usize]
                .get_or_insert_with(|| {
                    #[cfg(not(target_arch = "wasm32"))]
                    t.driver.prepare(&self.device);
                    Pool::new(&self.device)
                })
                .allocate(id),
        )
    }

    /// Start a detached readback. Overlapping callers share a result. Empty
    /// batches retain the last sample (compare sequence). Disabled tracking,
    /// device loss or readback failure returns None.
    pub fn resolve_timestamps_async(
        &mut self,
        kind: TimestampQuery,
    ) -> impl Future<Output = Option<Timestamp>> + 'static {
        let latest = &mut self.info.timestamps[kind as usize];
        let pending = self.timestamps.active.as_mut().and_then(|t| {
            if t.driver.failed() {
                return None;
            }
            let pool = t.pools[kind as usize].as_mut()?;
            if let Some(active) = pool.pending.as_ref().filter(|p| !p.done()) {
                return Some((active.clone(), t.driver.clone(), pool.read.clone()));
            }
            if pool.empty() {
                return None;
            }
            let state = Arc::new(Completion::default());
            if !t.driver.start(kind, &state) {
                return None;
            }
            pool.resolve(&self.device, &self.queue, latest, state.clone());
            pool.pending = Some(state.clone());
            Some((state, t.driver.clone(), pool.read.clone()))
        });
        let previous = self
            .track_timestamp()
            .then(|| self.info.timestamp(kind))
            .flatten();
        let queue = pending.as_ref().map(|_| self.queue.clone());
        async move {
            match (pending, queue) {
                (Some((state, driver, _read)), Some(queue)) => state.wait(driver, queue).await,
                _ => previous,
            }
        }
    }
}
