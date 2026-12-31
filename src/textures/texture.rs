//! Port of `three.js/src/textures/Texture.js` (the 2D path, rung-4 subset).
//!
//! One handle covers both roles the ladder needs: an image loaded from disk and
//! the colour attachment of a `RenderTarget` (`RenderTarget.texture`). Three
//! makes no distinction either — `renderTarget.texture` is a plain `Texture`
//! whose image is filled in by the backend.

use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;

use super::{GpuTexture, TextureId};
use super::{Image, TextureFilter};
use crate::math::{ColorSpace, Transfer};
use crate::math::{Matrix3, Vector2};

fn next_content_id() -> usize {
    thread_local! {
        static CONTENT_ID: Cell<usize> = const { Cell::new(0) };
    }
    CONTENT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

/// `three.js/src/constants.js` wrapping modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrapping {
    /// `ClampToEdgeWrapping` — the `Texture` default.
    ClampToEdge,
    /// `RepeatWrapping`.
    Repeat,
    /// `MirroredRepeatWrapping` — what `rtt()`'s options reach the sampler
    /// with in `webgpu_postprocessing_anamorphic`, and the reason its
    /// horizontal streak folds back instead of clamping at the screen edge.
    MirroredRepeat,
}

/// `Texture.minFilter` — the mip-aware half of the filter pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MinFilter {
    /// `NearestFilter`.
    Nearest,
    /// `NearestMipmapNearestFilter`.
    NearestMipmapNearest,
    /// `NearestMipmapLinearFilter`.
    NearestMipmapLinear,
    /// `LinearFilter`.
    Linear,
    /// `LinearMipmapNearestFilter`.
    LinearMipmapNearest,
    /// `LinearMipmapLinearFilter`, the `Texture` default.
    LinearMipmapLinear,
}

impl MinFilter {
    /// `WebGPUTextureUtils._convertFilterMode()`: every `Nearest*` constant
    /// is `'nearest'`, every `Linear*` one `'linear'`.
    pub fn min(self) -> TextureFilter {
        match self {
            MinFilter::Nearest
            | MinFilter::NearestMipmapNearest
            | MinFilter::NearestMipmapLinear => TextureFilter::Nearest,
            MinFilter::Linear | MinFilter::LinearMipmapNearest | MinFilter::LinearMipmapLinear => {
                TextureFilter::Linear
            }
        }
    }

    /// `WebGPUTextureUtils` maps `*MipmapLinear` to `mipmapFilter: 'linear'`
    /// and everything else to `'nearest'`.
    pub fn mipmap(self) -> TextureFilter {
        match self {
            MinFilter::NearestMipmapLinear | MinFilter::LinearMipmapLinear => TextureFilter::Linear,
            _ => TextureFilter::Nearest,
        }
    }
}

/// One entry of `Texture.mipmaps`: a level the file (or the page) supplies
/// rather than one the renderer generates. The same shape as a cube face,
/// and the same type: `data` is the level's bytes in the texture's GPU
/// format, every array layer of the level one after the other
/// (`KTX2Loader`'s `concat( layerMips )`); for a block-compressed format
/// these are whole blocks, rows of blocks top-down.
pub type Mipmap = Image;

/// The state behind a [`Texture`] handle.
pub struct TextureInner {
    pub(crate) pmrem: super::PmremState,
    /// `texture.image.width`.
    pub width: u32,
    /// `texture.image.height`.
    pub height: u32,
    /// RGBA8 rows, top-down as decoded. `None` for a render-target texture.
    pub data: Option<Vec<u8>>,
    /// `texture.colorSpace`.
    pub color_space: ColorSpace,
    /// `texture.flipY`.
    pub flip_y: bool,
    /// `texture.generateMipmaps`.
    pub generate_mipmaps: bool,
    /// `Texture.mipmapsAutoUpdate` — whether the renderer refills the mip chain
    /// when level 0 changes. `false` leaves the allocated levels alone.
    pub mipmaps_auto_update: bool,
    /// `Texture.mipmaps` — levels supplied by the page or the file, level 0
    /// first. When there are any they are the whole mip chain:
    /// `Textures.getMipLevels()` takes its count from them and nothing is
    /// generated on top (`webgpu_materials_texture_manualmipmap` paints each
    /// level a different colour; a `CompressedTexture` or a KTX2 `DataTexture`
    /// brings its own, and a block-compressed format could not be rendered
    /// into anyway). Each level is in the texture's format, top row first.
    pub mipmaps: Vec<Image>,
    /// `texture.wrapS`.
    pub wrap_s: Wrapping,
    /// `texture.wrapT`.
    pub wrap_t: Wrapping,
    /// `texture.magFilter`.
    pub mag_filter: TextureFilter,
    /// `texture.minFilter`.
    pub min_filter: MinFilter,
    /// `texture.anisotropy`.
    pub anisotropy: u16,
    /// `Texture.offset` / `.repeat` / `.center` / `.rotation` —
    /// `updateMatrix()`'s inputs.
    pub offset: Vector2,
    /// `texture.repeat`.
    pub repeat: Vector2,
    /// `texture.center`.
    pub center: Vector2,
    /// `texture.rotation`.
    pub rotation: f64,
    /// `Texture.matrix`, kept in step with the four above — unless
    /// [`Texture::set_matrix`] has overridden it.
    pub matrix: Matrix3,
    /// `Texture.channel` — which `uv` attribute `TextureNode.getDefaultUV()`
    /// samples along: `uv`, `uv1`, `uv2` or `uv3`. `GLTFLoader` sets it from a
    /// texture reference's `texCoord`.
    pub channel: usize,
    /// `false` for `renderTarget.texture` — the renderer owns the GPU texture.
    pub(crate) own_gpu: bool,
    /// `texture.isExternalTexture`: `gpu` is the caller's `sourceTexture`.
    pub(crate) is_external: bool,
    pub(crate) gpu: GpuTexture,
    /// The format to use if the renderer has to create it (render targets).
    pub format: wgpu::TextureFormat,
    /// `Texture.version` — "starts at 0 and counts how many times
    /// `needsUpdate` is set to true".
    pub version: u32,
    /// Never-reused counter copied by [`Texture::clone_texture`] and minted
    /// afresh whenever the CPU image changes (`set_data`, `set_mipmaps`). Lets
    /// the renderer share one GPU upload across compatible clones.
    pub(crate) content_id: usize,
    /// `image.depth` of a `CompressedArrayTexture` — the layer count. Zero
    /// for every 2-D texture, which is what marks this one as an array: it
    /// is bound as `texture_2d_array<f32>` and sampled with a layer index.
    pub depth: u32,
    /// `Texture.premultiplyAlpha`. Passed to `copy_external_image_to_texture`
    /// for browser image sources on `wasm32`; for CPU and compressed uploads it
    /// is recorded (e.g. from KTX2's `KHR_DF_FLAG_ALPHA_PREMULTIPLIED`) and not
    /// acted on, as three.js' WebGPU backend ignores it there as well.
    pub premultiply_alpha: bool,
    /// `texture.isStorageTexture` — a [`Texture::storage`]: created with
    /// `STORAGE_BINDING` and written by a compute kernel's `textureStore()`.
    /// It starts empty unless [`Texture::set_data`] gave it bytes.
    pub is_storage: bool,
    /// Browser image/canvas/video source for `Queue::copy_external_image_to_texture`.
    #[cfg(target_arch = "wasm32")]
    pub(crate) external_image: Option<wgpu::ExternalImageSource>,
}

/// 2D texture handle (cloning is a handle copy, as in JS).
///
/// # Drawn and live content (`CanvasTexture`)
///
/// There is no separate `CanvasTexture` wrapper type: [`Texture::new`] carries
/// the exact defaults of three.js' `new CanvasTexture( canvas )` (`flip_y =
/// true`, `generate_mipmaps = true`, [`MinFilter::LinearMipmapLinear`],
/// [`TextureFilter::Linear`], [`Wrapping::ClampToEdge`],
/// [`ColorSpace::NoColorSpace`], `premultiply_alpha = false`), and the renderer
/// uploads it on first use without an extra `needsUpdate`.
///
/// - **Label drawn once (CPU RGBA8):** paint into a `Vec<u8>` (top row first,
///   4 bytes per pixel), pass it to [`Texture::new`], and set
///   [`ColorSpace::Srgb`] for colour art or text:
///
///   ```
///   use three_rs::{ColorSpace, Texture};
///
///   let (w, h) = (64, 32);
///   let mut rgba = vec![0u8; (w * h * 4) as usize];
///   for px in rgba.chunks_exact_mut(4) {
///       px.copy_from_slice(&[240, 220, 40, 255]);
///   }
///   let label = Texture::new(w, h, Some(rgba));
///   label.set_color_space(ColorSpace::Srgb);
///   # assert_eq!(label.size(), (64, 32));
///   ```
///
/// - **Screen redrawn every frame (CPU RGBA8):** hand each frame's buffer to
///   [`Texture::set_data`]. At the same size and format, the renderer rewrites
///   the existing `wgpu::Texture` in place and regenerates its mip chain
///   without reallocating or rebuilding views and bind groups. Call
///   [`Texture::set_size`] before `set_data` when dimensions change:
///
///   ```
///   use three_rs::{ColorSpace, Texture};
///
///   let (w, h) = (64, 64);
///   let screen = Texture::new(w, h, Some(vec![0u8; (w * h * 4) as usize]));
///   screen.set_color_space(ColorSpace::Srgb);
///
///   // Inside the per-frame loop:
///   let mut frame = vec![0u8; (w * h * 4) as usize];
///   frame[0..4].copy_from_slice(&[255, 0, 0, 255]);
///   screen.set_data(frame);
///   # assert_eq!(screen.version(), 1);
///   ```
///
/// - **Browser `<canvas>`, `<video>`, `ImageBitmap`, `VideoFrame` (`wasm32`):**
///   construct with `Texture::from_external_image(wgpu::ExternalImageSource::...)`
///   and call [`Texture::set_needs_update`] after redrawing (or
///   `Texture::set_external_image` to swap in a new `VideoFrame` /
///   `ImageBitmap`). The renderer copies directly through WebGPU's
///   `GPUQueue.copyExternalImageToTexture`.
///
/// - **Pixels already on the GPU:** wrap a caller-owned `wgpu::Texture` with
///   [`Texture::external`] for zero-copy sampling (e.g. a dmabuf or video
///   decoder output), or use
///   [`Renderer::copy_texture_to_texture`](crate::Renderer::copy_texture_to_texture)
///   for GPU-to-GPU sub-region copies between renderer-owned textures.
#[derive(Clone)]
pub struct Texture(
    Rc<RefCell<TextureInner>>,
    TextureId,
    // Only graph handles carry the reflector. Its own placeholder has no back edge.
    Option<crate::nodes::reflector_node::Reflector>,
);

/// The id is identity, not content: leaving it out keeps the `Debug` of a
/// binding description — what `examples/dump_wgsl.rs` prints beside the WGSL —
/// a function of the texture itself.
impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Texture").field(&self.0).finish()
    }
}

impl Texture {
    pub(crate) fn with_reflector(
        mut self,
        reflector: crate::nodes::reflector_node::Reflector,
    ) -> Self {
        self.2 = Some(reflector);
        self
    }

    pub(crate) fn reflector(&self) -> Option<&crate::nodes::reflector_node::Reflector> {
        self.2.as_ref()
    }

    /// Invalidate derived PMREMs in every renderer. The underlying upload
    /// follows the usual last-handle lifetime.
    pub fn dispose(self) {
        self.0.borrow_mut().pmrem.owner.take();
    }

    /// `texture.needsPMREMUpdate = true`. Independent of ordinary uploads.
    pub fn set_needs_pmrem_update(&self) {
        self.0.borrow_mut().pmrem.version += 1;
    }

    /// `Texture.pmremVersion`, shared by all handles to this texture.
    pub fn pmrem_version(&self) -> u32 {
        self.0.borrow().pmrem.version
    }

    /// `new Texture()` defaults: `ClampToEdgeWrapping`, `LinearFilter`,
    /// `LinearMipmapLinearFilter`, `RGBAFormat`, `UnsignedByteType`,
    /// `NoColorSpace`, `flipY = true`, `generateMipmaps = true`, anisotropy 1.
    pub fn new(width: u32, height: u32, data: Option<Vec<u8>>) -> Self {
        Self(
            Rc::new(RefCell::new(TextureInner {
                pmrem: Default::default(),
                width,
                height,
                data,
                color_space: ColorSpace::NoColorSpace,
                flip_y: true,
                generate_mipmaps: true,
                mipmaps_auto_update: true,
                mipmaps: Vec::new(),
                wrap_s: Wrapping::ClampToEdge,
                wrap_t: Wrapping::ClampToEdge,
                mag_filter: TextureFilter::Linear,
                min_filter: MinFilter::LinearMipmapLinear,
                anisotropy: 1,
                offset: Vector2::new(0.0, 0.0),
                repeat: Vector2::new(1.0, 1.0),
                center: Vector2::new(0.0, 0.0),
                rotation: 0.0,
                matrix: Matrix3::identity(),
                channel: 0,
                own_gpu: true,
                is_external: false,
                gpu: GpuTexture::Empty,
                format: wgpu::TextureFormat::Rgba8Unorm,
                version: 0,
                content_id: next_content_id(),
                depth: 0,
                premultiply_alpha: false,
                is_storage: false,
                #[cfg(target_arch = "wasm32")]
                external_image: None,
            })),
            TextureId::next(),
            None,
        )
    }

    /// `new CanvasTexture( canvas )`, `new VideoTexture( video )` and
    /// `new VideoFrameTexture()` — a browser image source uploaded through
    /// WebGPU's `GPUQueue.copyExternalImageToTexture` (`wasm32` only).
    ///
    /// Covers every variant of [`wgpu::ExternalImageSource`]:
    /// `HTMLCanvasElement`, `OffscreenCanvas`, `HTMLVideoElement`,
    /// `ImageBitmap`, `HTMLImageElement`, `ImageData` and `VideoFrame`.
    ///
    /// Canvas, bitmap, image and `ImageData` sources keep `Texture` /
    /// `CanvasTexture` defaults (`flip_y = true`, `generate_mipmaps = true`,
    /// [`MinFilter::LinearMipmapLinear`], [`TextureFilter::Linear`],
    /// [`Wrapping::ClampToEdge`], [`ColorSpace::NoColorSpace`],
    /// `premultiply_alpha = false`). `HTMLVideoElement` and `VideoFrame`
    /// sources follow `VideoTexture` (`generate_mipmaps = false`,
    /// [`MinFilter::Linear`]); call [`set_generate_mipmaps`](Self::set_generate_mipmaps)
    /// and [`set_min_filter`](Self::set_min_filter) to opt into mipmaps. Set
    /// [`set_color_space(ColorSpace::Srgb)`](Self::set_color_space) for sRGB
    /// colour content (including video, as three.js' `WebGPURenderer` expects).
    ///
    /// As in three.js, subsequent draws into the source are not polled: call
    /// [`set_needs_update`](Self::set_needs_update) after redrawing a canvas
    /// or when a new video frame is ready, or
    /// [`set_external_image`](Self::set_external_image) to swap in a new
    /// `VideoFrame` or `ImageBitmap`. Resizing a canvas and calling
    /// `set_needs_update` reallocates the GPU texture to the new dimensions.
    /// An unready or unusable source (unloaded or seeking video, incomplete
    /// image, closed `VideoFrame`, zero-sized, no-context, cross-origin tainted
    /// or offscreen-transferred canvas) keeps the previous uploaded frame if
    /// one exists, or binds a 1×1 transparent-black placeholder on first use;
    /// failed copies warn once per texture `version` rather than panicking.
    /// Once such a source becomes usable, call `set_needs_update` again to
    /// upload it.
    /// Clones of a browser-source texture do not share GPU uploads, matching
    /// three.js' `WebGPURenderer`.
    #[cfg(target_arch = "wasm32")]
    pub fn from_external_image(source: wgpu::ExternalImageSource) -> Self {
        let is_video = matches!(
            source,
            wgpu::ExternalImageSource::HTMLVideoElement(_)
                | wgpu::ExternalImageSource::VideoFrame(_)
        );
        let (width, height) = external_image_ready_size(&source).unwrap_or((1, 1));
        let texture = Self::new(width, height, None);
        {
            let mut inner = texture.0.borrow_mut();
            if is_video {
                inner.generate_mipmaps = false;
                inner.min_filter = MinFilter::Linear;
            }
            inner.external_image = Some(source);
        }
        texture
    }

    /// Replaces this texture's browser image source (e.g. a fresh WebCodecs
    /// `VideoFrame` or `ImageBitmap`, the port's `VideoFrameTexture.setFrame`),
    /// mints a fresh content id so siblings keep their upload, and bumps
    /// `version` so the next render copies from the new source.
    ///
    /// Panics on a [`Texture::external`] or render-target texture that the
    /// renderer does not own.
    #[cfg(target_arch = "wasm32")]
    pub fn set_external_image(&self, source: wgpu::ExternalImageSource) {
        assert!(
            self.0.borrow().own_gpu,
            "three-rs: set_external_image on a texture the renderer does not own \
             (an external texture, or a render target's)"
        );
        let mut inner = self.0.borrow_mut();
        // An unready source keeps the size of the frame that stays on screen.
        if let Some((width, height)) = external_image_ready_size(&source) {
            inner.width = width;
            inner.height = height;
        }
        inner.data = None;
        inner.mipmaps.clear();
        inner.external_image = Some(source);
        inner.bump_content_id();
        inner.version += 1;
    }

    /// The texture behind a render target's colour attachment: no image data,
    /// no mipmaps, `flipY` irrelevant, and `minFilter = LinearFilter` (which is
    /// what `RenderTarget`'s options set).
    pub fn render_target(width: u32, height: u32, format: wgpu::TextureFormat) -> Self {
        let texture = Self::new(width, height, None);
        {
            let mut inner = texture.0.borrow_mut();
            inner.generate_mipmaps = false;
            inner.min_filter = MinFilter::Linear;
            inner.own_gpu = false;
            inner.format = format;
        }
        texture
    }

    /// `new StorageTexture( width, height )` (`renderers/common/StorageTexture.js`):
    /// a `Texture` with no image, `LinearFilter` on both filters and
    /// `isStorageTexture = true`. `generateMipmaps` keeps `Texture`'s `true`,
    /// so the GPU texture has the full chain; three regenerates it after a
    /// kernel has stored into level 0, before the next draw that samples it
    /// (`Bindings._update()`'s `needsMipmap`), and so does the renderer here.
    ///
    /// `rgba8unorm` by default; `set_texture_type( TextureType::HalfFloat )`
    /// makes it `rgba16float`, as `texture.type = HalfFloatType` does. Either
    /// is a format WebGPU allows as a write-only storage texture on every
    /// backend, which is what `webgpu_compute_texture*` bind it as.
    pub fn storage(width: u32, height: u32) -> Self {
        let texture = Self::new(width, height, None);
        {
            let mut inner = texture.0.borrow_mut();
            inner.min_filter = MinFilter::Linear;
            inner.is_storage = true;
        }
        texture
    }

    /// `new StorageArrayTexture( width, height, depth )`: a [`Texture::storage`]
    /// of `depth` layers, with `mipmapsAutoUpdate = false`. A kernel writes it
    /// with [`texture_store_layer`](crate::nodes::tsl::texture_store_layer) and
    /// a material samples it with [`texture_array`](crate::nodes::tsl::texture_array).
    pub fn storage_array(width: u32, height: u32, depth: u32) -> Self {
        let texture = Self::storage(width, height);
        texture.set_mipmaps_auto_update(false);
        texture.set_array_size(width, height, depth);
        texture
    }

    /// `storageArrayTexture.setSize( width, height, depth )`: a changed size
    /// replaces the GPU texture, contents included, at its next use.
    pub fn set_array_size(&self, width: u32, height: u32, depth: u32) {
        assert!(
            depth >= 1,
            "three-rs: an array texture has at least one layer"
        );
        let mut inner = self.0.borrow_mut();
        if (inner.width, inner.height, inner.depth) != (width, height, depth) {
            inner.width = width;
            inner.height = height;
            inner.depth = depth;
            inner.version += 1;
        }
    }

    /// `texture.isStorageTexture`.
    pub fn is_storage(&self) -> bool {
        self.0.borrow().is_storage
    }

    /// `new ExternalTexture( sourceTexture )` — a `wgpu::Texture` the caller
    /// created and goes on owning, wrapped so a material can sample it.
    ///
    /// This is how a host that already has GPU textures hands them to the
    /// scene: a Wayland compositor imports a client's dmabuf as a
    /// `wgpu::Texture` and wraps it here, and the renderer samples the client's
    /// pixels with no copy and no upload. Pair it with
    /// [`Renderer::with_device`](crate::renderer::Renderer::with_device), since
    /// the texture only works on the device it was created on.
    ///
    /// Size and format are taken from the wgpu texture, so they cannot drift
    /// from it. `own_gpu = false`: the renderer never re-creates, re-uploads or
    /// destroys it, and never generates mipmaps into it — the handle is a
    /// refcount, so the underlying texture lives as long as either side holds
    /// one. Filters and wrapping are `Texture`'s: `LinearFilter`,
    /// `LinearMipmapLinearFilter` over whatever levels `gpu` has, and
    /// `ClampToEdgeWrapping`.
    ///
    /// The GPU decodes `*Srgb` formats on sample. The format must use that
    /// suffix exactly when `color_space` uses the sRGB transfer function.
    pub fn external(gpu: wgpu::Texture, color_space: ColorSpace) -> Self {
        let texture = Self::new(0, 0, None);
        {
            let mut inner = texture.0.borrow_mut();
            inner.color_space = color_space;
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.own_gpu = false;
            inner.is_external = true;
            inner.set_source_texture(gpu);
        }
        texture
    }

    /// `texture.sourceTexture = gpu` on an [`external`](Self::external)
    /// texture: the next frame samples `gpu`, such as the next buffer of a
    /// swapchain. Size and format follow it.
    ///
    /// Clones made with [`clone_texture`](Self::clone_texture) keep the source
    /// they have, as in three.js. The new format must keep the sample type the
    /// texture's materials were built for, or they need `set_needs_update()`.
    ///
    /// Panics if this is not an external texture, or `gpu` is not one
    /// [`external`](Self::external) accepts.
    pub fn set_source_texture(&self, gpu: wgpu::Texture) {
        let mut inner = self.0.borrow_mut();
        assert!(
            inner.is_external,
            "three-rs: set_source_texture() is for Texture::external()"
        );
        inner.set_source_texture(gpu);
        inner.version += 1;
    }

    /// `new DataTexture( new Float32Array( data ), width, height, RedFormat,
    /// FloatType )` — the SDF atlas texture lib3's `VectorFontAtlas` hands to
    /// `texture()`.
    ///
    /// `DataTexture`'s constructor differs from `Texture`'s in three places
    /// (`DataTexture.js`): `flipY = false`, `generateMipmaps = false` and
    /// `minFilter = magFilter = NearestFilter`; lib3 then sets both filters back
    /// to `LinearFilter`, which is what this builds. The colour space stays
    /// `NoColorSpace` — the field is distance, not colour, and tagging it sRGB
    /// would put a transfer function on the SDF (plan §5.3).
    pub fn data_r32float(width: u32, height: u32, data: &[f32]) -> Self {
        assert_eq!(
            data.len() as u32,
            width * height,
            "three-rs: a RedFormat DataTexture holds one float per texel"
        );
        let texture = Self::new(width, height, Some(bytemuck::cast_slice(data).to_vec()));
        {
            let mut inner = texture.0.borrow_mut();
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.mag_filter = TextureFilter::Linear;
            inner.min_filter = MinFilter::Linear;
            inner.format = wgpu::TextureFormat::R32Float;
        }
        texture
    }

    /// `new DataTexture( new Uint16Array( data ), width, height, RedFormat,
    /// HalfFloatType )` — one binary16 bit pattern per texel (`r16float`),
    /// the format of `ImportanceSampledEnvironment`'s CDF tables.
    ///
    /// Keeps all of `DataTexture`'s defaults, as [`data_r8`](Self::data_r8)
    /// does: `flipY = false`, `generateMipmaps = false` and `NearestFilter`
    /// on both sides; set the filters afterwards for a filtered lookup.
    pub fn data_r16float(width: u32, height: u32, data: &[u16]) -> Self {
        assert_eq!(
            data.len() as u32,
            width * height,
            "three-rs: a RedFormat HalfFloatType DataTexture holds one half per texel"
        );
        let texture = Self::new(width, height, Some(bytemuck::cast_slice(data).to_vec()));
        {
            let mut inner = texture.0.borrow_mut();
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.mag_filter = TextureFilter::Nearest;
            inner.min_filter = MinFilter::Nearest;
            inner.format = wgpu::TextureFormat::R16Float;
        }
        texture
    }

    /// `new DataTexture( new Uint8Array( data ), width, height, RedFormat )` —
    /// `webgpu_materials_toon`'s gradient maps, one byte per texel
    /// (`r8unorm`).
    ///
    /// Unlike [`data_r32float`](Self::data_r32float) this keeps all of
    /// `DataTexture`'s own defaults: `NearestFilter` on both sides, which makes
    /// the map unfilterable (`is_unfilterable`), so
    /// three binds it with no sampler and reads it with `textureLoad`. That is
    /// what gives a toon ramp its hard steps.
    pub fn data_r8(width: u32, height: u32, data: &[u8]) -> Self {
        assert_eq!(
            data.len() as u32,
            width * height,
            "three-rs: a RedFormat UnsignedByteType DataTexture holds one byte per texel"
        );
        let texture = Self::new(width, height, Some(data.to_vec()));
        {
            let mut inner = texture.0.borrow_mut();
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.mag_filter = TextureFilter::Nearest;
            inner.min_filter = MinFilter::Nearest;
            inner.format = wgpu::TextureFormat::R8Unorm;
        }
        texture
    }

    /// `new DataTexture( new Uint8Array( data ), width, height )` — the
    /// defaults, `RGBAFormat` + `UnsignedByteType` (`rgba8unorm`, or
    /// `rgba8unorm-srgb` once the colour space is set to sRGB), with
    /// `DataTexture`'s own `flipY = false`, `generateMipmaps = false` and
    /// `NearestFilter` on both sides. `webgpu_textures_partialupdate`'s
    /// source for `copyTextureToTexture`.
    pub fn data_rgba8(width: u32, height: u32, data: Vec<u8>) -> Self {
        assert_eq!(
            data.len() as u32,
            width * height * 4,
            "three-rs: an RGBA UnsignedByteType DataTexture holds four bytes per texel"
        );
        let texture = Self::new(width, height, Some(data));
        {
            let mut inner = texture.0.borrow_mut();
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.mag_filter = TextureFilter::Nearest;
            inner.min_filter = MinFilter::Nearest;
        }
        texture
    }

    /// `new DataTexture( new Uint16Array( data ), width, height, RGBAFormat,
    /// HalfFloatType )` — what `DataTextureLoader` builds from
    /// [`HdrLoader::parse`](crate::loaders::HdrLoader::parse)'s half-float
    /// result.
    ///
    /// `DataTexture`'s constructor differs from `Texture`'s in three places
    /// (`DataTexture.js`): `flipY = false`, `generateMipmaps = false` and
    /// `minFilter = magFilter = NearestFilter`. `HDRLoader`'s `texData` then
    /// sets both filters back to `LinearFilter` and `flipY` to true, which
    /// [`HdrLoader::load`](crate::loaders::HdrLoader::load) does; the cube
    /// loader leaves `flipY` at the `DataTexture` default. The colour space
    /// is `NoColorSpace` here, and the loaders then set
    /// `LinearSRGBColorSpace`. Neither carries a transfer function, so
    /// `rgba16float` is the right format and nothing is applied on sample.
    ///
    /// `data` is one binary16 bit pattern per channel, four per texel, which is
    /// the `Uint16Array` upstream hands `write_texture` unchanged.
    pub fn data_rgba16float(width: u32, height: u32, data: &[u16]) -> Self {
        Self::data_float(
            width,
            height,
            wgpu::TextureFormat::Rgba16Float,
            bytemuck::cast_slice(data),
        )
    }

    /// `new DataTexture( new Float32Array( data ), width, height, RGBAFormat,
    /// FloatType )` — the `FloatType` half of the same loader.
    pub fn data_rgba32float(width: u32, height: u32, data: &[f32]) -> Self {
        Self::data_float(
            width,
            height,
            wgpu::TextureFormat::Rgba32Float,
            bytemuck::cast_slice(data),
        )
    }

    /// The `DataTexture` defaults shared by floating-point RG and RGBA textures.
    pub(crate) fn data_float(
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        bytes: &[u8],
    ) -> Self {
        let texel_bytes = format.block_copy_size(None).expect("float color format");
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(texel_bytes as usize));
        assert_eq!(
            expected,
            Some(bytes.len()),
            "three-rs: wrong {format:?} data length"
        );
        let texture = Self::new(width, height, Some(bytes.to_vec()));
        {
            let mut inner = texture.0.borrow_mut();
            inner.flip_y = false;
            inner.generate_mipmaps = false;
            inner.mag_filter = TextureFilter::Linear;
            inner.min_filter = MinFilter::Linear;
            inner.format = format;
        }
        texture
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

    /// `Texture.clone()` — `new Texture().copy( this )`: a second texture over
    /// the same image, with its own id, sampler state, uv transform and
    /// `channel` (`Clone` is JS' handle copy).
    ///
    /// At three.js `5f610f5`, `Texture.clone()` shares `TextureSource`, so
    /// replacing the image on one clone updates its siblings, and only three.js'
    /// WebGL renderer shares GPU uploads (`WebGPURenderer` uploads per
    /// `Texture`). Here each clone keeps its own CPU image (`TextureInner::data`),
    /// while uploaded 2D and compressed clones share one `wgpu::Texture` and one
    /// upload whenever their content id and upload-affecting settings (`format`,
    /// `flip_y`, `mipmaps`, size, `depth`) match; sampler state, uv transforms
    /// and `channel` stay per clone. Changes to image data or upload settings
    /// take effect on first use or when `version` moves (`set_data`,
    /// `set_needs_update`), splitting from siblings if needed; storage,
    /// render-target, external, browser external-image (`wasm32`) and
    /// `copy_texture_to_texture` destination textures do not share uploads.
    pub fn clone_texture(&self) -> Self {
        let inner = self.0.borrow();
        #[cfg(target_arch = "wasm32")]
        let content_id = if inner.external_image.is_some() {
            next_content_id()
        } else {
            inner.content_id
        };
        #[cfg(not(target_arch = "wasm32"))]
        let content_id = inner.content_id;
        Self(
            Rc::new(RefCell::new(TextureInner {
                pmrem: Default::default(),
                width: inner.width,
                height: inner.height,
                data: inner.data.clone(),
                color_space: inner.color_space,
                flip_y: inner.flip_y,
                generate_mipmaps: inner.generate_mipmaps,
                mipmaps_auto_update: inner.mipmaps_auto_update,
                // `Texture.copy()`: `this.mipmaps = source.mipmaps.slice( 0 )`.
                mipmaps: inner.mipmaps.clone(),
                wrap_s: inner.wrap_s,
                wrap_t: inner.wrap_t,
                mag_filter: inner.mag_filter,
                min_filter: inner.min_filter,
                anisotropy: inner.anisotropy,
                offset: inner.offset,
                repeat: inner.repeat,
                center: inner.center,
                rotation: inner.rotation,
                matrix: inner.matrix,
                channel: inner.channel,
                own_gpu: inner.own_gpu,
                is_external: inner.is_external,
                // `ExternalTexture.copy()`: `this.sourceTexture = source.sourceTexture`.
                gpu: if inner.is_external {
                    inner.gpu.clone()
                } else {
                    GpuTexture::Empty
                },
                format: inner.format,
                version: inner.version,
                content_id,
                depth: inner.depth,
                premultiply_alpha: inner.premultiply_alpha,
                is_storage: inner.is_storage,
                #[cfg(target_arch = "wasm32")]
                external_image: inner.external_image.clone(),
            })),
            TextureId::next(),
            None,
        )
    }

    /// `Texture.channel`.
    pub fn channel(&self) -> usize {
        self.0.borrow().channel
    }

    /// `texture.channel = n`. Panics for channels without a UV accessor.
    pub fn set_channel(&self, channel: usize) {
        assert!(
            self.try_set_channel(channel),
            "three-rs: Texture.channel {channel} has no uv accessor"
        );
    }

    pub(crate) fn try_set_channel(&self, channel: usize) -> bool {
        if channel >= crate::nodes::tsl::UV_ACCESSORS.len() {
            return false;
        }
        self.0.borrow_mut().channel = channel;
        true
    }

    /// `texture.colorSpace = SRGBColorSpace`. As with `CubeTexture`, the
    /// transfer function is applied by the GPU on sample — the format becomes
    /// `rgba8unorm-srgb` and `WGSLNodeBuilder.needsToWorkingColorSpace()` stays
    /// false, so no colour-space node appears in the generated WGSL.
    ///
    /// `WebGPUTextureUtils.getFormat()` picks the `-srgb` twin of whatever
    /// the format is — `rgba8unorm-srgb`, `bc7-rgba-unorm-srgb`,
    /// `astc-4x4-unorm-srgb` — and leaves a format that has none (the float
    /// formats, BC4/BC5/BC6H) alone, which is what wgpu's
    /// `add_srgb_suffix` / `remove_srgb_suffix` do.
    pub fn set_color_space(&self, color_space: ColorSpace) {
        let mut inner = self.0.borrow_mut();
        inner.color_space = color_space;
        inner.format = match color_space.transfer() {
            Transfer::Srgb => inner.format.add_srgb_suffix(),
            Transfer::Linear => inner.format.remove_srgb_suffix(),
        };
    }

    /// `texture.colorSpace`.
    pub fn color_space(&self) -> ColorSpace {
        self.0.borrow().color_space
    }

    /// `texture.flipY` — an upload-time concern only. `Texture.updateMatrix()`
    /// goes through `Matrix3.setUvTransform( offset, repeat, rotation, center )`,
    /// which has no `flipY` term, so the texture matrix is unaffected.
    pub fn set_flip_y(&self, flip_y: bool) {
        self.0.borrow_mut().flip_y = flip_y;
    }

    /// `texture.generateMipmaps = value`.
    pub fn set_generate_mipmaps(&self, generate_mipmaps: bool) {
        self.0.borrow_mut().generate_mipmaps = generate_mipmaps;
    }

    /// `texture.mipmapsAutoUpdate = value`.
    pub fn set_mipmaps_auto_update(&self, mipmaps_auto_update: bool) {
        self.0.borrow_mut().mipmaps_auto_update = mipmaps_auto_update;
    }

    /// `texture.mipmaps[ i ] = image` for every level at once. The levels
    /// must halve from the texture's own size down, as WebGPU's mip chain
    /// does; the upload writes each into its level and generates none.
    pub fn set_mipmaps(&self, mipmaps: Vec<Image>) {
        let mut inner = self.0.borrow_mut();
        for (level, image) in mipmaps.iter().enumerate() {
            let expected = (
                (inner.width >> level).max(1),
                (inner.height >> level).max(1),
            );
            assert_eq!(
                (image.width, image.height),
                expected,
                "three-rs: mipmap level {level} has the wrong size"
            );
        }
        inner.bump_content_id();
        #[cfg(target_arch = "wasm32")]
        if !mipmaps.is_empty() {
            inner.external_image = None;
        }
        inner.mipmaps = mipmaps;
    }

    /// `texture.minFilter = value`.
    pub fn set_min_filter(&self, min_filter: MinFilter) {
        self.0.borrow_mut().min_filter = min_filter;
    }

    /// `texture.magFilter = value`.
    pub fn set_mag_filter(&self, mag_filter: TextureFilter) {
        self.0.borrow_mut().mag_filter = mag_filter;
    }

    /// `WGSLNodeBuilder.isUnfilterable( texture )`'s `minFilter ===
    /// NearestFilter && magFilter === NearestFilter` clause — the one a plain
    /// colour texture can hit.
    ///
    /// A texture that is read with no interpolation at all is bound with a
    /// `non-filtering` sample type and no sampler beside it, and every tap on
    /// it is a `textureLoad` against `textureDimensions` rather than a
    /// `textureSample`. That is not an optimisation: it is what
    /// `webgpu_mrt`'s `pass( scene, camera, { minFilter: NearestFilter,
    /// magFilter: NearestFilter } )` buys, and the generated composite shader
    /// looks different because of it.
    ///
    /// Three compares against `NearestFilter` exactly, so
    /// `NearestMipmapNearest` and the rest stay filterable; `MinFilter::min()`
    /// would collapse them, which is why this reads the variant.
    pub(crate) fn is_unfilterable(&self) -> bool {
        let inner = self.0.borrow();
        inner.min_filter == MinFilter::Nearest && inner.mag_filter == TextureFilter::Nearest
    }

    /// Borrows the texture's full state.
    pub fn borrow(&self) -> Ref<'_, TextureInner> {
        self.0.borrow()
    }

    /// The shared state behind every handle to this texture.
    pub(crate) fn inner(&self) -> &Rc<RefCell<TextureInner>> {
        &self.0
    }

    pub(crate) fn borrow_mut_inner(&self) -> std::cell::RefMut<'_, TextureInner> {
        self.0.borrow_mut()
    }

    /// `( texture.wrapS, texture.wrapT )`.
    pub fn wrapping(&self) -> (Wrapping, Wrapping) {
        let inner = self.0.borrow();
        (inner.wrap_s, inner.wrap_t)
    }

    /// `texture.wrapS = texture.wrapT = wrapping`.
    pub fn set_wrapping(&self, wrap_s: Wrapping, wrap_t: Wrapping) {
        let mut inner = self.0.borrow_mut();
        inner.wrap_s = wrap_s;
        inner.wrap_t = wrap_t;
    }

    /// `texture.anisotropy = n`.
    pub fn set_anisotropy(&self, anisotropy: u16) {
        self.0.borrow_mut().anisotropy = anisotropy;
    }

    /// `texture.repeat.set( x, y )` — and `updateMatrix()`, which three.js runs
    /// for us every frame because `matrixAutoUpdate` is on by default.
    pub fn set_repeat(&self, x: f64, y: f64) {
        self.0.borrow_mut().repeat = Vector2::new(x, y);
        self.update_matrix();
    }

    /// `texture.offset.set( x, y )`.
    pub fn set_offset(&self, x: f64, y: f64) {
        self.0.borrow_mut().offset = Vector2::new(x, y);
        self.update_matrix();
    }

    /// `texture.center.set( x, y )`.
    pub fn set_center(&self, x: f64, y: f64) {
        self.0.borrow_mut().center = Vector2::new(x, y);
        self.update_matrix();
    }

    /// `texture.rotation = theta`.
    pub fn set_rotation(&self, rotation: f64) {
        self.0.borrow_mut().rotation = rotation;
        self.update_matrix();
    }

    /// `Texture.updateMatrix()`.
    pub fn update_matrix(&self) {
        let mut inner = self.0.borrow_mut();
        let (offset, repeat, center, rotation) =
            (inner.offset, inner.repeat, inner.center, inner.rotation);
        inner.matrix.set_uv_transform(
            offset.x, offset.y, repeat.x, repeat.y, rotation, center.x, center.y,
        );
    }

    /// `texture.matrix.set( … )` with `texture.matrixAutoUpdate = false` — the
    /// escape hatch `GLTFTextureTransformExtension` uses, because glTF composes
    /// its uv transform as `T * R * S` and three.js as `T * S * R`. There is no
    /// `matrixAutoUpdate` field here: only the `set_offset` family rebuilds the
    /// matrix, so an override simply has to be the last write.
    pub fn set_matrix(&self, matrix: Matrix3) {
        self.0.borrow_mut().matrix = matrix;
    }

    /// `Texture.matrix` — what `TextureNode.setupUV()` multiplies the UV by.
    pub fn matrix(&self) -> Matrix3 {
        self.0.borrow().matrix
    }

    /// `( texture.image.width, texture.image.height )`.
    pub fn size(&self) -> (u32, u32) {
        let inner = self.0.borrow();
        (inner.width, inner.height)
    }

    /// `texture.image.width = width; texture.image.height = height`.
    pub fn set_size(&self, width: u32, height: u32) {
        let mut inner = self.0.borrow_mut();
        inner.width = width;
        inner.height = height;
    }

    /// The byte length one full mip-0 image of this texture takes: `width *
    /// height * the format's texel size`, which is what [`set_data`] asserts
    /// and what the renderer uploads.
    ///
    /// [`set_data`]: Self::set_data
    pub fn data_len(&self) -> usize {
        let inner = self.0.borrow();
        let bytes_per_texel = inner
            .format
            .block_copy_size(None)
            .expect("three-rs: the texture format has no single block size")
            as usize;
        inner.width as usize * inner.height as usize * bytes_per_texel
    }

    /// `texture.image.data.set( data ); texture.needsUpdate = true` — new
    /// pixels for a texture that has already been uploaded, at the same size
    /// and format.
    ///
    /// This is the per-frame path for a texture whose contents change but whose
    /// allocation should not: a screencast frame, an shm client buffer, a video
    /// texture. When the upload is not shared with another clone (and its
    /// descriptor still fits), the renderer writes the bytes into the GPU
    /// texture it already has (and regenerates the mip chain if
    /// `generate_mipmaps`) instead of destroying and re-creating it, so the
    /// texture, its view and the bind groups built from it survive; a shared
    /// clone allocates its own GPU texture so siblings keep their pixels.
    ///
    /// Unlike `Material::set_needs_update`, no separate call is needed: setting
    /// the data *is* the change, so this bumps the version itself. Panics if
    /// `data` is not exactly [`data_len`](Self::data_len) bytes — a short
    /// buffer would otherwise shear or tear the image rather than fail.
    ///
    /// Calling it on a [`Texture::external`] or a render target's texture is a
    /// mistake: the renderer does not own those and will not upload into them.
    pub fn set_data(&self, data: Vec<u8>) {
        assert!(
            !self.is_array(),
            "three-rs: set_data on an array texture is not supported"
        );
        let expected = self.data_len();
        assert_eq!(
            data.len(),
            expected,
            "three-rs: set_data got {} bytes for a {:?} texture that holds {expected}",
            data.len(),
            self.size(),
        );
        assert!(
            self.0.borrow().own_gpu,
            "three-rs: set_data on a texture the renderer does not own \
             (an external texture, or a render target's) — write to the \
             wgpu::Texture directly"
        );
        let mut inner = self.0.borrow_mut();
        inner.data = Some(data);
        #[cfg(target_arch = "wasm32")]
        {
            inner.external_image = None;
        }
        inner.bump_content_id();
        inner.version += 1;
    }

    /// `texture.needsUpdate = true`: bump the version so the next frame
    /// reconciles this texture's GPU upload against its current image and
    /// upload settings.
    pub fn set_needs_update(&self) {
        self.0.borrow_mut().version += 1;
    }

    /// For browser external images (`wasm32`), checks readiness and returns
    /// `Some(Some((w, h)))` when ready or `Some(None)` when unready. Always
    /// `None` for CPU textures and off `wasm32`.
    pub(crate) fn external_image_state(&self) -> Option<Option<(u32, u32)>> {
        #[cfg(target_arch = "wasm32")]
        {
            self.0
                .borrow()
                .external_image
                .as_ref()
                .map(external_image_ready_size)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }

    /// `Texture.version` — how many times this texture has been marked changed.
    pub fn version(&self) -> u32 {
        self.0.borrow().version
    }

    pub(crate) fn set_gpu(&self, gpu: wgpu::Texture) {
        self.0.borrow_mut().gpu = GpuTexture::Owned(gpu);
    }

    /// Another renderer may have selected its own upload since our last draw.
    pub(crate) fn rebind_upload(&self, gpu: &Rc<wgpu::Texture>) {
        let current = match &self.0.borrow().gpu {
            GpuTexture::Cached(weak) => weak.as_ptr() == Rc::as_ptr(gpu),
            // Native wgpu ids are local to an instance.
            GpuTexture::Pinned(owned) => Rc::ptr_eq(owned, gpu),
            GpuTexture::Empty | GpuTexture::Owned(_) => false,
        };
        if !current {
            self.bind_upload(gpu);
        }
    }

    pub(crate) fn bind_upload(&self, gpu: &Rc<wgpu::Texture>) {
        let mut inner = self.0.borrow_mut();
        inner.gpu = if !inner.is_storage && (inner.data.is_some() || !inner.mipmaps.is_empty()) {
            GpuTexture::Cached(Rc::downgrade(gpu))
        } else {
            GpuTexture::Pinned(gpu.clone())
        };
    }

    pub(crate) fn clear_gpu(&self) {
        self.0.borrow_mut().gpu = GpuTexture::Empty;
    }

    pub(crate) fn has_gpu(&self) -> bool {
        self.0.borrow().gpu.get().is_some()
    }

    /// Exchange the GPU textures behind two handles, leaving both identities —
    /// and everything keyed on them — where they are. This is the port's half
    /// of `PassNode.toggleTexture()`; see
    /// [`RenderTarget::toggle_texture`](crate::renderer::RenderTarget::toggle_texture)
    /// for why the swap is on this end and not on the node's.
    pub(crate) fn swap_gpu(&self, other: &Texture) {
        if Rc::ptr_eq(&self.0, &other.0) {
            return;
        }
        std::mem::swap(&mut self.0.borrow_mut().gpu, &mut other.0.borrow_mut().gpu);
    }

    /// Runs `f` with the uploaded GPU texture. Panics if the texture has not
    /// been uploaded yet or its renderer-owned upload expired.
    ///
    /// Compatible clones from [`clone_texture`](Self::clone_texture) share the
    /// same underlying `wgpu::Texture` handle. In a browser, keep a wgpu
    /// clone alive while using its raw JavaScript texture or recording host
    /// commands through submission. On renderer-owned browser textures,
    /// `wgpu::Texture::destroy()` does nothing. The last wgpu owner releases GPU memory.
    pub fn with_gpu<R>(&self, f: impl FnOnce(&wgpu::Texture) -> R) -> R {
        let gpu = self
            .0
            .borrow()
            .gpu
            .get()
            .expect("three-rs: texture not uploaded");
        f(&gpu)
    }

    /// The GPU format this texture uploads as, or renders into.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.0.borrow().format
    }

    /// Sets the GPU format to use if the renderer has to create the texture —
    /// a render target's attachment.
    pub fn set_format(&self, format: wgpu::TextureFormat) {
        self.0.borrow_mut().format = format;
    }

    /// `texture.type = UnsignedByteType` — three.js names a render target
    /// attachment's storage by its data type, and
    /// `WebGPUTextureUtils.getFormat()` turns that into the GPU format. Set it
    /// on an attachment of a `PassNode`'s target before the first frame, the
    /// way `webgpu_postprocessing_bloom_emissive` sets it on the `emissive`
    /// output so the bloom chain reads an LDR texture.
    ///
    /// Panics for a depth type, as `color_gpu_format()` does.
    pub fn set_texture_type(&self, texture_type: crate::textures::TextureType) {
        self.set_format(texture_type.color_gpu_format());
    }

    /// `Texture.mipmapCount` — `floor( log2( max( w, h ) ) ) + 1`, or the
    /// length of `mipmaps` when the texture brings its own.
    pub fn mip_level_count(&self) -> u32 {
        let inner = self.0.borrow();
        // `Textures.getMipLevels()`: `texture.mipmaps.length` when the page
        // supplied levels, whatever `generateMipmaps` says.
        if !inner.mipmaps.is_empty() {
            return inner.mipmaps.len() as u32;
        }
        if !inner.generate_mipmaps {
            return 1;
        }
        let max = inner.width.max(inner.height) as f64;
        (max.log2().floor() as u32) + 1
    }
}

impl TextureInner {
    /// Adopts the caller's texture, after checking it can stand in for this one.
    fn set_source_texture(&mut self, gpu: wgpu::Texture) {
        assert_eq!(
            gpu.dimension(),
            wgpu::TextureDimension::D2,
            "three-rs: an external Texture is a 2D texture"
        );
        assert_eq!(
            gpu.depth_or_array_layers(),
            1,
            "three-rs: an external Texture is a single layer"
        );
        assert_eq!(
            gpu.sample_count(),
            1,
            "three-rs: an external Texture is not multisampled"
        );
        assert!(
            gpu.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING),
            "three-rs: an external Texture must be created with TEXTURE_BINDING"
        );
        let format = gpu.format();
        assert_eq!(
            format.is_srgb(),
            self.color_space.transfer() == Transfer::Srgb,
            "three-rs: {format:?} and {:?} disagree about the transfer function",
            self.color_space
        );
        self.width = gpu.width();
        self.height = gpu.height();
        self.format = format;
        self.gpu = GpuTexture::Owned(gpu);
    }

    /// Mint a fresh content id after replacing the CPU image.
    pub(crate) fn bump_content_id(&mut self) {
        self.content_id = next_content_id();
    }
}

/// The derived `Debug` printed every byte of `data` — megabytes for an SDF
/// atlas, and the program cache key used to be a `format!( "{:?}" )` of a
/// binding description that reaches here. The length stands in for the pixels.
impl std::fmt::Debug for TextureInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut ds = f.debug_struct("TextureInner");
        ds.field("width", &self.width)
            .field("height", &self.height)
            .field("data", &self.data.as_ref().map(|data| DataLen(data.len())))
            .field("color_space", &self.color_space)
            .field("flip_y", &self.flip_y)
            .field("generate_mipmaps", &self.generate_mipmaps)
            .field("mipmaps_auto_update", &self.mipmaps_auto_update)
            .field("mipmaps", &self.mipmaps.len())
            .field("wrap_s", &self.wrap_s)
            .field("wrap_t", &self.wrap_t)
            .field("mag_filter", &self.mag_filter)
            .field("min_filter", &self.min_filter)
            .field("anisotropy", &self.anisotropy)
            .field("offset", &self.offset)
            .field("repeat", &self.repeat)
            .field("center", &self.center)
            .field("rotation", &self.rotation)
            .field("matrix", &self.matrix)
            .field("own_gpu", &self.own_gpu)
            .field("is_external", &self.is_external)
            .field("gpu", &self.gpu)
            .field("format", &self.format)
            .field("depth", &self.depth)
            .field("premultiply_alpha", &self.premultiply_alpha)
            .field("is_storage", &self.is_storage);
        #[cfg(target_arch = "wasm32")]
        ds.field("external_image", &self.external_image.is_some());
        ds.finish()
    }
}

/// Pixel dimensions of a browser [`wgpu::ExternalImageSource`] when its
/// media/image/frame metadata reports a non-empty frame, or `None` for an
/// unloaded/seeking video, incomplete image, closed `VideoFrame`, or
/// zero-sized source. Other copy failures (no-context, cross-origin tainted,
/// or offscreen-transferred canvases) are caught when calling
/// `GPUQueue.copyExternalImageToTexture`.
#[cfg(target_arch = "wasm32")]
fn external_image_ready_size(source: &wgpu::ExternalImageSource) -> Option<(u32, u32)> {
    let (width, height) = match source {
        wgpu::ExternalImageSource::HTMLVideoElement(video) => {
            if video.ready_state() < web_sys::HtmlMediaElement::HAVE_CURRENT_DATA {
                return None;
            }
            (video.video_width(), video.video_height())
        }
        wgpu::ExternalImageSource::HTMLImageElement(image) => {
            if !image.complete() {
                return None;
            }
            (image.natural_width(), image.natural_height())
        }
        wgpu::ExternalImageSource::VideoFrame(frame) => {
            if frame.coded_width() == 0 || frame.coded_height() == 0 {
                return None;
            }
            (frame.display_width(), frame.display_height())
        }
        wgpu::ExternalImageSource::HTMLCanvasElement(canvas) => (canvas.width(), canvas.height()),
        wgpu::ExternalImageSource::OffscreenCanvas(canvas) => (canvas.width(), canvas.height()),
        wgpu::ExternalImageSource::ImageBitmap(bitmap) => (bitmap.width(), bitmap.height()),
        wgpu::ExternalImageSource::ImageData(data) => (data.width(), data.height()),
    };
    (width > 0 && height > 0).then_some((width, height))
}

/// `data: 1048576 bytes` in place of a million numbers.
pub(crate) struct DataLen(pub usize);

impl std::fmt::Debug for DataLen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(width: u32, height: u32) -> Texture {
        Texture::new(
            width,
            height,
            Some(vec![0u8; (width * height * 4) as usize]),
        )
    }

    /// `StorageTexture`'s constructor: no image, `LinearFilter` on both, and
    /// `Texture`'s `generateMipmaps = true` kept — a 512² one has ten levels.
    #[test]
    fn a_storage_texture_keeps_its_mip_chain() {
        let texture = Texture::storage(512, 512);
        assert!(texture.is_storage());
        assert!(texture.borrow().data.is_none());
        assert_eq!(texture.borrow().min_filter, MinFilter::Linear);
        assert_eq!(texture.borrow().mag_filter, TextureFilter::Linear);
        assert_eq!(texture.mip_level_count(), 10);
        assert!(!texture.is_unfilterable());
    }

    #[test]
    fn a_new_texture_is_at_version_zero() {
        assert_eq!(rgba(2, 2).version(), 0);
    }

    /// `Texture::new` matches three.js' `new CanvasTexture( canvas )` defaults.
    #[test]
    fn new_texture_matches_canvas_texture_defaults() {
        let texture = rgba(4, 4);
        let inner = texture.borrow();
        assert!(inner.flip_y);
        assert!(inner.generate_mipmaps);
        assert_eq!(inner.color_space, ColorSpace::NoColorSpace);
        assert_eq!(inner.mag_filter, TextureFilter::Linear);
        assert_eq!(inner.min_filter, MinFilter::LinearMipmapLinear);
        assert_eq!(inner.wrap_s, Wrapping::ClampToEdge);
        assert_eq!(inner.wrap_t, Wrapping::ClampToEdge);
        assert_eq!(inner.anisotropy, 1);
        assert!(!inner.premultiply_alpha);
        assert_eq!(inner.format, wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn set_data_replaces_the_image_and_bumps_the_version() {
        let texture = rgba(2, 2);
        texture.set_data(vec![7u8; 16]);

        assert_eq!(texture.version(), 1);
        assert_eq!(texture.borrow().data.as_deref(), Some(&[7u8; 16][..]));

        texture.set_data(vec![9u8; 16]);
        assert_eq!(texture.version(), 2);
    }

    #[test]
    fn needs_update_bumps_the_version_on_its_own() {
        let texture = rgba(2, 2);
        texture.set_needs_update();
        texture.set_needs_update();
        assert_eq!(texture.version(), 2);
    }

    /// The byte length follows the format, not a hardcoded RGBA8: the SDF
    /// atlas is `r32float`, one float per texel.
    #[test]
    fn data_len_follows_the_format() {
        assert_eq!(rgba(3, 5).data_len(), 3 * 5 * 4);

        let atlas = Texture::data_r32float(3, 5, &[0.0; 15]);
        assert_eq!(atlas.data_len(), 3 * 5 * 4);
    }

    #[test]
    #[should_panic(expected = "set_data got")]
    fn set_data_rejects_the_wrong_byte_count() {
        rgba(2, 2).set_data(vec![0u8; 15]);
    }

    /// An external texture's GPU handle is the caller's; the renderer must not
    /// be able to overwrite it through the CPU path.
    #[test]
    #[should_panic(expected = "does not own")]
    fn set_data_refuses_a_texture_the_renderer_does_not_own() {
        let target = Texture::render_target(2, 2, wgpu::TextureFormat::Rgba8Unorm);
        target.set_data(vec![0u8; 16]);
    }

    #[test]
    fn clone_texture_copies_content_id_and_image_setters_mint_a_new_one() {
        let original = rgba(2, 2);
        let clone = original.clone_texture();

        assert_ne!(original.id(), clone.id());
        assert_eq!(original.borrow().content_id, clone.borrow().content_id);

        clone.set_wrapping(Wrapping::Repeat, Wrapping::MirroredRepeat);
        clone.set_min_filter(MinFilter::Nearest);
        clone.set_mag_filter(TextureFilter::Nearest);
        clone.set_anisotropy(8);
        clone.set_repeat(2.0, 3.0);
        clone.set_channel(1);
        assert_eq!(original.borrow().content_id, clone.borrow().content_id);
        assert_eq!(
            original.wrapping(),
            (Wrapping::ClampToEdge, Wrapping::ClampToEdge)
        );
        assert_eq!(original.channel(), 0);
        assert_eq!(original.matrix(), Matrix3::identity());
        assert_ne!(clone.matrix(), Matrix3::identity());

        let base_id = clone.borrow().content_id;
        clone.set_data(vec![42u8; 16]);
        let after_data = clone.borrow().content_id;
        assert_ne!(after_data, base_id);
        assert_eq!(original.borrow().content_id, base_id);

        clone.set_mipmaps(vec![
            Image::rgba8(2, 2, vec![1u8; 16]),
            Image::rgba8(1, 1, vec![2u8; 4]),
        ]);
        let after_mipmaps = clone.borrow().content_id;
        assert_ne!(after_mipmaps, after_data);
        assert_eq!(clone.version(), 1);

        clone.set_size(4, 4);
        assert_eq!(clone.borrow().content_id, after_mipmaps);
        assert_eq!(clone.version(), 1);
    }
}
