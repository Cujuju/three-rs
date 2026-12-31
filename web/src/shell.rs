//! The graded examples, in a browser, on the browser's own WebGPU.
//!
//! The examples are not reimplemented here. They are included as modules —
//! `#[path = "../../examples/<name>.rs"] mod <name>;` — exactly as
//! `tests/e2e/main.rs` and `src/bin/viewer.rs` include them, so this is the
//! third driver of one corpus and not a second copy of it (issue #128).
//!
//! The shared browser host initializes WebGPU, presents the graded frame,
//! then drives the live example. Only assets, dispatch and grading live here.
//!
//! # Held on the graded frame: `&hold`
//!
//! With `&hold` there is no resize, animation loop or input. The canvas
//! stays the graded one. Instead the renderer's own 800x500 canvas texture is
//! read back, the same texture and the same copy `tests/e2e/main.rs` grades
//! natively, and handed to the page's JavaScript:
//!
//! - `window.__three_rs_graded` is `{ width, height, pixels }`, `pixels` a
//!   `Uint8Array` of tightly packed, top-down RGBA8;
//! - `<body data-graded="1">` says it is there;
//! - any failure on the way — no WebGPU, a fetch, a panic — sets
//!   `<body data-error="…">` instead, so a driver polling for one of the two
//!   attributes never waits out its timeout on a page that has already died.
//!
//! This is what `tools/web_gate.mjs` drives: it grades the pixels outside the
//! page with three.js' own `image.js`, exactly as the native ladder does. The
//! pixels are read from the texture rather than the canvas element because a
//! WebGPU canvas' `toDataURL()` after the frame has been presented is allowed
//! to be blank.
//!
//! # The page's clock
//!
//! The loop does not simply unpin. It keeps the clock pinned and advances it
//! itself: frame *n* is pinned to `rAF timestamp - first rAF timestamp`. Two
//! reasons. The graded frame happened at t = 0, and the first animated frame
//! should continue from there rather than jump forward by however long the
//! asset fetches took — a `Timer` created during `init()` recorded
//! `start_time = 0`, and an unpinned `performance.now()` would hand it a
//! multi-second first delta. And the pages that read an absolute time rather
//! than a delta (`Date.now() * 0.0005` and friends) then start where the
//! graded frame left off instead of at an arbitrary phase. Deltas are the
//! real ones either way, so the motion runs at wall-clock speed.
//!
//! # Nothing of Three's is committed
//!
//! The manifests hold paths relative to a three.js checkout and the assets are
//! fetched at run time from a pinned tag, the same promise `examples/gallery.rs`
//! keeps for the README's thumbnails.

use std::cell::RefCell;
use std::path::PathBuf;
use three_rs::addons::controls::OrbitControls;
use three_rs::cameras::CameraMut;
use three_rs_web::{App, Canvas, Error, Host, Options, Running};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// An example's three.js name: its module's, unless the table gives one.
/// Three's `webgpu_textures_2d-array_compressed` has a hyphen, which a Rust
/// module name cannot.
macro_rules! example_name {
    ($module:ident) => {
        stringify!($module)
    };
    ($module:ident $name:literal) => {
        $name
    };
}

/// The example's `init()`, awaited when it is `async` — a row that ends in
/// `await`, for a page whose own `init()` awaits something (issue #261:
/// `webgpu_lightprobe_cubecamera`'s six-face readback, a promise here).
macro_rules! example_init {
    ($module:ident) => {
        $module::init()
    };
    ($module:ident await) => {
        $module::init().await
    };
}

/// Every graded example, in the README's order, as modules plus the two enums
/// and the dispatch over them.
///
/// The table is hand-maintained, like the viewer's and
/// `examples/web_manifests.rs`', and for the same reason: `#[path]` takes a
/// string literal, so the includes cannot be generated from a list. The
/// freshness gate is `web_manifests`' `#[test]`, which asserts its own copy of
/// the list is the README's; a name here with no committed manifest fails to
/// compile at the `include_str!` below.
macro_rules! examples {
    ( $( $variant:ident , $module:ident , $path:literal $( , $name:literal )? $( , $aw:ident )? ; )* ) => {
        $(
            #[path = $path]
            #[allow(dead_code)] // the example's own `main()` is unused here
            mod $module;
        )*

        /// Which graded example the page was asked for.
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Which {
            $( $variant, )*
        }

        /// The built example, holding that module's own `App`.
        #[allow(clippy::large_enum_variant)] // one of these exists per page; an indirection buys nothing
        enum Example {
            $( $variant($module::App), )*
        }

        impl Which {
            const ALL: &'static [Which] = &[ $( Which::$variant, )* ];

            fn name(self) -> &'static str {
                match self {
                    $( Self::$variant => example_name!($module $( $name )?), )*
                }
            }

            /// The committed manifest, compiled in. Embedding it rather than
            /// fetching it saves a round trip and, more to the point, makes a
            /// manifest that was never generated a build error instead of a
            /// 404.
            fn manifest(self) -> &'static str {
                match self {
                    $( Self::$variant => include_str!(
                        concat!("../manifests/", example_name!($module $( $name )?), ".json")
                    ), )*
                }
            }

            /// `window.innerWidth`/`innerHeight` as the example itself
            /// declares them: the graded frame's size, which is what the first
            /// frame is rendered at before the window takes over.
            fn graded_size(self) -> (f64, f64) {
                match self {
                    $( Self::$variant => ($module::INNER_WIDTH, $module::INNER_HEIGHT), )*
                }
            }

            /// The example's `DPR` constant — the `setPixelRatio()` its page
            /// calls, pinned to 1 for grading. The canvas' backing store is
            /// sized by this so that the renderer's canvas texture and the
            /// surface agree exactly and the blit is one-to-one.
            fn dpr(self) -> f64 {
                match self {
                    $( Self::$variant => $module::DPR, )*
                }
            }

            async fn init(self) -> Example {
                match self {
                    $( Self::$variant => Example::$variant(example_init!($module $( $aw )?)), )*
                }
            }
        }

        impl Example {
            fn renderer(&mut self) -> &mut three_rs::Renderer {
                match self {
                    $( Example::$variant(app) => &mut app.renderer, )*
                }
            }

            /// The example's own `animate()`, unchanged and unassisted.
            fn animate(&mut self) {
                match self {
                    $( Example::$variant(app) => $module::animate(app), )*
                }
            }

            /// The example's own `resize()` — its page's `onWindowResize()`.
            fn resize(&mut self, width: f64, height: f64) {
                match self {
                    $( Example::$variant(app) => $module::resize(app, width, height), )*
                }
            }

            /// The example's own `OrbitControls`, if its page creates any.
            fn controls(&mut self) -> Option<&mut OrbitControls> {
                match self {
                    $( Example::$variant(app) => $module::controls(app), )*
                }
            }

            /// The controls and the camera at once, which every event handler
            /// needs: the JS holds the camera as `this.object` and Rust cannot,
            /// so `pointer_move` and friends take it as an argument. They are
            /// two fields of one `App` and borrowing both is sound, but only
            /// the example can say so.
            fn controls_and_camera(
                &mut self,
            ) -> Option<(&mut OrbitControls, CameraMut<'_>)> {
                match self {
                    $( Example::$variant(app) => $module::controls_and_camera(app)
                        .map(|(controls, camera)| (controls, camera.into())), )*
                }
            }
        }
    };
}

examples! {
DepthTexture, webgpu_depth_texture, "../../examples/webgpu_depth_texture.rs";
InstanceMesh, webgpu_instance_mesh, "../../examples/webgpu_instance_mesh.rs";
MaterialsBasic, webgpu_materials_basic, "../../examples/webgpu_materials_basic.rs";
Rtt, webgpu_rtt, "../../examples/webgpu_rtt.rs";
LightsPhong, webgpu_lights_phong, "../../examples/webgpu_lights_phong.rs";
Morphtargets, webgpu_morphtargets, "../../examples/webgpu_morphtargets.rs";
Shadowmap, webgpu_shadowmap, "../../examples/webgpu_shadowmap.rs";
LightsPhysical, webgpu_lights_physical, "../../examples/webgpu_lights_physical.rs";
PostprocessingMasking, webgpu_postprocessing_masking, "../../examples/webgpu_postprocessing_masking.rs";
TslGalaxy, webgpu_tsl_galaxy, "../../examples/webgpu_tsl_galaxy.rs";
Skinning, webgpu_skinning, "../../examples/webgpu_skinning.rs";
MeshBatch, webgpu_mesh_batch, "../../examples/webgpu_mesh_batch.rs";
PostprocessingRadialBlur, webgpu_postprocessing_radial_blur, "../../examples/webgpu_postprocessing_radial_blur.rs";
Materials, webgpu_materials, "../../examples/webgpu_materials.rs";
PostprocessingSsaa, webgpu_postprocessing_ssaa, "../../examples/webgpu_postprocessing_ssaa.rs";
PmremCubemap, webgpu_pmrem_cubemap, "../../examples/webgpu_pmrem_cubemap.rs";
PostprocessingBloomSelective, webgpu_postprocessing_bloom_selective, "../../examples/webgpu_postprocessing_bloom_selective.rs";
ComputePoints, webgpu_compute_points, "../../examples/webgpu_compute_points.rs";
LinesFat, webgpu_lines_fat, "../../examples/webgpu_lines_fat.rs";
LinesFatRaycasting, webgpu_lines_fat_raycasting, "../../examples/webgpu_lines_fat_raycasting.rs";
PmremTest, webgpu_pmrem_test, "../../examples/webgpu_pmrem_test.rs";
PostprocessingDifference, webgpu_postprocessing_difference, "../../examples/webgpu_postprocessing_difference.rs";
PostprocessingDirect, webgpu_postprocessing_direct, "../../examples/webgpu_postprocessing_direct.rs";
FurnaceTest, webgpu_furnace_test, "../../examples/webgpu_furnace_test.rs";
PostprocessingAnamorphic, webgpu_postprocessing_anamorphic, "../../examples/webgpu_postprocessing_anamorphic.rs";
PmremScene, webgpu_pmrem_scene, "../../examples/webgpu_pmrem_scene.rs";
PostprocessingBloom, webgpu_postprocessing_bloom, "../../examples/webgpu_postprocessing_bloom.rs";
MaterialsEnvmaps, webgpu_materials_envmaps, "../../examples/webgpu_materials_envmaps.rs";
MaterialsCubemapMipmaps, webgpu_materials_cubemap_mipmaps, "../../examples/webgpu_materials_cubemap_mipmaps.rs";
PostprocessingBloomEmissive, webgpu_postprocessing_bloom_emissive, "../../examples/webgpu_postprocessing_bloom_emissive.rs";
InstanceUniform, webgpu_instance_uniform, "../../examples/webgpu_instance_uniform.rs";
TslInteroperability, webgpu_tsl_interoperability, "../../examples/webgpu_tsl_interoperability.rs";
PmremEquirectangular, webgpu_pmrem_equirectangular, "../../examples/webgpu_pmrem_equirectangular.rs";
PostprocessingCa, webgpu_postprocessing_ca, "../../examples/webgpu_postprocessing_ca.rs";
LoaderGltf, webgpu_loader_gltf, "../../examples/webgpu_loader_gltf.rs";
Mrt, webgpu_mrt, "../../examples/webgpu_mrt.rs";
CustomFogBackground, webgpu_custom_fog_background, "../../examples/webgpu_custom_fog_background.rs";
LoaderGltfSheen, webgpu_loader_gltf_sheen, "../../examples/webgpu_loader_gltf_sheen.rs";
Deferred, webgpu_deferred, "../../examples/webgpu_deferred.rs";
LoaderGltfAnisotropy, webgpu_loader_gltf_anisotropy, "../../examples/webgpu_loader_gltf_anisotropy.rs";
LoaderGltfTransmission, webgpu_loader_gltf_transmission, "../../examples/webgpu_loader_gltf_transmission.rs";
MaterialsTextureManualmipmap, webgpu_materials_texture_manualmipmap, "../../examples/webgpu_materials_texture_manualmipmap.rs";
TslVfxFlames, webgpu_tsl_vfx_flames, "../../examples/webgpu_tsl_vfx_flames.rs";
ProceduralTexture, webgpu_procedural_texture, "../../examples/webgpu_procedural_texture.rs";
PostprocessingSobel, webgpu_postprocessing_sobel, "../../examples/webgpu_postprocessing_sobel.rs";
PostprocessingFxaa, webgpu_postprocessing_fxaa, "../../examples/webgpu_postprocessing_fxaa.rs";
PostprocessingTransition, webgpu_postprocessing_transition, "../../examples/webgpu_postprocessing_transition.rs";
TslRagingSea, webgpu_tsl_raging_sea, "../../examples/webgpu_tsl_raging_sea.rs";
TslAngularSlicing, webgpu_tsl_angular_slicing, "../../examples/webgpu_tsl_angular_slicing.rs";
Textures2dArrayCompressed, webgpu_textures_2d_array_compressed, "../../examples/webgpu_textures_2d-array_compressed.rs", "webgpu_textures_2d-array_compressed";
ComputeTexture, webgpu_compute_texture, "../../examples/webgpu_compute_texture.rs";
VolumePerlin, webgpu_volume_perlin, "../../examples/webgpu_volume_perlin.rs";
ShadowmapVsm, webgpu_shadowmap_vsm, "../../examples/webgpu_shadowmap_vsm.rs";
ShadowmapPointlight, webgpu_shadowmap_pointlight, "../../examples/webgpu_shadowmap_pointlight.rs";
StructDrawindirect, webgpu_struct_drawindirect, "../../examples/webgpu_struct_drawindirect.rs";
Particles, webgpu_particles, "../../examples/webgpu_particles.rs";
Clearcoat, webgpu_clearcoat, "../../examples/webgpu_clearcoat.rs";
ModifierCurve, webgpu_modifier_curve, "../../examples/webgpu_modifier_curve.rs";
CameraArray, webgpu_camera_array, "../../examples/webgpu_camera_array.rs";
Sprites, webgpu_sprites, "../../examples/webgpu_sprites.rs";
InstanceSprites, webgpu_instance_sprites, "../../examples/webgpu_instance_sprites.rs";
MaterialsToon, webgpu_materials_toon, "../../examples/webgpu_materials_toon.rs";
Occlusion, webgpu_occlusion, "../../examples/webgpu_occlusion.rs";
FogHeight, webgpu_fog_height, "../../examples/webgpu_fog_height.rs";
ShadowmapOpacity, webgpu_shadowmap_opacity, "../../examples/webgpu_shadowmap_opacity.rs";
MultipleRendertargets, webgpu_multiple_rendertargets, "../../examples/webgpu_multiple_rendertargets.rs";
MultipleRendertargetsReadback, webgpu_multiple_rendertargets_readback, "../../examples/webgpu_multiple_rendertargets_readback.rs";
Texturegrad, webgpu_texturegrad, "../../examples/webgpu_texturegrad.rs";
Texturegather, webgpu_texturegather, "../../examples/webgpu_texturegather.rs";
LightsSelective, webgpu_lights_selective, "../../examples/webgpu_lights_selective.rs";
LoaderGltfCompressed, webgpu_loader_gltf_compressed, "../../examples/webgpu_loader_gltf_compressed.rs";
Equirectangular, webgpu_equirectangular, "../../examples/webgpu_equirectangular.rs";
SkinningPoints, webgpu_skinning_points, "../../examples/webgpu_skinning_points.rs";
InstancePoints, webgpu_instance_points, "../../examples/webgpu_instance_points.rs";
TexturesPartialupdate, webgpu_textures_partialupdate, "../../examples/webgpu_textures_partialupdate.rs";
Layers, webgpu_layers, "../../examples/webgpu_layers.rs";
LoaderGltfDiffuseRoughness, webgpu_loader_gltf_diffuse_roughness, "../../examples/webgpu_loader_gltf_diffuse_roughness.rs";
CubemapMix, webgpu_cubemap_mix, "../../examples/webgpu_cubemap_mix.rs";
Mirror, webgpu_mirror, "../../examples/webgpu_mirror.rs";
TslHalftone, webgpu_tsl_halftone, "../../examples/webgpu_tsl_halftone.rs";
TslEarth, webgpu_tsl_earth, "../../examples/webgpu_tsl_earth.rs";
Lightprobe, webgpu_lightprobe, "../../examples/webgpu_lightprobe.rs";
LightprobeCubecamera, webgpu_lightprobe_cubecamera, "../../examples/webgpu_lightprobe_cubecamera.rs", await;
Sky, webgpu_sky, "../../examples/webgpu_sky.rs";
Backdrop, webgpu_backdrop, "../../examples/webgpu_backdrop.rs";
PostprocessingMotionBlur, webgpu_postprocessing_motion_blur, "../../examples/webgpu_postprocessing_motion_blur.rs";
Portal, webgpu_portal, "../../examples/webgpu_portal.rs";
DisplayStereo, webgpu_display_stereo, "../../examples/webgpu_display_stereo.rs";
Ocean, webgpu_ocean, "../../examples/webgpu_ocean.rs";
PostprocessingGodrays, webgpu_postprocessing_godrays, "../../examples/webgpu_postprocessing_godrays.rs";
PostprocessingLensflare, webgpu_postprocessing_lensflare, "../../examples/webgpu_postprocessing_lensflare.rs";
PostprocessingDofBasic, webgpu_postprocessing_dof_basic, "../../examples/webgpu_postprocessing_dof_basic.rs";
PostprocessingSsr, webgpu_postprocessing_ssr, "../../examples/webgpu_postprocessing_ssr.rs";
Postprocessing3dlut, webgpu_postprocessing_3dlut, "../../examples/webgpu_postprocessing_3dlut.rs";
PostprocessingOutline, webgpu_postprocessing_outline, "../../examples/webgpu_postprocessing_outline.rs";
Oit, webgpu_oit, "../../examples/webgpu_oit.rs";
Clipping, webgpu_clipping, "../../examples/webgpu_clipping.rs";
ClippingStencil, webgpu_clipping_stencil, "../../examples/webgpu_clipping_stencil.rs";
LoaderGltfIridescence, webgpu_loader_gltf_iridescence, "../../examples/webgpu_loader_gltf_iridescence.rs";
MaterialsTransmission, webgpu_materials_transmission, "../../examples/webgpu_materials_transmission.rs";
}

/// Where an example's assets come from: three.js at the commit this port is
/// graded against, so a browser frame reads the very bytes the native ladder
/// reads off disk. Pinned, never `main` — an asset changing upstream would
/// silently move a graded frame. 5f610f5 is past r186 for the cube PMREM
/// (#146); it becomes the r187 tag once upstream tags it.
const THREE_JS_REV: &str = "5f610f516730eb11e0166d9fc21dfc34538dcdeb";
const ASSET_BASE: &str = "https://raw.githubusercontent.com/mrdoob/three.js";

/// Our own rendered frame for each example, for the browsers that cannot run
/// one. Same raw-GitHub URLs the README's gallery grid uses.
const GALLERY_BASE: &str =
    "https://raw.githubusercontent.com/oneilltomhq/three-rs/main/docs/gallery";

thread_local! {
    static LIVE: RefCell<Option<Running>> = const { RefCell::new(None) };
    static HELD: RefCell<Option<Canvas>> = const { RefCell::new(None) };
}

struct Page {
    which: Which,
    example: Example,
    size: (f64, f64),
    origin_ms: Option<f64>,
    fps_window_start_ms: f64,
    fps_window_frames: u32,
}

impl App for Page {
    fn renderer(&mut self) -> &mut three_rs::Renderer {
        self.example.renderer()
    }
    fn controls(&mut self) -> Option<(&mut OrbitControls, CameraMut<'_>)> {
        self.example.controls_and_camera()
    }

    fn frame(&mut self, timestamp_ms: f64) -> bool {
        let origin = *self.origin_ms.get_or_insert(timestamp_ms);
        three_rs::testing::pin_time(Some(timestamp_ms - origin));

        self.example.animate();

        self.fps_window_frames += 1;
        let elapsed = timestamp_ms - self.fps_window_start_ms;
        if elapsed >= 500.0 {
            let fps = f64::from(self.fps_window_frames) * 1000.0 / elapsed;
            self.fps_window_start_ms = timestamp_ms;
            self.fps_window_frames = 0;
            let (width, height) = self.size;
            report(&format!(
                "{} — {}x{} — {fps:.0} fps{}",
                self.which.name(),
                width as u32,
                height as u32,
                if self.example.controls().is_some() {
                    " — drag to orbit, right-drag to pan, wheel to dolly, arrows to pan"
                } else {
                    ""
                }
            ));
        }

        false
    }

    fn resize(&mut self, width: f64, height: f64) {
        self.size = (width, height);
        self.example.resize(width, height);
    }
}

fn failure(error: Error) {
    let message = error.to_string();
    report(&message);
    mark_error(&message);
}

/// wasm-bindgen's entry point, called by the generated JS glue once the page
/// has its canvas.
///
/// Everything real happens in [`run`], on `spawn_local`: the adapter, the
/// device and every asset fetch are promises, and a page has one thread to
/// wait on them with.
#[wasm_bindgen(start)]
pub fn start() {
    // The readable console trace `console_error_panic_hook` gives, and the
    // same message on `<body data-error>` for a driver to find (see "Held on
    // the graded frame" above): a panic otherwise leaves a page that simply
    // never finishes.
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        mark_error(&format!("panic: {info}"));
    }));
    wasm_bindgen_futures::spawn_local(async {
        if let Err(message) = run().await {
            report(&message);
            mark_error(&message);
        }
    });
}

/// The `?example=` query parameter, or `None` when the page is the index.
fn requested_example() -> Option<String> {
    let search = window().location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get("example")
}

/// `&hold` in the query: stop on the graded frame and publish its pixels.
fn requested_hold() -> bool {
    let Ok(search) = window().location().search() else {
        return false;
    };
    web_sys::UrlSearchParams::new_with_str(&search)
        .map(|params| params.has("hold"))
        .unwrap_or(false)
}

/// Sets `data-<name>` on `<body>`, the one place a driver polls.
fn mark(name: &str, value: &str) {
    if let Some(body) = document().body() {
        let _ = body.set_attribute(&format!("data-{name}"), value);
    }
}

/// Records a failure where a driver will look for it. Set on every page, held
/// or not; an attribute nobody reads costs nothing.
fn mark_error(message: &str) {
    mark("error", message);
}

fn window() -> web_sys::Window {
    web_sys::window().expect("three-rs-web: no window")
}

fn document() -> web_sys::Document {
    window().document().expect("three-rs-web: no document")
}

/// Puts one line of text in the page's status element. This is the only
/// reporting channel a page has that is not the console, and every failure
/// below ends here rather than in a panic, because a panic in a page is a
/// blank rectangle.
fn report(message: &str) {
    if let Some(status) = document().get_element_by_id("status") {
        status.set_text_content(Some(message));
    }
}

/// The still frame and one line, for a browser with no WebGPU.
///
/// Not a panic and not an empty page: the thumbnail is what this example looks
/// like, and the sentence says why it is a picture rather than a rendering.
fn no_webgpu(name: &str, reason: &str) {
    if let Some(canvas) = document().get_element_by_id("canvas") {
        let _ = canvas
            .dyn_ref::<web_sys::HtmlElement>()
            .map(|element| element.style().set_property("display", "none"));
    }
    if let Some(still) = document().get_element_by_id("still") {
        let _ = still.set_attribute("src", &format!("{GALLERY_BASE}/{name}.jpg"));
        let _ = still
            .dyn_ref::<web_sys::HtmlElement>()
            .map(|element| element.style().set_property("display", "block"));
    }
    report(&format!(
        "This browser has no WebGPU ({reason}), so this is a still of the frame \
         three-rs renders natively."
    ));
    mark_error(&format!("no WebGPU: {reason}"));
}

async fn run() -> Result<(), String> {
    let name = requested_example().ok_or("no ?example= in the URL")?;
    let which = *Which::ALL
        .iter()
        .find(|candidate| candidate.name() == name)
        .ok_or_else(|| format!("no graded example named {name}"))?;

    let (graded_width, graded_height) = which.graded_size();
    let pixel_width = (graded_width * which.dpr()) as u32;
    let pixel_height = (graded_height * which.dpr()) as u32;

    let canvas: web_sys::HtmlCanvasElement = document()
        .get_element_by_id("canvas")
        .ok_or("the page has no #canvas")?
        .dyn_into()
        .map_err(|_| "#canvas is not a <canvas>")?;

    report(&format!("{name}: asking for a WebGPU adapter…"));
    let host = match Host::new(failure).await {
        Ok(host) => host,
        Err(Error::NoAdapter(reason)) => {
            no_webgpu(which.name(), &reason);
            return Ok(());
        }
        Err(e) => return Err(e.to_string()),
    };
    host.device()
        .on_uncaptured_error(std::sync::Arc::new(|error| {
            let message = format!("wgpu: {error}");
            web_sys::console::error_1(&JsValue::from_str(&message));
            if requested_hold() {
                mark_error(&message);
            }
        }));
    preload_assets(which).await?;
    report(&format!("{name}: rendering…"));
    three_rs::testing::pin_time(Some(0.0));
    let mut example = host.initialize(which.init()).await;
    example.animate();
    let page = Page {
        which,
        example,
        size: (graded_width, graded_height),
        origin_ms: None,
        fps_window_start_ms: 0.0,
        fps_window_frames: 0,
    };
    let mut view = host
        .attach(canvas.clone(), page, false)
        .map_err(|e| e.to_string())?;
    view.present().map_err(|e| e.to_string())?;
    report(&format!(
        "{name} — the graded frame, {pixel_width}x{pixel_height}, rendered in this browser"
    ));
    if requested_hold() {
        publish_graded_frame(view.renderer()).await?;
        HELD.with(|held| held.replace(Some(view)));
    } else {
        if let Some(body) = document().body() {
            let _ = body.class_list().add_1("playing");
        }
        let mut options = Options::default();
        options.pixel_ratio = Some(which.dpr());
        options.continuous = true;
        options.keys = true;
        let running = view.run(options, failure).map_err(|e| e.to_string())?;
        LIVE.with(|live| live.replace(Some(running)));
        let _ = canvas.focus();
    }
    Ok(())
}

/// Reads the renderer's canvas texture back and hands it to the page's
/// JavaScript as `window.__three_rs_graded`, then sets `data-graded`. See
/// "Held on the graded frame" in the module header.
async fn publish_graded_frame(renderer: &mut three_rs::Renderer) -> Result<(), String> {
    let (width, height, pixels) = renderer
        .read_canvas_pixels_async()
        .await
        .map_err(|error| format!("cannot read the graded frame back: {error}"))?;

    let graded = js_sys::Object::new();
    let set = |key: &str, value: &JsValue| {
        js_sys::Reflect::set(&graded, &JsValue::from_str(key), value)
            .map(|_| ())
            .map_err(|error| format!("cannot publish the graded frame: {error:?}"))
    };
    set("width", &JsValue::from(width))?;
    set("height", &JsValue::from(height))?;
    set(
        "pixels",
        &js_sys::Uint8Array::from(pixels.as_slice()).into(),
    )?;
    js_sys::Reflect::set(&window(), &JsValue::from_str("__three_rs_graded"), &graded)
        .map_err(|error| format!("cannot publish the graded frame: {error:?}"))?;

    mark("graded", "1");
    Ok(())
}

/// Fetches every asset the manifest names and hands it to the I/O seam under
/// the path the example will ask for.
///
/// The key is `three_js_dir().join(relative)`: on wasm32 `three_js_dir()` is
/// the fixed virtual root `/vendor/three.js`, and the examples build their
/// asset paths through that same function, so host and example agree without
/// either knowing about the other.
async fn preload_assets(which: Which) -> Result<(), String> {
    let assets: Vec<String> = serde_json::from_str(which.manifest())
        .map_err(|error| format!("{}: bad manifest: {error}", which.name()))?;

    let root = three_rs::testing::three_js_dir();

    for (index, asset) in assets.iter().enumerate() {
        report(&format!(
            "{}: fetching asset {} of {} — {asset}",
            which.name(),
            index + 1,
            assets.len()
        ));
        let url = format!("{ASSET_BASE}/{THREE_JS_REV}/{asset}");
        let bytes = fetch(&url).await?;
        three_rs::io::preload(PathBuf::from(&root).join(asset), bytes);
    }

    Ok(())
}

/// `fetch(url)` down to bytes.
///
/// Sequential rather than concurrent on purpose for this first pass: the
/// progress line is readable, a failure names the file that failed, and the
/// heaviest example fetches a couple of dozen files.
async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let response: web_sys::Response = JsFuture::from(window().fetch_with_str(url))
        .await
        .map_err(|error| format!("fetch {url} failed: {error:?}"))?
        .dyn_into()
        .map_err(|_| format!("fetch {url} did not return a Response"))?;

    if !response.ok() {
        return Err(format!("fetch {url}: HTTP {}", response.status()));
    }

    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|error| format!("{url}: no body: {error:?}"))?,
    )
    .await
    .map_err(|error| format!("{url}: cannot read the body: {error:?}"))?;

    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}
