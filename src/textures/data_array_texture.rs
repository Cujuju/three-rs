//! Port of `three.js/src/textures/DataArrayTexture.js` — a 2-D-array float
//! data texture (`rgba32float`, `NearestFilter`, no mipmaps, read with
//! `textureLoad`), used for morph targets (`Morph.js`) and per-layer CPU
//! uploads (`layerUpdates` / `addLayerUpdate()` / `clearLayerUpdates()`).

use super::TextureId;
use std::cell::{Ref, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Channels per `rgba32float` texel.
const RGBA_CHANNELS: usize = 4;

/// The state behind a [`DataArrayTexture`] handle.
pub struct DataArrayTextureInner {
    /// `new Float32Array( width * height * 4 * depth )` — one RGBA texel per
    /// element, layer-major.
    pub data: Vec<f32>,
    /// `image.width`.
    pub width: u32,
    /// `image.height`.
    pub height: u32,
    /// `image.depth` — the array layer count.
    pub depth: u32,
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
    /// `texture.type = FloatType` — `rgba32float` on the GPU. `NearestFilter`
    /// and no mipmaps, and the shader only ever `textureLoad`s it, so there is
    /// no sampler binding at all.
    ///
    /// Panics if `data` is not `width * height * 4 * depth` floats.
    pub fn new(data: Vec<f32>, width: u32, height: u32, depth: u32) -> Self {
        let expected = width as usize * height as usize * RGBA_CHANNELS * depth as usize;
        assert_eq!(
            data.len(),
            expected,
            "three-rs: a {width}x{height}x{depth} DataArrayTexture holds {expected} floats"
        );
        Self(
            Rc::new(RefCell::new(DataArrayTextureInner {
                data,
                width,
                height,
                depth,
                version: 1,
                uploaded: 0,
                layer_updates: BTreeSet::new(),
                gpu: None,
            })),
            TextureId::next(),
        )
    }

    /// `texture.id` — unique per texture, stable for its lifetime.
    pub fn id(&self) -> usize {
        self.1.get()
    }

    /// The handle's liveness, without the handle; see [`TextureOwner`].
    ///
    /// [`TextureOwner`]: super::TextureOwner
    pub(crate) fn owner(&self) -> super::TextureOwner {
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

    /// Edit the float payload in place and bump the version.
    pub fn with_f32_mut<R>(&self, f: impl FnOnce(&mut [f32]) -> R) -> R {
        let mut inner = self.0.borrow_mut();
        inner.version += 1;
        f(&mut inner.data)
    }

    /// Read the float payload.
    pub fn with_f32<R>(&self, f: impl FnOnce(&[f32]) -> R) -> R {
        let inner = self.0.borrow();
        f(&inner.data)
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

/// As `TextureInner`: the float payload has no place in a debug dump.
impl std::fmt::Debug for DataArrayTextureInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataArrayTextureInner")
            .field("data", &super::texture::DataLen(self.data.len()))
            .field("width", &self.width)
            .field("height", &self.height)
            .field("depth", &self.depth)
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
