//! Native wgpu releases allocations on last drop. WebGPU needs explicit
//! destruction to release GPU memory independently of JavaScript GC.

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::{Buffer, Recording};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use wgpu::Buffer;

pub(crate) trait Allocate {
    fn allocate_query_set(&self, desc: &wgpu::QuerySetDescriptor<'_>) -> QuerySet;
    fn allocate_buffer(&self, desc: &wgpu::BufferDescriptor<'_>) -> Buffer;
    fn allocate_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
}

impl Allocate for wgpu::Device {
    fn allocate_query_set(&self, desc: &wgpu::QuerySetDescriptor<'_>) -> QuerySet {
        let raw = self.create_query_set(desc);
        #[cfg(target_arch = "wasm32")]
        let raw = std::rc::Rc::new(browser::QueryAllocation { raw });
        QuerySet(raw)
    }

    fn allocate_buffer(&self, desc: &wgpu::BufferDescriptor<'_>) -> Buffer {
        let gpu = self.create_buffer(desc);
        #[cfg(target_arch = "wasm32")]
        let gpu = Buffer::owned(gpu);
        gpu
    }

    fn allocate_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture {
        let gpu = self.create_texture(desc);
        // Keep wgpu's last-reference callback on every clone, including views
        // and raw wgpu handles retained by callers of Texture::with_gpu.
        #[cfg(target_arch = "wasm32")]
        let gpu = {
            let raw = gpu
                .as_webgpu()
                .expect("three-rs: browser WebGPU texture")
                .clone();
            self.create_texture_from_webgpu_handle(
                raw,
                desc,
                Some(Box::new(move || {
                    browser::retire(browser::Resource::Texture(gpu));
                })),
            )
        };
        gpu
    }
}

/// Shared query pool. Keep the owner through submission. WebGPU retires the
/// last clone alongside buffers and textures after the outer recording.
#[derive(Clone, Debug)]
pub(crate) struct QuerySet(
    #[cfg(target_arch = "wasm32")] std::rc::Rc<browser::QueryAllocation>,
    #[cfg(not(target_arch = "wasm32"))] wgpu::QuerySet,
);

impl std::ops::Deref for QuerySet {
    type Target = wgpu::QuerySet;
    fn deref(&self) -> &Self::Target {
        #[cfg(target_arch = "wasm32")]
        {
            &self.0.raw
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            &self.0
        }
    }
}

pub(crate) fn host_buffer(raw: wgpu::Buffer) -> Buffer {
    #[cfg(target_arch = "wasm32")]
    let raw = Buffer::host(raw);
    raw
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use std::rc::Rc;

    // WebBuffer has no last-reference callback. Internal clones share this owner.
    #[derive(Clone, Debug)]
    pub(crate) struct Buffer(Rc<Allocation>);

    #[derive(Debug)]
    struct Allocation {
        raw: wgpu::Buffer,
        owned: bool,
    }

    impl Buffer {
        pub(super) fn owned(raw: wgpu::Buffer) -> Self {
            Self(Rc::new(Allocation { raw, owned: true }))
        }
        pub(super) fn host(raw: wgpu::Buffer) -> Self {
            Self(Rc::new(Allocation { raw, owned: false }))
        }
    }

    impl std::ops::Deref for Buffer {
        type Target = wgpu::Buffer;
        fn deref(&self) -> &Self::Target {
            &self.0.raw
        }
    }

    impl Drop for Allocation {
        fn drop(&mut self) {
            if self.owned {
                retire(Resource::Buffer(self.raw.clone()));
            }
        }
    }

    #[derive(Debug)]
    pub(super) struct QueryAllocation {
        pub(super) raw: wgpu::QuerySet,
    }

    impl Drop for QueryAllocation {
        fn drop(&mut self) {
            retire(Resource::QuerySet(self.raw.clone()));
        }
    }

    pub(super) enum Resource {
        QuerySet(wgpu::QuerySet),
        Buffer(wgpu::Buffer),
        Texture(wgpu::Texture),
    }

    impl Drop for Resource {
        fn drop(&mut self) {
            match self {
                Self::QuerySet(set) => set.destroy(),
                Self::Buffer(buffer) => buffer.destroy(),
                Self::Texture(texture) => texture.destroy(),
            }
        }
    }

    // A later draw can replace a resource used by an earlier bind group.
    // Nested passes submit first. Retire after the outer submission.
    thread_local! {
        static PENDING: RefCell<Option<Vec<Resource>>> = const { RefCell::new(None) };
    }

    pub(super) fn retire(resource: Resource) {
        PENDING.with_borrow_mut(|slot| {
            if let Some(retired) = slot {
                retired.push(resource);
            }
        });
    }

    pub(crate) struct Recording(bool);
    impl Recording {
        pub(crate) fn begin() -> Self {
            Self(PENDING.with_borrow_mut(|slot| {
                let outer = slot.is_none();
                slot.get_or_insert_with(Vec::new);
                outer
            }))
        }
    }
    impl Drop for Recording {
        fn drop(&mut self) {
            if self.0 {
                drop(PENDING.take());
            }
        }
    }
}
