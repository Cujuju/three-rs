//! Port of `three.js/src/textures/DataArrayTexture.js` — a 2-D-array data
//! texture with per-layer CPU uploads (`layerUpdates` / `addLayerUpdate()` /
//! `clearLayerUpdates()`).
//!
//! [`DataArrayTexture::new`] is the float form (`rgba32float`) `Morph.js` uses;
//! [`DataArrayTexture::with_format`] takes any other format. Both start with
//! three's defaults: `NearestFilter`, `ClampToEdgeWrapping`, no mipmaps and
//! `flipY = false`. `texture_load_array` reads texels, `data_array_texture` samples.

use super::{MinFilter, TextureFilter, TextureId, Wrapping};
use std::cell::{Ref, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Channels per `rgba32float` texel.
const RGBA_CHANNELS: usize = 4;

/// `texture.image.data`, by typed-array class.
#[derive(Clone)]
pub enum DataArrayTextureData {
    /// `Float32Array`.
    F32(Vec<f32>),
    /// Any other array, as the texel bytes of the texture's format.
    Bytes(Vec<u8>),
}

impl DataArrayTextureData {
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            Self::F32(data) => bytemuck::cast_slice(data),
            Self::Bytes(data) => data,
        }
    }
}

/// The state behind a [`DataArrayTexture`] handle.
pub struct DataArrayTextureInner {
    /// `image.data`, tightly packed rows, layer after layer.
    pub data: DataArrayTextureData,
    /// `image.width`.
    pub width: u32,
    /// `image.height`.
    pub height: u32,
    /// `image.depth` — the array layer count.
    pub depth: u32,
    /// `texture.format` + `texture.type` + `texture.colorSpace`, as the GPU
    /// format `WebGPUTextureUtils.getFormat()` would pick.
    pub format: wgpu::TextureFormat,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: MinFilter,
    /// `texture.wrapS`.
    pub wrap_s: Wrapping,
    /// `texture.wrapT`.
    pub wrap_t: Wrapping,
    /// `texture.anisotropy`.
    pub anisotropy: u16,
    /// `texture.generateMipmaps`.
    pub generate_mipmaps: bool,
    /// `texture.flipY`.
    pub flip_y: bool,
    /// `texture.version`, bumped by `needsUpdate = true`. The renderer
    /// re-uploads when this runs ahead of `uploaded`.
    pub version: u32,
    uploaded: u32,
    /// `texture.layerUpdates` — layer indices to upload on the next update.
    /// Empty means upload every layer.
    pub layer_updates: BTreeSet<u32>,
    pub(crate) gpu: Option<wgpu::Texture>,
}

/// Cloning is a handle copy, as in JS.
#[derive(Clone)]
pub struct DataArrayTexture(Rc<RefCell<DataArrayTextureInner>>, TextureId);

/// The id is identity, not content: leaving it out keeps the `Debug` of a
/// binding description — what `examples/dump_wgsl.rs` prints beside the WGSL —
/// a function of the texture itself.
impl std::fmt::Debug for DataArrayTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DataArrayTexture").field(&self.0).finish()
    }
}

impl DataArrayTexture {
    /// `dataArrayTexture.dispose()` — drops this handle, and nothing more: a texture
    /// handle is an `Rc`, so the renderer frees the GPU side once every handle
    /// is gone, at the top of the next render (`docs/scene-graph.md`,
    /// "Identity and eviction"). Dropping the handle does the same; this
    /// exists so three.js code ports line for line.
    pub fn dispose(self) {}

    /// `new DataArrayTexture( data, width, height, depth )` with
    /// `texture.type = FloatType` — `rgba32float` on the GPU.
    ///
    /// Panics if `data` is not `width * height * 4 * depth` floats.
    pub fn new(data: Vec<f32>, width: u32, height: u32, depth: u32) -> Self {
        let expected = width as usize * height as usize * RGBA_CHANNELS * depth as usize;
        assert_eq!(
            data.len(),
            expected,
            "three-rs: a {width}x{height}x{depth} DataArrayTexture holds {expected} floats"
        );
        Self::with_data(
            DataArrayTextureData::F32(data),
            [width, height, depth],
            wgpu::TextureFormat::Rgba32Float,
        )
    }

    /// `new DataArrayTexture( data, width, height, depth )` with
    /// `texture.format`, `.type` and `.colorSpace` already applied as `format`:
    /// the default `RGBAFormat` + `UnsignedByteType` is
    /// [`wgpu::TextureFormat::Rgba8Unorm`], and with `SRGBColorSpace`
    /// [`wgpu::TextureFormat::Rgba8UnormSrgb`].
    ///
    /// An integer format is read as `u32` or `i32` components. Neither it nor a
    /// 16-bit normalized format is ever filtered.
    ///
    /// Filtering a 32-bit float format needs
    /// [`wgpu::Features::FLOAT32_FILTERABLE`]. Without it, the shader reads
    /// the nearest texel with `textureLoad`, as for a 2-D [`Texture`](super::Texture).
    ///
    /// Panics if `format` is block-compressed or depth, or `data` is not exactly
    /// `width * height * depth` texels of it.
    pub fn with_format(
        data: Vec<u8>,
        width: u32,
        height: u32,
        depth: u32,
        format: wgpu::TextureFormat,
    ) -> Self {
        assert!(
            !format.is_compressed() && !format.is_depth_stencil_format(),
            "three-rs: {format:?} is not a DataArrayTexture format"
        );
        let texel = format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size");
        let expected = width as usize * height as usize * depth as usize * texel as usize;
        assert_eq!(
            data.len(),
            expected,
            "three-rs: a {width}x{height}x{depth} {format:?} DataArrayTexture holds {expected} bytes"
        );
        Self::with_data(
            DataArrayTextureData::Bytes(data),
            [width, height, depth],
            format,
        )
    }

    fn with_data(
        data: DataArrayTextureData,
        [width, height, depth]: [u32; 3],
        format: wgpu::TextureFormat,
    ) -> Self {
        Self(
            Rc::new(RefCell::new(DataArrayTextureInner {
                data,
                width,
                height,
                depth,
                format,
                mag_filter: TextureFilter::Nearest,
                min_filter: MinFilter::Nearest,
                wrap_s: Wrapping::ClampToEdge,
                wrap_t: Wrapping::ClampToEdge,
                anisotropy: 1,
                generate_mipmaps: false,
                flip_y: false,
                version: 1,
                uploaded: 0,
                layer_updates: BTreeSet::new(),
                gpu: None,
            })),
            TextureId::next(),
        )
    }

    /// `DataArrayTexture.clone()`: a second texture with its own id, copy of
    /// the data and sampler state (`Clone` is JS' handle copy). As in three.js,
    /// queued `layerUpdates` are not copied.
    pub fn clone_texture(&self) -> Self {
        let inner = self.0.borrow();
        let texture = Self::with_data(
            inner.data.clone(),
            [inner.width, inner.height, inner.depth],
            inner.format,
        );
        {
            let mut copy = texture.0.borrow_mut();
            copy.mag_filter = inner.mag_filter;
            copy.min_filter = inner.min_filter;
            copy.wrap_s = inner.wrap_s;
            copy.wrap_t = inner.wrap_t;
            copy.anisotropy = inner.anisotropy;
            copy.generate_mipmaps = inner.generate_mipmaps;
            copy.flip_y = inner.flip_y;
        }
        texture
    }

    /// The GPU format `texture.format` / `.type` / `.colorSpace` stand for.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.0.borrow().format
    }

    /// `texture.minFilter = value`. Moving to or from `NearestFilter` on both
    /// filters needs `material.needsUpdate`, as the shader changes.
    pub fn set_min_filter(&self, min_filter: MinFilter) {
        self.0.borrow_mut().min_filter = min_filter;
    }

    /// `texture.magFilter = value`; see [`set_min_filter`](Self::set_min_filter).
    pub fn set_mag_filter(&self, mag_filter: TextureFilter) {
        self.0.borrow_mut().mag_filter = mag_filter;
    }

    /// `( texture.wrapS, texture.wrapT )`.
    pub fn wrapping(&self) -> (Wrapping, Wrapping) {
        let inner = self.0.borrow();
        (inner.wrap_s, inner.wrap_t)
    }

    /// `texture.wrapS = wrap_s; texture.wrapT = wrap_t`. `wrapR` has no effect
    /// on an array: WebGPU clamps the layer index. An array that is never
    /// filtered (`NearestFilter` both ways, or an integer or 16-bit normalized
    /// format) wraps in the shader, so a change needs `material.needsUpdate`.
    pub fn set_wrapping(&self, wrap_s: Wrapping, wrap_t: Wrapping) {
        let mut inner = self.0.borrow_mut();
        inner.wrap_s = wrap_s;
        inner.wrap_t = wrap_t;
    }

    /// `texture.anisotropy = value`.
    pub fn set_anisotropy(&self, anisotropy: u16) {
        self.0.borrow_mut().anisotropy = anisotropy;
    }

    /// `texture.generateMipmaps = value`, before the first upload. The format
    /// must be filterable and renderable, or the first draw panics: integer and
    /// `rgb9e5ufloat` formats are not.
    pub fn set_generate_mipmaps(&self, generate_mipmaps: bool) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.gpu.is_none(),
            "three-rs: the mip chain of a DataArrayTexture is fixed once it is on the GPU"
        );
        inner.generate_mipmaps = generate_mipmaps;
    }

    /// `texture.flipY = value`; pair it with
    /// [`set_needs_update`](Self::set_needs_update) after the first upload.
    pub fn set_flip_y(&self, flip_y: bool) {
        self.0.borrow_mut().flip_y = flip_y;
    }

    /// The mip levels the GPU texture has.
    pub(crate) fn mip_level_count(&self) -> u32 {
        let inner = self.0.borrow();
        if inner.generate_mipmaps {
            inner.width.max(inner.height).max(1).ilog2() + 1
        } else {
            1
        }
    }

    /// `WGSLNodeBuilder.isUnfilterable()`: an integer or 16-bit normalized
    /// format, or `NearestFilter` on both filters.
    pub(crate) fn is_unfilterable(&self) -> bool {
        let inner = self.0.borrow();
        let nearest =
            inner.mag_filter == TextureFilter::Nearest && inner.min_filter == MinFilter::Nearest;
        let norm16 = inner
            .format
            .required_features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);
        nearest
            || norm16
            || !matches!(
                inner.format.sample_type(None, None),
                Some(wgpu::TextureSampleType::Float { .. })
            )
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// The handle's liveness, without the handle; see [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    #[doc(hidden)]
    pub fn owner(&self) -> std::rc::Weak<dyn std::any::Any> {
        Rc::downgrade(&self.0) as super::TextureOwner
    }

    /// Borrows the texture's data, width, height, depth, version and queued
    /// layer updates.
    pub fn borrow(&self) -> Ref<'_, DataArrayTextureInner> {
        self.0.borrow()
    }

    /// `( image.width, image.height, image.depth )`.
    pub fn size(&self) -> (u32, u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height, inner.depth)
    }

    /// `texture.needsUpdate = true`.
    pub fn set_needs_update(&self) {
        self.0.borrow_mut().version += 1;
    }

    /// `texture.version`.
    pub fn version(&self) -> u32 {
        self.0.borrow().version
    }

    /// Edit the float payload in place and bump the version. Panics on a
    /// texture made by [`with_format`](Self::with_format).
    pub fn with_f32_mut<R>(&self, f: impl FnOnce(&mut [f32]) -> R) -> R {
        let mut inner = self.0.borrow_mut();
        inner.version += 1;
        match &mut inner.data {
            DataArrayTextureData::F32(data) => f(data),
            DataArrayTextureData::Bytes(_) => {
                panic!("three-rs: data array texture is not a float texture")
            }
        }
    }

    /// Read the float payload. Panics as [`with_f32_mut`](Self::with_f32_mut)
    /// does.
    pub fn with_f32<R>(&self, f: impl FnOnce(&[f32]) -> R) -> R {
        match &self.0.borrow().data {
            DataArrayTextureData::F32(data) => f(data),
            DataArrayTextureData::Bytes(_) => {
                panic!("three-rs: data array texture is not a float texture")
            }
        }
    }

    /// Edit the texel bytes in place and bump the version. Works for every
    /// format; `f32` texels are in native byte order.
    pub fn with_bytes_mut<R>(&self, f: impl FnOnce(&mut [u8]) -> R) -> R {
        let mut inner = self.0.borrow_mut();
        inner.version += 1;
        match &mut inner.data {
            DataArrayTextureData::F32(data) => f(bytemuck::cast_slice_mut(data)),
            DataArrayTextureData::Bytes(data) => f(data),
        }
    }

    /// `texture.layerUpdates` — the layer indices queued for the next upload.
    /// Empty means the next upload sends every layer.
    pub fn layer_updates(&self) -> Ref<'_, BTreeSet<u32>> {
        Ref::map(self.0.borrow(), |inner| &inner.layer_updates)
    }

    /// `texture.addLayerUpdate( layerIndex )` — mark a single array layer for
    /// upload on the next update instead of the entire texture.
    ///
    /// Matches three.js: this records the layer without bumping [`version`](Self::version);
    /// pair it with [`with_f32_mut`](Self::with_f32_mut) or
    /// [`set_needs_update`](Self::set_needs_update) to trigger an upload.
    /// Panics if `layer_index >= depth`.
    pub fn add_layer_update(&self, layer_index: u32) {
        let mut inner = self.0.borrow_mut();
        assert!(
            layer_index < inner.depth,
            "three-rs: layer index {layer_index} out of range for DataArrayTexture with depth {}",
            inner.depth
        );
        inner.layer_updates.insert(layer_index);
    }

    /// `texture.clearLayerUpdates()` — clear the set of layers queued for
    /// upload.
    pub fn clear_layer_updates(&self) {
        self.0.borrow_mut().layer_updates.clear();
    }

    pub(crate) fn set_gpu(&self, gpu: wgpu::Texture) {
        self.0.borrow_mut().gpu = Some(gpu);
    }

    pub(crate) fn has_gpu(&self) -> bool {
        self.0.borrow().gpu.is_some()
    }

    /// True when the GPU texture is missing or the CPU-side payload has moved
    /// on since the last upload.
    pub(crate) fn needs_upload(&self) -> bool {
        let inner = self.0.borrow();
        inner.gpu.is_none() || inner.uploaded != inner.version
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
            .expect("three-rs: data array texture not uploaded"))
    }
}

/// As `TextureInner`: the payload has no place in a debug dump.
impl std::fmt::Debug for DataArrayTextureInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataArrayTextureInner")
            .field("data", &super::texture::DataLen(self.data.bytes().len()))
            .field("width", &self.width)
            .field("height", &self.height)
            .field("depth", &self.depth)
            .field("format", &self.format)
            .field("mag_filter", &self.mag_filter)
            .field("min_filter", &self.min_filter)
            .field("wrap_s", &self.wrap_s)
            .field("wrap_t", &self.wrap_t)
            .field("anisotropy", &self.anisotropy)
            .field("generate_mipmaps", &self.generate_mipmaps)
            .field("flip_y", &self.flip_y)
            .field("gpu", &self.gpu)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_needs_upload_with_empty_layer_updates() {
        let tex = DataArrayTexture::new(vec![0.0; 2 * 2 * 4 * 3], 2, 2, 3);
        assert_eq!(tex.size(), (2, 2, 3));
        assert_eq!(tex.version(), 1);
        assert!(tex.needs_upload());
        assert!(tex.layer_updates().is_empty());
    }

    #[test]
    #[should_panic(expected = "holds 48 floats")]
    fn new_panics_on_wrong_length() {
        DataArrayTexture::new(vec![0.0; 4], 2, 2, 3);
    }

    #[test]
    fn with_f32_mut_and_set_needs_update_bump_version() {
        let tex = DataArrayTexture::new(vec![0.0; 16], 1, 1, 4);
        assert_eq!(tex.version(), 1);
        tex.with_f32_mut(|data| {
            data[4] = 1.0;
        });
        assert_eq!(tex.version(), 2);
        tex.with_f32(|data| assert_eq!(data[4], 1.0));
        tex.set_needs_update();
        assert_eq!(tex.version(), 3);
    }

    #[test]
    fn add_and_clear_layer_updates_match_three_js() {
        let tex = DataArrayTexture::new(vec![0.0; 16], 1, 1, 4);
        let version_before = tex.version();
        tex.add_layer_update(2);
        tex.add_layer_update(0);
        tex.add_layer_update(2);
        // `addLayerUpdate` does not bump `version` (three.js `DataArrayTexture.js`).
        assert_eq!(tex.version(), version_before);
        let layers: Vec<u32> = tex.layer_updates().iter().copied().collect();
        assert_eq!(layers, vec![0, 2]);

        tex.clear_layer_updates();
        assert!(tex.layer_updates().is_empty());
    }

    #[test]
    #[should_panic(expected = "layer index 4 out of range")]
    fn add_layer_update_panics_out_of_range() {
        let tex = DataArrayTexture::new(vec![0.0; 16], 1, 1, 4);
        tex.add_layer_update(4);
    }
}
