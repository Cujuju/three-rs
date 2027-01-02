//! Ports of `three.js/src/textures/Data3DTexture.js` and
//! `src/renderers/common/Storage3DTexture.js` — the two volume textures.
//!
//! One Rust type covers both, the way `Texture` covers `StorageTexture`: they
//! differ in their constructor defaults and in whether the GPU texture is
//! created with `STORAGE_BINDING`, and nothing else the port reads.
//!
//! - `Data3DTexture` holds CPU bytes, is `NearestFilter` on both filters,
//!   `ClampToEdgeWrapping` on all three axes, `generateMipmaps = false`,
//!   `flipY = false` and `unpackAlignment = 1`. `webgpu_volume_perlin` sets
//!   `format = RedFormat` and both filters to `LinearFilter` on it.
//! - `Storage3DTexture` holds no bytes — a compute kernel writes it — and is
//!   `LinearFilter` on both filters with `mipmapsAutoUpdate = false`.
//!
//! Sampled, either is a `texture_3d<f32>` read through `texture3D()`
//! ([`crate::nodes::tsl::texture_3d`]); stored to, a
//! `texture_storage_3d<format, access>` ([`crate::nodes::tsl::texture_store`]).

use super::texture::DataLen;
use super::{MinFilter, TextureFilter, TextureId, Wrapping};
use std::cell::{Ref, RefCell};
use std::rc::Rc;

/// The state behind a [`Data3DTexture`] handle.
pub struct Data3DTextureInner {
    /// `image.width`.
    pub width: u32,
    /// `image.height`.
    pub height: u32,
    /// `image.depth`.
    pub depth: u32,
    /// `image.data`, tightly packed texel rows, slice after slice — the
    /// `Uint8Array` of `webgpu_volume_perlin` for an `r8unorm` texture. `None`
    /// for a storage texture, which the GPU fills.
    pub data: Option<Vec<u8>>,
    /// `texture.format` + `texture.type`, spelled as the GPU format
    /// `WebGPUTextureUtils.getFormat()` would pick.
    pub format: wgpu::TextureFormat,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: MinFilter,
    /// `texture.wrapS`.
    pub wrap_s: Wrapping,
    /// `texture.wrapT`.
    pub wrap_t: Wrapping,
    /// `texture.wrapR` — the third axis, unique to a volume texture.
    pub wrap_r: Wrapping,
    /// `texture.isStorageTexture` — created with `STORAGE_BINDING` and bound
    /// as `texture_storage_3d` by `storageTexture()` / `textureStore()`.
    pub is_storage: bool,
    /// `texture.isRenderTargetTexture` — the attachment of a
    /// [`RenderTarget::new_3d`](crate::RenderTarget::new_3d): created with
    /// `RENDER_ATTACHMENT`, drawn into slice by slice, never uploaded to.
    pub is_render_target: bool,
    /// `texture.generateMipmaps` — see
    /// [`set_generate_mipmaps`](Data3DTexture::set_generate_mipmaps).
    pub generate_mipmaps: bool,
    /// `texture.version`, bumped by `needsUpdate = true`.
    pub version: u32,
    uploaded: u32,
    pub(crate) gpu: Option<wgpu::Texture>,
}

/// Cloning is a handle copy, as in JS.
#[derive(Clone)]
pub struct Data3DTexture(Rc<RefCell<Data3DTextureInner>>, TextureId);

impl std::fmt::Debug for Data3DTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Data3DTexture").field(&self.0).finish()
    }
}

impl Data3DTexture {
    /// `data3DTexture.dispose()` — drops this handle, and nothing more: a texture
    /// handle is an `Rc`, so the renderer frees the GPU side once every handle
    /// is gone, at the top of the next render (`docs/scene-graph.md`,
    /// "Identity and eviction"). Dropping the handle does the same; this
    /// exists so three.js code ports line for line.
    pub fn dispose(self) {}

    /// `new Data3DTexture( data, width, height, depth )` with
    /// `texture.format` already applied as `format`: `RedFormat` +
    /// `UnsignedByteType` is [`wgpu::TextureFormat::R8Unorm`], the default
    /// `RGBAFormat` is [`wgpu::TextureFormat::Rgba8Unorm`].
    ///
    /// Panics if `data` is not exactly `width * height * depth` texels of
    /// `format` — a short volume would shear every slice after the first.
    pub fn new(
        data: Vec<u8>,
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texel = format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");
        assert_eq!(
            data.len(),
            (width * height * depth * texel) as usize,
            "three-rs: a {width}x{height}x{depth} {format:?} Data3DTexture holds {} bytes",
            width * height * depth * texel
        );
        Self::with(Some(data), width, height, depth, format, false)
    }

    /// `new Storage3DTexture( width, height, depth )`: `rgba8unorm` until
    /// [`set_format`](Self::set_format) says otherwise (`texture.type =
    /// HalfFloatType` is `rgba16float`), `LinearFilter` on both filters.
    ///
    /// `mipmapsAutoUpdate = false`, so three allocates the full chain and leaves
    /// all but level 0 empty unless kernels write them. The port allocates level
    /// 0 alone until [`set_generate_mipmaps`](Self::set_generate_mipmaps) asks
    /// for the rest.
    pub fn storage(width: u32, height: u32, depth: u32) -> Self {
        let texture = Self::with(
            None,
            width,
            height,
            depth,
            wgpu::TextureFormat::Rgba8Unorm,
            true,
        );
        {
            let mut inner = texture.0.borrow_mut();
            inner.mag_filter = TextureFilter::Linear;
            inner.min_filter = MinFilter::Linear;
        }
        texture
    }

    /// The `new Data3DTexture( null, width, height, depth )` a `RenderTarget3D`
    /// puts in `renderTarget.textures`, with `_setTextureOptions()`' minifying
    /// filter: `LinearFilter` unless the options say otherwise. The magnifying
    /// one stays `Data3DTexture`'s own `NearestFilter` until
    /// [`set_mag_filter`](Self::set_mag_filter).
    pub(crate) fn render_target(
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        let texture = Self::with(None, width, height, depth, format, false);
        {
            let mut inner = texture.0.borrow_mut();
            inner.min_filter = MinFilter::Linear;
            inner.is_render_target = true;
        }
        texture
    }

    /// `texture.isRenderTargetTexture`.
    pub fn is_render_target(&self) -> bool {
        self.0.borrow().is_render_target
    }

    fn with(
        data: Option<Vec<u8>>,
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
        is_storage: bool,
    ) -> Self {
        Self(
            Rc::new(RefCell::new(Data3DTextureInner {
                width,
                height,
                depth,
                data,
                format,
                mag_filter: TextureFilter::Nearest,
                min_filter: MinFilter::Nearest,
                wrap_s: Wrapping::ClampToEdge,
                wrap_t: Wrapping::ClampToEdge,
                wrap_r: Wrapping::ClampToEdge,
                is_storage,
                is_render_target: false,
                generate_mipmaps: false,
                version: 1,
                uploaded: 0,
                gpu: None,
            })),
            TextureId::next(),
        )
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// The liveness handle the renderer's caches sweep on; see
    /// [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    pub(crate) fn owner(&self) -> super::TextureOwner {
        Rc::downgrade(&self.0) as super::TextureOwner
    }

    /// Borrows the texture's data, size, format and sampling state.
    pub fn borrow(&self) -> Ref<'_, Data3DTextureInner> {
        self.0.borrow()
    }

    /// `( image.width, image.height, image.depth )`.
    pub fn size(&self) -> (u32, u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height, inner.depth)
    }

    /// The GPU format `texture.format` / `texture.type` was translated to.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.0.borrow().format
    }

    /// `texture.format` / `texture.type` before the first upload.
    pub fn set_format(&self, format: wgpu::TextureFormat) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.gpu.is_none(),
            "three-rs: the format of a Data3DTexture is fixed once it is on the GPU"
        );
        inner.format = format;
    }

    /// `storage3DTexture.setSize( width, height, depth )`: a changed size drops
    /// the GPU texture, contents included. Only `Storage3DTexture` has it.
    pub fn set_size(&self, width: u32, height: u32, depth: u32) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.is_storage,
            "three-rs: set_size() needs a Data3DTexture::storage()"
        );
        if (inner.width, inner.height, inner.depth) != (width, height, depth) {
            inner.width = width;
            inner.height = height;
            inner.depth = depth;
            inner.version += 1;
            inner.gpu = None;
        }
    }

    /// `texture.isStorageTexture`.
    pub fn is_storage(&self) -> bool {
        self.0.borrow().is_storage
    }

    /// `texture.generateMipmaps = true` on a storage texture: the GPU texture
    /// gets every level down to one texel (`Textures.getMipLevels()`), for
    /// kernels to write through
    /// [`StorageTextureNode::set_mip_level`](crate::nodes::tsl::StorageTextureNode::set_mip_level).
    /// Nothing else fills them.
    ///
    /// # Panics
    ///
    /// For a texture with CPU data, whose mips three does not draw either, or
    /// once the texture is on the GPU.
    pub fn set_generate_mipmaps(&self, generate_mipmaps: bool) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.is_storage,
            "three-rs: only a Data3DTexture::storage() can have mipmaps"
        );
        assert!(
            inner.gpu.is_none(),
            "three-rs: the mip chain of a Data3DTexture is fixed once it is on the GPU"
        );
        inner.generate_mipmaps = generate_mipmaps;
    }

    /// `Textures.getMipLevels( texture, width, height )`:
    /// `floor( log2( max( width, height ) ) ) + 1` with `generateMipmaps`, 1
    /// without. The depth is not in it, as it is not in three's.
    pub fn mip_level_count(&self) -> u32 {
        let inner = self.0.borrow();
        if inner.generate_mipmaps {
            inner.width.max(inner.height).max(1).ilog2() + 1
        } else {
            1
        }
    }

    /// `texture.minFilter = value`.
    pub fn set_min_filter(&self, min_filter: MinFilter) {
        self.0.borrow_mut().min_filter = min_filter;
    }

    /// `texture.magFilter = value`.
    pub fn set_mag_filter(&self, mag_filter: TextureFilter) {
        self.0.borrow_mut().mag_filter = mag_filter;
    }

    /// `texture.wrapS = wrap_s; texture.wrapT = wrap_t; texture.wrapR = wrap_r`.
    pub fn set_wrapping(&self, wrap_s: Wrapping, wrap_t: Wrapping, wrap_r: Wrapping) {
        let mut inner = self.0.borrow_mut();
        inner.wrap_s = wrap_s;
        inner.wrap_t = wrap_t;
        inner.wrap_r = wrap_r;
    }

    /// `WGSLNodeBuilder.isUnfilterable()` for this texture: `NearestFilter` on
    /// both filters (the `Data3DTexture` default), or `isUnfilterableFormat()`:
    /// an integer format, or a 32-bit float one on a device without
    /// `float32-filterable`.
    pub(crate) fn is_unfilterable(&self) -> bool {
        let inner = self.0.borrow();
        let nearest =
            inner.mag_filter == TextureFilter::Nearest && inner.min_filter == MinFilter::Nearest;
        let features = if crate::nodes::builder::float32_filterable() {
            wgpu::Features::FLOAT32_FILTERABLE
        } else {
            wgpu::Features::empty()
        };
        nearest
            || !matches!(
                inner.format.sample_type(None, Some(features)),
                Some(wgpu::TextureSampleType::Float { filterable: true })
            )
    }

    /// `texture.needsUpdate = true`.
    pub fn set_needs_update(&self) {
        self.0.borrow_mut().version += 1;
    }

    /// `texture.image.data.set( data ); texture.needsUpdate = true`.
    pub fn set_data(&self, data: Vec<u8>) {
        let mut inner = self.0.borrow_mut();
        assert!(
            !inner.is_storage && !inner.is_render_target,
            "three-rs: a Storage3DTexture or a render target is written by the GPU, not from the CPU"
        );
        let expected = inner.data.as_ref().map_or(0, Vec::len);
        assert_eq!(
            data.len(),
            expected,
            "three-rs: set_data got {} bytes for a Data3DTexture that holds {expected}",
            data.len()
        );
        inner.data = Some(data);
        inner.version += 1;
    }

    /// `texture.version`.
    pub fn version(&self) -> u32 {
        self.0.borrow().version
    }

    /// Drops a render target's GPU texture, and takes the size the next one
    /// will have.
    pub(crate) fn reset_gpu(&self, width: u32, height: u32) {
        let mut inner = self.0.borrow_mut();
        inner.width = width;
        inner.height = height;
        inner.gpu = None;
    }

    pub(crate) fn set_gpu(&self, gpu: wgpu::Texture) {
        self.0.borrow_mut().gpu = Some(gpu);
    }

    pub(crate) fn has_gpu(&self) -> bool {
        self.0.borrow().gpu.is_some()
    }

    /// True when the GPU texture is missing, or — for a data texture — the
    /// bytes have moved on since the last upload. A storage texture is never
    /// uploaded to, nor is a render target's, so once one exists it is current.
    pub(crate) fn needs_upload(&self) -> bool {
        let inner = self.0.borrow();
        let from_cpu = !inner.is_storage && !inner.is_render_target;
        inner.gpu.is_none() || (from_cpu && inner.uploaded != inner.version)
    }

    pub(crate) fn mark_uploaded(&self) {
        let mut inner = self.0.borrow_mut();
        inner.uploaded = inner.version;
    }

    /// Runs `f` with the uploaded GPU texture. Panics if the texture has not
    /// been uploaded yet.
    pub fn with_gpu<R>(&self, f: impl FnOnce(&wgpu::Texture) -> R) -> R {
        let inner = self.0.borrow();
        f(inner
            .gpu
            .as_ref()
            .expect("three-rs: 3D texture not uploaded"))
    }
}

impl std::fmt::Debug for Data3DTextureInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Data3DTextureInner")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("depth", &self.depth)
            .field("data", &self.data.as_ref().map(|data| DataLen(data.len())))
            .field("format", &self.format)
            .field("mag_filter", &self.mag_filter)
            .field("min_filter", &self.min_filter)
            .field("wrap_s", &self.wrap_s)
            .field("wrap_t", &self.wrap_t)
            .field("wrap_r", &self.wrap_r)
            .field("is_storage", &self.is_storage)
            .field("is_render_target", &self.is_render_target)
            .field("generate_mipmaps", &self.generate_mipmaps)
            .field("gpu", &self.gpu)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Data3DTexture`'s constructor defaults (`Data3DTexture.js`).
    #[test]
    fn a_data_3d_texture_is_nearest_and_clamped() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        let inner = texture.borrow();
        assert_eq!(inner.mag_filter, TextureFilter::Nearest);
        assert_eq!(inner.min_filter, MinFilter::Nearest);
        assert_eq!(inner.wrap_r, Wrapping::ClampToEdge);
        assert!(!inner.is_storage);
        drop(inner);
        assert!(texture.is_unfilterable());
        assert!(texture.needs_upload());
    }

    /// `webgpu_volume_perlin` turns both filters to `LinearFilter`, which is
    /// what makes the volume `textureSampleLevel`-able.
    #[test]
    fn linear_filters_make_it_filterable() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        assert!(!texture.is_unfilterable());
    }

    #[test]
    #[should_panic(expected = "holds 32 bytes")]
    fn the_byte_count_follows_the_format() {
        Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::Rgba8Unorm);
    }

    /// `Storage3DTexture`'s constructor defaults (`Storage3DTexture.js`).
    #[test]
    fn a_storage_3d_texture_is_linear_and_empty() {
        let texture = Data3DTexture::storage(4, 4, 4);
        assert!(texture.is_storage());
        assert!(!texture.is_unfilterable());
        assert!(texture.borrow().data.is_none());
        assert_eq!(texture.format(), wgpu::TextureFormat::Rgba8Unorm);
    }

    /// `Textures.getMipLevels()`: 72 x 56 x 72 is `VXGI.Opacity` on
    /// `webgpu_vxgi`, seven levels in three's own `createTexture()`.
    #[test]
    fn the_mip_chain_follows_width_and_height() {
        let texture = Data3DTexture::storage(72, 56, 72);
        assert_eq!(texture.mip_level_count(), 1);
        texture.set_generate_mipmaps(true);
        assert_eq!(texture.mip_level_count(), 7);
    }

    #[test]
    fn set_data_bumps_the_version() {
        let texture = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
        let before = texture.version();
        texture.set_data(vec![1; 8]);
        assert_eq!(texture.version(), before + 1);
    }
}
