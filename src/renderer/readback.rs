//! `Renderer.getArrayBufferAsync()` and `ReadbackBuffer`
//! (`src/renderers/common/ReadbackBuffer.js`): a storage buffer's bytes back
//! on the CPU, through a temporary staging buffer or one the caller keeps.

use std::ops::Deref;
use std::rc::{Rc, Weak};

use super::Renderer;
use crate::core::{IndirectStorageBufferAttribute, StorageBufferAttribute};
use crate::error::Error;
use crate::nodes::node::BufferNode;
use crate::nodes::tsl::{StorageArray, StructArray};

/// WebGPU's `copyBufferToBuffer()` / `mapAsync()` granularity, which three
/// checks `offset` and `count` against.
const COPY_ALIGNMENT: u64 = wgpu::COPY_BUFFER_ALIGNMENT;

/// Where a [`ReadbackBuffer`] is between two reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Free to be read into.
    Released,
    /// A map was asked for and has not come back.
    Pending,
    /// Mapped, holding this many bytes.
    Mapped(u64),
}

/// `new ReadbackBuffer( maxByteLength )` — a staging buffer that is allocated
/// once and reused by every [`Renderer::read_buffer_into`] it is handed to.
///
/// After a read, [`buffer`](Self::buffer) is the mapped memory itself, with no
/// copy. [`release`](Self::release) unmaps it; until then it cannot be read
/// into again. Dropping it is `readbackBuffer.dispose()`.
#[derive(Debug)]
pub struct ReadbackBuffer {
    /// `readbackBuffer.name`, which labels the GPU buffer.
    pub name: String,
    max_byte_length: u64,
    gpu: Option<Staging>,
    state: State,
    /// What the renderer's `info.memory` counts by: gone when this is.
    alive: Rc<()>,
}

#[derive(Debug)]
struct Staging {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
}

impl ReadbackBuffer {
    /// A readback buffer for reads of up to `max_byte_length` bytes, which
    /// must be a multiple of 4. Nothing is allocated before the first read.
    pub fn new(max_byte_length: u64) -> Self {
        assert!(
            max_byte_length > 0 && max_byte_length.is_multiple_of(COPY_ALIGNMENT),
            "three-rs: a ReadbackBuffer's size is a non-zero multiple of 4, not {max_byte_length}"
        );
        Self {
            name: String::new(),
            max_byte_length,
            gpu: None,
            state: State::Released,
            alive: Rc::new(()),
        }
    }

    /// `readbackBuffer.maxByteLength`.
    pub fn max_byte_length(&self) -> u64 {
        self.max_byte_length
    }

    /// `readbackBuffer.buffer` — the bytes of the last read, or `None` once
    /// released.
    pub fn buffer(&self) -> Option<ReadbackView<'_>> {
        let (State::Mapped(length), Some(staging)) = (self.state, &self.gpu) else {
            return None;
        };
        let view = staging
            .buffer
            .slice(..length)
            .get_mapped_range()
            .expect("three-rs: a Mapped readback buffer is mapped");
        Some(ReadbackView {
            view,
            _borrow: std::marker::PhantomData,
        })
    }

    /// `readbackBuffer.release()` — unmap the memory so that the buffer can be
    /// read into again.
    pub fn release(&mut self) {
        if self.state != State::Released {
            if let Some(staging) = &self.gpu {
                staging.buffer.unmap();
            }
            self.state = State::Released;
        }
    }

    /// `readbackBuffer.dispose()` — what dropping it does.
    pub fn dispose(self) {}

    /// The staging buffer on `device`, made on the first read there.
    fn staging(&mut self, device: &wgpu::Device) -> wgpu::Buffer {
        if let Some(staging) = self.gpu.as_ref().filter(|s| s.device == *device) {
            return staging.buffer.clone();
        }
        let label = format!("{}_readback", self.name);
        let buffer = create_staging(device, &label, self.max_byte_length);
        self.gpu = Some(Staging {
            device: device.clone(),
            buffer: buffer.clone(),
        });
        buffer
    }
}

/// The mapped bytes of a [`ReadbackBuffer`]. It borrows the buffer, so the
/// memory cannot be released under it.
#[derive(Debug)]
pub struct ReadbackView<'a> {
    view: wgpu::BufferView,
    _borrow: std::marker::PhantomData<&'a ReadbackBuffer>,
}

impl Deref for ReadbackView<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.view
    }
}

/// What `getArrayBufferAsync( attribute )` accepts, made from a reference to
/// any of them: a `StorageBufferAttribute`, an
/// `IndirectStorageBufferAttribute`, or the `instancedArray()` or
/// `attributeArray()` of numbers or of structs.
#[derive(Clone, Copy, Debug)]
pub struct ReadbackSource<'a>(Source<'a>);

#[derive(Clone, Copy, Debug)]
enum Source<'a> {
    Storage(&'a StorageBufferAttribute),
    Indirect(&'a IndirectStorageBufferAttribute),
    Node(&'a BufferNode),
}

impl<'a> From<&'a StorageBufferAttribute> for ReadbackSource<'a> {
    fn from(attribute: &'a StorageBufferAttribute) -> Self {
        Self(Source::Storage(attribute))
    }
}

impl<'a> From<&'a IndirectStorageBufferAttribute> for ReadbackSource<'a> {
    fn from(attribute: &'a IndirectStorageBufferAttribute) -> Self {
        Self(Source::Indirect(attribute))
    }
}

impl<'a> From<&'a StorageArray> for ReadbackSource<'a> {
    fn from(array: &'a StorageArray) -> Self {
        Self(Source::Node(array.buffer_node()))
    }
}

impl<'a> From<&'a StructArray> for ReadbackSource<'a> {
    fn from(array: &'a StructArray) -> Self {
        Self(Source::Node(array.buffer_node()))
    }
}

/// The [`ReadbackBuffer`]s a renderer has read into, for `info.memory`.
#[derive(Default)]
pub(super) struct ReadbackTally(Vec<(Weak<()>, u64)>);

impl ReadbackTally {
    fn insert(&mut self, target: &ReadbackBuffer) {
        let known = |(alive, _): &(Weak<()>, u64)| alive.as_ptr() == Rc::as_ptr(&target.alive);
        if !self.0.iter().any(known) {
            self.0
                .push((Rc::downgrade(&target.alive), target.max_byte_length));
        }
    }

    /// Forget the dropped ones; the count and byte size of the rest.
    fn sweep(&mut self) -> (usize, u64) {
        self.0.retain(|(alive, _)| alive.strong_count() > 0);
        (self.0.len(), self.0.iter().map(|(_, size)| size).sum())
    }
}

fn create_staging(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

fn readback_error(reason: impl ToString) -> Error {
    Error::Readback {
        reason: reason.to_string(),
    }
}

/// The byte length a read of `count` bytes at `offset` has: the rest of the
/// buffer without a count.
fn read_length(size: u64, offset: u64, count: Option<u64>) -> Result<u64, Error> {
    if !offset.is_multiple_of(COPY_ALIGNMENT)
        || count.is_some_and(|count| !count.is_multiple_of(COPY_ALIGNMENT))
    {
        return Err(readback_error("offset and count must be a multiple of 4"));
    }
    let available = size.saturating_sub(offset);
    let length = count.unwrap_or(available);
    if length == 0 || length > available {
        return Err(readback_error(format!(
            "{length} bytes at offset {offset} are not in a buffer of {size}"
        )));
    }
    Ok(length)
}

impl Renderer {
    /// `await renderer.getArrayBufferAsync( attribute, null, offset, count )`,
    /// blocking: `count` bytes from byte `offset`, or everything after it. The
    /// bytes are the GPU's, so a three-component element is padded to four.
    ///
    /// Both must be multiples of 4 and inside the buffer. On wasm32, which
    /// cannot block, use [`read_buffer_async`](Self::read_buffer_async).
    pub fn read_buffer<'a>(
        &mut self,
        source: impl Into<ReadbackSource<'a>>,
        offset: u64,
        count: Option<u64>,
    ) -> Result<Vec<u8>, Error> {
        let buffer = self.readback_source(source.into());
        self.read_gpu_buffer(&buffer, offset, count)
    }

    /// [`read_buffer`](Self::read_buffer) of a buffer already at hand.
    pub(super) fn read_gpu_buffer(
        &mut self,
        buffer: &wgpu::Buffer,
        offset: u64,
        count: Option<u64>,
    ) -> Result<Vec<u8>, Error> {
        let (staging, length) = self.submit_read(buffer, offset, count)?;
        self.map_read(staging.slice(..length))?;
        take_bytes(&staging, length)
    }

    /// [`read_buffer`](Self::read_buffer) for a caller that cannot block.
    pub async fn read_buffer_async<'a>(
        &mut self,
        source: impl Into<ReadbackSource<'a>>,
        offset: u64,
        count: Option<u64>,
    ) -> Result<Vec<u8>, Error> {
        let buffer = self.readback_source(source.into());
        let (staging, length) = self.submit_read(&buffer, offset, count)?;
        self.map_read_async(staging.slice(..length)).await?;
        take_bytes(&staging, length)
    }

    /// `await renderer.getArrayBufferAsync( attribute, readbackBuffer, offset,
    /// count )`, blocking: [`read_buffer`](Self::read_buffer) into a staging
    /// buffer the caller keeps. Fails if `target` has not been released since
    /// its last read, or is too small.
    pub fn read_buffer_into<'a>(
        &mut self,
        source: impl Into<ReadbackSource<'a>>,
        target: &mut ReadbackBuffer,
        offset: u64,
        count: Option<u64>,
    ) -> Result<(), Error> {
        let (staging, length) = self.submit_read_into(source.into(), target, offset, count)?;
        let mapped = self.map_read(staging.slice(..length));
        finish_read_into(target, length, mapped)
    }

    /// [`read_buffer_into`](Self::read_buffer_into) for a caller that cannot
    /// block.
    pub async fn read_buffer_into_async<'a>(
        &mut self,
        source: impl Into<ReadbackSource<'a>>,
        target: &mut ReadbackBuffer,
        offset: u64,
        count: Option<u64>,
    ) -> Result<(), Error> {
        let (staging, length) = self.submit_read_into(source.into(), target, offset, count)?;
        let mapped = self.map_read_async(staging.slice(..length)).await;
        finish_read_into(target, length, mapped)
    }

    /// Bring `info.memory`'s readback counts up to date.
    pub(super) fn sweep_readback_buffers(&mut self) {
        let (count, size) = self.readback_buffers.sweep();
        self.info.memory.readback_buffers = count;
        self.info.memory.readback_buffers_size = size;
    }

    /// Copy the range into a new staging buffer.
    fn submit_read(
        &mut self,
        buffer: &wgpu::Buffer,
        offset: u64,
        count: Option<u64>,
    ) -> Result<(wgpu::Buffer, u64), Error> {
        self.sweep_readback_buffers();
        let length = read_length(buffer.size(), offset, count)?;
        let staging = create_staging(&self.device, "three-rs storage readback", length);
        self.copy_for_readback(buffer, offset, &staging, length);
        Ok((staging, length))
    }

    /// Copy the range into `target`'s staging buffer.
    fn submit_read_into(
        &mut self,
        source: ReadbackSource<'_>,
        target: &mut ReadbackBuffer,
        offset: u64,
        count: Option<u64>,
    ) -> Result<(wgpu::Buffer, u64), Error> {
        if target.state != State::Released {
            return Err(readback_error(
                "ReadbackBuffer must be released before being used again",
            ));
        }
        let buffer = self.readback_source(source);
        let length = read_length(buffer.size(), offset, count)?;
        if length > target.max_byte_length {
            return Err(readback_error(format!(
                "{length} bytes do not fit a ReadbackBuffer of {}",
                target.max_byte_length
            )));
        }
        self.readback_buffers.insert(target);
        self.sweep_readback_buffers();
        let staging = target.staging(&self.device);
        self.copy_for_readback(&buffer, offset, &staging, length);
        target.state = State::Pending;
        Ok((staging, length))
    }

    /// The GPU buffer behind `source`, created with its initial contents if no
    /// kernel or draw has used it yet.
    fn readback_source(&mut self, source: ReadbackSource<'_>) -> wgpu::Buffer {
        match source.0 {
            Source::Storage(attribute) => {
                // As a `storage()` node has it, which is never normalized.
                let init = attribute.init_words(false);
                let size = (init.len() * 4) as u64;
                self.storage_buffer(attribute.id().get(), size, Some(&init))
            }
            Source::Indirect(attribute) => self.indirect_buffer(attribute),
            Source::Node(node) => {
                self.storage_buffer_for(node.id.get(), &node.source, node.count, node.element_ty)
            }
        }
        .gpu
    }

    fn copy_for_readback(
        &self,
        source: &wgpu::Buffer,
        offset: u64,
        staging: &wgpu::Buffer,
        length: u64,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("three-rs storage readback"),
            });
        encoder.copy_buffer_to_buffer(source, offset, staging, 0, length);
        self.queue.submit([encoder.finish()]);
    }

    /// Map `slice` for reading and wait for it, blocking.
    fn map_read(&self, slice: wgpu::BufferSlice<'_>) -> Result<(), Error> {
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(readback_error)?;
        Ok(())
    }

    /// Map `slice` for reading: awaited in the browser, where the map is a
    /// promise, and already over at the first poll natively.
    pub(super) async fn map_read_async(&self, slice: wgpu::BufferSlice<'_>) -> Result<(), Error> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.map_read(slice)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mapped = super::MapFuture::default();
            let done = mapped.state.clone();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let mut state = done.borrow_mut();
                state.0 = Some(result);
                if let Some(waker) = state.1.take() {
                    waker.wake();
                }
            });
            mapped.await.map_err(readback_error)
        }
    }
}

fn take_bytes(staging: &wgpu::Buffer, length: u64) -> Result<Vec<u8>, Error> {
    let bytes = staging
        .slice(..length)
        .get_mapped_range()
        .map_err(readback_error)?
        .to_vec();
    staging.unmap();
    Ok(bytes)
}

/// Record how the map of `target` ended. A failed one leaves it released.
fn finish_read_into(
    target: &mut ReadbackBuffer,
    length: u64,
    mapped: Result<(), Error>,
) -> Result<(), Error> {
    let staging = target
        .gpu
        .as_ref()
        .expect("three-rs: the read made the staging buffer");
    // Probed here so that `ReadbackBuffer::buffer()` cannot fail.
    let mapped = mapped.and_then(|()| {
        let slice = staging.buffer.slice(..length);
        slice.get_mapped_range().map(drop).map_err(readback_error)
    });
    match mapped {
        Ok(()) => {
            target.state = State::Mapped(length);
            Ok(())
        }
        Err(error) => {
            target.release();
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_is_aligned_and_inside_the_buffer() {
        assert_eq!(read_length(64, 0, None).unwrap(), 64);
        assert_eq!(read_length(64, 16, None).unwrap(), 48);
        assert_eq!(read_length(64, 16, Some(8)).unwrap(), 8);
        for (offset, count) in [
            (2, None),
            (0, Some(6)),
            (64, None),
            (60, Some(8)),
            (0, Some(0)),
        ] {
            assert!(
                read_length(64, offset, count).is_err(),
                "{offset} {count:?}"
            );
        }
    }

    #[test]
    #[should_panic(expected = "multiple of 4")]
    fn a_readback_buffer_size_is_aligned() {
        ReadbackBuffer::new(6);
    }
}
