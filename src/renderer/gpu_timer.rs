//! `GPUTimer` (three.js/src/renderers/common/GPUTimer.js) and the query pool
//! behind it (`TimestampQueryPool.js`, `WebGPUTimestampQueryPool.js`): the GPU
//! time of the passes recorded while a timer runs.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use super::Renderer;

/// `maxQueries` of `WebGPUTimestampQueryPool`, the most WebGPU allows in a set.
const MAX_QUERIES: u32 = wgpu::QUERY_SET_MAX_QUERIES;
/// A pass's beginning and its end.
const QUERIES_PER_PASS: u32 = 2;

/// Measures the GPU time of the render and compute passes the renderer issues
/// between [`begin`](Self::begin) and [`end`](Self::end), from the start of the
/// first to the end of the last. Timers can overlap.
///
/// ```no_run
/// # use three_rs::{GpuTimer, PerspectiveCamera, Renderer, Scene};
/// # fn frame(renderer: &mut Renderer, scene: &Scene, camera: &mut PerspectiveCamera) {
/// let timer = GpuTimer::begin(renderer);
/// renderer.render(scene, camera);
/// let timing = timer.end();
/// if let Some(time) = renderer.read_gpu_timing(&timing) {
///     println!("{} ms", time.delta);
/// }
/// # }
/// ```
///
/// Three's constructor and `begin()` are one call here and `end()` takes the
/// timer, so the two states it throws in cannot be reached. A timer dropped
/// without `end()` stops timing.
#[derive(Debug)]
#[must_use = "a timer stops when it is dropped"]
pub struct GpuTimer(Option<Arc<Measurement>>);

impl GpuTimer {
    /// `timer.begin()`. Without `Features::TIMESTAMP_QUERY` on the device,
    /// which a renderer that makes its own asks for, nothing is measured and
    /// the result is `None`.
    pub fn begin(renderer: &mut Renderer) -> Self {
        let device = &renderer.device;
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return Self(None);
        }
        let pool = renderer.timestamps.get_mut();
        let pool = pool.get_or_insert_with(|| Pool::new(device, &renderer.queue));
        let measurement = Arc::new(Measurement {
            state: Mutex::default(),
            period: pool.period,
        });
        pool.running.push(measurement.clone());
        Self(Some(measurement))
    }

    /// `timer.end()`: the result, once the GPU has one.
    pub fn end(self) -> GpuTiming {
        // Dropping the timer is what ends it.
        GpuTiming(self.0.clone())
    }
}

impl Drop for GpuTimer {
    fn drop(&mut self) {
        if let Some(measurement) = &self.0 {
            measurement.lock().ended = true;
        }
    }
}

/// The promise `timer.end()` returns: a future, which [`get`](Self::get) asks
/// without waiting.
///
/// As in three.js, the queries are read back by the renders that follow, so
/// it is settled a few frames later in an application that goes on rendering,
/// and never in one that stops to wait for it.
/// [`Renderer::read_gpu_timing`] is for that.
#[derive(Clone, Debug)]
pub struct GpuTiming(Option<Arc<Measurement>>);

/// What a [`GpuTimer`] measured, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuTime {
    /// When the first pass started, or `None` if there was none. Comparable
    /// only with other times of the same device.
    pub start: Option<f64>,
    /// When the last pass ended, or `None` if there was none.
    pub end: Option<f64>,
    /// The time between the two, 0 without any pass.
    pub delta: f64,
}

impl GpuTiming {
    /// The result if it is there: `Ready(None)` if it never will be, because
    /// the device has no timestamp queries or was lost.
    pub fn get(&self) -> Poll<Option<GpuTime>> {
        match &self.0 {
            Some(measurement) => measurement.result(&measurement.lock()),
            None => Poll::Ready(None),
        }
    }
}

impl Future for GpuTiming {
    type Output = Option<GpuTime>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Some(measurement) = &self.0 else {
            return Poll::Ready(None);
        };
        let mut state = measurement.lock();
        let result = measurement.result(&state);
        if result.is_pending() && !state.wakers.iter().any(|w| w.will_wake(cx.waker())) {
            state.wakers.push(cx.waker().clone());
        }
        result
    }
}

/// The timer object of `TimestampQueryPool.beginTimer()`.
#[derive(Debug)]
struct Measurement {
    state: Mutex<State>,
    /// Nanoseconds in a tick of the device's clock.
    period: f64,
}

#[derive(Debug, Default)]
struct State {
    /// Passes whose queries have not been read back.
    pending: usize,
    ended: bool,
    lost: bool,
    /// The earliest beginning and the latest end read back, in ticks.
    span: Option<(u64, u64)>,
    wakers: Vec<Waker>,
}

impl Measurement {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn result(&self, state: &State) -> Poll<Option<GpuTime>> {
        if state.lost {
            return Poll::Ready(None);
        }
        if !state.ended || state.pending > 0 {
            return Poll::Pending;
        }
        let milliseconds = |ticks: u64| ticks as f64 * self.period / 1e6;
        Poll::Ready(Some(GpuTime {
            start: state.span.map(|(start, _)| milliseconds(start)),
            end: state.span.map(|(_, end)| milliseconds(end)),
            delta: state
                .span
                .map_or(0.0, |(start, end)| milliseconds(end.saturating_sub(start))),
        }))
    }

    /// One pass's queries are read back, or lost.
    fn release(&self, times: Option<[u64; 2]>) {
        let wakers = {
            let mut state = self.lock();
            state.pending -= 1;
            match times {
                Some([begin, end]) => {
                    let (first, last) = state.span.unwrap_or((begin, end));
                    state.span = Some((first.min(begin), last.max(end)));
                }
                None => state.lost = true,
            }
            match self.result(&state) {
                Poll::Ready(_) => std::mem::take(&mut state.wakers),
                Poll::Pending => Vec::new(),
            }
        };
        wakers.into_iter().for_each(Waker::wake);
    }
}

/// `queryTimers`: for each pass of a query set, in order, the timers that were
/// running. Those it still holds when it is dropped are lost.
#[derive(Default)]
struct Passes(Vec<Vec<Arc<Measurement>>>);

impl Passes {
    fn query_count(&self) -> u32 {
        self.0.len() as u32 * QUERIES_PER_PASS
    }

    fn release(&mut self, times: &[[u64; 2]]) {
        for (timers, times) in self.0.drain(..).zip(times) {
            timers.iter().for_each(|timer| timer.release(Some(*times)));
        }
    }
}

impl Drop for Passes {
    fn drop(&mut self) {
        self.0
            .iter()
            .flatten()
            .for_each(|timer| timer.release(None));
    }
}

/// A query set and the passes that write to it.
struct Queries {
    set: wgpu::QuerySet,
    passes: Passes,
}

/// `WebGPUTimestampQueryPool`, made by the first timer.
///
/// Three resolves a set right after the passes that write to it, and goes on
/// using it. wgpu does not order the two on Metal: the resolve can run before
/// an earlier pass has written its timestamps, and returns what the set held
/// before. So a set is resolved here once its passes are known to be done, and
/// is free again only when it has been read.
pub(super) struct Pool {
    running: Vec<Arc<Measurement>>,
    current: Queries,
    /// Sets with no room left, waiting for their turn.
    full: VecDeque<Queries>,
    /// The set to read next, and whether the GPU is done with its passes.
    finishing: Option<(Queries, Arc<AtomicBool>)>,
    /// The set whose resolve is under way, or was last.
    resolving: Option<wgpu::QuerySet>,
    free: Vec<wgpu::QuerySet>,
    resolve: wgpu::Buffer,
    /// Mapped while `reading`. The map's callback holds it weakly: otherwise
    /// the buffer would hold itself, and outlive a renderer dropped meanwhile.
    result: Arc<wgpu::Buffer>,
    reading: Arc<AtomicBool>,
    period: f64,
}

impl Pool {
    // `Arc`, as a native map's callback is `Send`. A browser's is not.
    #[cfg_attr(target_arch = "wasm32", allow(clippy::arc_with_non_send_sync))]
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        use wgpu::BufferUsages as Usage;
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(MAX_QUERIES * wgpu::QUERY_SIZE),
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            running: Vec::new(),
            current: Queries {
                set: query_set(device),
                passes: Passes::default(),
            },
            full: VecDeque::new(),
            finishing: None,
            resolving: None,
            free: Vec::new(),
            resolve: buffer(
                "three-rs timer resolve",
                Usage::QUERY_RESOLVE | Usage::COPY_SRC,
            ),
            result: Arc::new(buffer(
                "three-rs timer result",
                Usage::COPY_DST | Usage::MAP_READ,
            )),
            reading: Arc::default(),
            period: f64::from(queue.get_timestamp_period()),
        }
    }

    /// `allocateQueries()`: where the next pass writes its two timestamps, or
    /// `None` while no timer is running.
    fn allocate(&mut self, device: &wgpu::Device) -> Option<PassQueries> {
        self.running.retain(|timer| !timer.lock().ended);
        if self.running.is_empty() {
            return None;
        }
        if self.current.passes.query_count() == MAX_QUERIES {
            let full = self.take_current(device);
            self.full.push_back(full);
        }
        let start = self.current.passes.query_count();
        for timer in &self.running {
            timer.lock().pending += 1;
        }
        self.current.passes.0.push(self.running.clone());
        Some(PassQueries {
            set: self.current.set.clone(),
            start,
        })
    }

    /// The queries so far; the next pass begins another set.
    fn take_current(&mut self, device: &wgpu::Device) -> Queries {
        let set = self.free.pop().unwrap_or_else(|| query_set(device));
        let passes = Passes::default();
        std::mem::replace(&mut self.current, Queries { set, passes })
    }

    /// Whether the device has a callback to run before the next
    /// [`read_back`](Self::read_back) can do anything.
    fn is_waiting(&self) -> bool {
        self.finishing.is_some() || self.reading.load(Ordering::Acquire)
    }

    /// `resolveQueries()`: takes the oldest queries a step further, to be read
    /// once their passes are done. `false` if there are none.
    fn read_back(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if self.reading.load(Ordering::Acquire) {
            return true;
        }
        self.free.extend(self.resolving.take());

        let (queries, done) = match self.finishing.take() {
            Some(finishing) => finishing,
            None => {
                let queries = match self.full.pop_front() {
                    Some(queries) => queries,
                    None if self.current.passes.0.is_empty() => return false,
                    None => self.take_current(device),
                };
                let done = Arc::new(AtomicBool::new(false));
                let signal = done.clone();
                queue.on_submitted_work_done(move || signal.store(true, Ordering::Release));
                (queries, done)
            }
        };
        if !done.load(Ordering::Acquire) {
            self.finishing = Some((queries, done));
            return true;
        }
        let Queries { set, mut passes } = queries;
        let count = passes.query_count();

        let size = u64::from(count * wgpu::QUERY_SIZE);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("three-rs timer readback"),
        });
        encoder.resolve_query_set(&set, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.result, 0, size);
        queue.submit(Some(encoder.finish()));
        self.resolving = Some(set);

        self.reading.store(true, Ordering::Release);
        let reading = self.reading.clone();
        let result = Arc::downgrade(&self.result);
        self.result
            .slice(..size)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                // `passes` counts as lost if it is dropped on the way.
                if let (Ok(()), Some(result)) = (mapped, result.upgrade()) {
                    let times = result
                        .slice(..size)
                        .get_mapped_range()
                        .map(|bytes| bytemuck::pod_collect_to_vec::<u8, [u64; 2]>(&bytes));
                    result.unmap();
                    if let Ok(times) = times {
                        passes.release(&times);
                    }
                }
                reading.store(false, Ordering::Release);
            });
        true
    }
}

fn query_set(device: &wgpu::Device) -> wgpu::QuerySet {
    device.create_query_set(&wgpu::QuerySetDescriptor {
        label: Some("three-rs timer"),
        ty: wgpu::QueryType::Timestamp,
        count: MAX_QUERIES,
    })
}

/// `initTimestampQuery()`'s `timestampWrites`, for either kind of pass.
pub(super) struct PassQueries {
    set: wgpu::QuerySet,
    start: u32,
}

impl PassQueries {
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

impl Renderer {
    /// The result of a [`GpuTimer`] this renderer ran, waiting for the GPU to
    /// have it. `None` as for [`GpuTiming::get`].
    ///
    /// Native only, as a browser cannot wait: there, await the [`GpuTiming`]
    /// while the page goes on rendering.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_gpu_timing(&mut self, timing: &GpuTiming) -> Option<GpuTime> {
        loop {
            if let Poll::Ready(time) = timing.get() {
                return time;
            }
            let pool = self.timestamps.get_mut().as_mut()?;
            // With nothing to read, the timer is another renderer's.
            if !pool.read_back(&self.device, &self.queue) {
                return None;
            }
            self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        }
    }

    /// `Backend.resolveTimestamps()`, once a frame.
    pub(super) fn resolve_timestamps(&mut self) {
        let Some(pool) = self.timestamps.get_mut() else {
            return;
        };
        if pool.is_waiting() {
            // As in `poll_occlusion()`: this only runs callbacks.
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        pool.read_back(&self.device, &self.queue);
    }

    /// `WebGPUBackend.initTimestampQuery()`.
    ///
    /// Three times a pass that `copyFramebufferToTexture()` splits with one
    /// pair of queries. Here each part has its own, which comes to the same
    /// span.
    pub(super) fn pass_queries(&self) -> Option<PassQueries> {
        let mut pool = self.timestamps.borrow_mut();
        pool.as_mut()?.allocate(&self.device)
    }
}
