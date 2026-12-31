//! The rung harness: render an example headless, then hand the frame to
//! three.js' own `test/e2e/image.js` for the downscale and the comparison.
//!
//! Run with: `cargo test --test e2e -- --nocapture`
//!
//! Each rung grades its first frame, exactly as three.js' harness does, and
//! then renders [`STEADY_FRAMES`] more of the same scene and times the last:
//! the performance ladder beside the pixel one (issue #57), so that a
//! per-frame cost the single graded frame cannot see fails here.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The rungs share one GPU. Run concurrently on the default test threads the
/// binary SIGSEGVs inside the Vulkan driver under device contention, so every
/// rung holds this for its whole render-and-compare. `--test-threads=1` is
/// then no longer required, only equivalent.
static GPU: Mutex<()> = Mutex::new(());

fn gpu() -> std::sync::MutexGuard<'static, ()> {
    // Pin both clocks to zero for the rung, the way three.js' own harness
    // does: `test/e2e/deterministic-injection.js` assigns `Date.now = () => 0`
    // and `performance.now = () => 0` into the page before the example runs,
    // so that an example animating on a clock still grades the same frame
    // every time. The override is thread-local (`three_rs::testing::pin_time`)
    // and every rung takes this guard, so pinning here pins it on whichever
    // test thread the rung landed on, once, before any example code runs.
    let guard = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    three_rs::testing::pin_time(Some(0.0));
    // And a page numbers its objects from the start: `range()` hashes the ids.
    three_rs::testing::reset_page();
    guard
}

/// Frames rendered after the graded one. The second frame is the first that
/// reuses every program, pipeline and upload the first built; the third and
/// fourth confirm that it stays that way. Only the last is held to the ceiling.
const STEADY_FRAMES: u32 = 3;

/// The ceiling on a steady frame, from the example's `animate()` to the GPU
/// finishing it. One number per build profile, because a debug build of the
/// examples and the renderer is five to seven times slower on the CPU and the
/// grader is normally run in debug (a plain `cargo test`).
///
/// How it was chosen, on this machine (Intel Iris Xe, Mesa 25.3.6, Fedora 43),
/// from the `--nocapture` output of this file:
///
/// - **debug**: the slowest rung is webgpu_materials_basic at ~111 ms (500
///   draws), then webgpu_depth_texture at ~63 ms; the other eight are under
///   35 ms. 600 ms is ~5x the slowest.
/// - **release**: the slowest is webgpu_materials_basic at ~16 ms (max ~27 ms
///   over 30 frames in `viewer --headless`); the other nine are under 11 ms.
///   100 ms is ~6x the slowest mean.
///
/// Both are wide enough that a busy machine, a driver hiccup or a slower GPU
/// does not fail the ladder, and both are low enough that the regression this
/// ladder exists for — 250 ms a frame in release from formatting a texture's
/// pixels into the program cache key, issue #55, several times that in debug —
/// cannot pass on any rung. Re-measure with `cargo test --test e2e --
/// --nocapture` (debug) or `cargo run --release --bin viewer -- <example>
/// --headless --frames 40` (release).
///
/// A software adapter (lavapipe) is not held to it: there the frame's time is
/// the rasteriser's, seconds on some pages. `steady_frame_builds_nothing`
/// still fails there on anything rebuilt or uploaded again.
const STEADY_FRAME_CEILING: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(600)
} else {
    Duration::from_millis(100)
};

/// Renders `STEADY_FRAMES` more frames through the example's own `animate()`,
/// waits for the GPU after each, prints their times, and asserts the last is
/// under [`STEADY_FRAME_CEILING`], unless the adapter is a CPU. Called after the pixel comparison, so the
/// graded frame is untouched.
fn steady_frame<A>(name: &str, app: &mut A, animate: fn(&mut A), device: fn(&A) -> &wgpu::Device) {
    let mut times = Vec::with_capacity(STEADY_FRAMES as usize);
    for _ in 0..STEADY_FRAMES {
        let t0 = Instant::now();
        animate(app);
        device(app)
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        times.push(t0.elapsed());
    }

    let last = *times.last().unwrap();
    let listed: Vec<String> = times
        .iter()
        .map(|t| format!("{:.2}", t.as_secs_f64() * 1e3))
        .collect();
    println!(
        "{name}: steady frame {:.2} ms (frames 2..{}: {} ms; ceiling {} ms)",
        last.as_secs_f64() * 1e3,
        STEADY_FRAMES + 1,
        listed.join(", "),
        STEADY_FRAME_CEILING.as_millis()
    );
    if device(app).adapter_info().device_type == wgpu::DeviceType::Cpu {
        println!("{name}: software adapter, ceiling not applied");
        return;
    }

    assert!(
        last <= STEADY_FRAME_CEILING,
        "{name}: steady frame took {:.2} ms, over the {} ms ceiling — something is \
         being rebuilt, re-uploaded or re-formatted every frame",
        last.as_secs_f64() * 1e3,
        STEADY_FRAME_CEILING.as_millis()
    );
}

#[path = "../../examples/webgpu_sandbox.rs"]
#[allow(dead_code)]
mod webgpu_sandbox;

#[path = "../../examples/webgpu_parallax_uv.rs"]
#[allow(dead_code)]
mod webgpu_parallax_uv;

#[path = "../../examples/webgpu_tonemapping.rs"]
#[allow(dead_code)]
mod webgpu_tonemapping;

#[path = "../../examples/webgpu_depth_texture.rs"]
#[allow(dead_code)] // the example's own `main()` is unused here
mod webgpu_depth_texture;

#[path = "../../examples/webgpu_instance_mesh.rs"]
#[allow(dead_code)]
mod webgpu_instance_mesh;

#[path = "../../examples/webgpu_instance_path.rs"]
#[allow(dead_code)]
mod webgpu_instance_path;

#[path = "../../examples/webgpu_modifier_curve.rs"]
#[allow(dead_code)]
mod webgpu_modifier_curve;

#[path = "../../examples/webgpu_instance_uniform.rs"]
#[allow(dead_code)]
mod webgpu_instance_uniform;

#[path = "../../examples/webgpu_materials.rs"]
#[allow(dead_code)]
mod webgpu_materials;

#[path = "../../examples/webgpu_materials_node_instance.rs"]
#[allow(dead_code)]
mod webgpu_materials_node_instance;

#[path = "../../examples/webgpu_materials_basic.rs"]
#[allow(dead_code)]
mod webgpu_materials_basic;

#[path = "../../examples/webgpu_materials_cubemap_mipmaps.rs"]
#[allow(dead_code)]
mod webgpu_materials_cubemap_mipmaps;

#[path = "../../examples/webgpu_materials_envmaps.rs"]
#[allow(dead_code)]
mod webgpu_materials_envmaps;

#[path = "../../examples/webgpu_materials_transmission.rs"]
#[allow(dead_code)]
mod webgpu_materials_transmission;

#[path = "../../examples/webgpu_multiple_rendertargets_readback.rs"]
#[allow(dead_code)]
mod webgpu_multiple_rendertargets_readback;

#[path = "../../examples/webgpu_multiple_rendertargets.rs"]
#[allow(dead_code)]
mod webgpu_multiple_rendertargets;

#[path = "../../examples/webgpu_rtt.rs"]
#[allow(dead_code)]
mod webgpu_rtt;

#[path = "../../examples/webgpu_postprocessing_masking.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_masking;

#[path = "../../examples/webgpu_postprocessing_difference.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_difference;

#[path = "../../examples/webgpu_postprocessing_direct.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_direct;

#[path = "../../examples/webgpu_postprocessing_radial_blur.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_radial_blur;

#[path = "../../examples/webgpu_postprocessing_ssaa.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssaa;

#[path = "../../examples/webgpu_postprocessing_ca.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ca;

#[path = "../../examples/webgpu_postprocessing_transition.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_transition;

#[path = "../../examples/webgpu_postprocessing_sobel.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_sobel;

#[path = "../../examples/webgpu_hdr.rs"]
#[allow(dead_code)]
mod webgpu_hdr;

#[path = "../../examples/webgpu_loader_texture_ktx2.rs"]
#[allow(dead_code)]
mod webgpu_loader_texture_ktx2;

#[path = "../../examples/webgpu_particles_soft.rs"]
#[allow(dead_code)]
mod webgpu_particles_soft;

#[path = "../../examples/webgpu_mrt_mask.rs"]
#[allow(dead_code)]
mod webgpu_mrt_mask;

#[path = "../../examples/webgpu_postprocessing_afterimage.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_afterimage;

#[path = "../../examples/webgpu_refraction.rs"]
#[allow(dead_code)]
mod webgpu_refraction;

#[path = "../../examples/webgpu_backdrop.rs"]
#[allow(dead_code)]
mod webgpu_backdrop;

#[path = "../../examples/webgpu_backdrop_area.rs"]
#[allow(dead_code)]
mod webgpu_backdrop_area;
#[path = "../../examples/webgpu_backdrop_water.rs"]
#[allow(dead_code)]
mod webgpu_backdrop_water;

#[path = "../../examples/webgpu_oit.rs"]
#[allow(dead_code)]
mod webgpu_oit;

#[path = "../../examples/webgpu_tsl_earth.rs"]
#[allow(dead_code)]
mod webgpu_tsl_earth;

#[path = "../../examples/webgpu_display_stereo.rs"]
#[allow(dead_code)]
mod webgpu_display_stereo;
#[path = "../../examples/webgpu_water.rs"]
#[allow(dead_code)]
mod webgpu_water;

#[path = "../../examples/webgpu_ocean.rs"]
#[allow(dead_code)]
mod webgpu_ocean;
#[path = "../../examples/webgpu_sky.rs"]
#[allow(dead_code)]
mod webgpu_sky;
#[path = "../../examples/webgpu_tsl_halftone.rs"]
#[allow(dead_code)]
mod webgpu_tsl_halftone;

#[path = "../../examples/webgpu_postprocessing.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing;

#[path = "../../examples/webgpu_postprocessing_fxaa.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_fxaa;

#[path = "../../examples/webgpu_procedural_texture.rs"]
#[allow(dead_code)]
mod webgpu_procedural_texture;

#[path = "../../examples/webgpu_postprocessing_anamorphic.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_anamorphic;
#[path = "../../examples/webgpu_postprocessing_bloom.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_bloom;

#[path = "../../examples/webgpu_postprocessing_bloom_selective.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_bloom_selective;

#[path = "../../examples/webgpu_postprocessing_bloom_emissive.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_bloom_emissive;

#[path = "../../examples/webgpu_portal.rs"]
#[allow(dead_code)]
mod webgpu_portal;
#[path = "../../examples/webgpu_postprocessing_motion_blur.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_motion_blur;
#[path = "../../examples/webgpu_postprocessing_sss.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_sss;

#[path = "../../examples/webgpu_postprocessing_dof_basic.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_dof_basic;

#[path = "../../examples/webgpu_postprocessing_dof.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_dof;

#[path = "../../examples/webgpu_postprocessing_smaa.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_smaa;

#[path = "../../examples/webgpu_postprocessing_pixel.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_pixel;

#[path = "../../examples/webgpu_baking_shadowmap.rs"]
#[allow(dead_code)]
mod webgpu_baking_shadowmap;

#[path = "../../examples/webgpu_custom_fog.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog;
#[path = "../../examples/webgpu_custom_fog_scattering.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog_scattering;
#[path = "../../examples/webgpu_postprocessing_fog.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_fog;
#[path = "../../examples/webgpu_postprocessing_ssr_mirror.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_mirror;

#[path = "../../examples/webgpu_postprocessing_ssr_stochastic.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_stochastic;

#[path = "../../examples/webgpu_postprocessing_ssr_animation.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssr_animation;

#[path = "../../examples/webgpu_postprocessing_ssgi.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssgi;

#[path = "../../examples/webgpu_postprocessing_ssgi_ballpool.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_ssgi_ballpool;

#[path = "../../examples/webgpu_reflection.rs"]
#[allow(dead_code)]
mod webgpu_reflection;

#[path = "../../examples/webgpu_reflection_blurred.rs"]
#[allow(dead_code)]
mod webgpu_reflection_blurred;

#[path = "../../examples/webgpu_reflection_roughness.rs"]
#[allow(dead_code)]
mod webgpu_reflection_roughness;

#[path = "../../examples/webgpu_postprocessing_retro.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_retro;

#[path = "../../examples/webgpu_upscaling_fsr1.rs"]
#[allow(dead_code)]
mod webgpu_upscaling_fsr1;

#[path = "../../examples/webgpu_pmrem_cubemap.rs"]
#[allow(dead_code)]
mod webgpu_pmrem_cubemap;

#[path = "../../examples/webgpu_furnace_test.rs"]
#[allow(dead_code)]
mod webgpu_furnace_test;

#[path = "../../examples/webgpu_pmrem_test.rs"]
#[allow(dead_code)]
mod webgpu_pmrem_test;

#[path = "../../examples/webgpu_pmrem_scene.rs"]
#[allow(dead_code)]
mod webgpu_pmrem_scene;

#[path = "../../examples/webgpu_pmrem_equirectangular.rs"]
#[allow(dead_code)]
mod webgpu_pmrem_equirectangular;

#[path = "../../examples/webgpu_mrt.rs"]
#[allow(dead_code)]
mod webgpu_mrt;

#[path = "../../examples/webgpu_geometry_loft.rs"]
#[allow(dead_code)]
mod webgpu_geometry_loft;
#[path = "../../examples/webgpu_loader_gltf.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf;
#[path = "../../examples/webgpu_performance.rs"]
#[allow(dead_code)]
mod webgpu_performance;
#[path = "../../examples/webgpu_performance_renderbundle.rs"]
#[allow(dead_code)]
mod webgpu_performance_renderbundle;

#[path = "../../examples/webgpu_loader_gltf_sheen.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_sheen;

#[path = "../../examples/webgpu_custom_fog_background.rs"]
#[allow(dead_code)]
mod webgpu_custom_fog_background;

#[path = "../../examples/webgpu_deferred.rs"]
#[allow(dead_code)]
mod webgpu_deferred;
#[path = "../../examples/webgpu_loader_gltf_anisotropy.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_anisotropy;
#[path = "../../examples/webgpu_loader_gltf_iridescence.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_iridescence;
#[path = "../../examples/webgpu_loader_gltf_transmission.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_transmission;
#[path = "../../examples/webgpu_materials_texture_manualmipmap.rs"]
#[allow(dead_code)]
mod webgpu_materials_texture_manualmipmap;

#[path = "../../examples/webgpu_tsl_angular_slicing.rs"]
#[allow(dead_code)]
mod webgpu_tsl_angular_slicing;

#[path = "../../examples/webgpu_textures_2d-array_compressed.rs"]
#[allow(dead_code)]
mod webgpu_textures_2d_array_compressed;

#[path = "../../examples/webgpu_fog_height.rs"]
#[allow(dead_code)]
mod webgpu_fog_height;

#[path = "../../examples/webgpu_shadowmap_opacity.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap_opacity;

#[path = "../../examples/webgpu_shadowmap_csm.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap_csm;

#[path = "../../examples/webgpu_shadowmap_array.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap_array;

#[path = "../../examples/webgpu_shadow_contact.rs"]
#[allow(dead_code)]
mod webgpu_shadow_contact;

#[path = "../../examples/webgpu_materials_retroreflection.rs"]
#[allow(dead_code)]
mod webgpu_materials_retroreflection;

#[path = "../../examples/webgpu_loader_gltf_dispersion.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_dispersion;

#[path = "../../examples/webgpu_materials_envmaps_bpcem.rs"]
#[allow(dead_code)]
mod webgpu_materials_envmaps_bpcem;

#[path = "../../examples/webgpu_loader_gltf_diffuse_roughness.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_diffuse_roughness;

#[path = "../../examples/webgpu_cubemap_adjustments.rs"]
#[allow(dead_code)]
mod webgpu_cubemap_adjustments;

#[path = "../../examples/webgpu_cubemap_dynamic.rs"]
#[allow(dead_code)]
mod webgpu_cubemap_dynamic;

#[path = "../../examples/webgpu_materials_envmaps_groundprojected.rs"]
#[allow(dead_code)]
mod webgpu_materials_envmaps_groundprojected;

#[path = "../../examples/webgpu_cubemap_mix.rs"]
#[allow(dead_code)]
mod webgpu_cubemap_mix;

#[path = "../../examples/webgpu_textures_partialupdate.rs"]
#[allow(dead_code)]
mod webgpu_textures_partialupdate;

#[path = "../../examples/webgpu_multisampled_renderbuffers.rs"]
#[allow(dead_code)]
mod webgpu_multisampled_renderbuffers;

#[path = "../../examples/webgpu_clearcoat.rs"]
#[allow(dead_code)]
mod webgpu_clearcoat;

#[path = "../../examples/webgpu_layers.rs"]
#[allow(dead_code)]
mod webgpu_layers;

#[path = "../../examples/webgpu_baking_lightprobes.rs"]
#[allow(dead_code)]
mod webgpu_baking_lightprobes;

#[path = "../../examples/webgpu_lightprobes.rs"]
#[allow(dead_code)]
mod webgpu_lightprobes;

#[path = "../../examples/webgpu_lightprobes_complex.rs"]
#[allow(dead_code)]
mod webgpu_lightprobes_complex;

#[path = "../../examples/webgpu_camera.rs"]
#[allow(dead_code)]
mod webgpu_camera;

#[path = "../../examples/webgpu_textures_anisotropy.rs"]
#[allow(dead_code)]
mod webgpu_textures_anisotropy;

#[path = "../../examples/webgpu_camera_array.rs"]
#[allow(dead_code)]
mod webgpu_camera_array;

#[path = "../../examples/webgpu_lights_custom.rs"]
#[allow(dead_code)]
mod webgpu_lights_custom;

#[path = "../../examples/webgpu_lights_ies_spotlight.rs"]
#[allow(dead_code)]
mod webgpu_lights_ies_spotlight;

#[path = "../../examples/webgpu_lights_phong.rs"]
#[allow(dead_code)]
mod webgpu_lights_phong;

#[path = "../../examples/webgpu_lights_rectarealight.rs"]
#[allow(dead_code)]
mod webgpu_lights_rectarealight;

#[path = "../../examples/webgpu_lights_selective.rs"]
#[allow(dead_code)]
mod webgpu_lights_selective;

#[path = "../../examples/webgpu_morphtargets.rs"]
#[allow(dead_code)]
mod webgpu_morphtargets;

#[path = "../../examples/webgpu_tsl_compute_attractors_particles.rs"]
#[allow(dead_code)]
mod webgpu_tsl_compute_attractors_particles;

#[path = "../../examples/webgpu_compute_particles.rs"]
#[allow(dead_code)]
mod webgpu_compute_particles;

#[path = "../../examples/webgpu_compute_particles_rain.rs"]
#[allow(dead_code)]
mod webgpu_compute_particles_rain;

#[path = "../../examples/webgpu_compute_particles_snow.rs"]
#[allow(dead_code)]
mod webgpu_compute_particles_snow;

#[path = "../../examples/webgpu_morphtargets_face.rs"]
#[allow(dead_code)]
mod webgpu_morphtargets_face;

#[path = "../../examples/webgpu_skinning_instancing.rs"]
#[allow(dead_code)]
mod webgpu_skinning_instancing;

#[path = "../../examples/webgpu_skinning_instancing_individual.rs"]
#[allow(dead_code)]
mod webgpu_skinning_instancing_individual;

#[path = "../../examples/webgpu_instancing_morph.rs"]
#[allow(dead_code)]
mod webgpu_instancing_morph;

#[path = "../../examples/webgpu_lights_sunlight.rs"]
#[allow(dead_code)]
mod webgpu_lights_sunlight;

#[path = "../../examples/webgpu_lights_dynamic.rs"]
#[allow(dead_code)]
mod webgpu_lights_dynamic;

#[path = "../../examples/webgpu_materials_video.rs"]
#[allow(dead_code)]
mod webgpu_materials_video;

#[path = "../../examples/webgpu_video_frame.rs"]
#[allow(dead_code)]
mod webgpu_video_frame;

#[path = "../../examples/webgpu_unwrap.rs"]
#[allow(dead_code)]
mod webgpu_unwrap;
#[path = "../../examples/webgpu_video_panorama.rs"]
#[allow(dead_code)]
mod webgpu_video_panorama;

#[path = "../../examples/webgpu_vxgi.rs"]
#[allow(dead_code)]
mod webgpu_vxgi;

#[path = "../../examples/webgpu_compute_birds.rs"]
#[allow(dead_code)]
mod webgpu_compute_birds;
#[path = "../../examples/webgpu_compute_cloth.rs"]
#[allow(dead_code)]
mod webgpu_compute_cloth;
#[path = "../../examples/webgpu_compute_geometry.rs"]
#[allow(dead_code)]
mod webgpu_compute_geometry;
#[path = "../../examples/webgpu_compute_particles_fluid.rs"]
#[allow(dead_code)]
mod webgpu_compute_particles_fluid;
#[path = "../../examples/webgpu_compute_points.rs"]
#[allow(dead_code)]
mod webgpu_compute_points;
#[path = "../../examples/webgpu_compute_prefix_sum.rs"]
#[allow(dead_code)]
mod webgpu_compute_prefix_sum;
#[path = "../../examples/webgpu_compute_reduce.rs"]
#[allow(dead_code)]
mod webgpu_compute_reduce;
#[path = "../../examples/webgpu_compute_sort_bitonic.rs"]
#[allow(dead_code)]
mod webgpu_compute_sort_bitonic;
#[path = "../../examples/webgpu_compute_texture.rs"]
#[allow(dead_code)]
mod webgpu_compute_texture;
#[path = "../../examples/webgpu_compute_texture_3d.rs"]
#[allow(dead_code)]
mod webgpu_compute_texture_3d;
#[path = "../../examples/webgpu_compute_texture_pingpong.rs"]
#[allow(dead_code)]
mod webgpu_compute_texture_pingpong;
#[path = "../../examples/webgpu_compute_water.rs"]
#[allow(dead_code)]
mod webgpu_compute_water;
#[path = "../../examples/webgpu_instance_points.rs"]
#[allow(dead_code)]
mod webgpu_instance_points;
#[path = "../../examples/webgpu_lights_physical.rs"]
#[allow(dead_code)]
mod webgpu_lights_physical;
#[path = "../../examples/webgpu_lights_pointlights.rs"]
#[allow(dead_code)]
mod webgpu_lights_pointlights;
#[path = "../../examples/webgpu_lights_projector.rs"]
#[allow(dead_code)]
mod webgpu_lights_projector;
#[path = "../../examples/webgpu_lights_spotlight.rs"]
#[allow(dead_code)]
mod webgpu_lights_spotlight;
#[path = "../../examples/webgpu_lines_fat.rs"]
#[allow(dead_code)]
mod webgpu_lines_fat;
#[path = "../../examples/webgpu_lines_fat_raycasting.rs"]
#[allow(dead_code)]
mod webgpu_lines_fat_raycasting;
#[path = "../../examples/webgpu_lines_fat_wireframe.rs"]
#[allow(dead_code)]
mod webgpu_lines_fat_wireframe;
#[path = "../../examples/webgpu_mesh_batch.rs"]
#[allow(dead_code)]
mod webgpu_mesh_batch;
#[path = "../../examples/webgpu_shadowmap.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap;
#[path = "../../examples/webgpu_shadowmap_pointlight.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap_pointlight;
#[path = "../../examples/webgpu_shadowmap_vsm.rs"]
#[allow(dead_code)]
mod webgpu_shadowmap_vsm;
#[path = "../../examples/webgpu_skinning.rs"]
#[allow(dead_code)]
mod webgpu_skinning;
#[path = "../../examples/webgpu_skinning_points.rs"]
#[allow(dead_code)]
mod webgpu_skinning_points;
#[path = "../../examples/webgpu_tsl_galaxy.rs"]
#[allow(dead_code)]
mod webgpu_tsl_galaxy;
#[path = "../../examples/webgpu_tsl_interoperability.rs"]
#[allow(dead_code)]
mod webgpu_tsl_interoperability;
#[path = "../../examples/webgpu_tsl_vfx_flames.rs"]
#[allow(dead_code)]
mod webgpu_tsl_vfx_flames;
#[path = "../../examples/webgpu_tsl_vfx_linkedparticles.rs"]
#[allow(dead_code)]
mod webgpu_tsl_vfx_linkedparticles;

#[path = "../../examples/webgpu_tsl_raging_sea.rs"]
#[allow(dead_code)]
mod webgpu_tsl_raging_sea;

#[path = "../../examples/webgpu_tsl_procedural_terrain.rs"]
#[allow(dead_code)]
mod webgpu_tsl_procedural_terrain;

#[path = "../../examples/webgpu_tsl_wood.rs"]
#[allow(dead_code)]
mod webgpu_tsl_wood;

#[path = "../../examples/webgpu_tsl_vfx_tornado.rs"]
#[allow(dead_code)]
mod webgpu_tsl_vfx_tornado;

#[path = "../../examples/webgpu_upscaling_taau.rs"]
#[allow(dead_code)]
mod webgpu_upscaling_taau;

#[path = "../../examples/webgpu_volume_perlin.rs"]
#[allow(dead_code)]
mod webgpu_volume_perlin;

#[path = "../../examples/webgpu_volume_cloud.rs"]
#[allow(dead_code)]
mod webgpu_volume_cloud;

#[path = "../../examples/webgpu_volume_fire.rs"]
#[allow(dead_code)]
mod webgpu_volume_fire;

#[path = "../../examples/webgpu_caustics.rs"]
#[allow(dead_code)]
mod webgpu_caustics;

#[path = "../../examples/webgpu_volume_aurora.rs"]
#[allow(dead_code)]
mod webgpu_volume_aurora;

#[path = "../../examples/webgpu_volume_lighting.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting;

#[path = "../../examples/webgpu_volume_caustics.rs"]
#[allow(dead_code)]
mod webgpu_volume_caustics;

#[path = "../../examples/webgpu_volume_lighting_rectarea.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting_rectarea;

#[path = "../../examples/webgpu_volume_lighting_traa.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting_traa;

#[path = "../../examples/webgpu_struct_drawindirect.rs"]
#[allow(dead_code)]
mod webgpu_struct_drawindirect;

#[path = "../../examples/webgpu_particles.rs"]
#[allow(dead_code)]
mod webgpu_particles;

#[path = "../../examples/webgpu_sprites.rs"]
#[allow(dead_code)]
mod webgpu_sprites;

#[path = "../../examples/webgpu_instance_sprites.rs"]
#[allow(dead_code)]
mod webgpu_instance_sprites;

#[path = "../../examples/webgpu_materials_sss.rs"]
#[allow(dead_code)]
mod webgpu_materials_sss;

#[path = "../../examples/webgpu_materials_matcap.rs"]
#[allow(dead_code)]
mod webgpu_materials_matcap;

#[path = "../../examples/webgpu_materials_displacementmap.rs"]
#[allow(dead_code)]
mod webgpu_materials_displacementmap;

#[path = "../../examples/webgpu_materials_lightmap.rs"]
#[allow(dead_code)]
mod webgpu_materials_lightmap;

#[path = "../../examples/webgpu_materials_toon.rs"]
#[allow(dead_code)]
mod webgpu_materials_toon;

#[path = "../../examples/webgpu_occlusion.rs"]
#[allow(dead_code)]
mod webgpu_occlusion;

#[path = "../../examples/webgpu_mirror.rs"]
#[allow(dead_code)]
mod webgpu_mirror;

#[path = "../../examples/webgpu_materials_alphahash.rs"]
#[allow(dead_code)]
mod webgpu_materials_alphahash;

#[path = "../../examples/webgpu_materials_arrays.rs"]
#[allow(dead_code)]
mod webgpu_materials_arrays;

#[path = "../../examples/webgpu_loader_gltf_compressed.rs"]
#[allow(dead_code)]
mod webgpu_loader_gltf_compressed;

#[path = "../../examples/webgpu_equirectangular.rs"]
#[allow(dead_code)]
mod webgpu_equirectangular;

#[path = "../../examples/webgpu_texturegather.rs"]
#[allow(dead_code)]
mod webgpu_texturegather;

#[path = "../../examples/webgpu_texturegrad.rs"]
#[allow(dead_code)]
mod webgpu_texturegrad;

#[path = "../../examples/webgpu_color_grading.rs"]
#[allow(dead_code)]
mod webgpu_color_grading;

#[path = "../../examples/webgpu_lensflares.rs"]
#[allow(dead_code)]
mod webgpu_lensflares;

#[path = "../../examples/webgpu_lod_transition.rs"]
#[allow(dead_code)]
mod webgpu_lod_transition;

#[path = "../../examples/webgpu_postprocessing_3dlut.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_3dlut;

#[path = "../../examples/webgpu_postprocessing_godrays.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_godrays;

#[path = "../../examples/webgpu_postprocessing_lensflare.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_lensflare;

#[path = "../../examples/webgpu_postprocessing_outline.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_outline;

#[path = "../../examples/webgpu_clipping.rs"]
#[allow(dead_code)]
mod webgpu_clipping;

#[path = "../../examples/webgpu_tsl_noise_smoothing.rs"]
#[allow(dead_code)]
mod webgpu_tsl_noise_smoothing;

#[path = "../../examples/webgpu_tsl_occlusion_dither.rs"]
#[allow(dead_code)]
mod webgpu_tsl_occlusion_dither;

#[path = "../../examples/webgpu_materialx_noise.rs"]
#[allow(dead_code)]
mod webgpu_materialx_noise;

#[path = "../../examples/webgpu_camera_logarithmicdepthbuffer.rs"]
#[allow(dead_code)]
mod webgpu_camera_logarithmicdepthbuffer;

#[path = "../../examples/webgpu_centroid_sampling.rs"]
#[allow(dead_code)]
mod webgpu_centroid_sampling;
#[path = "../../examples/webgpu_clipping_stencil.rs"]
#[allow(dead_code)]
mod webgpu_clipping_stencil;
#[path = "../../examples/webgpu_rendertarget_2d-array_3d.rs"]
#[allow(dead_code)]
mod webgpu_rendertarget_2d_array_3d;
#[path = "../../examples/webgpu_reversed_depth_buffer.rs"]
#[allow(dead_code)]
mod webgpu_reversed_depth_buffer;
#[path = "../../examples/webgpu_storage_buffer.rs"]
#[allow(dead_code)]
mod webgpu_storage_buffer;
#[path = "../../examples/webgpu_textures_2d-array.rs"]
#[allow(dead_code)]
mod webgpu_textures_2d_array;

/// The two clipping rungs' pixel tests.
mod clipping;

fn three_js_dir() -> PathBuf {
    three_rs::testing::three_js_dir()
}

fn out_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/e2e")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

use three_rs::testing::Comparison;

/// Three's reference screenshot for `name`, through the comparator in
/// `three_rs::testing`.
fn compare(name: &str, actual: &Path, out: &Path) -> Comparison {
    let expected = three_js_dir()
        .join("examples/screenshots")
        .join(format!("{name}.jpg"));
    let result = three_rs::testing::compare(actual, &expected, out);
    println!("compare: {result:?}");
    result
}

#[test]
fn webgpu_sandbox() {
    let name = "webgpu_sandbox";
    let out = out_dir(name);
    let _gpu = gpu();
    let mut app = webgpu_sandbox::init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    webgpu_sandbox::animate(&mut app);

    // Sparse draws can slip through an image threshold. Check their native
    // topologies in addition to the screenshot.
    let render = app.renderer.info().render;
    assert_eq!((render.points, render.lines), (1000, 4));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));
    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);
    let result = compare(name, &actual, &out);
    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_sandbox::animate, |app| {
        app.renderer.device()
    });
    let rotation = app.cube.borrow().rotation;
    let frames = f64::from(STEADY_FRAMES + 1);
    assert!((rotation.x - frames * 0.01).abs() < 1e-12);
    assert!((rotation.y - frames * 0.02).abs() < 1e-12);
}

#[test]
fn webgpu_parallax_uv() {
    let name = "webgpu_parallax_uv";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_parallax_uv::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_parallax_uv::animate(&mut app);
    println!("{name}: {}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_parallax_uv::animate, |app| {
        app.renderer.device()
    });

    // Hold the camera still so the two slider checks cannot pass by
    // mistaking the page's automatic orbit for a texture change.
    app.controls.auto_rotate = false;
    let mut frame = || {
        app.renderer.render(&app.scene, &mut app.camera);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let base = frame();
    app.parallax_scale.set(vec![0.2]);
    let shifted = frame();
    assert!(base != shifted, "parallax scale had no effect");
    app.scale_uv.set(vec![1.0]);
    assert!(shifted != frame(), "UV scale had no effect");
}

#[test]
fn webgpu_tonemapping() {
    let name = "webgpu_tonemapping";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tonemapping::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tonemapping::animate(&mut app);
    println!("{name}: {}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tonemapping::animate, |app| {
        app.renderer.device()
    });

    // Exercise the page's tone-mapping selector without moving the camera.
    // At exposure 1 the linear clamp and no tone mapping can both produce
    // the same 8-bit pixels. At 0.7 only the latter ignores exposure.
    // Compare against the final steady frame. OrbitControls ran between
    // the reference capture and this point. Keep the view fixed from here.
    app.renderer.render(&app.scene, &mut app.camera);
    let fixed = app.renderer.read_canvas_pixels().unwrap().2;
    app.renderer.tone_mapping_exposure = 0.7;
    let mut frames: Vec<Vec<u8>> = Vec::new();
    for (label, operator) in webgpu_tonemapping::TONE_MAPPING_OPTIONS {
        app.renderer.tone_mapping = operator;
        app.renderer.render(&app.scene, &mut app.camera);
        let frame = app.renderer.read_canvas_pixels().unwrap().2;
        for previous in &frames {
            let changed = frame
                .as_chunks::<4>()
                .0
                .iter()
                .zip(previous.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            assert!(
                changed > 1000,
                "duplicate tone mapping: {label} ({changed} pixels changed)"
            );
        }
        frames.push(frame);
    }
    app.renderer.tone_mapping_exposure = 1.0;
    app.renderer.render(&app.scene, &mut app.camera);
    let restored = app.renderer.read_canvas_pixels().unwrap().2;
    let path = out.join("restored.png");
    three_rs::testing::write_png(path.to_str().unwrap(), width, height, &restored);
    let result = compare(name, &path, &out.join("restored"));
    println!("restored neutral: {result:?}");
    assert!(result.pass, "restored {name}: {result:?}");
    assert!(
        restored == fixed,
        "Neutral did not round-trip, {} changed channels",
        restored.iter().zip(&fixed).filter(|(x, y)| x != y).count()
    );

    app.scene.background_blurriness = 0.8;
    app.renderer.render(&app.scene, &mut app.camera);
    let blurred = app.renderer.read_canvas_pixels().unwrap().2;
    assert!(blurred != fixed, "background blur had no effect");
    app.scene.background_intensity = 0.0;
    app.renderer.render(&app.scene, &mut app.camera);
    let dark = app.renderer.read_canvas_pixels().unwrap().2;
    assert!(dark != blurred, "background intensity had no effect");
}

#[test]
fn webgpu_depth_texture() {
    let name = "webgpu_depth_texture";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_depth_texture::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_depth_texture::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_depth_texture::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_instance_mesh() {
    let name = "webgpu_instance_mesh";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instance_mesh::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instance_mesh::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_instance_mesh::animate, |app| {
        app.renderer.device()
    });
}

/// Not graded: three.js itself scores 0.314% (314 pixels) against its own
/// `webgpu_instance_path.jpg` on this machine, over the 0.1% limit, and the
/// port's frame is pixel-identical to three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`, max channel difference 0). See
/// `docs/webgpu_modifier_curve-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_instance_path() {
    let name = "webgpu_instance_path";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instance_path::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instance_path::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_instance_path::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_modifier_curve() {
    let name = "webgpu_modifier_curve";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_modifier_curve::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_modifier_curve::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_modifier_curve::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_instance_uniform() {
    let name = "webgpu_instance_uniform";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instance_uniform::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instance_uniform::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // The point of the page: twelve meshes drawing from one node graph, with
    // the per-object `vec3` uniform the only difference between the draws.
    // Three programs and three pipelines — the grid, the teapot material and
    // the output pass — and twelve of the fourteen `NodeBuilder::build` runs
    // produce WGSL the cache already has.
    //
    // Three's page hands the *same* `Material` object to all twelve meshes and
    // so builds twice; a `MeshBasicNodeMaterial` is a value here and
    // `Material.clone()` gets a fresh `MaterialId` (`src/materials/mod.rs`), so
    // the port builds once per mesh and deduplicates on the generated WGSL. The
    // GPU sees the same three modules and three pipelines either way; the
    // difference is twelve first-frame builds, and nothing on a steady frame.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");
    assert_eq!(
        (
            info.build.programs_compiled,
            info.build.pipelines_built,
            info.memory.programs
        ),
        (14, 3, 3),
        "twelve instance-uniform teapots must share one program and one pipeline"
    );

    steady_frame(name, &mut app, webgpu_instance_uniform::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_materials() {
    let name = "webgpu_materials";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // Materials 28 and 29 of the page are the same expression twice: once
    // through an `Fn()` with a named input, once with the texture captured.
    // Three generates byte-identical WGSL for the two and they share one
    // program; so must the port. Nineteen programs are built — the grid, the
    // seventeen teapots and the output pass — and eighteen survive
    // deduplication.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");
    assert_eq!(
        (info.build.programs_compiled, info.memory.programs),
        (19, 18),
        "the two desaturate materials must share one program"
    );

    steady_frame(name, &mut app, webgpu_materials::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_materials_cubemap_mipmaps`: two spheres over the same nine cube
/// levels, one with the mips loaded from files and one with them generated by
/// the backend. The frame is the comparison, so a bug in either upload path
/// shows up as one sphere disagreeing with the other.
#[test]
fn webgpu_materials_cubemap_mipmaps() {
    let name = "webgpu_materials_cubemap_mipmaps";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_cubemap_mipmaps::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_cubemap_mipmaps::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_cubemap_mipmaps::animate,
        |app| app.renderer.device(),
    );
}

/// `webgpu_materials_envmaps`: the cube-reflection default of the environment
/// mapping page — a `CubeTexture` background and one `MeshBasicMaterial`
/// sphere reflecting it. Both the GUI's `Type` and its `Refraction` toggle
/// are at their defaults for the first frame, so nothing equirectangular and
/// nothing refractive is in this image.
#[test]
fn webgpu_materials_envmaps() {
    let name = "webgpu_materials_envmaps";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_envmaps::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_envmaps::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_envmaps::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_materials_basic() {
    let name = "webgpu_materials_basic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_basic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_basic::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_basic::animate, |app| {
        app.renderer.device()
    });
}

/// Not graded: three.js itself scores 0.143% (143 pixels) against its own
/// `webgpu_materials_node_instance.jpg` on this machine, over the 0.1% limit.
/// The port scores the same 143, and its frame is byte-for-byte three's.
/// See `docs/webgpu_materials_node_instance-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materials_node_instance() {
    let name = "webgpu_materials_node_instance";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_node_instance::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_node_instance::animate(&mut app);
    // 1600 materials, one build, and the output pass.
    assert_eq!(app.renderer.info().build.programs_compiled, 2);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_node_instance::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_rtt() {
    let name = "webgpu_rtt";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_rtt::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_rtt::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_rtt::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_masking() {
    let name = "webgpu_postprocessing_masking";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_masking::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_masking::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_masking::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_difference() {
    let name = "webgpu_postprocessing_difference";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_difference::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_difference::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_difference::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_direct() {
    let name = "webgpu_postprocessing_direct";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_direct::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_direct::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_direct::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_radial_blur() {
    let name = "webgpu_postprocessing_radial_blur";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_radial_blur::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_radial_blur::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_radial_blur::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_ssaa() {
    let name = "webgpu_postprocessing_ssaa";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssaa::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssaa::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_ssaa::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_ca() {
    let name = "webgpu_postprocessing_ca";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ca::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ca::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_ca::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_transition() {
    let name = "webgpu_postprocessing_transition";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_transition::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_transition::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_transition::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_sobel() {
    let name = "webgpu_postprocessing_sobel";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_sobel::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_sobel::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_sobel::animate,
        |app| app.renderer.device(),
    );
}

/// Five spheres and a chart of gradients, through ACES, the sRGB transfer and
/// a table of the Color Grading extension's: a preset exported to `.cube` text
/// and parsed back. `tests/addons_color_grading.rs` checks the table's numbers
/// for every preset, and `tests/color_grading_frames.rs` the other two views.
#[test]
fn webgpu_color_grading() {
    let name = "webgpu_color_grading";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_color_grading::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_color_grading::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_color_grading::animate, |app| {
        app.renderer.device()
    });
}

/// Three thousand boxes in fog, and three lights with a flare each: one in
/// view, whose five elements draw over the frame, and two out of it. Each
/// flare in view also copies 16x16 pixels of the frame twice, inside the
/// scene pass, and puts them back.
#[test]
fn webgpu_lensflares() {
    let name = "webgpu_lensflares";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lensflares::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lensflares::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lensflares::animate, |app| {
        app.renderer.device()
    });
}

/// 625 statues, each an `LOD` of the statue and an `Impostor` that crossfade
/// under complementary dither masks: 24 statues, 52 in transition and 549
/// impostors. The impostors' atlas is baked inside the frame, through MRT, and
/// both levels cast shadows.
#[test]
fn webgpu_lod_transition() {
    let name = "webgpu_lod_transition";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lod_transition::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lod_transition::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lod_transition::animate, |app| {
        app.renderer.device()
    });
}

/// The coffee mug and its smoke through `renderOutput()` and `Lut3DNode`,
/// graded by `Bourbon 64.CUBE` at full intensity. The nine tables are all
/// loaded in `init()`, through the three LUT loaders, as the page does.
#[test]
fn webgpu_postprocessing_3dlut() {
    let name = "webgpu_postprocessing_3dlut";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_3dlut::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_3dlut::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_3dlut::animate,
        |app| app.renderer.device(),
    );
}

/// Spheres, a torus, a floor and `tree.obj` under a shadow-casting light,
/// with `OutlineNode`'s outline added over the scene pass. No pointer has
/// moved, so the selection is empty: the outline's passes are skipped and
/// its composite adds nothing, as in three.js' frame. `tests/outline_frames.rs`
/// covers a selection.
#[test]
fn webgpu_postprocessing_outline() {
    let name = "webgpu_postprocessing_outline";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_outline::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_outline::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_outline::animate,
        |app| app.renderer.device(),
    );
}

/// A soft brush above white, on a half-float canvas in extended sRGB.
///
/// Ignored: three.js itself scores 3593 of 100000 pixels (3.6%) against its
/// own `webgpu_hdr.jpg` on this machine, over the 0.1% limit. The canvas is
/// white in both, and the text in the picture is the page's `#no-hdr` notice,
/// a DOM element the browser lays out in the machine's own font. The port has
/// no DOM, so its white frame scores 11200. What the page draws is gated by
/// `tests/hdr_canvas_frames.rs` instead. See `docs/webgpu_hdr-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_hdr() {
    let name = "webgpu_hdr";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_hdr::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_hdr::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_hdr::animate, |app| {
        app.renderer.device()
    });
}

/// Sixteen KTX2 files, each drawn through its own scissored viewport.
///
/// Ignored: three.js itself scores 2078 of 100000 pixels (2.1%) against its
/// own `webgpu_loader_texture_ktx2.jpg` on this machine, over the 0.1% limit.
/// Most of the picture is the page's headings, descriptions and labels, which
/// the browser lays out in the machine's own fonts. The port has no DOM, so
/// it scores 3676. What the page draws, all sixteen textures of it, is gated
/// by `tests/loader_texture_ktx2_frames.rs` instead. See
/// `docs/webgpu_loader_texture_ktx2-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_loader_texture_ktx2() {
    let name = "webgpu_loader_texture_ktx2";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_texture_ktx2::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_texture_ktx2::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_loader_texture_ktx2::animate, |app| {
        app.renderer.device()
    });
}

/// Fifty smoke sprites that fade out where they meet the statue and the
/// ground, reading the opaque scene's depth from a copy of the antialiased
/// canvas's own depth buffer. At the pinned time every sprite is mid-life, so
/// the fade decides the picture.
#[test]
fn webgpu_particles_soft() {
    let name = "webgpu_particles_soft";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_particles_soft::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_particles_soft::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_particles_soft::animate, |app| {
        app.renderer.device()
    });
}

/// Michelle and one of four spheres glow: their materials' own `mrtNode`s
/// write the pass's `mask` output, which is blurred and added to the picture.
#[test]
fn webgpu_mrt_mask() {
    let name = "webgpu_mrt_mask";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_mrt_mask::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_mrt_mask::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_mrt_mask::animate, |app| {
        app.renderer.device()
    });
}

/// 50000 additive sprites spiralling on a sphere through one scene pass and
/// `AfterImageNode`'s feedback composite. The graded frame is the first, so
/// the composite's previous target is still zero.
///
/// Ignored: the port's frame is identical to three.js' own frame for the page
/// here, and three itself fails `webgpu_postprocessing_afterimage.jpg` on
/// this machine by the same 562 pixels. See
/// `docs/webgpu_postprocessing_afterimage-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_afterimage() {
    let name = "webgpu_postprocessing_afterimage";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_afterimage::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_afterimage::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_afterimage::animate,
        |app| app.renderer.device(),
    );
}

/// The coffee mug under `retroPass()` and the CRT stack.
///
/// Ignored: three.js itself scores 1503 of 100000 pixels (1.5%) against its
/// own `webgpu_postprocessing_retro.jpg` on this machine, over the 0.1% limit,
/// and the port scores the same 1503. Against three's own frame here
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, 800×500) 4243 pixels differ
/// by more than 2 of 255 (max 49), all scattered over the JPEG-textured mug
/// and table. See `docs/webgpu_postprocessing_retro-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_retro() {
    let name = "webgpu_postprocessing_retro";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_retro::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_retro::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_retro::animate,
        |app| app.renderer.device(),
    );
}

/// A model on a floor, lit by nothing but a light map that builds up as four
/// shadow-casting lights jump around.
///
/// Ignored: three.js itself scores 46249 of 100000 pixels (46.2%) against its
/// own `webgpu_baking_shadowmap.jpg` on this machine, over the 0.1% limit, and
/// lists the page in its e2e suite's exceptions ("Need more time to render").
/// The port scores the same 46249. The graded frame is the first, whose light
/// map holds one sample at a weight of 1/200. Time alone does not reach the
/// screenshot: after 300 frames both score 43800, and the settled picture is
/// darker than it. Against three's own
/// frames here the port differs in 0 pixels on frames 1, 3, 12 and 300.
/// `tests/baking_shadowmap_frames.rs` gates the light map itself. See
/// `docs/webgpu_baking_shadowmap-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_baking_shadowmap() {
    let name = "webgpu_baking_shadowmap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_baking_shadowmap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_baking_shadowmap::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_baking_shadowmap::animate, |app| {
        app.renderer.device()
    });
}

/// A torus knot in a room lit only by the probes `LightProbeGridVoxelBaker`
/// bakes over the page's first twenty frames.
///
/// Ignored: three.js itself scores 24025 of 100000 pixels (24%) against its
/// own `webgpu_baking_lightprobes.jpg` on this machine, and lists the page in
/// its e2e suite's exceptions. The screenshot is a finished bake in random
/// colors; the suite's frame is the first, before anything is baked. The port
/// scores 23705, as three does with its progress bar hidden. Against three's
/// own frames here the port is pixel-identical at 800×500, on the first frame
/// and on the finished bake. `tests/baking_lightprobes_frames.rs` gates the
/// bake. See `docs/webgpu_baking_lightprobes-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_baking_lightprobes() {
    let name = "webgpu_baking_lightprobes";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_baking_lightprobes::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_baking_lightprobes::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_baking_lightprobes::animate, |app| {
        app.renderer.device()
    });
}

/// Lucy in cloud fog raymarched at 0.4 of the resolution into a red target
/// and brought back by a joint bilateral filter over the full-size depth. See
/// `docs/webgpu_postprocessing_fog-progress.md`.
#[test]
fn webgpu_postprocessing_fog() {
    let name = "webgpu_postprocessing_fog";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_fog::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_fog::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_fog::animate, |app| {
        app.renderer.device()
    });
}

/// `createNoise3DTexture()`'s bytes. The hash is FNV-1a over the
/// `Uint8Array` the page's own function returns at r188, run under node.
#[test]
fn postprocessing_fog_volume_matches_three() {
    let data = webgpu_postprocessing_fog::volume_data();
    assert_eq!(data.len(), 96 * 96 * 96);
    let hash = data.iter().fold(0xcbf29ce484222325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(hash, 0x02d73ca4c652346c);
}

/// The GUI's three filters, its density and its resolution scale. The Gaussian
/// filter reads the raymarch without sampling it in the composite, so this
/// also holds the raymarch to being redrawn under it.
#[test]
fn postprocessing_fog_filters_and_density_change_the_frame() {
    use webgpu_postprocessing_fog::{animate, init, App, Filter};
    let _gpu = gpu();
    let mut app = init();
    let frame = |app: &mut App| {
        animate(app);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    // Ignores the few levels a shadow edge moves by.
    let differ = |a: &[u8], b: &[u8]| {
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .filter(|(a, b)| a[0].abs_diff(b[0]) > 8)
            .count()
    };
    let bilateral = frame(&mut app);
    assert_eq!(app.fog.low_res_fog.texture().size(), (320, 200));
    app.set_filter(Filter::Raw);
    let raw = frame(&mut app);
    app.set_filter(Filter::Gaussian);
    let blurred = frame(&mut app);
    assert!(bilateral != raw && blurred != raw && blurred != bilateral);
    app.fog.fog_density.set(vec![0.0]);
    let blurred_clear = frame(&mut app);
    let lit = differ(&blurred, &blurred_clear);
    assert!(lit > 1000, "density moved {lit} pixels under the blur");
    app.set_filter(Filter::JointBilateral);
    let clear = frame(&mut app);
    let lit = differ(&bilateral, &clear);
    assert!(lit > 1000, "density moved {lit} pixels");
    app.set_grid(true);
    app.set_resolution_scale(0.5);
    let grid = frame(&mut app);
    assert!(differ(&grid, &clear) > 1000);
    assert_eq!(app.fog.low_res_fog.texture().size(), (400, 250));
}

/// A valley of half a million instanced trees under a node fog and a
/// background gradient, lit by a baked sky and a shadow map drawn once. See
/// `docs/webgpu_custom_fog-progress.md`.
#[test]
fn webgpu_custom_fog() {
    let name = "webgpu_custom_fog";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_custom_fog::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_custom_fog::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_custom_fog::animate, |app| {
        app.renderer.device()
    });
}

/// An avenue of posts and towers under a `SunLight`'s two shadow cascades, lit
/// by a baked sky. See `docs/webgpu_lights_sunlight-progress.md`.
#[test]
fn webgpu_lights_sunlight() {
    let name = "webgpu_lights_sunlight";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_sunlight::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_sunlight::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_sunlight::animate, |app| {
        app.renderer.device()
    });
}

/// The GUI's cascade tint, shadow range, shadow resolution and sun. Every step
/// ends by putting the value back, and the last frame is the first again.
#[test]
fn lights_sunlight_settings_change_the_frame() {
    use webgpu_lights_sunlight::{animate, init, App};
    let _gpu = gpu();
    let mut app = init();
    let frame = |app: &mut App| {
        animate(app);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let differ = |a: &[u8], b: &[u8]| {
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8))
            .count()
    };
    let page = frame(&mut app);

    app.set_show_cascades(true);
    let tinted = frame(&mut app);
    let moved = differ(&page, &tinted);
    assert!(moved > 20_000, "the tint moved {moved} pixels");
    // Red, green and blue scaled apart, by another amount past the split.
    let ratio = |x: usize, y: usize| {
        let at = (y * 800 + x) * 4;
        [0, 2].map(|c| f64::from(tinted[at + c]) / f64::from(page[at + c]))
    };
    let (near, far) = (ratio(400, 490), ratio(400, 252));
    assert!(
        (near[0] - far[0]).abs() > 0.1 || (near[1] - far[1]).abs() > 0.1,
        "one tint for both cascades: {near:?} and {far:?}"
    );
    app.set_show_cascades(false);
    assert_eq!(frame(&mut app), page);

    app.set_shadow_far(100.);
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 100, "the shadow range moved {moved} pixels");
    app.set_shadow_far(1000.);

    app.set_shadow_resolution(256.);
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 100, "the resolution moved {moved} pixels");
    app.set_shadow_resolution(2048.);
    assert_eq!(frame(&mut app), page);

    app.params.azimuth = 60.;
    app.params.elevation = 40.;
    app.update_sun();
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 100_000, "the sun moved {moved} pixels");
    app.params.azimuth = 135.;
    app.params.elevation = 10.;
    app.update_sun();
    assert_eq!(frame(&mut app), page);
}

/// A field of standard materials under two point lights that
/// `DynamicLighting` reads from uniform arrays. See
/// `docs/webgpu_lights_dynamic-progress.md`.
#[test]
fn webgpu_lights_dynamic() {
    let name = "webgpu_lights_dynamic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_dynamic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_dynamic::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_dynamic::animate, |app| {
        app.renderer.device()
    });
}

/// The GUI's buttons and its two switches. In dynamic mode
/// no light that comes or goes compiles a program for the lit materials.
#[test]
fn lights_dynamic_settings_change_the_frame() {
    use webgpu_lights_dynamic::{animate, init, App};
    let _gpu = gpu();
    let mut app = init();
    let frame = |app: &mut App| {
        animate(app);
        let compiled = app.renderer.info().build.programs_compiled;
        (app.renderer.read_canvas_pixels().unwrap().2, compiled)
    };
    let differ = |a: &[u8], b: &[u8], by: u8| {
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > by))
            .count()
    };
    let (page, _) = frame(&mut app);

    app.add_light();
    let (three_lights, compiled) = frame(&mut app);
    // The new light's marker is a new material.
    assert_eq!(compiled, 1, "a third light compiled");
    let moved = differ(&page, &three_lights, 8);
    assert!(moved > 20_000, "the third light moved {moved} pixels");

    app.set_dynamic(false);
    let (one_by_one, compiled) = frame(&mut app);
    assert!(compiled > 0, "the lights were still batched");
    // The ambient light's own node adds to the radiance as well, which its
    // data node does not: the metals are a little brighter.
    let moved = differ(&three_lights, &one_by_one, 8);
    assert!(moved < 5_000, "the modes differ in {moved} pixels");
    app.set_dynamic(true);

    app.remove_light();
    let (again, compiled) = frame(&mut app);
    assert_eq!((again == page, compiled), (true, 0));

    app.remove_all_lights();
    let (dark, compiled) = frame(&mut app);
    assert_eq!(compiled, 0, "no lights compiled");
    assert!(dark.as_chunks::<4>().0.iter().all(|p| p[0] < 80));

    app.set_auto_add(true);
    animate(&mut app);
    assert_eq!(app.point_lights.len(), 0);
    three_rs::testing::pin_time(Some(500.));
    animate(&mut app);
    animate(&mut app);
    assert_eq!(app.point_lights.len(), 1);
    app.set_auto_add(false);
    three_rs::testing::pin_time(Some(5000.));
    animate(&mut app);
    assert_eq!(app.point_lights.len(), 1);
    three_rs::testing::pin_time(Some(0.));
}

/// The GUI's fog, its forest cull, its sun and its new terrain. Every step
/// ends by putting the value back, so each is measured against the page's own
/// frame.
#[test]
fn custom_fog_settings_change_the_frame() {
    use webgpu_custom_fog::{animate, init, App};
    let _gpu = gpu();
    let mut app = init();
    let frame = |app: &mut App| {
        animate(app);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let differ = |a: &[u8], b: &[u8]| {
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .filter(|(a, b)| a[0].abs_diff(b[0]) > 8)
            .count()
    };
    let page = frame(&mut app);

    app.fog.fog_top.set(vec![115.]);
    app.fog.haze.set(vec![0.004]);
    let foggy = frame(&mut app);
    let moved = differ(&page, &foggy);
    assert!(moved > 40_000, "the fog moved {moved} pixels");
    app.fog.fog_top.set(vec![55.]);
    app.fog.haze.set(vec![0.0012]);

    let (from, to) = (app.forest.from.get(), app.forest.to.get());
    app.forest.from.set(vec![50.]);
    app.forest.to.set(vec![100.]);
    let culled = frame(&mut app);
    let moved = differ(&page, &culled);
    assert!(moved > 1000, "the cull moved {moved} pixels");
    app.forest.from.set(from);
    app.forest.to.set(to);
    assert_eq!(differ(&page, &frame(&mut app)), 0);

    app.update_sun(40., 60.);
    let noon = frame(&mut app);
    let moved = differ(&page, &noon);
    assert!(moved > 20_000, "the sun moved {moved} pixels");
    app.update_sun(11., 150.);
    assert_eq!(differ(&page, &frame(&mut app)), 0);

    app.new_seed();
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 20_000, "the new seed moved {moved} pixels");
}

/// Bare trees in exponential fog, with a half-size blur of the frame mixed in
/// by the fog's own factor. See `docs/webgpu_custom_fog_scattering-progress.md`.
#[test]
fn webgpu_custom_fog_scattering() {
    let name = "webgpu_custom_fog_scattering";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_custom_fog_scattering::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_custom_fog_scattering::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_custom_fog_scattering::animate,
        |app| app.renderer.device(),
    );
}

/// The GUI: the blur in or out, the density, which also moves the far plane,
/// and the blur's spread.
#[test]
fn custom_fog_scattering_settings_change_the_frame() {
    use webgpu_custom_fog_scattering::{animate, init, App};
    let _gpu = gpu();
    let mut app = init();
    let frame = |app: &mut App| {
        animate(app);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let differ = |a: &[u8], b: &[u8]| {
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .filter(|(a, b)| a[0].abs_diff(b[0]) > 8)
            .count()
    };
    let page = frame(&mut app);

    app.set_scattering_enabled(false);
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 1000, "the scattering moved {moved} pixels");
    app.set_scattering_enabled(true);
    assert_eq!(differ(&page, &frame(&mut app)), 0);

    app.scattering.factor.set(vec![5.]);
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 1000, "the spread moved {moved} pixels");
    app.scattering.factor.set(vec![2.]);

    app.set_density(0.05);
    let far = app.camera.borrow().far;
    assert!(((-(0.05 * far).powi(2)).exp() - 0.001).abs() < 1e-12);
    let moved = differ(&page, &frame(&mut app));
    assert!(moved > 20_000, "the density moved {moved} pixels");
    app.set_density(0.11);
    assert_eq!(differ(&page, &frame(&mut app)), 0);
}

/// The steampunk camera on a mirror disc, reflecting the previous frame.
///
/// Ignored: three.js itself scores 5388 of 100000 pixels (5.4%) against its
/// own `webgpu_postprocessing_ssr_mirror.jpg` on this machine, over the 0.1%
/// limit, and lists the page in its e2e suite's exceptions. The port scores
/// 5368. The screenshot predates the page: it was last taken before SSR moved
/// into the materials, so letting the reflection converge does not reach it
/// either (three 10060, the port 10047, after 12 frames). Against three's own
/// frames here the port differs in 0 pixels on the first frame and 2 on the
/// twelfth. `tests/ssr_mirror_frames.rs` gates the reflection itself. See
/// `docs/webgpu_postprocessing_ssr_mirror-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_ssr_mirror() {
    let name = "webgpu_postprocessing_ssr_mirror";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssr_mirror::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssr_mirror::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_ssr_mirror::animate,
        |app| app.renderer.device(),
    );
}

/// The Warkarma dungeon through the whole denoised SSR chain: pre-pass,
/// stochastic rays, temporal reprojection, recurrent denoise, then the beauty
/// shading the result, graded, TRAA and RCAS.
///
/// The rays trace the previous frame, which the graded one does not have: its
/// environment specular is black, as three's is before the reprojection is
/// set up. `tests/ssr_pages_frames.rs` gates the reflection itself. See
/// `docs/webgpu_postprocessing_ssr_stochastic-progress.md`.
#[test]
fn webgpu_postprocessing_ssr_stochastic() {
    let name = "webgpu_postprocessing_ssr_stochastic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssr_stochastic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssr_stochastic::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_ssr_stochastic::animate,
        |app| app.renderer.device(),
    );
}

/// Turning spheres on a polished floor, through `ssr_stochastic`'s chain with
/// TRAA alone behind it. The clock is pinned, so the graded frame is `time =
/// 0`; `tests/ssr_pages_frames.rs` gates the reflection. See
/// `docs/webgpu_postprocessing_ssr_animation-progress.md`.
#[test]
fn webgpu_postprocessing_ssr_animation() {
    let name = "webgpu_postprocessing_ssr_animation";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssr_animation::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssr_animation::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_ssr_animation::animate,
        |app| app.renderer.device(),
    );
}

/// The Cornell box lit by last frame's beauty.
///
/// Ignored: three.js r188 itself scores 8843 of 100000 pixels (8.8%) against
/// its own `webgpu_postprocessing_ssgi.jpg` on this machine, over the 0.1%
/// limit, and lists the page in its e2e suite's exceptions. The port scores
/// the same 8843, and its frame is three's to the pixel. The harness takes
/// the first frame, whose SSGI has no previous beauty to gather, and the
/// screenshot is of a settled picture:
/// [`webgpu_postprocessing_ssgi_settled`] compares that one.
/// See `docs/webgpu_postprocessing_ssgi-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_ssgi() {
    let name = "webgpu_postprocessing_ssgi";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssgi::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssgi::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_ssgi::animate, |app| {
        app.renderer.device()
    });
}

/// The page's twelfth frame against the same screenshot, at the same limit:
/// the light has bounced and TRAA has a history. three's own twelfth frame
/// differs from it in 2 of 100000 pixels here, and so does the port's.
/// This is not the page's grade, which is the first frame, as for every page.
#[test]
fn webgpu_postprocessing_ssgi_settled() {
    let out = out_dir("webgpu_postprocessing_ssgi_settled");
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssgi::init();
    for _ in 0..12 {
        webgpu_postprocessing_ssgi::animate(&mut app);
    }

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);
    let result = compare("webgpu_postprocessing_ssgi", &actual, &out);
    println!(
        "webgpu_postprocessing_ssgi, frame 12: {} of {} pixels different",
        result.num_different_pixels,
        result.width * result.height
    );
    assert!(
        result.pass,
        "diff wrong in {} pixels; see {}",
        result.num_different_pixels,
        out.display()
    );
}

/// 412 balls in a lit box, with SSGI denoised over time.
///
/// Ignored: three.js r188 itself scores 72684 of 100000 pixels (72.7%)
/// against its own `webgpu_postprocessing_ssgi_ballpool.jpg` on this machine,
/// over the 0.1% limit, and lists the page in its e2e suite's exceptions. The
/// port scores the same 72684, and its frame is three's to the pixel. The
/// screenshot shows the balls settled on the floor; the harness freezes the
/// clock, so they hang where they were created, for three.js and here. See
/// `docs/webgpu_postprocessing_ssgi_ballpool-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_ssgi_ballpool() {
    let name = "webgpu_postprocessing_ssgi_ballpool";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_ssgi_ballpool::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_ssgi_ballpool::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_ssgi_ballpool::animate,
        |app| app.renderer.device(),
    );
}

/// Littlest Tokyo drawn at half resolution and upsampled by `taau()`, then
/// sharpened by RCAS.
///
/// Ignored: three.js r188 itself scores 612 of 100000 pixels (0.6%) against
/// its own `webgpu_upscaling_taau.jpg` on this machine, over the 0.1% limit,
/// and the port scores 611. Against three's own frame here
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, 800×500) 252 pixels differ by
/// more than 2 of 255 (max 14). See `docs/webgpu_upscaling_taau-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_upscaling_taau() {
    let name = "webgpu_upscaling_taau";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_upscaling_taau::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_upscaling_taau::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_upscaling_taau::animate, |app| {
        app.renderer.device()
    });
}

/// Littlest Tokyo drawn at half resolution and upscaled by `fsr1()`.
///
/// Ignored: three.js itself scores 703 of 100000 pixels (0.7%) against its
/// own `webgpu_upscaling_fsr1.jpg` on this machine, twice, over the 0.1%
/// limit, and the port scores 698. Against three's own screenshot here
/// (`tools/dump-webgpu.mjs`' `actual.jpg`) three's compare finds 0; at
/// 800×500, 690 pixels differ by more than 2 of 255 (max 31), single edge
/// pixels over the model. See `docs/webgpu_upscaling_fsr1-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_upscaling_fsr1() {
    let name = "webgpu_upscaling_fsr1";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_upscaling_fsr1::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_upscaling_fsr1::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_upscaling_fsr1::animate, |app| {
        app.renderer.device()
    });
}

/// Two screen-space halftone patterns written over `MeshStandardNodeMaterial`'s
/// `Output` through `outputNode`, on a torus knot, a sphere and the skinned
/// `Michelle.glb` in its bind pose.
#[test]
fn webgpu_tsl_halftone() {
    let name = "webgpu_tsl_halftone";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_halftone::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_halftone::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_halftone::animate, |app| {
        app.renderer.device()
    });
}

/// A `bumpMap()` of a TSL expression, a night side and an atmosphere mixed in
/// through `outputNode`, and a `BackSide` transparent shell.
#[test]
fn webgpu_tsl_earth() {
    let name = "webgpu_tsl_earth";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_earth::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_earth::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_earth::animate, |app| {
        app.renderer.device()
    });
}

/// `viewportSharedTexture()` / `viewportSafeUV()` as a `backdropNode`: a
/// transparent plane across a Phong box that shows the frame behind it,
/// offset by a normal map, except where the offset would pull in what is in
/// front of it. The renderer copies the colour and depth attachments between
/// the opaque walls and the plane (#169).
///
/// Not graded: three.js itself scores 0.344% (344 pixels) against its own
/// `webgpu_refraction.jpg` on this machine, over the 0.1% limit; the port
/// scores 336. Against three's own frame here (`tools/dump-webgpu.mjs`'
/// `actual_full.png`) 13 pixels differ by more than 2 of 255. See
/// `docs/webgpu_refraction-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_refraction() {
    let name = "webgpu_refraction";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_refraction::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_refraction::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_refraction::animate, |app| {
        app.renderer.device()
    });
}

/// Three.js itself scores 97 pixels against its own r188
/// `webgpu_postprocessing.jpg` on this machine, just under the limit of 100,
/// and the port's frame is pixel-identical to three's
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, max channel difference 0). See
/// `docs/webgpu_postprocessing-progress.md`.
#[test]
fn webgpu_postprocessing() {
    let name = "webgpu_postprocessing";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_fxaa() {
    let name = "webgpu_postprocessing_fxaa";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_fxaa::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_fxaa::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_fxaa::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_procedural_texture() {
    let name = "webgpu_procedural_texture";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_procedural_texture::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_procedural_texture::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_procedural_texture::animate, |app| {
        app.renderer.device()
    });
}

/// The fifty spheres, against
/// `tests/fixtures/webgpu_postprocessing_bloom_selective/spheres_t0.json` —
/// three.js' own `Color` / `Vector3` run in node under the e2e harness's
/// seeded `Math.random` (the fixture's `oracle.mjs`).
///
/// Nine draws per sphere, and the third of each nine is the coin flip that
/// decides whether that sphere blooms. An off-by-one in the sequence would not
/// nudge the image, it would glow a different set of spheres — so this is
/// asserted before a single pixel is compared, and its failure message names
/// the sphere rather than a percentage.
fn assert_spheres(scene: &three_rs::Scene) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/webgpu_postprocessing_bloom_selective/spheres_t0.json");
    let oracle: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&path).expect("the oracle fixture is readable"),
    )
    .expect("the oracle fixture is JSON");
    let expected = oracle["spheres"].as_array().expect("an array of spheres");

    let children = scene.children();
    assert_eq!(children.len(), expected.len(), "sphere count");

    for (i, (child, want)) in children.iter().zip(expected).enumerate() {
        let object = child.borrow();

        let position = [object.position.x, object.position.y, object.position.z];
        let want_position: Vec<f64> = want["position"]
            .as_array()
            .expect("position is an array")
            .iter()
            .map(|v| v.as_f64().expect("a number"))
            .collect();
        for (axis, (a, e)) in position.iter().zip(&want_position).enumerate() {
            // The same 1e-9 every rung's oracle uses: Rust's `f64::sin` and
            // V8's differ by up to an ulp, which the `* 10000` in the harness
            // PRNG turns into ~2e-12 of the fraction.
            assert!(
                (a - e).abs() <= 1e-9,
                "sphere {i} position[{axis}]: {a} vs {e}"
            );
        }

        let scale = want["scale"].as_f64().expect("a number");
        assert!(
            (object.scale.x - scale).abs() <= 1e-9,
            "sphere {i} scale: {} vs {scale}",
            object.scale.x
        );

        let material = object.material().expect("every sphere has a material");
        let color = material
            .color
            .get_hex(three_rs::math::ColorSpace::LinearSrgb);
        let want_color = want["color"].as_u64().expect("a number") as u32;
        assert_eq!(color, want_color, "sphere {i} color");

        // `material.mrtNode.get( 'bloomIntensity' ).value` — the uniform the
        // page's pointer handler would toggle, read back out of the graph.
        let node = material
            .mrt_node
            .as_ref()
            .expect("every sphere has an mrtNode")
            .get("bloomIntensity")
            .expect("the mrtNode has a bloomIntensity channel");
        let value = match node.node() {
            three_rs::nodes::Node::Uniform(uniform) => match &uniform.source {
                three_rs::nodes::UniformSource::Value(values) => values[0],
                other => panic!("sphere {i} bloomIntensity is {other:?}, not a value uniform"),
            },
            other => panic!("sphere {i} bloomIntensity is {other:?}, not a uniform"),
        };
        assert_eq!(
            value,
            want["bloomIntensity"].as_f64().expect("a number"),
            "sphere {i} bloomIntensity"
        );
    }
}

#[test]
fn webgpu_postprocessing_bloom_selective() {
    let name = "webgpu_postprocessing_bloom_selective";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_bloom_selective::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // Before the GPU is asked for anything: the scene itself.
    assert_spheres(&app.scene.borrow());

    webgpu_postprocessing_bloom_selective::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_bloom_selective::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_anamorphic() {
    let name = "webgpu_postprocessing_anamorphic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_anamorphic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_anamorphic::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_anamorphic::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_bloom() {
    let name = "webgpu_postprocessing_bloom";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_bloom::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // Before the GPU is asked for anything: the scene the loader built. The
    // numeric gate against three's own `GLTFLoader` parse is
    // `tests/gltf_primary_ion_drive.rs`; this is the one fact the *example*
    // owns, that the glTF scene is under the scene graph with its 20 nodes.
    assert_eq!(
        app.gltf_scene.borrow().children.len(),
        1,
        "the glTF scene's single child"
    );

    webgpu_postprocessing_bloom::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_bloom::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_postprocessing_bloom_emissive() {
    let name = "webgpu_postprocessing_bloom_emissive";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_bloom_emissive::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_bloom_emissive::animate(&mut app);

    // `emissiveTexture.type = UnsignedByteType`: attachment 1 is LDR where
    // attachment 0 is `rgba16float`, which is the whole reason the pipeline
    // carries a colour target per attachment.
    assert_eq!(
        app.scene_pass.texture_named("emissive").format(),
        wgpu::TextureFormat::Rgba8Unorm,
        "the emissive attachment is UnsignedByteType"
    );
    assert_eq!(
        app.scene_pass.texture().format(),
        wgpu::TextureFormat::Rgba16Float,
        "the colour attachment is HalfFloatType"
    );

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_bloom_emissive::animate,
        |app| app.renderer.device(),
    );
}

/// A plane whose colour is a pass of a second scene tapped at `screenUV`:
/// the nested render runs from inside the main one, through the camera the
/// main render holds shared (`docs/webgpu_portal-progress.md`).
#[test]
fn webgpu_portal() {
    let name = "webgpu_portal";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_portal::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_portal::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_portal::animate, |app| {
        app.renderer.device()
    });
}

/// three.js r188 took the page off its e2e exception list. three's own frame
/// is 44 of 100000 pixels (0.044%) off its reference on this machine.
///
/// The port's is the same 44. With the TRAA resolve left out, its canvas and
/// three's are the same bytes at 800x500, for the SSS texture alone and for
/// the scene pass with it.
#[test]
fn webgpu_postprocessing_sss() {
    let name = "webgpu_postprocessing_sss";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_sss::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_sss::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_postprocessing_sss::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_motion_blur() {
    let name = "webgpu_postprocessing_motion_blur";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_motion_blur::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_motion_blur::animate(&mut app);

    // The graded frame is the first, where `VelocityNode` seeds every
    // previous matrix with the current one: the velocity attachment is zero,
    // and the score says the MRT builds and composes, not that it moves.
    // `tests/velocity_frames.rs` checks the motion.
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_motion_blur::animate,
        |app| app.renderer.device(),
    );
}

/// `OITPassNode`: the opaque knot through the pass's own target, the seven
/// transparent meshes accumulated into `accum` / `revealage` over the shared
/// depth and composited over it. On the graded frame the OIT target is new,
/// so its depth is cleared and the knot does not occlude the transparents —
/// three's frame shows the same (`docs/webgpu_oit-progress.md`).
/// `tests/oit_frames.rs` checks the order independence itself.
#[test]
fn webgpu_oit() {
    let name = "webgpu_oit";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_oit::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_oit::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_oit::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_postprocessing_dof_basic() {
    let name = "webgpu_postprocessing_dof_basic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_dof_basic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_dof_basic::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_dof_basic::animate,
        |app| app.renderer.device(),
    );
}

/// A grid of instanced spheres through a scene pass and `DepthOfFieldNode`'s
/// nine draws.
///
/// three.js graded the page again in afd453f49e, after excepting it as a
/// "Black screen". On this machine both three's own frame and the port's score
/// 0 pixels against `webgpu_postprocessing_dof.jpg`. See
/// `docs/webgpu_postprocessing_dof-progress.md`.
#[test]
fn webgpu_postprocessing_dof() {
    let name = "webgpu_postprocessing_dof";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_dof::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_dof::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_postprocessing_dof::animate, |app| {
        app.renderer.device()
    });
}

/// Two spinning boxes, one white wireframe and one brick-textured, through a
/// scene pass and `SMAANode`'s edge, weight and blend passes, with the lookup
/// textures decoded from three's base64 PNGs.
///
/// Not graded: three.js itself scores 0.258% (258 pixels) against its own
/// `webgpu_postprocessing_smaa.jpg` on this machine, over the 0.1% limit,
/// all of it along the boxes' diagonal wireframe lines; the port scores the
/// same 258, and against three's own frame here (`tools/dump-webgpu.mjs`'
/// `actual_full.png`) no graded pixel differs. See
/// `docs/webgpu_postprocessing_smaa-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_smaa() {
    let name = "webgpu_postprocessing_smaa";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_smaa::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_smaa::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_postprocessing_smaa::animate, |app| {
        app.renderer.device()
    });
}

/// Two checkered boxes and a crystal on a checkered plane with
/// `BasicShadowMap` shadows, through `PixelationPassNode` at a sixth of the
/// drawing buffer with its depth- and normal-edge outlines.
///
/// Not graded: three.js itself scores 0.405% (405 pixels) against its own
/// `webgpu_postprocessing_pixel.jpg` on this machine, over the 0.1% limit;
/// the port scores the same 405, and its frame is pixel-identical to three's
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, max channel difference 0).
/// See `docs/webgpu_postprocessing_pixel-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_postprocessing_pixel() {
    let name = "webgpu_postprocessing_pixel";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_pixel::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_pixel::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_pixel::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_lines_fat() {
    let name = "webgpu_lines_fat";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lines_fat::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lines_fat::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lines_fat::animate, |app| {
        app.renderer.device()
    });
}

/// The world-units fat line: `Line2NodeMaterial`'s `worldUnits` branch with
/// `alphaToCoverage` on a four-sample target, and a raycast from a pointer at
/// infinity that must hit nothing (the marker spheres stay hidden).
#[test]
fn webgpu_lines_fat_raycasting() {
    let name = "webgpu_lines_fat_raycasting";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lines_fat_raycasting::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lines_fat_raycasting::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));
    assert!(
        !app.sphere_inter.borrow().visible && !app.sphere_on_line.borrow().visible,
        "a ray from ( Infinity, Infinity ) is NaN and hits nothing"
    );

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_lines_fat_raycasting::animate,
        |app| app.renderer.device(),
    );
}

/// Screen-space WireframeGeometry2 with a second, scissored camera.
#[test]
fn webgpu_lines_fat_wireframe() {
    let name = "webgpu_lines_fat_wireframe";
    let out = out_dir(name);
    let _gpu = gpu();
    let mut app = webgpu_lines_fat_wireframe::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lines_fat_wireframe::animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));
    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);
    let result = compare(name, &actual, &out);
    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lines_fat_wireframe::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_pmrem_cubemap() {
    let name = "webgpu_pmrem_cubemap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_pmrem_cubemap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_pmrem_cubemap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_pmrem_cubemap::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_pmrem_test() {
    let name = "webgpu_pmrem_test";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_pmrem_test::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_pmrem_test::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_pmrem_test::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_pmrem_equirectangular`: the same PMREM machinery as
/// One UltraHDR equirectangular map as both `scene.background` (a 512² cube)
/// and `scene.environment` (a PMREM), with DamagedHelmet and its five maps in
/// front of it.
///
/// This is the gate on [`Scene::environment`](three_rs::Scene::environment):
/// the helmet's material carries no `envMap`, so every reflection in the frame
/// comes from the scene-level fallback that `NodeMaterial.setupEnvironment()`
/// reaches for. It is also the gate on `fitCameraToSelection` — the camera is
/// derived from the loaded model's bounding box, so a wrong `Box3` moves every
/// pixel.
#[test]
fn webgpu_loader_gltf() {
    let name = "webgpu_loader_gltf";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_loader_gltf::animate, |app| {
        app.renderer.device()
    });
}

/// `Object3D.static` over a whole glTF scene: every mesh of the dungeon is
/// refreshed on its first draw and on no other. The frame is lit by the
/// environment alone.
#[test]
fn webgpu_performance() {
    let name = "webgpu_performance";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_performance::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_performance::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_performance::animate, |app| {
        app.renderer.device()
    });
}

/// `BundleGroup`: 4001 toon draws, 15 geometries and an instanced mesh recorded
/// into one render bundle and executed after the background. From the second
/// frame on nothing is recorded, and the camera turns all the same.
#[test]
fn webgpu_performance_renderbundle() {
    let name = "webgpu_performance_renderbundle";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_performance_renderbundle::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_performance_renderbundle::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_performance_renderbundle::animate,
        |app| app.renderer.device(),
    );
}

/// `LoftGeometry`: 51 lofted meshes with procedural materials, under a 4096²
/// PCF shadow map and the room environment.
#[test]
fn webgpu_geometry_loft() {
    let name = "webgpu_geometry_loft";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_geometry_loft::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_geometry_loft::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_geometry_loft::animate, |app| {
        app.renderer.device()
    });
}

/// `KHR_materials_sheen`: the sheen half of `PhysicalLightingModel`, lit by
/// nothing but the environment.
///
/// SheenChair's fabric is the ladder's first material with `sheen > 0`, so
/// this is the gate on `BRDF_Sheen`'s indirect half — `IBLSheenBRDF`'s
/// analytic fit applied to the environment's `irradiance`, and the
/// energy compensation that takes what the sheen lobe reflected away from the
/// diffuse and specular terms underneath it. The page has no lights (its one
/// `DirectionalLight` is commented out upstream), so a sheen term that leaked
/// into the direct path would not show and a missing energy compensation
/// would brighten the whole chair.
///
/// It is also the gate on `KHR_texture_transform` (every map in the asset has
/// one, two of them rotated, which glTF composes `T * R * S` where three.js'
/// `Texture.updateMatrix` composes `T * S * R`) and on `Texture.channel` —
/// the occlusion maps are `TEXCOORD_1`, so this is the first fragment shader
/// that reads two uv sets. See `docs/nodes.md` §25.
#[test]
fn webgpu_loader_gltf_sheen() {
    let name = "webgpu_loader_gltf_sheen";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_sheen::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_sheen::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_loader_gltf_sheen::animate, |app| {
        app.renderer.device()
    });
}

/// The Anisotropy Barn Lamp: `KHR_materials_anisotropy` on the shade,
/// `KHR_materials_transmission` + `_volume` on the glass, an UltraHDR
/// equirect as both `scene.environment` and a blurred `scene.background`.
///
/// Two things carry the frame. The scene has no lights at all, so every lit
/// pixel comes from the PMREM — the anisotropic bent normal is what bends the
/// shade's reflection, and a wrong tangent frame shows up as a streak in the
/// wrong direction rather than as an error. And the glass is drawn in a second
/// pass that samples the renderer's mipped copy of the opaque frame, so a
/// missed copy leaves an opaque white bulb over roughly 2% of the image.
#[test]
fn webgpu_loader_gltf_anisotropy() {
    let name = "webgpu_loader_gltf_anisotropy";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_anisotropy::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_anisotropy::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_anisotropy::animate,
        |app| app.renderer.device(),
    );
}

/// `IridescentDishWithOlives.glb`: two stacked transmissive materials over one
/// opaque copy, under the anisotropy page's blurred PMREM.
///
/// The glass dish and the glass cover are both `KHR_materials_transmission`,
/// and the cover sits over the dish, so most of the model is a transmissive
/// fragment reading the renderer's mipped copy of the opaque frame (the olives
/// and the gold leaf) — the second transmissive mesh does not see the first.
/// The dish's iridescent look is a `specularColorTexture` at factor 2, the
/// cover's `thicknessTexture` drives the volume attenuation, the gold leaf is
/// the ladder's first `alphaMode: MASK` material (the `materialAlphaTest`
/// uniform), and the olives and dish carry `COLOR_0`. Every primitive is
/// Draco-compressed, and the cover's pose is an `AnimationMixer` at delta 0.
/// See `docs/nodes.md` §94.
#[test]
fn webgpu_loader_gltf_transmission() {
    let name = "webgpu_loader_gltf_transmission";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_transmission::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_transmission::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_transmission::animate,
        |app| app.renderer.device(),
    );
}

/// The Iridescence Lamp: `KHR_materials_iridescence` on two of its three
/// meshes (one of them also transmissive), a Radiance `.hdr` as both
/// `scene.environment` and the sharp cube `scene.background`, and an
/// auto-rotating camera turned three times before the graded frame.
///
/// The scene has no lights, so the iridescence reaches the frame only through
/// the iridescent F0 `computeMultiscattering` mixes in — `evalIridescence`,
/// its loop and both `Schlick_to_F0` calls. See `docs/nodes.md` §95.
#[test]
fn webgpu_loader_gltf_iridescence() {
    let name = "webgpu_loader_gltf_iridescence";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_iridescence::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_iridescence::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_iridescence::animate,
        |app| app.renderer.device(),
    );
}

/// A `transmission: 1` sphere in front of the UltraHDR skybox: the ladder's
/// direct test of the transmission path (`docs/nodes.md` §26, §96). Unlike the
/// barn lamp's glass, the transmissive surface covers a fifth of the frame and
/// everything behind it is background, so a missing or mis-sampled opaque-frame
/// copy is not a detail — it is the sphere.
///
/// The `alphaMap` bands are the second half: seven stripes where
/// `DiffuseColor.a` alternates 1 and 0, which is the one place
/// `transparent: true` blending shows.
#[test]
fn webgpu_materials_transmission() {
    let name = "webgpu_materials_transmission";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_transmission::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_transmission::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_materials_transmission::animate,
        |app| app.renderer.device(),
    );
}

/// `scene.fog` (issue #140) and page-supplied mip levels. Two scenes under
/// `new THREE.Fog( 0x000000, 1500, 4000 )`, one per scissor half: the floor
/// fades into the black background through the render-group fog uniforms,
/// and its texture's eight hand-painted levels — one colour each — show which
/// mip the sampler picks, linear-filtered on the left and
/// `NearestMipmapNearest` on the right. A generated chain in place of the
/// page's levels turns the red / green / blue bands grey.
#[test]
fn webgpu_materials_texture_manualmipmap() {
    let name = "webgpu_materials_texture_manualmipmap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_texture_manualmipmap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_texture_manualmipmap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_texture_manualmipmap::animate,
        |app| app.renderer.device(),
    );
}

/// Gathered taps (`texture.sample( uv ).offset( ivec2 ).gather( 0 )` →
/// `textureGather`, and `.gather( 0 ).compare( 1 )` on the depth texture →
/// `textureGatherCompare`) of a 100x100 render target holding a lit box. The
/// page's two canvases are the two halves of one canvas here.
#[test]
fn webgpu_texturegather() {
    let name = "webgpu_texturegather";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_texturegather::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_texturegather::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_texturegather::animate, |app| {
        app.renderer.device()
    });
}

/// Explicit-gradient sampling (`textureNode.grad( gradX, gradY )` →
/// `textureSampleGrad`): a unit plane of `uv_grid_opengl.jpg` blurred by four
/// gradient taps, the bottom half at zero gradient. The page's two canvases
/// (WebGPU and WebGL backend) are the two halves of one canvas here.
#[test]
fn webgpu_texturegrad() {
    let name = "webgpu_texturegrad";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_texturegrad::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_texturegrad::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_texturegrad::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_multiple_rendertargets() {
    let name = "webgpu_multiple_rendertargets";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_multiple_rendertargets::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_multiple_rendertargets::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_multiple_rendertargets::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_multiple_rendertargets_readback() {
    let name = "webgpu_multiple_rendertargets_readback";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_multiple_rendertargets_readback::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_multiple_rendertargets_readback::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_multiple_rendertargets_readback::animate,
        |app| app.renderer.device(),
    );
}

/// The occlusion rung: a Phong plane whose `colorNode` is an
/// `updateType = NodeUpdateType.OBJECT` node asking
/// `frame.renderer.isOccluded( sphere )`, and the sphere behind it wrapped in
/// an occlusion query (`object.occlusionTest`). The query's answer is two
/// frames away, so the graded frame is the plane in its "visible" blue;
/// `tests/renderer_occlusion.rs` checks the green that follows.
#[test]
fn webgpu_fog_height() {
    let name = "webgpu_fog_height";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_fog_height::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_fog_height::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_fog_height::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_shadowmap_opacity() {
    let name = "webgpu_shadowmap_opacity";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap_opacity::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap_opacity::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadowmap_opacity::animate, |app| {
        app.renderer.device()
    });
}

/// The cascaded-shadow rung: one directional light whose `shadow.shadowNode`
/// is a `CSMShadowNode` of four maps, each fitted to a slice of the camera's
/// frustum and read under a `linearDepth` range check. The light's own shadow
/// map is never rendered.
#[test]
fn webgpu_shadowmap_csm() {
    let name = "webgpu_shadowmap_csm";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap_csm::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap_csm::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadowmap_csm::animate, |app| {
        app.renderer.device()
    });
}

/// The tiled-shadow rung: one directional light whose `shadow.shadowNode` is a
/// `TileShadowNode` of two by two maps, the layers of a depth array texture
/// drawn by one `ArrayCamera` render. Instanced, batched and plain casters.
#[test]
fn webgpu_shadowmap_array() {
    let name = "webgpu_shadowmap_array";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap_array::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap_array::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadowmap_array::animate, |app| {
        app.renderer.device()
    });
}

/// The contact-shadow rung: no light. An orthographic camera under the meshes
/// draws their height into a target's alpha with `scene.overrideMaterial`, and
/// a plane shows it through `gaussianBlur()`.
#[test]
fn webgpu_shadow_contact() {
    let name = "webgpu_shadow_contact";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadow_contact::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadow_contact::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadow_contact::animate, |app| {
        app.renderer.device()
    });
}

/// `MeshPhysicalMaterial.retroreflectivity`: the bands of five traffic cones
/// send a lamp on the camera back to it, over a wet floor that is a
/// `reflector()` blurred by `hashBlur()`.
#[test]
fn webgpu_materials_retroreflection() {
    let name = "webgpu_materials_retroreflection";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_retroreflection::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_retroreflection::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_retroreflection::animate,
        |app| app.renderer.device(),
    );
}

/// `KHR_materials_dispersion`: a grid of glass prisms whose index of refraction
/// and dispersion both vary, in front of a cloth seen through them.
#[test]
fn webgpu_loader_gltf_dispersion() {
    let name = "webgpu_loader_gltf_dispersion";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_dispersion::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_dispersion::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_dispersion::animate,
        |app| app.renderer.device(),
    );
}

/// Box projected environment mapping: a floor whose `envNode` is a
/// `pmremTexture()` read along `getParallaxCorrectNormal()`, between brick
/// walls lit by two `RectAreaLight`s.
///
/// Ignored: three itself fails `webgpu_materials_envmaps_bpcem.jpg` on this
/// machine by 2678 pixels. The port scores 2683, and no channel of its
/// full-size frame is more than 2 from three's own. See
/// `docs/webgpu_materials_envmaps_bpcem-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materials_envmaps_bpcem() {
    let name = "webgpu_materials_envmaps_bpcem";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_envmaps_bpcem::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_envmaps_bpcem::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_envmaps_bpcem::animate,
        |app| app.renderer.device(),
    );
}

/// `KHR_materials_diffuse_roughness`: the EON rough-diffuse lobe of
/// `PhysicalLightingModel`, lit only by a `RoomEnvironment` PMREM.
///
/// The parameter sweep puts a plain `MeshStandardMaterial` beside a
/// `MeshPhysicalMaterial` at `diffuseRoughness = 1` over four albedos, and
/// sweeps `diffuseRoughness` over `[ 0, 1 ]` at two specular roughnesses.
/// With no lights the lobe shows through `EON_DirectionalAlbedo` in
/// `indirectDiffuse()` and `indirectSpecular()`'s diffuse half, so a missing
/// or misplaced term darkens or brightens whole columns. It is also the gate
/// on the page's index-winding flip. See `docs/nodes.md` §54.
#[test]
fn webgpu_loader_gltf_diffuse_roughness() {
    let name = "webgpu_loader_gltf_diffuse_roughness";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_diffuse_roughness::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_diffuse_roughness::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_diffuse_roughness::animate,
        |app| app.renderer.device(),
    );
}

/// `scene.environmentNode` as a graph: two PMREMs cross-faded by
/// `oscSine( time.mul( .1 ) )`, lighting DamagedHelmet, and the same node read
/// at roughness 0.5 as the background. At the pinned `time = 0` the mix is all
/// Milky Way, so this grades the graph's plumbing — both lighting contexts, the
/// background context and the `getTextureLevel` override — not the blend.
/// See `docs/nodes.md` §54.5.
#[test]
fn webgpu_cubemap_mix() {
    let name = "webgpu_cubemap_mix";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_cubemap_mix::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_cubemap_mix::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_cubemap_mix::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_cubemap_adjustments`: two HDR PMREMs blended by height, rotated and
/// colour-adjusted in one graph that is both the environment and the
/// background. three.js r188 scores 33 of 100000 against its own reference
/// here.
#[test]
fn webgpu_cubemap_adjustments() {
    let name = "webgpu_cubemap_adjustments";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_cubemap_adjustments::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_cubemap_adjustments::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_cubemap_adjustments::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_cubemap_dynamic`: a `CubeCamera` captures the scene into a cube with
/// mipmaps every frame, and the sphere reads the PMREM filtered from it.
/// three.js r188 scores 0 of 100000 against its own reference here.
#[test]
fn webgpu_cubemap_dynamic() {
    let name = "webgpu_cubemap_dynamic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_cubemap_dynamic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_cubemap_dynamic::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_cubemap_dynamic::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_materials_envmaps_groundprojected`: a car lit by an HDR's PMREM, standing on
/// the ground that `getGroundProjectedNormal()` makes of the same HDR's cube.
/// three.js r188 scores 3 of 100000 against its own reference here.
#[test]
fn webgpu_materials_envmaps_groundprojected() {
    let name = "webgpu_materials_envmaps_groundprojected";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_envmaps_groundprojected::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_envmaps_groundprojected::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_envmaps_groundprojected::animate,
        |app| app.renderer.device(),
    );
}

/// The partial-update rung: a carbon-fibre plane whose map is patched by
/// `renderer.copyTextureToTexture( dataTexture, diffuseMap, null, position )`
/// every tenth of a second.
///
/// Under the pinned clock the page never reaches its first copy, so the graded
/// frame is the untouched texture — as it is for three's grader. The second
/// half of the rung moves the clock to 150 ms, lets `animate()` make exactly
/// one copy, and checks the next frame against three's semantics rather than
/// a screenshot: every pixel that changed lies in the one 32 x 32-texel block
/// at `position` (texel rows counted from the bottom of the image, because the
/// map was uploaded with `flipY`), and the block shows the copied colour.
#[test]
fn webgpu_textures_partialupdate() {
    let name = "webgpu_textures_partialupdate";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_textures_partialupdate::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_textures_partialupdate::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_textures_partialupdate::animate,
        |app| app.renderer.device(),
    );

    // The copy. 150 ms is past the page's 0.1 s interval: the first frame at
    // it renders the old texture and then copies; the second renders the
    // patched one and copies nothing (0.15 - 0.15 is not over 0.1).
    three_rs::testing::pin_time(Some(150.0));
    webgpu_textures_partialupdate::animate(&mut app);
    webgpu_textures_partialupdate::animate(&mut app);
    three_rs::testing::pin_time(Some(0.0));
    let (_, _, patched) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(
        out.join("patched.png").to_str().unwrap(),
        width,
        height,
        &patched,
    );

    // The same three draws the page makes: `randInt( 1, 16 )` twice, then
    // the colour.
    let mut random = three_rs::testing::DeterministicRandom::new();
    let mut rand_int = |low: i32, high: i32| low + (random.next() * (high - low + 1) as f64) as i32;
    let x = (32 * rand_int(1, 16) - 32) as f64;
    let y = (32 * rand_int(1, 16) - 32) as f64;
    assert_eq!((app.position.x, app.position.y), (x, y));
    let [r, g, b] = [app.data[0], app.data[1], app.data[2]];

    // The 2 x 2 plane at the camera's distance 2 under a 70 degree vertical
    // field of view: `250 / ( 2 * tan( 35 deg ) )` pixels per unit, 512 texels
    // across two units.
    let half = 250.0 / (2.0 * 35f64.to_radians().tan());
    let texel = 2.0 * half / 512.0;
    let (left, bottom) = (400.0 - half, 250.0 + half);
    let expected = (
        left + x * texel,
        left + (x + 32.0) * texel,
        bottom - (y + 32.0) * texel,
        bottom - y * texel,
    );

    let (mut min_x, mut max_x, mut min_y, mut max_y) = (u32::MAX, 0, u32::MAX, 0);
    for py in 0..height {
        for px in 0..width {
            let i = ((py * width + px) * 4) as usize;
            if pixels[i..i + 3] != patched[i..i + 3] {
                min_x = min_x.min(px);
                max_x = max_x.max(px);
                min_y = min_y.min(py);
                max_y = max_y.max(py);
            }
        }
    }
    println!(
        "{name}: copy at ({x}, {y}), colour ({r}, {g}, {b}); changed pixels span \
         x {min_x}..={max_x}, y {min_y}..={max_y}; expected x {:.1}..{:.1}, y {:.1}..{:.1}",
        expected.0, expected.1, expected.2, expected.3
    );
    let near = |got: u32, want: f64| (got as f64 - want).abs() <= 2.0;
    assert!(
        near(min_x, expected.0)
            && near(max_x + 1, expected.1)
            && near(min_y, expected.2)
            && near(max_y + 1, expected.3),
        "{name}: the copied block is not where copyTextureToTexture puts it"
    );

    // The block's centre: the copied bytes, decoded from sRGB by the sampler
    // and encoded back by the output transform.
    let (cx, cy) = (
        ((min_x + max_x) / 2) as usize,
        ((min_y + max_y) / 2) as usize,
    );
    let i = (cy * width as usize + cx) * 4;
    for (got, want) in patched[i..i + 3].iter().zip([r, g, b]) {
        assert!(
            (*got as i32 - want as i32).abs() <= 2,
            "{name}: the copied block shows {:?}, not ({r}, {g}, {b})",
            &patched[i..i + 3]
        );
    }
}

/// Not graded: three.js itself scores 3.782% (3782 pixels) against its own
/// `webgpu_materials_alphahash.jpg` on this machine, far over the 0.1% limit —
/// the hashed-alpha noise is `fract( 10000 * sin( … ) )` of
/// `floor( positionLocal * 2^n )`, which turns any last-bit difference in the
/// reference machine's `sin` or derivatives into a different grain. The
/// port's frame is pixel-identical to three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`, max channel difference 0). See
/// `docs/webgpu_materials_alphahash-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materials_alphahash() {
    let name = "webgpu_materials_alphahash";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_alphahash::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_alphahash::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_alphahash::animate, |app| {
        app.renderer.device()
    });
}

/// Not graded: three.js itself scores 0.251% (251 pixels) against its own
/// `webgpu_materials_arrays.jpg` on this machine, over the 0.1% limit, all of
/// them on MSAA-resolved silhouette edges. The port's frame is
/// pixel-identical to three's (`tools/dump-webgpu.mjs`' `actual_full.png`,
/// max channel difference 0). See `docs/webgpu_materials_arrays-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materials_arrays() {
    let name = "webgpu_materials_arrays";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_arrays::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_arrays::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_arrays::animate, |app| {
        app.renderer.device()
    });
}

/// The multisampled render target rung: two `InstancedMesh`es of fifty boxes,
/// one `wireframe`, drawn into a `RenderTarget` with `samples: 4` (an MSAA
/// colour attachment resolved into `rgba8unorm`, and a multisampled depth
/// buffer) and shown through a `QuadMesh`. The wireframe is a `line-list`
/// through `Geometries.getWireframeAttribute()`'s index.
///
/// Not graded: three.js itself scores 2405 pixels against its own
/// `webgpu_multisampled_renderbuffers.jpg` on this machine, all on the
/// wireframe lines, whose rasterised coverage differs from the reference's
/// GPU. The port's frame scores 0 against three's own frame
/// (`tools/dump-webgpu.mjs`' `actual_full.png`), so it scores the same 2405.
/// See `docs/webgpu_multisampled_renderbuffers-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_multisampled_renderbuffers() {
    let name = "webgpu_multisampled_renderbuffers";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_multisampled_renderbuffers::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_multisampled_renderbuffers::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_multisampled_renderbuffers::animate,
        |app| app.renderer.device(),
    );
}

/// The occlusion rung: a Phong plane whose `colorNode` is an
/// `updateType = NodeUpdateType.OBJECT` node asking
/// `frame.renderer.isOccluded( sphere )`, and the sphere behind it wrapped in
/// an occlusion query (`object.occlusionTest`). The query's answer is two
/// frames away, so the graded frame is the plane in its "visible" blue;
/// `tests/renderer_occlusion.rs` checks the green that follows.
#[test]
fn webgpu_occlusion() {
    let name = "webgpu_occlusion";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_occlusion::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_occlusion::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_occlusion::animate, |app| {
        app.renderer.device()
    });
}

/// `reflector()`: a Phong box whose floor and back wall are planar mirrors,
/// each rendering the scene from its mirrored camera into a half-float target
/// before it is drawn. With `bounces` on, each mirror also renders inside the
/// other's render, so the frame is five scene renders (`docs/nodes.md` §55).
#[test]
fn webgpu_mirror() {
    let name = "webgpu_mirror";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_mirror::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_mirror::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_mirror::animate, |app| {
        app.renderer.device()
    });
}

/// `MeshSSSNodeMaterial` on the Stanford bunny out of `FbxLoader`: a physical
/// material whose per-light term lets the light through, tinted by a
/// thickness map, under an ambient, a directional and two decay-free point
/// lights.
#[test]
fn webgpu_materials_sss() {
    let name = "webgpu_materials_sss";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_sss::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_sss::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    println!("{name}: info {:?}", app.renderer.info());

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_sss::animate, |app| {
        app.renderer.device()
    });
}

/// `MeshMatcapNodeMaterial` on the Lee Perry-Smith head: an OpenEXR matcap
/// read at the normal-mapped view normal, ACES Filmic, no lights.
///
/// Not graded: three.js itself scores 0.131% (131 pixels) against its own
/// `webgpu_materials_matcap.jpg` on this machine, over the 0.1% limit. The
/// port scores the same 131. Its frame is within 5 levels of three's
/// (`tools/dump-webgpu.mjs`' `actual_full.png`), and byte-identical to it when
/// the normal map is decoded by libjpeg-turbo, as Chromium does, instead of
/// zune-jpeg. See `docs/webgpu_materials_matcap-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materials_matcap() {
    let name = "webgpu_materials_matcap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_matcap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_matcap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_matcap::animate, |app| {
        app.renderer.device()
    });
}

/// A displacement map moving a ninja head's vertices along their normals, with
/// a normal map, an ambient-occlusion map, a cube environment map and three
/// point lights, seen by an orthographic camera under damped `OrbitControls`.
#[test]
fn webgpu_materials_displacementmap() {
    let name = "webgpu_materials_displacementmap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_displacementmap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_displacementmap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_materials_displacementmap::animate,
        |app| app.renderer.device(),
    );
}

/// A model `ObjectLoader` reads: one mesh of three Phong materials, each with a
/// light map on its second uv set and one texture as both bump and specular
/// map, inside a gradient sky dome.
#[test]
fn webgpu_materials_lightmap() {
    let name = "webgpu_materials_lightmap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_lightmap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_lightmap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_lightmap::animate, |app| {
        app.renderer.device()
    });
}

/// `MeshToonNodeMaterial` through `toonOutlinePass()`: 216 toon spheres, each
/// with a `RedFormat` `DataTexture` gradient ramp read by `textureLoad`,
/// every one drawn twice — its back-side outline first — under an ambient
/// and a point light, then the text labels and the light's own sphere, which
/// take no outline.
#[test]
fn webgpu_materials_toon() {
    let name = "webgpu_materials_toon";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_toon::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_toon::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_materials_toon::animate, |app| {
        app.renderer.device()
    });
}

/// The clearcoat rung (issue #171): four `MeshPhysicalMaterial` spheres with
/// `clearcoat = 1` under one point light and the Pisa PMREM. The light is what
/// makes it a gate on `PhysicalLightingModel.direct()`'s clearcoat lobe — the
/// coat's own sharp highlight over a rougher base — and two of the spheres
/// light that lobe about a second normal from `clearcoatNormalMap`. The car
/// paint's normal map is `FlakesTexture`, a canvas the port rasterises from
/// the grader's seeded `Math.random()`.
#[test]
fn webgpu_clearcoat() {
    let name = "webgpu_clearcoat";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_clearcoat::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_clearcoat::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_clearcoat::animate, |app| {
        app.renderer.device()
    });
}

/// Three instanced `Mesh`es of 2500 petals each, one per layer
/// (`particles.layers.set( i )`), under a camera enabled on layers 0–2: a gate
/// on `_projectObject`'s `layers.test( camera.layers )` and on `RotateNode`'s
/// `vec3` branch, which turns each petal by its instanced rotation.
#[test]
fn webgpu_layers() {
    let name = "webgpu_layers";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_layers::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_layers::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_layers::animate, |app| {
        app.renderer.device()
    });
}

/// One scene drawn twice per frame into the two halves of the canvas
/// (`setScissorTest` / `setScissor` / `setViewport`), through a perspective
/// camera on a rig and an overview camera that sees the first one's
/// `CameraHelper`: a gate on the helper, on `wireframe` meshes (the
/// `line-list` wireframe index) and on the viewport-and-scissor output pass.
///
/// Not graded: three.js itself scores 0.922% (922 pixels) against its own
/// `webgpu_camera.jpg` on this machine, over the 0.1% limit, and the port's
/// frame is pixel-identical to three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`, max channel difference 0). See
/// `docs/webgpu_camera-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_camera() {
    let name = "webgpu_camera";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_camera::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_camera::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_camera::animate, |app| {
        app.renderer.device()
    });
}

/// The crate floor twice, one half of the canvas each through the scissor:
/// the left sampler with `maxAnisotropy` 16, the right with 1. The canvas is
/// transparent above the horizon, so the frame is composited over the page's
/// `#f1f1f1` body before it is graded, as `page.screenshot()` sees it.
///
/// Not graded: three.js itself scores 9.234% (9234 pixels) against its own
/// `webgpu_textures_anisotropy.jpg` on this machine — the reference's
/// minified texels come from another GPU's sampler, in both halves — and the
/// port's frame is pixel-identical to three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`, max channel difference 0), so it scores the same 9234.
/// See `docs/webgpu_textures_anisotropy-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_textures_anisotropy() {
    let name = "webgpu_textures_anisotropy";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_textures_anisotropy::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_textures_anisotropy::animate(&mut app);

    let (width, height, mut pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));
    three_rs::testing::composite_over_page(
        &mut pixels,
        webgpu_textures_anisotropy::PAGE_BACKGROUND,
    );

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_textures_anisotropy::animate, |app| {
        app.renderer.device()
    });
}

/// Two hundred `Sprite`s sharing one `SpriteNodeMaterial`, each turned by its
/// own `userData.rotation` through `userData( 'rotation', 'float' )`, under a
/// `rangeFogFactor` fog node.
#[test]
fn webgpu_sprites() {
    let name = "webgpu_sprites";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_sprites::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_sprites::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_sprites::animate, |app| {
        app.renderer.device()
    });
}

/// One `Sprite` drawn 10000 times, placed by an instanced attribute and turned
/// by `instanceIndex`, alpha-tested through its `alphaMap`, under `FogExp2`.
#[test]
fn webgpu_instance_sprites() {
    let name = "webgpu_instance_sprites";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instance_sprites::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instance_sprites::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_instance_sprites::animate, |app| {
        app.renderer.device()
    });
}

/// Two `SpriteNodeMaterial`s over 2000 and 1000 instances, the fire drawn
/// through `drawIndexedIndirect`. At three's pinned time every sprite's
/// opacity is zero, so the graded frame is the grid on the background;
/// `tests/nodes_compute_indirect_wgsl.rs` checks the sprite's shaders
/// against three's dump and `tests/renderer_compute_indirect.rs` the frame a
/// later time draws.
#[test]
fn webgpu_particles() {
    let name = "webgpu_particles";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_particles::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_particles::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_particles::animate, |app| {
        app.renderer.device()
    });
}

/// The indirect draw and the `struct` storage buffer
/// (`IndirectStorageBufferAttribute`, `drawIndirect`). three's page renders
/// before it runs its two kernels, so the graded frame draws the
/// zero-instance arguments the buffer was created with and is the clear
/// colour alone; `tests/renderer_compute_indirect.rs` checks the kernels'
/// arguments and the frame they draw, and `tests/nodes_compute_indirect_wgsl.rs`
/// checks the kernels against three's own dump.
#[test]
fn webgpu_struct_drawindirect() {
    let name = "webgpu_struct_drawindirect";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_struct_drawindirect::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_struct_drawindirect::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_struct_drawindirect::animate, |app| {
        app.renderer.device()
    });
}

/// The gate on `Data3DTexture` and `texture3D` (issue #166): a 128³ `r8unorm`
/// volume of `ImprovedNoise`, raymarched by `RaymarchingBox` with a bisection
/// refinement and a central-difference normal. The iso-surface's shape is the
/// noise and the threshold; its colour is the normal and the position, so a
/// wrong texel order, filter or gradient moves most of the lit pixels.
#[test]
fn webgpu_volume_perlin() {
    let name = "webgpu_volume_perlin";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_perlin::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_perlin::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_perlin::animate, |app| {
        app.renderer.device()
    });
}

/// The composited raymarch: every step of every pixel the box covers goes under
/// the ones before it and the result is blended over the sky sphere, so a wrong
/// step count, premultiply or loop exit changes the cloud's opacity rather than
/// an edge.
#[test]
fn webgpu_volume_cloud() {
    let name = "webgpu_volume_cloud";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_cloud::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_cloud::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_cloud::animate, |app| {
        app.renderer.device()
    });
}

/// The fire on its first frame. The clock is pinned, so the fluid has not
/// stepped and nothing burns: what is graded is the curl-noise kernel, both
/// volume passes, the transmitted shadow and the composite, over empty fields.
#[test]
fn webgpu_volume_fire() {
    let name = "webgpu_volume_fire";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_fire::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_fire::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_fire::animate, |app| {
        app.renderer.device()
    });
}

/// A glowing volume in a low-resolution pass of its own, blurred over a lake
/// whose reflection sees a second copy of it that the camera does not.
#[test]
fn webgpu_volume_aurora() {
    let name = "webgpu_volume_aurora";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_aurora::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_aurora::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_aurora::animate, |app| {
        app.renderer.device()
    });
}

/// A glass duck whose `castShadowNode` draws its caustics into a half-float
/// shadow map, brighter than white.
#[test]
fn webgpu_caustics() {
    let name = "webgpu_caustics";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_caustics::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_caustics::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_caustics::animate, |app| {
        app.renderer.device()
    });
}

/// The page's controls: less occlusion spreads the light, and the coloured
/// pane casts a shadow of its own in the duck's place.
#[test]
fn caustics_switches_shadow_casters() {
    use webgpu_caustics::{animate, init, resize, show_glass};
    let _gpu = gpu();
    let mut app = init();
    resize(&mut app, 400.0, 250.0);
    let duck = app.gltf.children()[0].clone();
    let start = duck.borrow().rotation;
    let frame = |app: &mut webgpu_caustics::App| {
        // The same pose each time, so only the control changes the picture.
        duck.borrow_mut().set_rotation(start.x, start.y, start.z);
        animate(app);
        app.renderer.read_canvas_pixels().unwrap().2
    };
    let changed = |a: &[u8], b: &[u8]| {
        a.iter()
            .zip(b)
            .filter(|(a, b)| a.abs_diff(**b) > 10)
            .count()
    };

    let first = frame(&mut app);
    app.caustic_occlusion.set(vec![1.0]);
    let open = frame(&mut app);
    assert!(changed(&open, &first) > 500);
    show_glass(&mut app, true);
    let glass = frame(&mut app);
    assert!(changed(&glass, &open) > 500);
}

/// Fog lit by a point light and by a spot light with a picture in front of it,
/// both casting into the fog, drawn at quarter size over the scene.
#[test]
fn webgpu_volume_lighting() {
    let name = "webgpu_volume_lighting";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_lighting::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_lighting::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_lighting::animate, |app| {
        app.renderer.device()
    });
}

/// Three rectangular area lights in a box of fog, over a floor of alternating
/// roughness.
///
/// Ignored: three.js itself scores 912 of 100000 pixels (0.912%) against its
/// own `webgpu_volume_lighting_rectarea.jpg` on this machine, over the 0.1%
/// limit. All but a few are the edges of the floor's tiles, which a triangle
/// 2000 units across puts a pixel away from where the screenshot's GPU did.
/// The port scores the same 912, and its frame is three's own frame here: 0 of
/// 400000 pixels differ. The volume's shader is gated in
/// `tests/nodes_volume_wgsl.rs`. See
/// `docs/webgpu_volume_lighting_rectarea-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_volume_lighting_rectarea() {
    let name = "webgpu_volume_lighting_rectarea";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_lighting_rectarea::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_lighting_rectarea::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_volume_lighting_rectarea::animate,
        |app| app.renderer.device(),
    );
}

/// Fog drawn among the other objects of an `output` + `velocity` MRT pass,
/// marched to the depth of a pre pass of the opaque ones, and resolved by
/// `traa()` over that same depth. The graded frame is the history's first,
/// so it is the noisy march unblended. See
/// `docs/webgpu_volume_lighting_traa-progress.md`.
#[test]
fn webgpu_volume_lighting_traa() {
    let name = "webgpu_volume_lighting_traa";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_lighting_traa::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_lighting_traa::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_volume_lighting_traa::animate,
        |app| app.renderer.device(),
    );
}

/// A transmissive duck whose `castShadowNode` draws its caustics into the
/// half-float colour target of a transmitted shadow, which the fog and the
/// floor are lit by. See `docs/webgpu_volume_caustics-progress.md`.
#[test]
fn webgpu_volume_caustics() {
    let name = "webgpu_volume_caustics";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_volume_caustics::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_volume_caustics::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_volume_caustics::animate, |app| {
        app.renderer.device()
    });
}

/// The gate on storage textures (issue #166): a kernel `textureStore`s the
/// plasma into a 512² `StorageTexture` once, in `init()`, and the plane
/// samples it through the mip chain the renderer rebuilds after the store. A
/// store that never landed leaves the plane transparent black; mips left
/// stale by the store leave it black at the minified sample — either is most
/// of the plane's 250² pixels.
#[test]
fn webgpu_compute_texture() {
    let name = "webgpu_compute_texture";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_texture::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_texture::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_texture::animate, |app| {
        app.renderer.device()
    });
}

/// Hash noise blurred between two half-float storage textures.
///
/// Ignored: three.js itself scores 11207 of 100000 pixels (11.2%) against its
/// own `webgpu_compute_texture_pingpong.jpg` on this machine, over the 0.1%
/// limit. The noise is `fract( sin( … ) * 43758.5453 )`, so the picture is the
/// low bits of the GPU's `sin()`, and the screenshot is another GPU's. The
/// port scores the same 11207: against three's own frame here it differs in 0
/// of the 400000 pixels at 800x500.
/// `tests/compute_texture_pingpong_frames.rs` gates the blur and the page's
/// sequencing. See `docs/webgpu_compute_texture_pingpong-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_texture_pingpong() {
    let name = "webgpu_compute_texture_pingpong";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_texture_pingpong::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_texture_pingpong::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_compute_texture_pingpong::animate,
        |app| app.renderer.device(),
    );
}

/// Two reductions of 262144 ones, side by side after their first run.
///
/// Ignored: three.js itself scores 2875 of 100000 pixels (2.9%) against its
/// own `webgpu_compute_reduce.jpg` on this machine, over the 0.1% limit, in
/// the text of an HTML panel over the bottom half of the frame.
///
/// The port scores 34981, and that is its own shortfall: it does not draw the
/// panel. Against three's own frame here with the page's HTML hidden it
/// differs in 0 of the 400000 pixels at 800x500.
/// `tests/compute_reduce_frames.rs` checks every algorithm's sums. See
/// `docs/webgpu_compute_reduce-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_reduce() {
    let name = "webgpu_compute_reduce";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_reduce::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_reduce::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_reduce::animate, |app| {
        app.renderer.device()
    });
}

/// Two bitonic sorts of 16384 shuffled elements, side by side, 26 steps in.
///
/// Ignored: three.js itself scores 23288 of 100000 pixels (23.3%) against its
/// own `webgpu_compute_sort_bitonic.jpg` on this machine, over the 0.1% limit.
/// The page steps on `setTimeout()`, which the harness does not pin, so the
/// step on screen is however far the machine got: 27 for three here, 26 in the
/// screenshot (the page is in `puppeteer.js`' exception list). The port at
/// step 27 differs from three's frame in 0 of the 400000 pixels at 800x500; at
/// step 26, which is what this draws, it is 32 of 100000 from the screenshot.
/// `tests/bitonic_sort_frames.rs` gates every step. See
/// `docs/webgpu_compute_sort_bitonic-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_sort_bitonic() {
    let name = "webgpu_compute_sort_bitonic";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_sort_bitonic::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // The first step is due at once, the others every 100 ms.
    for step in 0..26 {
        three_rs::testing::pin_time(Some(f64::from(step) * 100.0));
        webgpu_compute_sort_bitonic::animate(&mut app);
    }
    three_rs::testing::pin_time(Some(0.0));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_compute_sort_bitonic::animate,
        |app| app.renderer.device(),
    );
}

/// The running sum of 16384 ones, by `PrefixSum`'s three subgroup kernels, or
/// by its one invocation on a device without subgroups. The page sums at once
/// and resets a second later, and its screenshot has the sum.
/// `tests/prefix_sum_frames.rs` checks the numbers. See
/// `docs/webgpu_compute_prefix_sum-progress.md`.
#[test]
fn webgpu_compute_prefix_sum() {
    let name = "webgpu_compute_prefix_sum";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_prefix_sum::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_prefix_sum::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_prefix_sum::animate, |app| {
        app.renderer.device()
    });
}

/// The gate on `Storage3DTexture` and on a dispatch of more than 65535
/// workgroups: a kernel fills a 200³ volume with MaterialX noise and a box of
/// raymarched cloud, in front of a canvas-gradient sky, samples it. A second
/// row that never ran leaves the far half of the box empty.
/// `tests/compute_texture_3d_frames.rs` has the frames after this one.
#[test]
fn webgpu_compute_texture_3d() {
    let name = "webgpu_compute_texture_3d";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_texture_3d::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_texture_3d::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_texture_3d::animate, |app| {
        app.renderer.device()
    });
}

/// A KTX2 `CompressedArrayTexture` (issue #172): the six-layer UASTC
/// `spiritedaway.ktx2`, transcoded by `Ktx2Loader` for this adapter — BC7
/// where the device has `TEXTURE_COMPRESSION_BC` — and sampled one layer at a
/// time through a `texture_2d_array<f32>` binding. The layer is `1`, because
/// the pinned clock gives the page's `depthStep` a zero delta. A wrong layer,
/// a flipped uv or a mis-strided block upload each change most of the plane.
#[test]
fn webgpu_textures_2d_array_compressed() {
    let name = "webgpu_textures_2d-array_compressed";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_textures_2d_array_compressed::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_textures_2d_array_compressed::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_textures_2d_array_compressed::animate,
        |app| app.renderer.device(),
    );
}

/// `coffeemat.glb`: meshopt-compressed, quantized geometry and five
/// `KHR_texture_basisu` maps, transcoded by `Ktx2Loader` after
/// `detectSupport( renderer )` — BC7 where the device has
/// `TEXTURE_COMPRESSION_BC` — each behind a `KHR_texture_transform` into an
/// atlas. Lit by one camera-parented `PointLight` under Reinhard tone mapping.
/// A wrong meshopt filter or quantization scale moves the whole model; a
/// wrong transcode or texture transform repaints it.
#[test]
fn webgpu_loader_gltf_compressed() {
    let name = "webgpu_loader_gltf_compressed";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_loader_gltf_compressed::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_loader_gltf_compressed::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_loader_gltf_compressed::animate,
        |app| app.renderer.device(),
    );
}

/// `scene.backgroundNode = texture( map, equirectUV(), 0 )`: a 4096×2048
/// sRGB JPEG on the skybox sphere, sampled at level 0 along
/// `positionWorldDirection`. No mesh and no light, so every pixel is the
/// `equirectUV` mapping; a wrong `atan2` argument order, a missing clamp or a
/// flipped v moves the whole panorama. The camera has auto-rotated 0.1° from
/// `( 1, 0, 0 )` by the graded frame.
#[test]
fn webgpu_equirectangular() {
    let name = "webgpu_equirectangular";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_equirectangular::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_equirectangular::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_equirectangular::animate, |app| {
        app.renderer.device()
    });
}

/// `StereoPassNode`: the scene rendered twice into one half-float target,
/// the left eye of a `StereoCamera` (`aspect = 0.5`) into the left half and
/// the right eye into the right, each half a viewport of the pass's target.
/// Five hundred env-mapped spheres in front of the `Park3Med` cube; time is
/// pinned, so they sit at `x = 5 cos( i )`, `y = 5 sin( 1.1 i )`.
#[test]
fn webgpu_display_stereo() {
    let name = "webgpu_display_stereo";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_display_stereo::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_display_stereo::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_display_stereo::animate, |app| {
        app.renderer.device()
    });
}

/// `SkyMesh`: the Preetham sky with the sun disc and the cloud slab, whose
/// noise is baked into a mipmapped 512² target on the first draw, on a box
/// scaled to 450 000, and a sphere reflecting it through a `CubeCamera`
/// that renders the scene into a 256² half-float cube every frame. Rendering
/// into the cube skips tone mapping, so the sphere's reflection and the sky
/// behind it reach ACES Filmic at exposure 0.05 together. Time is pinned, so
/// the clouds have neither drifted nor evolved.
#[test]
fn webgpu_sky() {
    let name = "webgpu_sky";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_sky::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_sky::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_sky::animate, |app| {
        app.renderer.device()
    });
}

/// `WaterMesh`: a 10 000-unit plane whose planar mirror, rendered at half
/// resolution, is distorted by four scrolling taps of `waternormals.jpg` and
/// Fresnel-mixed with the water colour and a sun highlight. The sky is a
/// `SkyMesh` with the sun 2° up, and the roughness-0 cube is lit only by a
/// PMREM of that sky. The scene pass gets a faint bloom before ACES Filmic at
/// exposure 0.1. Time is pinned, so the normal map has not scrolled and the
/// cube sits at `y = 5` unrotated.
#[test]
fn webgpu_ocean() {
    let name = "webgpu_ocean";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_ocean::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // `updateSun()` moved the sky through `sceneEnv` and back, so it is the
    // scene's last child, after the cube, and `sceneEnv` is empty again.
    {
        let scene = app.scene.borrow();
        let root = scene.node.borrow();
        assert_eq!(root.children.len(), 3, "water, cube, sky");
        assert!(three_rs::ObjectRef::ptr_eq(
            &root.children[2],
            &app.sky.mesh
        ));
    }
    assert!(app.scene_env.node.borrow().children.is_empty());

    // The constructor adds the mirror's target to the water, so the first
    // frame already mirrors about the water's surface.
    {
        let target = app.water.mirror_sampler.target();
        let water = app.water.mesh.borrow();
        assert_eq!(water.children.len(), 1, "the mirror's target");
        assert!(three_rs::ObjectRef::ptr_eq(&water.children[0], &target));
    }

    webgpu_ocean::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_ocean::animate, |app| {
        app.renderer.device()
    });

    // The target sits where the water puts it.
    let target = app.water.mirror_sampler.target();
    assert_eq!(
        target.borrow().matrix_world.elements,
        app.water.mesh.borrow().matrix_world.elements,
        "the target follows the water"
    );
}

/// `Water2Mesh`: "The Night Pool" under two scrolling normal maps, whose
/// Fresnel term mixes a planar mirror of the scene with the framebuffer behind
/// the water, read at a distorted uv and tinted. The refraction only sees the
/// pool because `renderOrder = Infinity` draws the water last. The scene pass
/// is an MRT whose emissive half is bloomed, then ACES Filmic at exposure 0.5
/// and FXAA. Time is pinned, so the flow is at the start of its cycle. three's
/// e2e skipped the page until r188.
#[test]
fn webgpu_water() {
    let name = "webgpu_water";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_water::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_water::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_water::animate, |app| {
        app.renderer.device()
    });
}

/// A tree of instanced boxes over a checkerboard floor whose emissive term is
/// `reflector( { resolutionScale: 0.2 } )`, read at a uv the floor's normal map
/// bends. The scene pass is blurred along its own linear depth and vignetted
/// with `blendOverlay()`. The tree is generated from the seeded
/// `Math.random()`, so one draw out of order moves every branch after it.
#[test]
fn webgpu_reflection() {
    let name = "webgpu_reflection";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_reflection::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_reflection::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // `resolutionScale: 0.2` of the 800x500 drawing buffer.
    assert_eq!(app.reflection.reflector().value().size(), (160, 100));

    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_reflection::animate, |app| {
        app.renderer.device()
    });
}

/// Michelle over a mirror whose reflection `hashBlur()` smears by its own depth:
/// `reflector( { resolutionScale: .5, depth: true, bounces: false } )`, forty
/// premultiplied taps of the colour masked by `getDepthNode()`. The rings on
/// the floor are the point light's `colorNode` as well.
#[test]
fn webgpu_reflection_blurred() {
    let name = "webgpu_reflection_blurred";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_reflection_blurred::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_reflection_blurred::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // `resolutionScale: .5` of the 800x500 drawing buffer.
    assert_eq!(app.reflection.reflector().value().size(), (400, 250));

    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_reflection_blurred::animate, |app| {
        app.renderer.device()
    });
}

/// A uv-grid box over a metallic floor whose colour is `textureBicubic( reflection,
/// roughness )`: `reflector( { resolutionScale: .5, bounces: false,
/// generateMipmaps: true } )` read at the mip level a scrolling Perlin texture
/// picks, under an `UltraHDRLoader` environment.
#[test]
fn webgpu_reflection_roughness() {
    let name = "webgpu_reflection_roughness";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_reflection_roughness::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_reflection_roughness::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // `resolutionScale: .5` of the 800x500 drawing buffer.
    assert_eq!(app.reflection.reflector().value().size(), (400, 250));

    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_reflection_roughness::animate,
        |app| app.renderer.device(),
    );
}

/// Issue #139's rung: `gears.glb` is three Draco-compressed meshes, and the
/// outer hull's `maskNode` cuts an angular wedge out of it — in the shadow
/// pass too — while its `outputNode` paints the exposed back faces a flat
/// colour. A decoder that got the Draco positions, normals or index wrong
/// moves the whole silhouette; a missing mask in the shadow pass leaves the
/// wedge's shadow on the plane.
#[test]
fn webgpu_tsl_angular_slicing() {
    let name = "webgpu_tsl_angular_slicing";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_angular_slicing::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_angular_slicing::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_angular_slicing::animate, |app| {
        app.renderer.device()
    });
}

/// The gate on `pass.getViewZNode()`: the depth attachment of a **4×MSAA**
/// pass, read back with `textureLoad( …, 0 )` through a
/// `texture_depth_multisampled_2d` binding and converted with
/// `perspectiveDepthToViewZ( depth, cameraNear, cameraFar )`.
///
/// Everything the frame shows rides on that one number. The scene is
/// `webgpu_loader_gltf`'s helmet with no background at all, so most of the
/// image is the *cleared* depth — 1.0, a view z of −`far` — which saturates
/// `smoothstep( 2.7, 4 )` and paints the fog colour. Getting the near/far
/// uniforms, the sample index or the multisample flag wrong changes the whole
/// picture rather than an edge. See `docs/nodes.md` §24.
#[test]
fn webgpu_custom_fog_background() {
    let name = "webgpu_custom_fog_background";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_custom_fog_background::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_custom_fog_background::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    // The `antialias: true` renderer makes the pass target multisampled, and
    // its depth attachment is what the composite binds.
    assert!(
        app.scene_pass.depth_texture().is_multisample(),
        "the pass's depth attachment is a 4x MSAA texture"
    );

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_custom_fog_background::animate,
        |app| app.renderer.device(),
    );
}

/// The gate on a deferred frame: a three-attachment G-buffer, a resolve quad
/// that runs the standard lighting flow over it through `overrideNodes()`, and
/// a transparent pass that shares the opaque pass's depth attachment without
/// clearing it.
///
/// Every switch this rung adds shows in the pixels rather than at an edge.
/// `lighting.enabled = false` on the G-buffer pass is the difference between
/// storing albedo and storing a lit colour; `opaque = false` on the transparent
/// pass is the difference between six lit planes and six planes over a second
/// copy of the skybox; the shared depth texture is the difference between
/// planes that hide behind the teapot and planes that draw through it. See
/// `docs/nodes.md` §27.
#[test]
fn webgpu_deferred() {
    let name = "webgpu_deferred";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_deferred::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_deferred::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    // `pass( scene, camera, { depthTexture: opaquePass.getTexture( 'depth' ) } )`
    // — one depth attachment, two passes. If the transparent pass ever grows
    // its own, the planes stop occluding against the teapot and the diff is
    // tiny but wrong.
    assert_eq!(
        app.transparent_pass.depth_texture().id(),
        app.opaque_pass.depth_texture().id(),
        "the transparent pass must share the opaque pass's depth attachment"
    );

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_deferred::animate, |app| {
        app.renderer.device()
    });
}

/// The gate on multiple render targets as a *pass* property rather than a
/// material one, and on `WGSLNodeBuilder.isUnfilterable()`.
///
/// One draw of `webgpu_loader_gltf`'s scene fills four attachments; the
/// composite reads all four with `textureLoad` and no sampler, because
/// `pass( …, { minFilter: NearestFilter, magFilter: NearestFilter } )` makes
/// every one of them unfilterable. The skybox writes all four too — it is an
/// ordinary draw under the same MRT — which is what puts the environment in
/// the `normal` and `diffuse` bands. See `docs/nodes.md` §23.
#[test]
fn webgpu_mrt() {
    let name = "webgpu_mrt";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_mrt::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_mrt::animate(&mut app);

    // "optimize textures": attachment 0 stays HalfFloatType and the other
    // three are `UnsignedByteType`, so the pipeline needs a colour target per
    // attachment rather than one shared format.
    assert_eq!(
        app.scene_pass.texture().format(),
        wgpu::TextureFormat::Rgba16Float,
        "the colour attachment is HalfFloatType"
    );
    for extra in ["normal", "diffuse", "emissive"] {
        assert_eq!(
            app.scene_pass.texture_named(extra).format(),
            wgpu::TextureFormat::Rgba8Unorm,
            "the {extra} attachment is UnsignedByteType"
        );
    }

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_mrt::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_pmrem_test`, fed from an **UltraHDR** JPEG rather than a Radiance
/// `.hdr`, with a `backgroundNode` sampling the atlas at a fixed roughness of
/// 0.5.
///
/// The picture is entirely the loader's: the geometry is thirty spheres over
/// roughness x metalness with no lights, so every visible value comes out of
/// `UltraHdrLoader`'s gain-map reconstruction. `src/loaders/ultra_hdr_loader.rs`
/// carries the unit tests for the metadata parsers and the recovery formula;
/// this is the gate on the pixels they produce.
#[test]
fn webgpu_pmrem_equirectangular() {
    let name = "webgpu_pmrem_equirectangular";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_pmrem_equirectangular::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_pmrem_equirectangular::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_pmrem_equirectangular::animate,
        |app| app.renderer.device(),
    );
}

/// The white-furnace gate, which is the reason this example exists.
///
/// Under a **constant** environment an energy-conserving BSDF returns that
/// constant: every one of the 121 roughness x metalness spheres has to come
/// out the colour of the furnace, so the whole frame is one value and the
/// spheres are invisible. The identity is exact in the WGSL — for metalness 0
/// the diffuse term is `L * ( 1 - ( ssD + msD ) )` against a specular term of
/// `L * ( ssD + msD )`, and for metalness 1 with a white base colour
/// `Fss_ess = Ess` and `Fms * Ems = 1 - Ess` — so the only error is
/// discretisation: the 256-sample GGX prefilter, the half-float atlas and the
/// 16x16 DFG LUT.
///
/// The tolerance is therefore **one 8-bit sRGB step**, which at 0.8 sRGB is
/// about 0.4% of the linear value and is the floor the output pass quantises
/// to anyway; three's own frame is exactly uniform at `0xcccccc`, all 400 000
/// pixels. The expected byte comes from the page's own `COLOR` constant, not
/// from a reference image.
///
/// A wrong energy term does not fail this quietly: it shows up as a band
/// across a row or a column of the grid, which is a large multiple of one
/// step.
fn assert_white_furnace(width: u32, height: u32, pixels: &[u8]) {
    const TOLERANCE: i32 = 1;
    let expected = ((webgpu_furnace_test::COLOR >> 16) & 0xff) as i32;

    let mut lowest = 255i32;
    let mut highest = 0i32;
    let mut worst: Option<(u32, u32, [u8; 3])> = None;

    for y in 0..height {
        for x in 0..width {
            let at = ((y * width + x) * 4) as usize;
            let rgb = [pixels[at], pixels[at + 1], pixels[at + 2]];
            for channel in rgb {
                let value = channel as i32;
                lowest = lowest.min(value);
                highest = highest.max(value);
                if (value - expected).abs() > TOLERANCE && worst.is_none() {
                    worst = Some((x, y, rgb));
                }
            }
        }
    }

    println!(
        "webgpu_furnace_test: furnace channels {lowest}..={highest}, expected \
         {expected} +/- {TOLERANCE}"
    );

    assert!(
        worst.is_none(),
        "white furnace broken: pixel {:?} is {:?}, expected every channel within \
         {TOLERANCE} of {expected} (channels seen: {lowest}..={highest}). A \
         roughness or metalness row that does not return the environment is an \
         energy term, not a pixel difference",
        worst.map(|(x, y, _)| (x, y)),
        worst.map(|(_, _, rgb)| rgb),
    );
}

#[test]
fn webgpu_furnace_test() {
    let name = "webgpu_furnace_test";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_furnace_test::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_furnace_test::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    // The numeric gate first: it says *what* is wrong, where the image diff
    // only says that something is.
    assert_white_furnace(width, height, &pixels);

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_furnace_test::animate, |app| {
        app.renderer.device()
    });
}

/// **The six faces, and the one example that can see them.**
///
/// `webgpu_furnace_test` reaches `fromScene` with a solid-colour environment,
/// so its PMREM is one value everywhere and a permuted face or a flipped `up`
/// are invisible in it (`docs/webgpu_furnace_test-progress.md`). This example
/// is the first one whose environment scene has *content*: a cube-texture
/// background and six coloured spheres. So the face table is observable, and
/// this is where it is held.
///
/// Two independent claims, neither of them from a reference image.
///
/// **1. Each layer of the PMREM is the matching layer of the background
/// cube.** Level 0 of a PMREM is `PMREM / GGX` at roughness 0, which is the
/// source cube read along each texel's own direction, and the source is the
/// scene captured by `CubeCamera`. Both the capture (the skybox) and any later
/// read go through the same `vec3( -d.x, d.yz )` cube lookup, and the WebGPU
/// face table with its `fov = -90` (which flips *both* screen axes, since
/// `width = aspect * height` goes negative too) is exactly the inverse of that
/// lookup. Working it through for layer 0:
///
/// ```text
/// px camera: up ( 0, -1, 0 ), lookAt ( -1, 0, 0 )
/// Object3D.lookAt:  z = ( 1, 0, 0 ), x = cross( up, z ) = ( 0, 0, 1 ),
///                   y = cross( z, x ) = ( 0, -1, 0 )
/// fov -90 flips both axes ⇒ screen ( a, b ) sees ray ( -1, b, -a )
/// the skybox reads vec3( 1, b, -a ) ⇒ +X face at u = ( 1 + a ) / 2,
/// v = ( 1 - b ) / 2 — screen pixel ( a, b ) itself
/// ```
///
/// So layer *i* holds `images[ i ]` upright, down-sampled from 1024² to 256².
/// A test that recomputed the port's own mapping would agree with itself; this
/// one holds the identity as a literal.
///
/// The comparison is over the 12 non-central blocks of a 4 × 4 grid of 64²
/// block means, which skips the sphere (angular radius `asin 0.2` = 11.5°, so
/// 26 px around the face centre) and absorbs the few pixels of drift that
/// come of the background being a *tessellated* 32 × 32 sphere rather than a
/// full-screen blit. Every one of the 6 images × 8 dihedral orientations is
/// scored, and the expected image in the identity orientation has to be the
/// best by a wide margin — so this gate fails on a permuted face and on a
/// flipped or rolled `up`.
///
/// **2. Each layer holds the right sphere.** The six `MeshBasicMaterial`
/// spheres sit one per axis at distance 1, so the centre of layer *i* is the
/// colour of the sphere face *i*'s camera looks at — px at **-x**, nx at +x,
/// py at +y, ny at -y, pz at +z, nz at -z — and the six colours are distinct.
/// That pins the direction table on its own, independently of the background.
fn assert_face_tiles(app: &mut webgpu_pmrem_scene::App) {
    /// `_setSize( 256 )`.
    const FACE: usize = 256;
    /// The Park3Med faces are 1024², four times the 256² face.
    const SIDE: usize = 1024;
    /// `CubeTexture.images` is in three's order px, nx, py, ny, pz, nz.
    const NAMES: [&str; 6] = ["px", "nx", "py", "ny", "pz", "nz"];
    /// Layer *i* of the PMREM ⇒ that index into `images`. Derived above.
    const TILE_IMAGE: [usize; 6] = [0, 1, 2, 3, 4, 5];
    /// The sphere each face looks at. `SPHERES` is in the page's own order,
    /// so this is the page's own colours, not new constants.
    const TILE_SPHERE: [usize; 6] = [3, 2, 5, 4, 1, 0];

    let pmrem = app.environment.texture().clone();

    // The sRGB EOTF the *hardware* applies to an `Rgba8UnormSrgb` cube face
    // before it filters it — the IEC 61966-2-1 curve, not three's rational
    // approximation of it, so this side of the comparison owes the port
    // nothing.
    fn to_linear(value: u8) -> f32 {
        let value = value as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    // The 4 × 4 grid of block means, for the PMREM face and for each image.
    let block_means = |read: &dyn Fn(usize, usize) -> [f32; 3], size: usize| {
        let step = size / 4;
        let mut means = [[[0.0f32; 3]; 4]; 4];
        for (by, row) in means.iter_mut().enumerate() {
            for (bx, mean) in row.iter_mut().enumerate() {
                let mut sum = [0.0f64; 3];
                for y in by * step..(by + 1) * step {
                    for x in bx * step..(bx + 1) * step {
                        let rgb = read(x, y);
                        for c in 0..3 {
                            sum[c] += rgb[c] as f64;
                        }
                    }
                }
                let n = (step * step) as f64;
                *mean = [
                    (sum[0] / n) as f32,
                    (sum[1] / n) as f32,
                    (sum[2] / n) as f32,
                ];
            }
        }
        means
    };

    /// One of the eight symmetries of the square, as a block-index map.
    type Dihedral = (&'static str, fn(usize, usize) -> (usize, usize));

    // The eight symmetries of the square, as block-index maps.
    let dihedral: [Dihedral; 8] = [
        ("identity", |x, y| (x, y)),
        ("flipX", |x, y| (3 - x, y)),
        ("flipY", |x, y| (x, 3 - y)),
        ("rot180", |x, y| (3 - x, 3 - y)),
        ("transpose", |x, y| (y, x)),
        ("rot90", |x, y| (3 - y, x)),
        ("rot270", |x, y| (y, 3 - x)),
        ("antitranspose", |x, y| (3 - y, 3 - x)),
    ];

    let images: Vec<(usize, usize, Vec<u8>)> = {
        let cube = app.cube.borrow();
        cube.images
            .iter()
            .map(|image| {
                (
                    image.width as usize,
                    image.height as usize,
                    image.data.clone(),
                )
            })
            .collect()
    };
    let image_means: Vec<[[[f32; 3]; 4]; 4]> = images
        .iter()
        .map(|(width, _, data)| {
            assert_eq!(*width, SIDE, "the Park3Med faces are 1024²");
            block_means(
                &|x, y| {
                    let at = (y * width + x) * 4;
                    [
                        to_linear(data[at]),
                        to_linear(data[at + 1]),
                        to_linear(data[at + 2]),
                    ]
                },
                SIDE,
            )
        })
        .collect();

    for face in 0..6 {
        let (face_width, face_height, atlas) = app
            .renderer
            .read_cube_pixels_rgba16f(&pmrem, face as u32, 0)
            .unwrap();
        assert_eq!((face_width, face_height), (FACE as u32, FACE as u32));

        let tile_means = block_means(
            &|x, y| {
                let at = (y * FACE + x) * 4;
                [atlas[at], atlas[at + 1], atlas[at + 2]]
            },
            FACE,
        );

        // Score every image in every orientation over the 12 blocks the
        // sphere does not touch.
        let mut scores: Vec<(f32, usize, &str)> = Vec::new();
        for (image, means) in image_means.iter().enumerate() {
            for (name, map) in dihedral {
                let mut error = 0.0f32;
                for (by, row) in tile_means.iter().enumerate() {
                    for (bx, mean) in row.iter().enumerate() {
                        if (1..=2).contains(&bx) && (1..=2).contains(&by) {
                            continue;
                        }
                        let (ix, iy) = map(bx, by);
                        for c in 0..3 {
                            error += (mean[c] - means[iy][ix][c]).abs();
                        }
                    }
                }
                scores.push((error / (12.0 * 3.0), image, name));
            }
        }
        scores.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        let (best, image, orientation) = scores[0];
        let runner_up = scores[1];
        println!(
            "face {face}: best {}.jpg {orientation} at {best:.4}, \
             then {}.jpg {} at {:.4}",
            NAMES[image], NAMES[runner_up.1], runner_up.2, runner_up.0
        );
        assert_eq!(
            (image, orientation),
            (TILE_IMAGE[face], "identity"),
            "face {face} is {}.jpg {orientation}, not {}.jpg upright — a permuted \
             face or a flipped `up`",
            NAMES[image],
            NAMES[TILE_IMAGE[face]]
        );
        assert!(
            best < 0.002,
            "face {face} matches {}.jpg upright but only to {best:.4} in linear light",
            NAMES[image]
        );
        assert!(
            runner_up.0 > best * 5.0,
            "face {face}: {}.jpg upright ({best:.4}) is not clearly better than {}.jpg {} \
             ({:.4}), so this gate is not discriminating",
            NAMES[image],
            NAMES[runner_up.1],
            runner_up.2,
            runner_up.0
        );

        // The sphere in the middle of the tile.
        let (hex, _) = webgpu_pmrem_scene::SPHERES[TILE_SPHERE[face]];
        let expected = three_rs::Color::from_hex(hex);
        let expected = [expected.r as f32, expected.g as f32, expected.b as f32];
        let mut centre = [0.0f64; 3];
        for y in FACE / 2 - 4..FACE / 2 + 4 {
            for x in FACE / 2 - 4..FACE / 2 + 4 {
                let at = (y * FACE + x) * 4;
                for c in 0..3 {
                    centre[c] += atlas[at + c] as f64;
                }
            }
        }
        let centre = [
            (centre[0] / 64.0) as f32,
            (centre[1] / 64.0) as f32,
            (centre[2] / 64.0) as f32,
        ];
        println!(
            "face {face}: centre {centre:?}, sphere {:#08x} {expected:?}",
            hex
        );
        for c in 0..3 {
            assert!(
                (centre[c] - expected[c]).abs() < 0.01,
                "face {face} looks at the {:#08x} sphere, but the middle of its layer is \
                 {centre:?}",
                hex
            );
        }
    }
}

#[test]
fn webgpu_pmrem_scene() {
    let name = "webgpu_pmrem_scene";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_pmrem_scene::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // The generator gate first, before a pixel of the frame is looked at:
    // this is the one example on the ladder whose environment scene is not a
    // solid colour, so it is the one whose atlas can say whether the six face
    // viewports really hold six different images in the right places.
    assert_face_tiles(&mut app);

    webgpu_pmrem_scene::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_pmrem_scene::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_lights_phong() {
    let name = "webgpu_lights_phong";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_phong::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_phong::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_phong::animate, |app| {
        app.renderer.device()
    });

    // The reference JPEG is at t=0, where even a double-speed orbit matches.
    // webgpu_lights_phong.html sets lightTime = time * 0.5.
    three_rs::testing::pin_time(Some(2000.0));
    webgpu_lights_phong::animate(&mut app);
    three_rs::testing::pin_time(Some(0.0));
    let first = app.lights[0].borrow();
    let expected = 0.7_f64.sin() * 3.0;
    assert!((first.position.x - expected).abs() < 1e-12);
}

/// Three rectangular area lights over a floor of alternating roughness.
///
/// Ignored: three.js itself scores 127 of 100000 pixels (0.127%) against its
/// own `webgpu_lights_rectarealight.jpg` on this machine, over the 0.1%
/// limit. The port scores the same 127, and its frame is three's own frame
/// here to the last bit: 0 of 400000 pixels differ. The shading is gated in
/// `tests/nodes_display_wgsl.rs`, the tables and the helper in
/// `tests/rect_area_light.rs`. See
/// `docs/webgpu_lights_rectarealight-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_lights_rectarealight() {
    let name = "webgpu_lights_rectarealight";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_rectarealight::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_rectarealight::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_lights_rectarealight::animate,
        |app| app.renderer.device(),
    );
}

/// Four `IESSpotLight`s with shadows, each shaped by the profile `IesLoader`
/// reads. See `docs/webgpu_lights_ies_spotlight-progress.md`.
#[test]
fn webgpu_lights_ies_spotlight() {
    let name = "webgpu_lights_ies_spotlight";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_ies_spotlight::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_ies_spotlight::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_lights_ies_spotlight::animate,
        |app| app.renderer.device(),
    );
}

/// Three `MeshStandardNodeMaterial` teapots, two of them lit by one light
/// each through `lights( [ … ] )`, the middle one by all four.
#[test]
fn webgpu_lights_selective() {
    let name = "webgpu_lights_selective";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_selective::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_selective::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_selective::animate, |app| {
        app.renderer.device()
    });
}

/// Not graded: three.js itself scores 0.416% (416 pixels) against its own
/// `webgpu_lights_custom.jpg` on this machine, over the 0.1% limit, and the
/// port's frame is pixel-identical to three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`, 0 differing pixels). Three's frame passes at 0 pixels
/// under SwiftShader, so the reference is SwiftShader's coverage of 500000
/// one-pixel MSAA points. See `docs/webgpu_lights_custom-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_lights_custom() {
    let name = "webgpu_lights_custom";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_custom::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_custom::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_custom::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_camera_array() {
    let name = "webgpu_camera_array";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_camera_array::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_camera_array::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_camera_array::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_morphtargets() {
    let name = "webgpu_morphtargets";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_morphtargets::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_morphtargets::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_morphtargets::animate, |app| {
        app.renderer.device()
    });
}

/// DamagedHelmet under a checker along the `uv1` that `unwrap_uvs` gives it,
/// with the 1333 charts of its atlas in the corner. No other rung unwraps a
/// model. Three draws the atlas on a 2D canvas, which the page's CSS puts over
/// the frame, so the grader sees both.
#[test]
fn webgpu_unwrap() {
    let name = "webgpu_unwrap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_unwrap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_unwrap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_unwrap::animate, |app| {
        app.renderer.device()
    });

    // The panel's other views swap the model's material and leave the atlas.
    let mut frames = vec![pixels];
    for view in [
        webgpu_unwrap::View::Islands,
        webgpu_unwrap::View::Density,
        webgpu_unwrap::View::Original,
    ] {
        app.params.view = view;
        webgpu_unwrap::update_materials(&mut app);
        webgpu_unwrap::animate(&mut app);
        let (_, _, frame) = app.renderer.read_canvas_pixels().unwrap();
        three_rs::testing::write_png(
            out.join(format!("{view:?}.png")).to_str().unwrap(),
            width,
            height,
            &frame,
        );
        assert!(!frames.contains(&frame), "{view:?}");
        frames.push(frame);
    }
}

/// `pano.webm` inside a sphere. Three's harness stops the clock on the video's
/// first frame, which is VP8, and the port decodes that same frame from the
/// file. No other rung has a mirrored geometry with a video for its map.
#[test]
fn webgpu_video_panorama() {
    let name = "webgpu_video_panorama";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_video_panorama::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_video_panorama::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_video_panorama::animate, |app| {
        app.renderer.device()
    });

    // Drag the view a quarter round and up past the limit, a second on: a new
    // camera over a new frame, uploaded once.
    webgpu_video_panorama::pointer_down(&mut app, 500.0, 100.0);
    webgpu_video_panorama::pointer_move(&mut app, -400.0, 1100.0);
    webgpu_video_panorama::pointer_up(&mut app);
    webgpu_video_panorama::pointer_move(&mut app, 0.0, 0.0);
    three_rs::testing::pin_time(Some(1000.0));
    webgpu_video_panorama::animate(&mut app);
    three_rs::testing::pin_time(Some(0.0));
    assert_eq!((app.lon, app.lat), (90.0, -85.0));
    assert_eq!(app.renderer.info().build.textures_uploaded, 1);
    let (_, _, later) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(
        out.join("later.png").to_str().unwrap(),
        width,
        height,
        &later,
    );
    assert_ne!(pixels, later);
}

/// `sintel.mp4` over 200 cubes of 200 Phong materials that share one
/// `VideoTexture`. Three's harness stops the clock on the frame the page seeks
/// to, 3 s, and the port decodes that same frame from the file.
#[test]
fn webgpu_materials_video() {
    let name = "webgpu_materials_video";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materials_video::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materials_video::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_materials_video::animate, |app| {
        app.renderer.device()
    });

    // The pinned clock holds the video still, for three as for the port. Move
    // it 1 s on: the texture takes the frame at 4 s with one upload.
    three_rs::testing::pin_time(Some(1000.0));
    webgpu_materials_video::animate(&mut app);
    let uploads = app.renderer.info().build.textures_uploaded;
    let (_, _, later) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::pin_time(Some(0.0));
    three_rs::testing::write_png(
        out.join("later.png").to_str().unwrap(),
        width,
        height,
        &later,
    );
    assert_eq!(uploads, 1, "one frame of the video, uploaded once");
    let changed = pixels
        .chunks(4)
        .zip(later.chunks(4))
        .filter(|(before, after)| before != after)
        .count();
    println!("{name}: {changed} pixels change between the frames at 3 s and 4 s");
    assert!(changed > 100_000, "the video should have moved on");
}

/// Not graded: three.js itself scores 0.536% (536 pixels) against its own
/// `webgpu_compute_particles.jpg` on this machine, over the 0.1% limit. The
/// port scores the same 536, and its frame is pixel-identical to three's at
/// full resolution (`tools/dump-webgpu.mjs`' `actual_full.png`). See
/// `docs/webgpu_compute_particles-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_particles() {
    let name = "webgpu_compute_particles";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_particles::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_particles::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_compute_particles::animate, |app| {
        app.renderer.device()
    });
}

/// Not graded: three.js itself scores 1.960% (1960 pixels) against its own
/// `webgpu_tsl_compute_attractors_particles.jpg` on this machine, over the 0.1%
/// limit. The port scores the same 1960, and 2 of the 400000 pixels of its
/// full-resolution frame differ from three's (`tools/dump-webgpu.mjs`'
/// `actual_full.png`). See `docs/webgpu_tsl_compute_attractors_particles-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_tsl_compute_attractors_particles() {
    let name = "webgpu_tsl_compute_attractors_particles";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_compute_attractors_particles::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_compute_attractors_particles::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_tsl_compute_attractors_particles::animate,
        |app| app.renderer.device(),
    );
}

/// 25000 drops of 50000 falling on a box and Suzanne, and the ripples they
/// leave: a kernel reads what an orthographic camera above the scene wrote
/// with `scene.overrideMaterial`. At time zero the picture covers the layout
/// hashes, one step of the update kernel, `billboarding()` and the lit meshes.
/// `tests/nodes_compute_particles_wgsl.rs` holds the kernels' text.
#[test]
fn webgpu_compute_particles_rain() {
    let name = "webgpu_compute_particles_rain";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_particles_rain::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_particles_rain::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_compute_particles_rain::animate,
        |app| app.renderer.device(),
    );
}

/// 100000 flakes over a tree, where a second mesh holds the ones that have
/// landed: a kernel reads the height an orthographic camera above the scene
/// wrote with `scene.overrideMaterial`, which moves each flake by its own
/// `positionNode`. Composed from two passes and a blur of each. At time zero
/// one step of the update kernel has run, so the picture covers the falling
/// flakes, the fog and the composition; what lands is in
/// `tests/snow_frames.rs`.
#[test]
fn webgpu_compute_particles_snow() {
    let name = "webgpu_compute_particles_snow";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_particles_snow::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_particles_snow::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_compute_particles_snow::animate,
        |app| app.renderer.device(),
    );
}

/// `facecap.glb`: 52 relative blend shapes with positions and normals, driven
/// by the clip's first key, on meshopt-compressed quantized geometry with a
/// KTX 2.0 map, lit only by a `RoomEnvironment` PMREM through ACES Filmic. The
/// camera still looks at the origin: the page renders before its first
/// `controls.update()` with the target it set.
#[test]
fn webgpu_morphtargets_face() {
    let name = "webgpu_morphtargets_face";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_morphtargets_face::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_morphtargets_face::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_morphtargets_face::animate, |app| {
        app.renderer.device()
    });
}

/// `sintel.mp4` through a `VideoDecoder` into a `VideoFrameTexture`.
///
/// Three's harness waits for the network before it lets the page draw, and by
/// then the video is over and its plane removed: the reference is black, and
/// passing it shows only that the plane is gone. So the rung first compares the
/// 720th frame with three's own render of it,
/// `tests/fixtures/video/webgpu_video_frame_held.jpg`, which
/// `tools/dump-webgpu.mjs` writes from `tools/dump-pages/video_frame_held.html`
/// at the size and quality of three's reference screenshots.
#[test]
fn webgpu_video_frame() {
    let name = "webgpu_video_frame";
    let out = out_dir(name);
    let held_out = out_dir("webgpu_video_frame_held");
    let _gpu = gpu();

    let mut app = webgpu_video_frame::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // Before the first decoded frame the texture has no image: one texel. The
    // first frame's size then needs another GPU texture under the same material.
    app.renderer.render(&app.scene, &mut app.camera);

    webgpu_video_frame::decode(&mut app, 719);
    webgpu_video_frame::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());
    let (width, height, held) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));
    let actual = held_out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &held);
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/video/webgpu_video_frame_held.jpg");
    let result = three_rs::testing::compare(&actual, &expected, &held_out);
    println!("{name}: frame 720 {result:?}");
    assert!(
        result.pass,
        "frame 720 is wrong in {} pixels; see {}",
        result.num_different_pixels,
        held_out.display()
    );

    // While it plays: three more decoded frames.
    steady_frame(name, &mut app, webgpu_video_frame::animate, |app| {
        app.renderer.device()
    });

    // The graded frame, after the video.
    webgpu_video_frame::finish_decoding(&mut app);
    webgpu_video_frame::animate(&mut app);
    assert!(app.scene.node.borrow().children.is_empty());

    let (_, _, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
}

/// The Cornell box lit by voxel cone tracing: the scene is voxelized, lit
/// through its point light's cube shadow map and bounced once in compute, the
/// `vxgi()` quad gathers three cones per pixel from the G-buffer, and the
/// materials take that as their indirect diffuse light. The gather is noisy,
/// the noise is a function of the pixel alone, and one frame of TRAA leaves it
/// in, so the picture is dithered as three's is.
#[test]
fn webgpu_vxgi() {
    let name = "webgpu_vxgi";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_vxgi::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_vxgi::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_vxgi::animate, |app| {
        app.renderer.device()
    });
}

/// An MLS-MPM fluid of 32768 particles: four compute passes over arrays of
/// structs, and a mesh that reads them in its vertex stage.
///
/// Ignored: three.js r188 itself scores 39897 of 100000 pixels (39.897%)
/// against its own `webgpu_compute_particles_fluid.jpg`, which shows a fluid
/// that has run for a while; three lists the page in its own e2e
/// `exceptionList`. The port scores 39840, and its frame is within 2 of 255 of
/// three's own frame here in every channel of the 400000 pixels. The step is
/// `1e-5` s in this frame, so the simulation is gated by
/// `tests/renderer_compute_particles_fluid.rs` and the shaders by
/// `tests/nodes_compute_particles_fluid_wgsl.rs`. See
/// `docs/webgpu_compute_particles_fluid-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_particles_fluid() {
    let name = "webgpu_compute_particles_fluid";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_particles_fluid::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_particles_fluid::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_compute_particles_fluid::animate,
        |app| app.renderer.device(),
    );
}

/// A pool of water with a hundred ducks on it, before either has moved.
///
/// The page steps every second frame, so the graded frame is the noise the
/// pool was filled with: what it grades is the water's vertex stage reading
/// `HeightA`, its normals, and the ducks' `positionNode` reading an array of
/// structs. `tests/renderer_compute_water.rs` gates the kernels, against
/// three's own numbers for sixty steps, and
/// `tests/nodes_compute_water_wgsl.rs` what they compile to. See
/// `docs/webgpu_compute_water-progress.md`.
#[test]
fn webgpu_compute_water() {
    let name = "webgpu_compute_water";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_water::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_water::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_water::animate, |app| {
        app.renderer.device()
    });
}

/// 8192 birds steered by two compute passes, under fog.
///
/// Ignored: three.js r188 itself scores 477 of 100000 pixels (0.477%) against
/// its own `webgpu_compute_birds.jpg` on this machine, over the 0.1% limit: the
/// edges of birds a pixel or two wide. The port scores the same 477, and its
/// frame is three's own frame here in every one of the 400000 pixels.
/// `deltaTime` is 0 in this frame, so the forces are gated by
/// `tests/renderer_compute_birds.rs` and the shaders by
/// `tests/nodes_compute_birds_wgsl.rs`. See
/// `docs/webgpu_compute_birds-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_birds() {
    let name = "webgpu_compute_birds";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_birds::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_birds::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_birds::animate, |app| {
        app.renderer.device()
    });
}

/// A cloth of springs with a ball swinging through it, simulated by two compute
/// passes and drawn from the buffer they write.
///
/// Ignored: three.js r188 itself scores 99468 of 100000 pixels (99.468%)
/// against its own `webgpu_compute_cloth.jpg` on this machine. The page is on
/// three's own e2e exception list ("Timming issues?"), and its screenshot shows
/// a white cloth draped over the ball. The harness's clock stands at 0, so no
/// kernel has run in this frame and the sheet is flat. The port's frame is
/// compared with three's own frame here in
/// `docs/webgpu_compute_cloth-progress.md`, the shaders in
/// `tests/nodes_compute_cloth_wgsl.rs` and the vertices after 240 steps in
/// `tests/renderer_compute_cloth.rs`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_compute_cloth() {
    let name = "webgpu_compute_cloth";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_cloth::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_cloth::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_cloth::animate, |app| {
        app.renderer.device()
    });
}

/// Particles spawned where the pointer is, each joined to its two nearest by
/// quads a compute pass lays, under bloom.
///
/// Ignored: three.js r188 itself scores 25246 of 100000 pixels (25.246%)
/// against its own `webgpu_tsl_vfx_linkedparticles.jpg` on this machine. The
/// page is on three's own e2e exception list ("Black screen"), and its
/// screenshot shows a trail of linked particles. The harness's clock stands at
/// 0, where no particle has a link or a colour yet. The port's frame is
/// compared with three's own frame here in
/// `docs/webgpu_tsl_vfx_linkedparticles-progress.md`, the shaders in
/// `tests/nodes_linked_particles_wgsl.rs` and the particles after 60 frames in
/// `tests/renderer_linked_particles.rs`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_tsl_vfx_linkedparticles() {
    let name = "webgpu_tsl_vfx_linkedparticles";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_vfx_linkedparticles::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_vfx_linkedparticles::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_tsl_vfx_linkedparticles::animate,
        |app| app.renderer.device(),
    );
}

/// A head of springs, moved by the material's `geometryNode` and drawn from
/// the storage buffer it writes.
///
/// There is no pointer in this frame, so the springs are at rest: the frame
/// says that the kernels ran before the draw and that the draw read their
/// buffer, and `tests/renderer_compute_geometry.rs` says what a pinch does. See
/// `docs/webgpu_compute_geometry-progress.md`.
#[test]
fn webgpu_compute_geometry() {
    let name = "webgpu_compute_geometry";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_geometry::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_geometry::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_compute_geometry::animate, |app| {
        app.renderer.device()
    });
}

/// Thirty Michelles drawn from one `SkinnedMesh` with an `instanceMatrix`:
/// one skeleton poses them all and the instance places each, under two point
/// lights, blurred by a `gaussianBlur()` whose direction is the pass's own
/// linear depth. The clip is at its first keyframe and `oscSine( 0 )` is zero,
/// so the `range()` colours are generated but weighted out of the frame;
/// `skinned_instances_match_three` in `tests/nodes_display_wgsl.rs` covers
/// them.
#[test]
fn webgpu_skinning_instancing() {
    let name = "webgpu_skinning_instancing";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_skinning_instancing::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_skinning_instancing::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_skinning_instancing::animate, |app| {
        app.renderer.device()
    });
}

/// Thirty Michelles, each at its own time of the clip and with its own build,
/// skinned by one compute kernel from per-instance bone matrices and drawn by
/// an ordinary `Mesh` with a `count`, whose shadows fall on a `ShadowMaterial`.
///
/// Not graded: three.js itself scores 0.140% (140 pixels) against its own
/// `webgpu_skinning_instancing_individual.jpg` on this machine, over the 0.1%
/// limit, and the port's frame is pixel-identical to three's
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, 0 differing pixels), so it
/// scores the same 140. See
/// `docs/webgpu_skinning_instancing_individual-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_skinning_instancing_individual() {
    let name = "webgpu_skinning_instancing_individual";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_skinning_instancing_individual::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_skinning_instancing_individual::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_skinning_instancing_individual::animate,
        |app| app.renderer.device(),
    );
}

/// 1024 horses, one `InstancedMesh`, each at its own time of one morph clip
/// through its row of `morphTexture`, under a `SunLight` whose two shadow
/// cascades follow the camera.
///
/// Not graded: three.js itself scores 1.891% (1891 pixels) against its own
/// `webgpu_instancing_morph.jpg` on this machine, over the 0.1%
/// limit, and the port's frame is pixel-identical to three's
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, 0 differing pixels), so it
/// scores the same 1891.
/// See `docs/webgpu_instancing_morph-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_instancing_morph() {
    let name = "webgpu_instancing_morph";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instancing_morph::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instancing_morph::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_instancing_morph::animate, |app| {
        app.renderer.device()
    });
}

/// The rung whose pixels prove the least.
///
/// Three's own frame is black apart from the particle cloud, which at 400x250
/// — the size `image.js` downscales to — is a couple of lit pixels near the
/// centre. Everything the compute stage does is upstream of a frame that
/// Three's comparator would pass at 0.0% if the particles never moved. So this
/// test is here because the brief requires every rung to be graded, and the
/// rung's real gates are `tests/nodes_compute_wgsl.rs` (what the kernels
/// compile to) and `tests/renderer_compute_points.rs` (what they wrote). See
/// docs/rung12-progress.md.
#[test]
fn webgpu_compute_points() {
    let name = "webgpu_compute_points";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_compute_points::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_compute_points::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // Not a pixel assertion — a liveness one, and the only thing this frame
    // can honestly say. The compute stage put 300 000 particles somewhere;
    // if the frame is entirely black, nothing was drawn at all, and the
    // comparison above would still have passed.
    let lit = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 0)
        .count();
    assert!(lit > 0, "{name}: the frame is completely black");
    println!("{name}: {lit} lit pixels at {width}x{height}");

    steady_frame(name, &mut app, webgpu_compute_points::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_tsl_galaxy() {
    let name = "webgpu_tsl_galaxy";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_galaxy::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_galaxy::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_galaxy::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_tsl_vfx_flames() {
    let name = "webgpu_tsl_vfx_flames";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_vfx_flames::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_vfx_flames::animate(&mut app);
    println!("{name}: info {:?}", app.renderer.info());

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_vfx_flames::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_tsl_raging_sea() {
    let name = "webgpu_tsl_raging_sea";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_raging_sea::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_raging_sea::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_tsl_raging_sea::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_tsl_procedural_terrain() {
    let name = "webgpu_tsl_procedural_terrain";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_procedural_terrain::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_procedural_terrain::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(
        name,
        &mut app,
        webgpu_tsl_procedural_terrain::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_tsl_wood() {
    let name = "webgpu_tsl_wood";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_wood::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_wood::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    // The draw calls and triangles the README's graded table records.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    steady_frame(name, &mut app, webgpu_tsl_wood::animate, |app| {
        app.renderer.device()
    });
}

/// Two twisted cylinders and a floor of scrolled Perlin noise, through bloom.
///
/// Ignored: three.js itself scores 103 of 100000 pixels against its own
/// `webgpu_tsl_vfx_tornado.jpg` on this machine, over the 0.1% limit, and the
/// port scores the same 103. Against three's own frame here
/// (`tools/dump-webgpu.mjs`' `actual_full.png`, 800x500) the port differs in
/// 0 pixels. `tests/nodes_tornado_wgsl.rs` gates its WGSL. See
/// `docs/webgpu_tsl_vfx_tornado-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_tsl_vfx_tornado() {
    let name = "webgpu_tsl_vfx_tornado";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_vfx_tornado::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_vfx_tornado::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_tsl_vfx_tornado::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_tsl_interoperability() {
    let name = "webgpu_tsl_interoperability";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_interoperability::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_interoperability::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    // `outputColorSpace = LinearSRGBColorSpace` is the working space, so
    // `needsFrameBufferTarget` is false: two programs and two pipelines, the
    // two quads, and no colour-transform pass behind them.
    let info = app.renderer.info();
    println!("{name}: info {info:?}");
    assert_eq!(
        (
            info.render.calls,
            info.build.pipelines_built,
            info.memory.programs
        ),
        (2, 2, 2),
        "a linear output space draws the scene straight into the canvas"
    );

    steady_frame(
        name,
        &mut app,
        webgpu_tsl_interoperability::animate,
        |app| app.renderer.device(),
    );
}

#[test]
fn webgpu_mesh_batch() {
    let name = "webgpu_mesh_batch";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_mesh_batch::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_mesh_batch::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_mesh_batch::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_shadowmap() {
    let name = "webgpu_shadowmap";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadowmap::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_shadowmap_vsm() {
    let name = "webgpu_shadowmap_vsm";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap_vsm::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap_vsm::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_shadowmap_vsm::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_shadowmap_pointlight() {
    let name = "webgpu_shadowmap_pointlight";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_shadowmap_pointlight::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_shadowmap_pointlight::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_shadowmap_pointlight::animate,
        |app| app.renderer.device(),
    );
}

/// Two furnished rooms with a doorway between them, each with a
/// `LightProbeGrid` of its own, the two baked in turns so that each bounce
/// sees the other room.
#[test]
fn webgpu_lightprobes_complex() {
    let name = "webgpu_lightprobes_complex";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lightprobes_complex::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lightprobes_complex::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lightprobes_complex::animate, |app| {
        app.renderer.device()
    });
}

/// A Cornell box whose indirect light is a `LightProbeGrid` of 6×6×6 probes,
/// baked three bounces deep before the first frame.
#[test]
fn webgpu_lightprobes() {
    let name = "webgpu_lightprobes";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lightprobes::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lightprobes::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lightprobes::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_lights_spotlight`: `SpotLight.map` under a PCF shadow, and Lucy.
/// See `docs/webgpu_lights_spotlight-progress.md`.
#[test]
fn webgpu_lights_spotlight() {
    let name = "webgpu_lights_spotlight";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_spotlight::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_spotlight::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_spotlight::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_lights_projector`: `ProjectorLight` with a `colorNode`, over Lucy.
/// See `docs/webgpu_lights_projector-progress.md`.
#[test]
fn webgpu_lights_projector() {
    let name = "webgpu_lights_projector";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_projector::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_projector::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_projector::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_lights_pointlights`: two point lights pushing a head's triangles out.
///
/// Ignored: three.js itself scores 208 of 100000 pixels (0.208%) against its
/// own `webgpu_lights_pointlights.jpg` on this machine, over the 0.1% limit.
/// The port scores the same 208, and its frame is byte for byte three's own
/// frame here. `tests/nodes_lights_pointlights_wgsl.rs` gates the
/// displacement. See `docs/webgpu_lights_pointlights-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_lights_pointlights() {
    let name = "webgpu_lights_pointlights";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_pointlights::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_pointlights::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_pointlights::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_lights_physical() {
    let name = "webgpu_lights_physical";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_lights_physical::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_lights_physical::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_lights_physical::animate, |app| {
        app.renderer.device()
    });
}

/// `backdropNode` over `viewportSharedTexture()`: eight transparent spheres
/// around a skinned Michelle, each filtering the frame drawn before it. Every
/// sphere's `viewportSharedTexture()` is its own node, so the renderer copies
/// the colour attachment before each of them (#169).
#[test]
fn webgpu_backdrop() {
    let name = "webgpu_backdrop";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_backdrop::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_backdrop::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_backdrop::animate, |app| {
        app.renderer.device()
    });
}

/// `hashBlur( viewportSharedTexture() )` on a transparent double-sided box,
/// cut into a checkerboard that reads `modelScale`. After the graded frame it
/// walks the page's `material` option and its `box scale x` slider.
#[test]
fn webgpu_backdrop_area() {
    use webgpu_backdrop_area::{animate, set_effect, Effect};

    let name = "webgpu_backdrop_area";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_backdrop_area::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, animate, |app| app.renderer.device());

    // The page's `material` option, with the clock still pinned.
    let mut modes = vec![pixels];
    for effect in [Effect::Blurred, Effect::Depth, Effect::Pixel] {
        set_effect(&mut app, effect);
        animate(&mut app);
        let (width, height, frame) = app.renderer.read_canvas_pixels().unwrap();
        let path = out.join(format!("{effect:?}.png"));
        three_rs::testing::write_png(path.to_str().unwrap(), width, height, &frame);
        assert!(!modes.contains(&frame), "{effect:?} draws another mode");
        modes.push(frame);
    }
    set_effect(&mut app, Effect::Checker);
    app.volume.borrow_mut().scale.x = 0.5;
    animate(&mut app);
    assert!(app.renderer.read_canvas_pixels().unwrap().2 != modes[0]);
    app.volume.borrow_mut().scale.x = 1.0;
    animate(&mut app);
    assert!(app.renderer.read_canvas_pixels().unwrap().2 == modes[0]);
}

/// Michelle on a pillar in water that refracts the frame and the depth behind
/// it, under a depth blur. After the graded frame it hides the water, then
/// moves the clock and the page's `floor position` slider.
#[test]
fn webgpu_backdrop_water() {
    use webgpu_backdrop_water::animate;

    let name = "webgpu_backdrop_water";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_backdrop_water::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    // `BackSide` negates the sky's `normalWorld`, so green falls towards the
    // horizon (137 to 134 in three's frame). Un-negated it rises, which the
    // page limit does not catch.
    let green = |y: usize| pixels[(y * 800 + 100) * 4 + 1];
    assert!(green(0) > green(96), "the sky's gradient is upside down");

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, animate, |app| app.renderer.device());

    app.controls.auto_rotate = false;
    animate(&mut app);
    let wet = app.renderer.read_canvas_pixels().unwrap().2;
    app.water.borrow_mut().visible = false;
    animate(&mut app);
    let dry = app.renderer.read_canvas_pixels().unwrap().2;
    assert!(wet != dry, "the water draws something");
    app.water.borrow_mut().visible = true;

    app.floor_position = -0.6;
    three_rs::testing::pin_time(Some(500.0));
    animate(&mut app);
    three_rs::testing::pin_time(Some(0.0));
    let ice = app.objects.borrow().children[0].clone();
    assert!((ice.borrow().position.y - 16.5_f64.sin() * 0.3).abs() < 1e-9);
    assert!((app.model.borrow().position.y + 0.6).abs() < 1e-9);
    assert!((app.floor.borrow().position.y + 5.6).abs() < 1e-9);
    assert!((app.mixer.time - 0.5).abs() < 1e-9);
    assert!(app.renderer.read_canvas_pixels().unwrap().2 != wet);
}

#[test]
fn webgpu_skinning() {
    let name = "webgpu_skinning";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_skinning::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_skinning::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_skinning::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_skinning_points() {
    let name = "webgpu_skinning_points";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_skinning_points::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_skinning_points::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_skinning_points::animate, |app| {
        app.renderer.device()
    });
}

#[test]
fn webgpu_instance_points() {
    let name = "webgpu_instance_points";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_instance_points::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_instance_points::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(name, &mut app, webgpu_instance_points::animate, |app| {
        app.renderer.device()
    });
}

/// A point light's cube shadow map ray-marched at half resolution
/// (`GodraysNode`), blurred edge-aware (`BilateralBlurNode`) and blended over
/// the beauty pass (`depthAwareBlend`). The graded frame is the first, so the
/// whole chain has to size its targets on it: the blur and the march each
/// run their input's update first.
#[test]
fn webgpu_postprocessing_godrays() {
    let name = "webgpu_postprocessing_godrays";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_godrays::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_godrays::animate(&mut app);

    // `Math.round( 0.5 * 800 )` x `Math.round( 0.5 * 500 )`: the march is
    // drawn at half the drawing buffer, and the blur at the march's size.
    assert_eq!(app.godrays_pass.texture().size(), (400, 250));
    assert_eq!(app.blur_pass.texture().size(), (400, 250));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_godrays::animate,
        |app| app.renderer.device(),
    );
}

/// An MRT scene pass whose emissive attachment is bloomed, mirrored into
/// ghosts (`LensflareNode`) at a quarter of the drawing buffer and
/// Gaussian-blurred, then summed with the colour and the bloom under ACES.
#[test]
fn webgpu_postprocessing_lensflare() {
    let name = "webgpu_postprocessing_lensflare";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_postprocessing_lensflare::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_postprocessing_lensflare::animate(&mut app);

    // `Math.round( 800 / 4 )` x `Math.round( 500 / 4 )`, and the blur reads
    // the flare's full-size `rtt()`.
    assert_eq!(app.flare_pass.texture().size(), (200, 125));
    assert_eq!(app.blur_pass.texture().size(), (800, 500));

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());
    let info = app.renderer.info();
    println!("{name}: info {info:?}");

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );
    steady_frame(
        name,
        &mut app,
        webgpu_postprocessing_lensflare::animate,
        |app| app.renderer.device(),
    );
}

/// Not graded: three.js itself scores 0.818% (818 pixels) against its own
/// `webgpu_storage_buffer.jpg` on this machine, over the 0.1% limit, and lists
/// the page in `test/e2e/puppeteer.js`' exceptions. See
/// `docs/webgpu_storage_buffer-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_storage_buffer() {
    let name = "webgpu_storage_buffer";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_storage_buffer::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_storage_buffer::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_storage_buffer::animate, |app| {
        app.renderer.device()
    });
}

/// `webgpu_textures_2d-array`: one slice of a `DataArrayTexture`, a head scan
/// of 109 `RedFormat` layers read with `textureLoad`. The layer is
/// `( oscTriangle( time * 0.5 ) + 1 ) / 2 * 109`, 109 at time 0, which the
/// driver clamps to the last. Three's own frame differs in 0 pixels, and so
/// does this.
#[test]
fn webgpu_textures_2d_array() {
    let name = "webgpu_textures_2d-array";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_textures_2d_array::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_textures_2d_array::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_textures_2d_array::animate, |app| {
        app.renderer.device()
    });
}

/// A scan as an array texture and a volume, and the two render targets a quad
/// copies it into, one slice every 50 ms.
///
/// The pinned clock would leave one slice in the targets. `setInterval()` is
/// not pinned in three's harness: its screenshot here, and its reference, both
/// hold 53, so the interval is fired that often before the frame.
///
/// Ignored: three itself fails `webgpu_rendertarget_2d-array_3d.jpg` on this
/// machine by 739 pixels, all in the four HTML captions, whose font is not the
/// reference machine's, and lists the page as an exception. The port does not
/// draw the captions and scores 1629. Outside their boxes it is identical to
/// three's own frame. See `docs/webgpu_rendertarget_2d-array_3d-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_rendertarget_2d_array_3d() {
    let name = "webgpu_rendertarget_2d-array_3d";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_rendertarget_2d_array_3d::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    for _ in 1..53 {
        webgpu_rendertarget_2d_array_3d::write_slice(&mut app);
    }
    webgpu_rendertarget_2d_array_3d::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_rendertarget_2d_array_3d::animate,
        |app| app.renderer.device(),
    );
}

/// A dithered sphere, averaged over the frames and blurred over the pixels.
///
/// Ignored: three itself fails `webgpu_tsl_noise_smoothing.jpg` by 30358
/// pixels, and so does the port, by 29974. The JPEG shows the average of many
/// frames and the harness draws the first. That frame is identical to three's
/// own but for the two HTML captions, which the port does not draw. See
/// `docs/webgpu_tsl_noise_smoothing-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_tsl_noise_smoothing() {
    let name = "webgpu_tsl_noise_smoothing";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_noise_smoothing::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_noise_smoothing::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_tsl_noise_smoothing::animate, |app| {
        app.renderer.device()
    });
}

/// Walls dithered away between the camera and a character, with their shadows
/// kept whole (`maskShadowNode`). The Bayer matrix is still loading on the
/// graded frame, so what is inside the cone is cut in full.
#[test]
fn webgpu_tsl_occlusion_dither() {
    let name = "webgpu_tsl_occlusion_dither";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_tsl_occlusion_dither::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_tsl_occlusion_dither::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_tsl_occlusion_dither::animate,
        |app| app.renderer.device(),
    );
}

/// Twenty-one spheres, each a noise of MaterialX's, the last a checkerboard on
/// hexagonal tiles.
///
/// Ignored: three itself fails `webgpu_materialx_noise.jpg` by 154 pixels
/// (0.154%), and so does the port, by the same 154. The two frames are
/// identical. See `docs/webgpu_materialx_noise-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_materialx_noise() {
    let name = "webgpu_materialx_noise";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_materialx_noise::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_materialx_noise::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_materialx_noise::animate, |app| {
        app.renderer.device()
    });
}

/// The same hundred squares without and with multisampling, their uvs ending on
/// the edge of an atlas tile.
///
/// Ignored: three itself fails `webgpu_centroid_sampling.jpg` on this machine
/// by 637 pixels: 578 in the two HTML captions, whose font is not the reference
/// machine's, and 59 on the outlines of the multisampled squares. The port does
/// not draw the captions and scores 571. Below them it is identical to three's
/// own frame. See
/// `docs/webgpu_centroid_sampling-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_centroid_sampling() {
    let name = "webgpu_centroid_sampling";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_centroid_sampling::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_centroid_sampling::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(name, &mut app, webgpu_centroid_sampling::animate, |app| {
        app.renderer.device()
    });
}

/// A micrometre to a thousand light years in one scene, without and with a
/// logarithmic depth buffer.
///
/// Ignored: three itself fails `webgpu_camera_logarithmicdepthbuffer.jpg` on
/// this machine by 1085 pixels. The port scores 1919, 834 of them the HTML
/// captions. See `docs/webgpu_camera_logarithmicdepthbuffer-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_camera_logarithmicdepthbuffer() {
    let name = "webgpu_camera_logarithmicdepthbuffer";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_camera_logarithmicdepthbuffer::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_camera_logarithmicdepthbuffer::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_camera_logarithmicdepthbuffer::animate,
        |app| app.renderer.device(),
    );
}

/// Surfaces a fraction of a unit apart, up to 3200 units away, in the usual, a
/// logarithmic and a reversed depth buffer.
///
/// Ignored: three itself fails `webgpu_reversed_depth_buffer.jpg` on this
/// machine by 1329 pixels. The port scores 2590. It differs from three's own
/// frame here only in the captions, which are HTML. See
/// `docs/webgpu_reversed_depth_buffer-progress.md`.
#[test]
#[ignore = "three.js itself fails its own reference for this page on this machine"]
fn webgpu_reversed_depth_buffer() {
    let name = "webgpu_reversed_depth_buffer";
    let out = out_dir(name);
    let _gpu = gpu();

    let mut app = webgpu_reversed_depth_buffer::init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    webgpu_reversed_depth_buffer::animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (800, 500));

    let actual = out.join("actual.png");
    three_rs::testing::write_png(actual.to_str().unwrap(), width, height, &pixels);

    let result = compare(name, &actual, &out);

    println!(
        "{name}: {:.1}% different ({} of {} pixels, {}x{}), limit {}%",
        result.different_pixels,
        result.num_different_pixels,
        result.width * result.height,
        result.width,
        result.height,
        result.max_different_pixels
    );
    println!("images: {}", out.display());

    assert!(
        result.pass,
        "diff wrong in {:.1}% of pixels ({} pixels); see {}",
        result.different_pixels,
        result.num_different_pixels,
        out.display()
    );

    steady_frame(
        name,
        &mut app,
        webgpu_reversed_depth_buffer::animate,
        |app| app.renderer.device(),
    );
}

/// Issue #56's "done when", as issue #67's counts: a steady frame builds and
/// uploads *nothing*. Every graded rung is rendered three times; the first
/// frame builds its programs and uploads its geometries and textures, and by
/// the second nothing in the scene is new to the renderer — the same
/// steady-frame behaviour `WebGPURenderer` has, where `RenderObjects.get()`
/// finds every render object's cache key unchanged and
/// `NodeManager.getForRender()` never reaches the builder.
///
/// Frames two and three are held to `BuildCounts::default()` — every field at
/// exactly zero, an equality rather than a ceiling, which is the whole reason
/// the count ladder exists beside the time one: the counts are deterministic
/// where a time is not, and a re-upload of a live geometry that a generous
/// time ceiling would never notice is one number here.
///
/// A rung's frame is not always one `render()`: rtt and the depth texture
/// render into a target and then draw a full-screen quad, and postprocessing
/// masking is three `PassNode`s and a `RenderPipeline`. `testing::strip` turns
/// `info.auto_reset` off and resets once per *frame*, the way three.js'
/// postprocessing does, so the counts below are the whole frame's — and it
/// keeps each frame's pixels too, so `target/e2e/<rung>/steady-strip.png` is
/// the three frames side by side with their counts under them (issue #68).
#[test]
fn steady_frame_builds_nothing() {
    let _gpu = gpu();

    /// One rung's frame. Every `rung!` below expands inside this function
    /// rather than inline, so a page's `App`, its strip and its closures die
    /// when the rung returns. Expanded inline, the 100-odd rungs were
    /// siblings in one frame, and a debug build gives each sibling its own
    /// stack slot: the frame was the sum of every page (about 1.4 MB of
    /// `App`s alone, each 10 to 22 KB, before the strips), which overflowed
    /// the 2 MB test thread in its prologue (issue #344). Release overlapped
    /// the slots and never saw it. `#[inline(never)]` keeps the frame real in
    /// every profile.
    #[inline(never)]
    fn rung<R>(body: impl FnOnce() -> R) -> R {
        body()
    }

    macro_rules! rung {
        ($module:ident) => {
            rung!($module, 0)
        };
        ($module:ident, $textures:expr) => {
            rung!($module, $textures, 1)
        };
        // `$steady_from`: the first frame index held to zero. 1 for every
        // rung but one; see `webgpu_postprocessing_difference` below.
        ($module:ident, $textures:expr, $steady_from:expr) => {{
            rung!($module, $textures, $steady_from, $module::init())
        }};
        // `$init`: the app, for a page whose `init()` is `async` and has to
        // be blocked on with `pollster::block_on( $module::init() )`.
        ($module:ident, $textures:expr, $steady_from:expr, $init:expr) => {
            rung!($module, $textures, $steady_from, $init, ["", ""])
        };
        // `$after`: one empty label per frame after the first, for a page
        // whose first steady frame is later than the third.
        ($module:ident, $textures:expr, $steady_from:expr, $init:expr, [$($after:literal),*]) => {
            rung(|| {
                let mut app = $init;

                // `[ "", "" ]`: nothing is done to the scene between the three
                // frames, which is what makes frames two and three steady.
                let strip = three_rs::testing::strip(
                    &mut app,
                    |app| &mut app.renderer,
                    &mut |app: &mut $module::App| $module::animate(app),
                    &mut [$(($after, &mut |_: &mut $module::App| {})),*],
                )
                .unwrap();

                for (index, frame) in strip.frames.iter().enumerate() {
                    println!(
                        "{}: frame {} — {}",
                        stringify!($module),
                        index + 1,
                        frame.info
                    );
                }

                assert!(
                    strip.frames[0].info.build.total() > 0,
                    "{}: the first frame built nothing, so the counters are not wired",
                    stringify!($module)
                );
                assert!(
                    strip.frames[2].info.render.calls > 0,
                    "{}: the third frame drew nothing, so it is not a frame",
                    stringify!($module)
                );
                strip.assert_steady_uploading($steady_from.., $textures);

                let png = out_dir(stringify!($module)).join("steady-strip.png");
                strip.write_png(png.to_str().expect("three-rs: the strip path is UTF-8"));
                println!("{}: strip {}", stringify!($module), png.display());
            })
        };
    }

    rung!(webgpu_sandbox);
    rung!(webgpu_parallax_uv);
    rung!(webgpu_tonemapping);
    rung!(webgpu_depth_texture);
    rung!(webgpu_instance_mesh);
    rung!(webgpu_instance_path);
    rung!(webgpu_textures_anisotropy);
    rung!(webgpu_modifier_curve);
    rung!(webgpu_instance_uniform);
    rung!(webgpu_materials);
    rung!(webgpu_materials_basic);
    rung!(webgpu_materials_node_instance);
    rung!(webgpu_materials_envmaps);
    rung!(webgpu_materials_cubemap_mipmaps);
    rung!(webgpu_rtt);
    rung!(webgpu_postprocessing_masking);
    // A two-frame cycle: `PassNode.toggleTexture()` swaps the current and
    // previous textures' GPU allocations before every render, so frame two
    // is the first to see each texture handle over its *other* allocation,
    // and makes the one view per handle and the one bind group that pairing
    // needs (issue #137). Frame three is back on frame one's pairing and
    // must create nothing; so must every frame after.
    rung!(webgpu_postprocessing_difference, 0, 2);
    rung!(webgpu_postprocessing_direct);
    rung!(webgpu_postprocessing_radial_blur);
    rung!(webgpu_postprocessing_ssaa);
    rung!(webgpu_postprocessing_ca);
    rung!(webgpu_postprocessing_bloom_selective);
    rung!(webgpu_postprocessing_anamorphic);
    rung!(webgpu_postprocessing_bloom);
    // The cube background and the PMREM environment are both built in
    // `init()`, before the first frame, so the steady frames build nothing for
    // them either.
    rung!(webgpu_postprocessing_bloom_emissive);
    // The velocity history is per object and per camera, filled on the first
    // frame; the steady frames roll it over and build nothing. The skeleton's
    // `boneTexture` and `previousBoneTexture` are marked `needsUpdate` on every
    // object update, moving or not: three.js r188 writes the same two 20×20
    // textures on every frame of this page.
    rung!(webgpu_postprocessing_motion_blur, 2);
    // The TRAA's `Reprojection` and its history and resolve swap, settling as
    // `webgpu_upscaling_taau`'s below do: frame two makes the views and bind
    // groups of the swapped targets and the resized previous depth, and frame
    // three the one bind group that pairs the first history with that depth.
    // three.js creates bind groups on its frames two and three as well, and
    // nothing on its fourth.
    rung!(
        webgpu_postprocessing_sss,
        0,
        3,
        webgpu_postprocessing_sss::init(),
        ["", "", ""]
    );
    // One `boneTexture` a skeleton. three.js writes one a frame here, since
    // `gltf.scene.clone()` keeps the skeleton of its source; the port loads
    // the model twice instead (#300), so it has two.
    rung!(webgpu_portal, 2);
    // The PMREM is built in `init()`; the steady frames are the scene pass,
    // the box-blurred mix and the FXAA quad. The one upload is the model's
    // `boneTexture`, as in three.js.
    rung!(webgpu_postprocessing_dof_basic, 1);
    // The node's six targets are sized on the first frame; the steady frames
    // are the scene pass, its nine quads and the output blit.
    rung!(webgpu_postprocessing_dof);
    // SMAA's three targets are sized on the first frame and its lookup
    // textures uploaded once; the boxes only turn.
    rung!(webgpu_postprocessing_smaa);
    // The pixelation pass's target is sized on the first frame; the crystal's
    // bob, spin and emissive pulse are transforms and a uniform.
    rung!(webgpu_postprocessing_pixel);
    rung!(webgpu_lights_phong);
    rung!(webgpu_lights_selective);
    rung!(webgpu_lights_rectarealight);
    rung!(webgpu_lights_ies_spotlight);
    rung!(webgpu_morphtargets);
    rung!(webgpu_morphtargets_face);
    // The video stands on one frame under the pinned clock, and a frame already
    // in the texture is not uploaded again.
    rung!(webgpu_materials_video);
    // A decoded frame per rendered one, each uploaded once.
    rung!(webgpu_video_frame, 1);
    rung!(webgpu_video_panorama);
    rung!(webgpu_unwrap);
    // The bake is steady from its fifth frame: the fourth packs the first pass
    // into the grid, and the fifth is the first to trace against those probes.
    rung!(
        webgpu_baking_lightprobes,
        0,
        4,
        webgpu_baking_lightprobes::init(),
        ["", "", "", "", "", "", "", ""]
    );
    rung!(webgpu_lightprobes);
    rung!(webgpu_lightprobes_complex);
    rung!(webgpu_compute_particles);
    rung!(webgpu_tsl_compute_attractors_particles);
    rung!(webgpu_compute_particles_rain);
    rung!(webgpu_compute_particles_snow);
    rung!(webgpu_tsl_galaxy);
    rung!(webgpu_tsl_interoperability);
    rung!(webgpu_tsl_vfx_flames);
    rung!(webgpu_tsl_raging_sea);
    rung!(webgpu_tsl_procedural_terrain);
    rung!(webgpu_tsl_wood);
    rung!(webgpu_tsl_vfx_tornado);
    rung!(webgpu_shadowmap);
    rung!(webgpu_shadowmap_vsm);
    rung!(webgpu_shadowmap_pointlight);
    rung!(webgpu_lights_spotlight);
    rung!(webgpu_lights_pointlights);
    rung!(webgpu_lights_projector);
    rung!(webgpu_lights_physical);
    // The PMREM is built once, before the first frame; `update` is idempotent,
    // so the steady frames neither render nor upload anything for it.
    rung!(webgpu_pmrem_cubemap);
    rung!(webgpu_pmrem_test);
    // `fromScene` builds the PMREM in `init()`, so `update` is a no-op here
    // too and the steady frames are the scene pass and the output blit.
    rung!(webgpu_furnace_test);
    rung!(webgpu_pmrem_scene);
    // `Skeleton.update()` marks the `boneTexture` dirty every frame; three.js
    // writes the one texture a frame on both pages too.
    rung!(webgpu_skinning, 1);
    rung!(webgpu_skinning_points, 1);
    // `Skeleton.update()` sets `boneTexture.needsUpdate` every frame, moved or
    // not; three.js uploads the same one.
    rung!(webgpu_skinning_instancing, 1);
    rung!(webgpu_skinning_instancing_individual);
    rung!(webgpu_instancing_morph);
    rung!(webgpu_lights_sunlight);
    rung!(webgpu_lights_dynamic);
    rung!(webgpu_instance_points);
    // The batch rewrites its indirect texture every `onBeforeRender()` and its
    // matrices texture every `animateMeshes()`; three.js uploads the same two.
    rung!(webgpu_mesh_batch, 2);
    rung!(webgpu_compute_birds);
    rung!(webgpu_compute_cloth);
    rung!(webgpu_tsl_vfx_linkedparticles);
    rung!(webgpu_compute_particles_fluid);
    // The page steps every other frame, by two kernels in turn: frame two is
    // the first to run one, and frame four the other.
    rung!(
        webgpu_compute_water,
        0,
        4,
        webgpu_compute_water::init(),
        ["", "", "", "", ""]
    );
    rung!(webgpu_compute_geometry);
    rung!(webgpu_compute_points);
    rung!(webgpu_lines_fat);
    rung!(webgpu_lines_fat_raycasting);
    rung!(webgpu_lines_fat_wireframe);
    rung!(webgpu_loader_gltf);
    // Static meshes: from the second frame on, only the render group's
    // uniforms are written.
    rung!(webgpu_performance);
    // One render bundle, recorded on the first frame.
    rung!(webgpu_performance_renderbundle);
    // Every mesh turns with the group: the uniforms, and nothing else.
    rung!(webgpu_geometry_loft);
    rung!(webgpu_loader_gltf_sheen);
    rung!(webgpu_mrt);
    rung!(webgpu_custom_fog_background);
    rung!(webgpu_deferred);
    rung!(webgpu_loader_gltf_anisotropy);
    rung!(webgpu_loader_gltf_transmission);
    rung!(webgpu_materials_texture_manualmipmap);
    rung!(webgpu_postprocessing_transition);
    rung!(webgpu_postprocessing_sobel);
    rung!(webgpu_postprocessing);
    rung!(webgpu_postprocessing_fxaa);
    rung!(webgpu_procedural_texture);
    // `webgpu_camera` is not here: its `render()` calls
    // `cameraPerspectiveHelper.update()` every frame, which sets the helper's
    // `position.needsUpdate` and so re-uploads that buffer on every frame,
    // exactly as three.js does. A steady frame there writes one buffer.
    rung!(webgpu_layers);
    rung!(webgpu_multisampled_renderbuffers);
    rung!(webgpu_materials_arrays);
    rung!(webgpu_materials_alphahash);
    rung!(webgpu_textures_partialupdate);
    rung!(webgpu_cubemap_mix);
    // Both PMREMs are built on the first frame.
    rung!(webgpu_cubemap_adjustments);
    // Six captures and a PMREM every frame, into the same targets.
    rung!(webgpu_cubemap_dynamic);
    rung!(webgpu_materials_envmaps_groundprojected);
    rung!(webgpu_loader_gltf_diffuse_roughness);
    rung!(webgpu_equirectangular);
    rung!(webgpu_loader_gltf_compressed);
    rung!(webgpu_texturegrad);
    rung!(webgpu_texturegather);
    rung!(webgpu_occlusion);
    rung!(webgpu_materials_toon);
    rung!(webgpu_materials_sss);
    rung!(webgpu_materials_lightmap);
    rung!(webgpu_materials_displacementmap);
    rung!(webgpu_materials_matcap);
    rung!(webgpu_instance_sprites);
    rung!(webgpu_sprites);
    rung!(webgpu_clearcoat);
    rung!(webgpu_lights_custom);
    rung!(webgpu_camera_array);
    rung!(webgpu_particles);
    rung!(webgpu_struct_drawindirect);
    rung!(webgpu_volume_perlin);
    rung!(webgpu_volume_cloud);
    rung!(webgpu_volume_fire);
    rung!(webgpu_volume_aurora);
    rung!(webgpu_caustics);
    // `bayer16`'s image arrives after the frame that first draws with it, as
    // three's decoded PNG does, so frame two uploads one texture.
    rung!(webgpu_volume_lighting, 0, 2);
    // The same `bayer16`.
    rung!(webgpu_volume_lighting_rectarea, 0, 2);
    // TRAA's history and resolve swap and its previous depth is resized, as in
    // `webgpu_postprocessing_sss`: views and bind groups on frame two, one
    // bind group on frame three, nothing after.
    rung!(
        webgpu_volume_lighting_traa,
        0,
        3,
        webgpu_volume_lighting_traa::init(),
        ["", "", "", ""]
    );
    // `bayer16`'s image arrives in the second frame.
    rung!(webgpu_volume_caustics, 0, 2);
    rung!(webgpu_compute_texture);
    // The two directions alternate, and so does the plane's map: frame two is
    // the first to run the second kernel and to sample `ping`.
    rung!(webgpu_compute_texture_pingpong, 0, 2);
    rung!(webgpu_compute_texture_3d);
    rung!(webgpu_compute_reduce, 0, 1);
    rung!(webgpu_compute_sort_bitonic);
    rung!(webgpu_compute_prefix_sum);
    rung!(webgpu_textures_2d_array_compressed);
    rung!(webgpu_tsl_angular_slicing);
    rung!(webgpu_fog_height);
    rung!(webgpu_shadowmap_opacity);
    // The cascades are refitted and their four maps redrawn every frame; the
    // helper is invisible, so the positions its `update()` marks are never
    // uploaded.
    rung!(webgpu_shadowmap_csm);
    // The helper's displays and camera wireframes join the scene after the
    // first frame, so frame two builds them. The batch of trees writes its
    // indirect texture for the tiles and again for the camera, as in three.
    rung!(webgpu_shadowmap_array, 2, 2);
    rung!(webgpu_shadow_contact);
    rung!(webgpu_materials_retroreflection);
    rung!(webgpu_loader_gltf_dispersion);
    rung!(webgpu_materials_envmaps_bpcem);
    // The same two-frame cycle as `webgpu_postprocessing_difference`'s
    // above: `AfterImageNode`'s `_compRT` / `_oldRT` swap is the port's
    // `toggle_texture()` before every render, so frame two is the first to
    // see each texture handle over its other allocation and makes the views
    // and bind groups that pairing needs. Frame three must create nothing.
    rung!(webgpu_postprocessing_afterimage, 0, 2);
    // The same swap.
    rung!(webgpu_hdr, 0, 2);
    rung!(webgpu_loader_texture_ktx2);
    rung!(webgpu_particles_soft);
    // `skeleton.update()` marks Michelle's bone texture `needsUpdate` every
    // frame; three.js uploads the same one.
    rung!(webgpu_mrt_mask, 1);
    // The `boneTexture`, once a frame as in three.js.
    rung!(webgpu_tsl_halftone, 1);
    rung!(webgpu_sky);
    rung!(webgpu_display_stereo);
    rung!(webgpu_ocean);
    // The mirror's and the framebuffer copy's targets are sized on the first
    // frame; the flow's advance is a uniform.
    rung!(webgpu_water);
    // The volume is voxelized and lit on the first frame only. TRAA's history
    // and resolve swap as TAAU's do (`webgpu_upscaling_taau` below), and its
    // previous depth is resized after the first resolve: three views and two
    // bind groups on frame two, one bind group on frame three, and nothing on
    // frames four and five.
    rung!(webgpu_vxgi, 0, 3, webgpu_vxgi::init(), ["", "", "", ""]);
    rung!(webgpu_tsl_earth);
    rung!(webgpu_mirror);
    rung!(webgpu_reflection);
    // Michelle's bone texture: the mixer moves her every frame and
    // `skeleton.update()` rewrites it, as three.js does. The reflector draws
    // her a second time from the same upload.
    rung!(webgpu_reflection_blurred, 1);
    rung!(webgpu_reflection_roughness);
    rung!(webgpu_refraction);
    rung!(webgpu_postprocessing_retro);
    // The two light maps swap each frame, so the second frame is the first to
    // read the one and draw the other.
    rung!(webgpu_baking_shadowmap, 0, 2);
    // The two-frame cycle of `webgpu_postprocessing_difference` above, on the
    // pre-pass's depth: `reprojectedBeauty()` reads the previous one.
    rung!(webgpu_postprocessing_ssr_mirror, 0, 2);
    rung!(webgpu_postprocessing_fog);
    rung!(webgpu_custom_fog);
    rung!(webgpu_custom_fog_scattering);
    // That cycle and TRAA's, whose previous depth is 1×1 on frame one as
    // `webgpu_upscaling_taau`'s below is, so frame three too makes one bind
    // group. Frames four to eight create nothing.
    rung!(
        webgpu_postprocessing_ssgi,
        0,
        3,
        webgpu_postprocessing_ssgi::init(),
        ["", "", ""]
    );
    rung!(
        webgpu_postprocessing_ssgi_ballpool,
        0,
        3,
        webgpu_postprocessing_ssgi_ballpool::init(),
        ["", "", ""]
    );
    // The denoised chain alternates three pairs: the pre-pass's depth, TRAA's
    // history, and the reprojection's own history for the denoiser's, which
    // is first read on frame two, by the program that frame builds. Frame
    // three binds two pairings neither of the first two had. Frame four must
    // create nothing.
    rung!(
        webgpu_postprocessing_ssr_stochastic,
        0,
        3,
        webgpu_postprocessing_ssr_stochastic::init(),
        ["", "", ""]
    );
    rung!(
        webgpu_postprocessing_ssr_animation,
        0,
        3,
        webgpu_postprocessing_ssr_animation::init(),
        ["", "", ""]
    );
    // Frame one resolves against TAAU's 1×1 previous-depth target, which is
    // then resized to the pass's depth and copied into, as three's
    // `Reprojection.update()` does. The history and the resolve also swap
    // every frame, so frame two is the first to see each of them over its
    // other allocation, and the first to bind the resized depth: it makes
    // their views and the resolve's and the sharpen's bind groups. Frame
    // three is back on frame one's history, now with the resized depth, a
    // pairing that needs one more bind group. Frame four must create nothing.
    // The two uploads are the current and the previous `boneTexture`, which
    // three.js writes every frame too.
    rung!(
        webgpu_upscaling_taau,
        2,
        3,
        webgpu_upscaling_taau::init(),
        ["", "", ""]
    );
    // The `boneTexture` on both pages, once a frame as in three.js.
    rung!(webgpu_upscaling_fsr1, 1);
    rung!(webgpu_backdrop, 1);
    rung!(webgpu_backdrop_area, 1);
    rung!(webgpu_backdrop_water, 1);
    rung!(webgpu_oit);
    rung!(webgpu_multiple_rendertargets);
    rung!(webgpu_multiple_rendertargets_readback);
    // Every target the chain draws into is sized on the first frame; the
    // steady frames resize nothing and build nothing.
    rung!(webgpu_postprocessing_godrays);
    rung!(webgpu_postprocessing_lensflare);
    // The nine tables are parsed in `init()` and only the graded one is ever
    // uploaded, on frame one; `animate()` rewrites the size and intensity
    // uniforms in place and keeps the one `Lut3DNode`.
    rung!(webgpu_postprocessing_3dlut);
    // The table is made, exported and parsed in `init()`; a frame only finds
    // that no parameter has changed.
    rung!(webgpu_color_grading);
    // The flare's three pipelines are built by the frame's first queued draw.
    rung!(webgpu_lensflares);
    // The atlas is baked in the first frame that draws an impostor.
    rung!(webgpu_lod_transition);
    // An empty selection: `OutlineNode.updateBefore()` returns before its
    // first draw every frame, so only the scene pass and the output build.
    rung!(webgpu_postprocessing_outline);
    // The planes are a render-group uniform rewritten per draw and the stencil
    // state is part of the pipeline key, so both pages build everything on
    // frame one and nothing after.
    rung!(webgpu_clipping);
    rung!(webgpu_clipping_stencil);
    // The equirect-to-cube conversion and the PMREM run in `init()`; every
    // frame draws the same five calls, and only frame one builds anything.
    rung!(webgpu_loader_gltf_iridescence);
    // Two transmission copies a frame, at the first back-side and the first
    // front-side draw: both textures exist from frame one.
    rung!(webgpu_materials_transmission);
    rung!(webgpu_textures_2d_array);
    rung!(webgpu_storage_buffer);
    // Two quads and two blurs alternate, one of each per target.
    rung!(webgpu_tsl_noise_smoothing, 0, 2);
    // Xbot walks: `Skeleton.update()` marks its `boneTexture` dirty every
    // frame, and three.js writes the same one.
    rung!(webgpu_tsl_occlusion_dither, 1);
    rung!(webgpu_materialx_noise);
    rung!(webgpu_centroid_sampling);
    rung!(webgpu_camera_logarithmicdepthbuffer);
    rung!(webgpu_reversed_depth_buffer);
    rung!(webgpu_rendertarget_2d_array_3d);
}

// ---------------------------------------------------------------------------
// issue #58: cache identity and eviction
// ---------------------------------------------------------------------------

/// Issue #58 as counts (issue #67): what a scene mutation costs, and what it
/// gives back.
///
/// The cache tests below reach into the renderer's cache lengths, which is the
/// only way to see an entry that was never evicted. `info` says the same thing
/// in the vocabulary a consumer has: swapping one mesh's geometry uploads
/// **exactly one** geometry and builds nothing else, and dropping the mesh
/// takes the resident count back down. A renderer that re-uploaded a live
/// geometry every frame, or that never freed a dead one, moves one of these
/// numbers; neither shows up in a frame time.
///
/// The two steps are issue #68's `[ "replace geometry", "drop geometry" ]`, so
/// the record is a strip: three frames of the cube, each with its counts under
/// it, in `target/e2e/geometry_mutation/strip.png`.
#[test]
fn a_scene_mutation_uploads_exactly_what_changed() {
    use std::rc::Rc;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::{
        box_geometry, BuildCounts, Mesh, ObjectRef, PerspectiveCamera, Renderer,
        RendererParameters, Scene,
    };

    /// The smallest thing `testing::strip` renders: a renderer, a scene, a
    /// camera, and the handle the steps mutate.
    struct App {
        renderer: Renderer,
        scene: Scene,
        camera: PerspectiveCamera,
        mesh: Option<ObjectRef>,
    }

    let _gpu = gpu();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    let camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let mesh = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    let scene = Scene::new();
    scene.add(&mesh);

    let mut app = App {
        renderer,
        scene,
        camera,
        mesh: Some(mesh),
    };

    let strip = three_rs::testing::strip(
        &mut app,
        |app| &mut app.renderer,
        &mut |app: &mut App| app.renderer.render(&app.scene, &mut app.camera),
        &mut [
            // Replace the one geometry, keeping the mesh and its material.
            ("replace geometry", &mut |app: &mut App| {
                app.mesh
                    .as_ref()
                    .expect("three-rs: the mesh is still here")
                    .borrow_mut()
                    .mesh_mut()
                    .expect("three-rs: the mesh is a mesh")
                    .geometry = Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1));
            }),
            // And drop it, which is the only signal the renderer gets.
            ("drop geometry", &mut |app: &mut App| {
                let mesh = app.mesh.take().expect("three-rs: the mesh is still here");
                app.scene.remove(&mesh);
            }),
        ],
    )
    .unwrap();

    for (index, frame) in strip.frames.iter().enumerate() {
        println!(
            "mutation: frame {} ({}) — {}",
            index + 1,
            frame.label,
            frame.info
        );
    }

    let png = out_dir("geometry_mutation").join("strip.png");
    strip.write_png(png.to_str().expect("three-rs: the strip path is UTF-8"));
    println!("mutation: strip {}", png.display());

    let [first, replaced, dropped] = match strip.frames.as_slice() {
        [first, replaced, dropped] => [&first.info, &replaced.info, &dropped.info],
        frames => panic!("three-rs: expected three frames, got {}", frames.len()),
    };

    // One upload, and nothing else: the resident count holds because the
    // geometry that was replaced is swept in the same render that uploads its
    // replacement.
    assert_eq!(
        replaced.build.geometries_uploaded, 1,
        "replacing one geometry should upload exactly one"
    );
    assert_eq!(
        replaced.build.programs_compiled, 0,
        "the material did not change, so nothing should have been built"
    );
    assert_eq!(
        replaced.memory.geometries, first.memory.geometries,
        "the replaced geometry should have been swept as the new one arrived"
    );

    // And the resident count goes back down by one. This is the #58 regression
    // — nothing was ever removed from the cache — as a number.
    assert_eq!(
        dropped.memory.geometries,
        first.memory.geometries - 1,
        "the dropped geometry should have left the cache"
    );
    assert_eq!(
        dropped.build,
        BuildCounts::default(),
        "dropping an object builds nothing"
    );
}

/// Issue #50: the readback off a `RenderTarget` is the readback off the canvas.
///
/// `read_canvas_pixels()` was the only readback, and it reads the canvas, which
/// is right only for as long as `present()` is a blit of that canvas. Both now
/// go through one copy-to-buffer-and-map path, so the way to check the new one
/// is to render the same scene twice — once to a target, once to the canvas —
/// and read each back its own way. Same pixels, or the shared path is not
/// shared.
#[test]
fn a_render_target_reads_back_the_same_pixels_as_the_canvas() {
    use std::rc::Rc;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::{
        box_geometry, Mesh, PerspectiveCamera, RenderTarget, Renderer, RendererParameters, Scene,
    };

    let _gpu = gpu();

    // `antialias: false` so the canvas is single-sample, as a default
    // `RenderTarget` is; an MSAA canvas against a single-sample target would be
    // comparing the resolve, not the readback.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);

    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let mesh = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    let scene = Scene::new();
    scene.add(&mesh);

    renderer.render(&scene, &mut camera);
    let (canvas_width, canvas_height, canvas) = renderer.read_canvas_pixels().unwrap();

    let target = RenderTarget::new(canvas_width, canvas_height);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    renderer.set_render_target(None);

    let (width, height, pixels) = renderer.read_target_pixels(&target).unwrap();

    assert_eq!(
        (width, height),
        (canvas_width, canvas_height),
        "the target is the canvas' size"
    );
    assert_eq!(
        pixels.len(),
        (width * height * 4) as usize,
        "tightly packed RGBA8, the row padding stripped"
    );
    assert!(
        pixels.iter().any(|byte| *byte != 0),
        "the target was drawn to, so it cannot read back as all zeroes"
    );

    let differing = canvas
        .iter()
        .zip(pixels.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        differing, 0,
        "the same scene read off the target and off the canvas: {differing} bytes differ"
    );
}

/// Issue #47: a vertex moved in place, and the one buffer write it costs.
///
/// `attribute.array_mut()` then `set_needs_update()` is three.js'
/// `attribute.needsUpdate = true`, and the renderer's answer to it has to be
/// exactly one `queue.write_buffer` — not a new geometry, not a re-upload of
/// the attributes that did not change. The sibling test above is the same
/// scene with the geometry *replaced*; this is what the cheaper route costs.
#[test]
fn a_mutated_attribute_rewrites_one_buffer() {
    use std::rc::Rc;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::{box_geometry, Mesh, PerspectiveCamera, Renderer, RendererParameters, Scene};

    let _gpu = gpu();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let geometry = Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
    let mesh = Mesh::new(geometry.clone(), MeshBasicNodeMaterial::new());
    let scene = Scene::new();
    scene.add(&mesh);

    renderer.render(&scene, &mut camera);
    let (width, height, before) = renderer.read_canvas_pixels().unwrap();

    // Slide every vertex a long way to the left, through the `Rc` the mesh is
    // holding — no new geometry, no new mesh, nothing removed from the scene.
    let position = geometry
        .get_attribute("position")
        .expect("three-rs: the box has a position attribute");
    let uploaded = position.version();
    {
        let mut array = position.array_mut();
        for x in array.iter_mut().step_by(3) {
            *x -= 1.5;
        }
    }
    position.set_needs_update();
    assert_eq!(
        position.version(),
        uploaded + 1,
        "set_needs_update() bumps the attribute's version once"
    );

    renderer.render(&scene, &mut camera);
    let info = renderer.info().clone();
    println!("mutated attribute: {info}");

    assert_eq!(
        info.build.buffers_written, 1,
        "one moved attribute is one buffer write"
    );
    assert_eq!(
        info.build.geometries_uploaded, 0,
        "the geometry kept its id, so nothing was uploaded"
    );
    assert_eq!(
        info.build.programs_compiled, 0,
        "moving a vertex does not touch the material"
    );

    let (after_width, after_height, after) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (after_width, after_height));

    let moved = before
        .iter()
        .zip(after.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        moved > 0,
        "the box moved, so the frame must have changed; {moved} bytes differ"
    );

    // A third render changes nothing: the version now matches what was
    // uploaded, so the steady frame is a steady frame again.
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().build,
        three_rs::BuildCounts::default(),
        "a frame after the re-upload builds nothing"
    );
}

/// Issue #137: a draw's uniform buffer and bind group are kept across frames,
/// so a steady frame creates neither — and the cache must not freeze what is
/// in them. Changing a material's colour, and then moving the mesh, has to
/// reach the pixels through the same buffer and the same bind group, with no
/// creation at all.
#[test]
fn a_mutated_uniform_reaches_the_pixels_through_the_kept_buffer() {
    use std::rc::Rc;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::{
        box_geometry, BuildCounts, Color, Mesh, PerspectiveCamera, Renderer, RendererParameters,
        Scene,
    };

    let _gpu = gpu();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff0000);
    let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material);
    let scene = Scene::new();
    scene.add(&mesh);

    // The centre texel, RGBA.
    let centre = |renderer: &mut Renderer| {
        let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
        let at = ((height / 2 * width + width / 2) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };

    // Two frames: the first builds, the second is steady.
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().build,
        BuildCounts::default(),
        "a steady frame creates no buffer, view, sampler or bind group"
    );
    let red = centre(&mut renderer);
    assert!(
        red[0] > 200 && red[1] < 50 && red[2] < 50,
        "the box starts red, got {red:?}"
    );

    // `material.color = …` with no `needsUpdate`: the program is unchanged,
    // only the uniform's bytes move.
    mesh.borrow_mut()
        .mesh_mut()
        .expect("three-rs: the mesh is a mesh")
        .material
        .as_mut()
        .expect("three-rs: the mesh has a material")
        .color = Color::from_hex(0x0000ff);
    renderer.render(&scene, &mut camera);
    let info = renderer.info().clone();
    println!("mutated uniform: {info}");
    assert_eq!(
        info.build,
        BuildCounts::default(),
        "a new colour is a buffer write, not a new buffer or bind group"
    );
    let blue = centre(&mut renderer);
    assert!(
        blue[0] < 50 && blue[1] < 50 && blue[2] > 200,
        "the colour change must reach the pixels, got {blue:?} (was {red:?})"
    );

    // And the object's half of the same group: move the box off the centre.
    mesh.borrow_mut().position.x = 3.0;
    renderer.render(&scene, &mut camera);
    assert_eq!(
        renderer.info().build,
        BuildCounts::default(),
        "a moved object is a buffer write, not a new buffer or bind group"
    );
    let moved = centre(&mut renderer);
    assert_ne!(
        moved, blue,
        "the box moved off the centre, so the centre must have changed"
    );
}

/// Issue #58's repro, and the two properties that between them make it
/// impossible rather than unlikely.
///
/// The bug: the geometry cache was keyed by `Rc::as_ptr( &geometry )` and never
/// evicted, so a geometry allocated at a dropped one's address was served the
/// dead one's GPU buffers — a panic ("the geometry has no uv attribute") when
/// the attribute sets differed, the wrong shape drawn silently when they did
/// not. The issue's repro won that race on allocation attempt 18.
///
/// Reproducing the *collision* on this branch is not possible, which is the
/// point: a cached entry holds a `Weak` on the geometry, and a `Weak` keeps the
/// block reserved, so for as long as a stale entry could be found its address
/// cannot be handed out — and by the time the sweep releases it, the entry it
/// would have collided with is gone. The two halves are asserted separately:
///
/// 1. **the address is not handed out** while the renderer still holds the
///    entry. This is the assertion that fails on `main`, within a couple of
///    dozen allocations;
/// 2. **the id is not handed out either**, ever — so even a collision the
///    allocator manufactured some other way could not find the wrong entry.
///
/// Then the repro's own scenario runs end to end: drop the line, render, draw a
/// textured plane, and check that it drew.
#[test]
fn a_dropped_geometry_does_not_lend_its_buffers_to_the_next_one() {
    use std::rc::Rc;
    use three_rs::core::BufferGeometry;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::nodes::tsl::texture;
    use three_rs::{
        plane_geometry, Color, LineSegments, Mesh, PerspectiveCamera, Renderer, RendererParameters,
        Scene, Texture, Vector3,
    };

    /// Allocations the test is willing to make hunting for the freed address.
    /// The issue's repro found it on attempt 18.
    const ABA_TRIES: usize = 1000;

    let _gpu = gpu();

    // -- 2. ids are never reused, even when addresses are ------------------
    //
    // No renderer involved: drop an `Rc<BufferGeometry>` and allocate another
    // and the allocator hands the block straight back, which is the whole
    // premise of the bug. The id must not come back with it.
    let (freed, id_before) = {
        let g = Rc::new(BufferGeometry::new());
        (Rc::as_ptr(&g) as usize, g.id())
    };
    let again = Rc::new(BufferGeometry::new());
    if Rc::as_ptr(&again) as usize == freed {
        assert_ne!(
            again.id(),
            id_before,
            "two geometries at the same address must not share a cache key"
        );
    } else {
        println!(
            "a_dropped_geometry_does_not_lend_its_buffers_to_the_next_one: the \
             allocator did not hand the freed block straight back, so the id-reuse \
             half of this test did not run"
        );
    }
    drop(again);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 3.0;

    // Frame 1: a line, position only. (The renderer holds a geometry or two of
    // its own — the full-screen quad, the background skybox — so the cache
    // counts here are relative, never absolute.)
    let line_ptr = {
        let mut g = BufferGeometry::new();
        g.set_from_points(&[Vector3::new(-1.0, 0.0, 0.0), Vector3::new(1.0, 0.0, 0.0)]);
        let geometry = Rc::new(g);
        let ptr = Rc::as_ptr(&geometry) as usize;
        let line = LineSegments::new(
            geometry,
            MeshBasicNodeMaterial::line(Color::from_hex(0xffffff)),
        );
        let scene = Scene::new();
        scene.add(&line);
        renderer.render(&scene, &mut camera);
        ptr
    };
    let with_line = renderer.geometry_cache_len();

    // -- 1. the freed address stays reserved while the entry lives ---------
    //
    // This is the repro's loop, and on `main` it finds the address: the line's
    // block is free the moment the line is dropped, and the renderer's entry
    // for it is still there to be found. Here the entry's `Weak` holds the
    // block, so no geometry can land on it.
    let mut probes = Vec::with_capacity(ABA_TRIES);
    for attempt in 1..=ABA_TRIES {
        let p = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
        assert_ne!(
            Rc::as_ptr(&p) as usize,
            line_ptr,
            "allocation {attempt} landed on the dropped line geometry's address \
             {line_ptr:#x} while the renderer still holds its GPU buffers"
        );
        probes.push(p);
    }
    drop(probes);

    // Frame 2: nothing. The sweep drops the line's entry, and with it the
    // `Weak` that was reserving the block.
    let empty = Scene::new();
    renderer.render(&empty, &mut camera);
    assert_eq!(
        renderer.geometry_cache_len(),
        with_line - 1,
        "the dropped line geometry should have been swept out of the cache"
    );

    // Frame 3: the repro's textured plane, which has `uv` where the line had
    // none. On `main` this is where it panicked.
    let tex = Texture::new(2, 2, Some(vec![255u8; 16]));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(texture(&tex));
    let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    let scene = Scene::new();
    scene.add(&mesh);
    renderer.render(&scene, &mut camera);

    // and it drew: the plane is white against a cleared canvas.
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let centre = ((h as usize / 2) * w as usize + w as usize / 2) * 4;
    assert_eq!(
        &pixels[centre..centre + 4],
        &[255, 255, 255, 255],
        "the textured plane should have drawn white at the centre of the frame"
    );
}

/// Nothing the consumer has dropped stays in the renderer's caches.
///
/// Fifty frames, each with a geometry and a material created for that frame and
/// dropped at the end of it — a layout that rebuilds, a per-frame tween, text
/// re-laid-out. Every one of the three maps must hold steady: the geometry
/// cache exactly, since an `Rc`'s strong count is exact, and the two by-use
/// caches within their grace window (`CACHE_GRACE_RENDERS`), which is why those
/// two are compared against a bound rather than against one.
#[test]
fn churning_geometry_and_materials_does_not_grow_the_caches() {
    use std::rc::Rc;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::nodes::tsl::{instance_index, uniform_array_vec3};
    use three_rs::{
        box_geometry, InstancedMesh, PerspectiveCamera, Renderer, RendererParameters, Scene,
    };

    const FRAMES: usize = 50;
    /// A frame's entries, times the grace window, plus room for the renderer's
    /// own materials (the default, background and output ones). The point is
    /// that it does not climb with `FRAMES`.
    const BOUND: usize = 12;

    let _gpu = gpu();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(64.0, 64.0);
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;

    let mut sizes = Vec::new();
    let mut bindings = Vec::new();
    for frame in 0..FRAMES {
        // A new geometry and a new material every frame, both dropped with the
        // scene at the end of it. The `uniformArray` is what puts an entry in
        // the third cache.
        let size = 1.0 + frame as f64 * 0.01;
        let geometry = Rc::new(box_geometry(size, size, size, 1, 1, 1));
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node =
            Some(uniform_array_vec3(&[[1.0; 3]; 8]).element_xyz(instance_index()));
        let mesh = InstancedMesh::new(geometry, material, 8);
        let scene = Scene::new();
        scene.add(&mesh);
        renderer.render(&scene, &mut camera);

        sizes.push((
            renderer.geometry_cache_len(),
            renderer.material_cache_len(),
            renderer.buffer_cache_len(),
        ));
        bindings.push(renderer.binding_cache_lens());
    }

    // Issue #137's caches: each frame's mesh is a new object with a new
    // material, so its draw buffers and bind groups are new entries every
    // frame, and must age out at the same rate they arrive.
    println!(
        "churn: binding caches (draw buffers, views, bind groups) frame 10 {:?}, frame {FRAMES} {:?}",
        bindings[9],
        bindings[FRAMES - 1]
    );
    let (settled, last) = (bindings[9], bindings[FRAMES - 1]);
    assert!(
        last.0 <= settled.0 && last.1 <= settled.1 && last.2 <= settled.2,
        "the binding caches were still growing at frame {FRAMES}: {settled:?} at frame 10, \
         {last:?} at the end"
    );

    println!(
        "churn: cache sizes (geometry, material, buffer) frame 1 {:?}, frame 10 {:?}, \
         frame {FRAMES} {:?}",
        sizes[0],
        sizes[9],
        sizes[FRAMES - 1]
    );

    let (geometries, materials, buffers) = sizes[FRAMES - 1];
    assert_eq!(
        geometries, sizes[0].0,
        "the frame's own geometry plus the renderer's should be all that is uploaded          after {FRAMES} frames, not {geometries}"
    );
    assert!(
        materials <= BOUND && buffers <= BOUND,
        "the by-use caches grew over {FRAMES} frames of churn: {materials} materials, \
         {buffers} buffers, both expected to settle under {BOUND}"
    );
    assert!(
        sizes[FRAMES - 1] <= sizes[9],
        "the caches were still growing at frame {FRAMES}: {:?} at frame 10, {:?} at the end",
        sizes[9],
        sizes[FRAMES - 1]
    );
}
