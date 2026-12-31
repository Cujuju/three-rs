use super::{Completion, PassTimestamp, Timestamp, TimestampId};
use crate::renderer::info::Latest;
use std::{sync::Arc, time::Duration};

// A pending map must not keep its own buffer alive after both renderer and
// future are dropped. Browser callbacks and GPU handles stay on one thread.
#[cfg(target_arch = "wasm32")]
use std::rc::Rc as Shared;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as Shared;

// WebGPUBackend.initTimestampQuery allocates 2048 slots per kind.
const QUERIES: u32 = 2048;
const QUERIES_PER_PASS: u32 = 2;

pub(in crate::renderer) struct Pair {
    set: wgpu::QuerySet,
    start: u32,
}

impl Pair {
    pub(in crate::renderer) fn render(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index: Some(self.start + 1),
        }
    }

    pub(in crate::renderer) fn compute(&self) -> wgpu::ComputePassTimestampWrites<'_> {
        wgpu::ComputePassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index: Some(self.start + 1),
        }
    }
}

pub(super) struct Pool {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    pub(super) read: Shared<wgpu::Buffer>,
    ids: Vec<TimestampId>,
    skipped: u64,
    pub(super) pending: Option<Arc<Completion>>,
}

impl Pool {
    pub(super) fn new(device: &wgpu::Device) -> Self {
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
            read: Shared::new(buffer(Usage::COPY_DST | Usage::MAP_READ)),
            ids: Vec::new(),
            skipped: 0,
            pending: None,
        }
    }

    pub(super) fn empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub(super) fn allocate(&mut self, id: TimestampId) -> Pair {
        let capacity = (QUERIES / QUERIES_PER_PASS) as usize;
        let index = if self.ids.len() < capacity {
            self.ids.push(id);
            self.ids.len() - 1
        } else {
            let index = (self.skipped % capacity as u64) as usize;
            self.ids[index] = id;
            self.skipped += 1;
            index
        };
        Pair {
            set: self.set.clone(),
            start: index as u32 * QUERIES_PER_PASS,
        }
    }

    pub(super) fn resolve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        latest: &mut Latest,
        state: Arc<Completion>,
    ) {
        let ids = std::mem::take(&mut self.ids);
        let skipped_passes = std::mem::take(&mut self.skipped);
        let count = ids.len() as u32 * QUERIES_PER_PASS;
        let size = u64::from(count * wgpu::QUERY_SIZE);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.set, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, size);
        queue.submit([encoder.finish()]);
        let period = f64::from(queue.get_timestamp_period());
        let read = Shared::downgrade(&self.read);
        let latest = latest.0.get_or_insert_default().clone();
        self.read
            .slice(..size)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                let result = mapped.ok().and_then(|()| {
                    let read = read.upgrade()?;
                    let passes = read
                        .slice(..size)
                        .get_mapped_range()
                        .ok()
                        .and_then(|bytes| {
                            let times: Vec<[u64; QUERIES_PER_PASS as usize]> =
                                bytemuck::pod_collect_to_vec(&bytes);
                            ids.into_iter()
                                .zip(times)
                                .map(|(id, [start, end])| {
                                    let ns = end.checked_sub(start)? as f64 * period;
                                    Some(PassTimestamp {
                                        id,
                                        duration: Duration::try_from_secs_f64(ns / 1e9).ok()?,
                                    })
                                })
                                .collect::<Option<Vec<_>>>()
                        });
                    read.unmap();
                    let mut passes = passes?;
                    let oldest = (skipped_passes % passes.len() as u64) as usize;
                    passes.rotate_left(oldest);
                    let frame = passes.last()?.id.frame;
                    let duration = passes
                        .iter()
                        .rev()
                        .take_while(|p| p.id.frame == frame)
                        .try_fold(Duration::ZERO, |sum, p| sum.checked_add(p.duration))?;
                    let mut last = latest.lock().unwrap();
                    let sequence = last.as_ref().map_or(1, |sample| sample.sequence + 1);
                    let sample = Timestamp {
                        frame,
                        sequence,
                        duration,
                        skipped_passes,
                        passes: passes.into(),
                    };
                    *last = Some(sample.clone());
                    Some(sample)
                });
                state.finish(result);
            });
    }
}
