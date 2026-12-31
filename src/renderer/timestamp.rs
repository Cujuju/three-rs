//! Pass timestamps, following WebGPUTimestampQueryPool. Only the last frame
//! contributes to a resolve. Queue order permits reusing its indices immediately.

use super::{info::Latest, Renderer};
use std::future::{poll_fn, Future};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::time::Duration;

/// The two independent pass pools in three.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampQuery {
    /// Scene and quad passes, including nested renders.
    Render,
    /// Direct and indirect compute passes.
    Compute,
}

/// The most recently resolved GPU time for one kind of pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timestamp {
    /// Renderer node frame recorded by the passes.
    pub frame: u64,
    /// Increases on each successful resolve, even within the same frame.
    pub sequence: u64,
    /// Sum of the pass durations.
    pub duration: Duration,
    /// Passes beyond the query limit, excluded from the duration.
    pub skipped_passes: u64,
}

impl Timestamp {
    /// The units of three.js' `info.render.timestamp` and `info.compute.timestamp`.
    pub fn milliseconds(self) -> f64 {
        self.duration.as_secs_f64() * 1_000.0
    }
}

pub(super) struct Timestamps {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) requested: bool,
    pools: Option<Box<[Option<Pool>; 2]>>,
    #[cfg(not(target_arch = "wasm32"))]
    poller: Option<std::sync::mpsc::Sender<wgpu::SubmissionIndex>>,
}

impl Timestamps {
    pub(super) fn new(requested: bool, device: &wgpu::Device) -> Self {
        let enabled = requested && device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            requested,
            pools: enabled.then(|| Box::new([None, None])),
            #[cfg(not(target_arch = "wasm32"))]
            poller: None,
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
        self.timestamps.pools.is_some()
    }

    pub(super) fn timestamp_pair(&mut self, kind: TimestampQuery) -> Option<Pair> {
        let pool = self.timestamps.pools.as_mut()?[kind as usize]
            .get_or_insert_with(|| Pool::new(&self.device));
        let frame = self.node_frame.frame_id;
        if pool.frame != frame {
            pool.frame = frame;
            pool.count = 0;
            pool.skipped = 0;
        }
        if pool.count == pool.set.count() {
            pool.skipped += 1;
            return None;
        }
        let start = pool.count;
        pool.count += QUERIES_PER_PASS;
        Some(Pair {
            set: pool.set.clone(),
            start,
        })
    }

    /// Start a readback immediately, without borrowing the renderer across await.
    /// Overlapping callers share a result. Empty or failed reads retain the last
    /// sample (compare [Timestamp::sequence]). Disabled tracking returns None.
    pub fn resolve_timestamps_async(
        &mut self,
        kind: TimestampQuery,
    ) -> impl Future<Output = Option<Timestamp>> + 'static {
        let latest = &mut self.info.timestamps[kind as usize];
        let mut pending = None;
        if let Some(pool) = self
            .timestamps
            .pools
            .as_mut()
            .and_then(|p| p[kind as usize].as_mut())
        {
            if let Some(active) = &pool.pending {
                if active.lock().unwrap().result.is_none() {
                    pending = Some(active.clone());
                }
            }
            if pending.is_none() && pool.count != 0 {
                let state = Arc::new(Mutex::new(Completion::default()));
                let _submission = pool.resolve(&self.device, &self.queue, latest, state.clone());
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let sender = self
                        .timestamps
                        .poller
                        .get_or_insert_with(|| poll_submissions(self.device.clone()));
                    let _ = sender.send(_submission);
                }
                pool.pending = Some(state.clone());
                pending = Some(state);
            }
        }
        let previous = latest.get();
        poll_fn(move |cx| {
            let Some(state) = &pending else {
                return Poll::Ready(previous);
            };
            let mut completion = state.lock().unwrap();
            if let Some(result) = completion.result {
                return Poll::Ready(result);
            }
            if !completion.waiters.iter().any(|w| w.will_wake(cx.waker())) {
                completion.waiters.push(cx.waker().clone());
            }
            Poll::Pending
        })
    }
}

// Browser WebGPU runs map callbacks itself. Native polls run off the render
// thread and drain already submitted work when the renderer drops its sender.
#[cfg(not(target_arch = "wasm32"))]
fn poll_submissions(device: wgpu::Device) -> std::sync::mpsc::Sender<wgpu::SubmissionIndex> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for index in receiver {
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
    });
    sender
}

#[derive(Default)]
struct Completion {
    result: Option<Option<Timestamp>>,
    waiters: Vec<Waker>,
}

// WebGPUBackend.initTimestampQuery allocates 2048 slots per kind.
const QUERIES: u32 = 2048;
const QUERIES_PER_PASS: u32 = 2;

pub(super) struct Pair {
    set: wgpu::QuerySet,
    start: u32,
}

impl Pair {
    pub(super) fn render(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index: Some(self.start + 1),
        }
    }

    pub(super) fn compute(&self) -> wgpu::ComputePassTimestampWrites<'_> {
        wgpu::ComputePassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index: Some(self.start + 1),
        }
    }
}

struct Pool {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    frame: u64,
    count: u32,
    skipped: u64,
    pending: Option<Arc<Mutex<Completion>>>,
}

impl Pool {
    fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as Usage;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("three-rs timestamps"),
                size: u64::from(QUERIES * wgpu::QUERY_SIZE),
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("three-rs timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: QUERIES,
            }),
            resolve: buffer(Usage::QUERY_RESOLVE | Usage::COPY_SRC),
            read: buffer(Usage::COPY_DST | Usage::MAP_READ),
            frame: 0,
            count: 0,
            skipped: 0,
            pending: None,
        }
    }

    fn resolve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        latest: &mut Latest,
        state: Arc<Mutex<Completion>>,
    ) -> wgpu::SubmissionIndex {
        let frame = self.frame;
        let skipped_passes = std::mem::take(&mut self.skipped);
        let count = std::mem::take(&mut self.count);
        let size = u64::from(count * wgpu::QUERY_SIZE);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.set, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, size);
        let submission = queue.submit([encoder.finish()]);
        let period = f64::from(queue.get_timestamp_period());
        let read = self.read.clone();
        let latest = latest.0.get_or_insert_default().clone();
        self.read
            .slice(..size)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                let duration = mapped.ok().and_then(|()| {
                    let ticks = read
                        .slice(..size)
                        .get_mapped_range()
                        .ok()
                        .and_then(|bytes| {
                            let times: Vec<[u64; QUERIES_PER_PASS as usize]> =
                                bytemuck::pod_collect_to_vec(&bytes);
                            times.iter().try_fold(0u64, |total, pair| {
                                total.checked_add(pair[1].checked_sub(pair[0])?)
                            })
                        });
                    read.unmap();
                    let nanoseconds = ticks? as f64 * period;
                    Duration::try_from_secs_f64(nanoseconds / 1e9).ok()
                });
                let result = {
                    let mut last = latest.lock().unwrap();
                    if let Some(duration) = duration {
                        let sequence = last.map_or(1, |sample| sample.sequence + 1);
                        *last = Some(Timestamp {
                            frame,
                            sequence,
                            duration,
                            skipped_passes,
                        });
                    }
                    *last
                };
                let waiters = {
                    let mut completion = state.lock().unwrap();
                    completion.result = Some(result);
                    std::mem::take(&mut completion.waiters)
                };
                for waker in waiters {
                    waker.wake();
                }
            });
        submission
    }
}
