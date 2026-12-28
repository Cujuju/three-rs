//! The display-node quads of #144, built as the three.js pages that three's
//! dumps come from build them. Shared by `tests/nodes_display_wgsl.rs`, which
//! checks them against `tests/fixtures/nodes_display/`, and by
//! `examples/dump_wgsl.rs`, which prints them.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::loaders::LutCubeLoader;
use three_rs::materials::{quad_vertex_node, render_output, MeshBasicNodeMaterial};
use three_rs::nodes::display::convert_to_texture;
use three_rs::nodes::display::{
    after_image, anaglyph_pass, ao, barrel_uv, bayer_dither, bilateral_blur, bleach, bloom,
    box_blur, chromatic_aberration, circle, color_bleeding, denoise, depth_aware_blend, dof,
    dot_screen, film, fxaa, gaussian_blur, godrays, hash_blur_with, lensflare, lut_3d, motion_blur,
    outline, parallax_barrier_pass, pixelation_pass, recurrent_denoise, reprojected_beauty,
    retro_pass, rgb_shift, rtt, scanlines, sepia, smaa, sobel, ssao, ssgi, ssr, sss, taau,
    temporal_denoise, temporal_reproject, toon_outline_pass, traa, viewport_shared_texture_at,
    BoxBlurOptions, DenoiseAlphaSource, DenoiseMode, DenoiseOptions, DenoiseQuality,
    DepthAwareBlendOptions, Fsr1Node, GaussianBlurOptions, HashBlurOptions, LensflareParams,
    OutlineParams, RecurrentDenoiseOptions, RetroPassOptions, SampleFn, SharpenNode, SsrOptions,
    TemporalReprojectMode, TemporalReprojectOptions,
};
use three_rs::nodes::mrt;
use three_rs::nodes::tsl::{
    distance, float, get_specular_dominant_factor, ggx_reflection_sample, metalness, normal_view,
    osc_sine, pack_normal_to_octahedral, pack_normal_to_rgb, pass_depth_texture,
    perspective_depth_to_view_z, posterize, replace_default_uv, roughness, sample, saturation,
    screen_size, screen_uv, texture_3d_sampled, texture_uv, time, to_var, uniform_value,
    unpack_octahedral_to_normal, unpack_rgb_to_normal, uv, vec2, vec2_join, vec3_join, vec4_join,
};
use three_rs::nodes::velocity::{velocity, velocity_view_z};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::{DepthTexture, MinFilter, Texture, TextureFilter, TextureType};
use three_rs::{pass, Color, PerspectiveCamera, PointLight, Scene, ToneMapping};

/// One quad: the name the gate reports it by, the three.js dump file it is
/// checked against, and the material.
pub struct DisplayQuad {
    pub label: &'static str,
    pub fixture: &'static str,
    pub material: MeshBasicNodeMaterial,
}

fn quad(
    label: &'static str,
    fixture: &'static str,
    fragment: three_rs::nodes::NodeRef,
) -> DisplayQuad {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(fragment);
    material.vertex_node = Some(quad_vertex_node());
    DisplayQuad {
        label,
        fixture,
        material,
    }
}

/// A half-float render target's texture, which is what three's
/// `convertToTexture()` / `PassNode` hand every one of these nodes.
fn input() -> Texture {
    Texture::render_target(256, 256, wgpu::TextureFormat::Rgba16Float)
}

pub fn display_quads() -> Vec<DisplayQuad> {
    let mut quads = Vec::new();

    // webgpu_procedural_texture `m02`: `gaussianBlur( proceduralToTexture,
    // uniform( .5 ), 20 )`. The vertical pass (`m03`) is the same module with
    // the other direction.
    let blur = gaussian_blur(
        &input(),
        Some(uniform_value(Type::F32, vec![0.5])),
        20,
        GaussianBlurOptions::default(),
    );
    let mut horizontal = blur.quad_materials()[0].clone();
    horizontal.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "gaussian_blur_horizontal",
        fixture: "webgpu_procedural_texture_m02_gaussian_blur_horizontal.wgsl",
        material: horizontal,
    });
    let mut vertical = blur.quad_materials()[1].clone();
    vertical.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "gaussian_blur_vertical",
        fixture: "webgpu_procedural_texture_m03_gaussian_blur_vertical.wgsl",
        material: vertical,
    });

    // webgpu_postprocessing_sobel `m18`: `sobel( renderOutput( scenePass ) )`
    // — the operator over the `RTT` of the render output.
    quads.push(quad(
        "sobel",
        "webgpu_postprocessing_sobel_m18_sobel.wgsl",
        sobel(&input()).node(),
    ));

    // webgpu_postprocessing `m03`: `dotScreen( scenePassColor, 1.57, 0.3 )`,
    // converted to a texture for the rgbShift after it.
    quads.push(quad(
        "dot_screen",
        "webgpu_postprocessing_m03_dot_screen.wgsl",
        dot_screen(texture_uv(&input(), uv()), float(1.57), float(0.3)),
    ));

    // …`m05`: `rgbShift( dotScreenPass, 0.001 )` as the `RenderPipeline`'s
    // output, so under `renderOutput()` with no tone mapping.
    quads.push(quad(
        "rgb_shift",
        "webgpu_postprocessing_m05_rgb_shift.wgsl",
        render_output(
            rgb_shift(&input(), float(0.001), float(0.0)),
            ToneMapping::None,
        ),
    ));

    // webgpu_postprocessing_fxaa `m04`: `fxaa( renderOutput( scenePass ) )`
    // as the `RenderPipeline`'s output with `outputColorTransform = false`,
    // so the quad's fragment is the node itself.
    quads.push(quad(
        "fxaa",
        "webgpu_postprocessing_fxaa_m04_fxaa.wgsl",
        fxaa(&input()).node(),
    ));

    // webgpu_postprocessing_ca `m21`: `chromaticAberration( outputPass, 1.5,
    // vec2( 0.5 ), 1.2 )`, again with `outputColorTransform = false`.
    quads.push(quad(
        "chromatic_aberration",
        "webgpu_postprocessing_ca_m21_chromatic_aberration.wgsl",
        chromatic_aberration(
            &input(),
            uniform_value(Type::F32, vec![1.5]),
            uniform_value(Type::Vec2, vec![0.5, 0.5]),
            uniform_value(Type::F32, vec![1.2]),
        ),
    ));

    // webgpu_postprocessing_afterimage `m04`: `afterImage( scenePass, 0.96 )`.
    let after = after_image(&input(), uniform_value(Type::F32, vec![0.96]));
    let mut after_quad = after.quad_material().clone();
    after_quad.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "after_image",
        fixture: "webgpu_postprocessing_afterimage_m04_after_image.wgsl",
        material: after_quad,
    });

    // webgpu_postprocessing_pixel `m09`: `pixelationPass( scene, camera, 6,
    // uniform( 0.3 ), uniform( 0.4 ) )` as the `RenderPipeline`'s output.
    let pixel = pixelation_pass(
        6,
        uniform_value(Type::F32, vec![0.3]),
        uniform_value(Type::F32, vec![0.4]),
    );
    quads.push(quad(
        "pixelation",
        "webgpu_postprocessing_pixel_m09_pixelation.wgsl",
        render_output(pixel.node(), ToneMapping::None),
    ));

    // webgpu_postprocessing_dof_basic `m23`: `boxBlur( scenePassColor, {
    // size: blurSize, separation: blurSpread } )`. Only its loops are
    // compared: the rest of that module is the depth-of-field mix.
    let mut options = BoxBlurOptions::default();
    options.size = uniform_value(Type::F32, vec![2.0]);
    options.separation = uniform_value(Type::F32, vec![4.0]);
    quads.push(quad(
        "box_blur",
        "webgpu_postprocessing_dof_basic_m23_box_blur.wgsl",
        box_blur(&input(), options),
    ));

    // webgpu_backdrop_area `m08`: `hashBlur( viewportSharedTexture(), .05 )`.
    // Again only the loop is compared: three dumps it inside the backdrop
    // material, `hashBlur`'s tap is the viewport texture's nearest load.
    quads.push(quad(
        "hash_blur",
        "webgpu_backdrop_area_m08_hash_blur.wgsl",
        hash_blur_with(
            viewport_shared_texture_at,
            screen_uv(),
            float(0.05),
            HashBlurOptions::default(),
        ),
    ));

    // webgpu_postprocessing_motion_blur `m14`: the page's whole output node,
    // `motionBlur( beauty, velocity.mul( blurAmount ) )` under a vignette, as
    // the `RenderPipeline`'s output with the sRGB output transform. The two
    // inputs are the scene pass's `output` and `velocity` attachments, the
    // latter `RGFormat`, so the node is a `vec2`.
    let beauty = input();
    let velocity_texture = input();
    velocity_texture.set_format(wgpu::TextureFormat::Rg16Float);
    let velocity = texture_uv(&velocity_texture, uv()).mul(uniform_value(Type::F32, vec![1.0]));
    let m_blur = motion_blur(&beauty, velocity, 16);
    let vignette = distance(screen_uv(), float(0.5))
        .remap(0.6, 1.0, 0.0, 1.0)
        .mul(2.0)
        .clamp(0.0, 1.0)
        .one_minus();
    quads.push(quad(
        "motion_blur",
        "webgpu_postprocessing_motion_blur_m14_motion_blur.wgsl",
        render_output(
            vec4_join(vec![m_blur.mul(vignette).xyz(), m_blur.w()]),
            ToneMapping::None,
        ),
    ));

    // webgpu_postprocessing_traa `m05`: `traa( scenePass.getTextureNode(
    // 'output' ), …( 'depth' ), …( 'velocity' ), camera )`'s resolve quad,
    // `TRAA / Resolve`, whose `fragmentNode` is the whole resolve.
    let traa = traa(
        &input(),
        &DepthTexture::new(),
        &input(),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            70.0, 1.0, 0.1, 10.0,
        ))),
    );
    let mut resolve = traa.quad_material();
    resolve.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "traa",
        fixture: "webgpu_postprocessing_traa_m05_traa_resolve.wgsl",
        material: resolve,
    });

    // webgpu_upscaling_taau `m35` and `m36`: `taau( scenePass.getTextureNode(
    // 'output' ), …( 'depth' ), …( 'velocity' ), camera )`'s two quads. The
    // seed, `TAAU.seed`, writes the bilinear beauty; the resolve,
    // `TAAU.resolve`, is the whole reconstruction.
    let taau = taau(
        &input(),
        &DepthTexture::new(),
        &input(),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            25.0, 1.0, 0.1, 100.0,
        ))),
    );
    let mut seed = taau.seed_material();
    seed.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "taau_seed",
        fixture: "webgpu_upscaling_taau_m35_taau_seed.wgsl",
        material: seed,
    });
    let mut resolve = taau.quad_material();
    resolve.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "taau_resolve",
        fixture: "webgpu_upscaling_taau_m36_taau_resolve.wgsl",
        material: resolve,
    });

    // webgpu_display_stereo `m06` with the effect set to Anaglyph:
    // `anaglyphPass( scene, camera )`'s composite quad, which mixes the two
    // eye targets with the default Dubois red/cyan matrices. `stereoPass` has
    // no quad of its own (it renders both eyes straight into its target).
    let stereo_camera = || {
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            60.0, 1.6, 0.1, 100.0,
        )))
    };
    let stereo_scene = || std::rc::Rc::new(std::cell::RefCell::new(three_rs::Scene::new()));
    let mut anaglyph = anaglyph_pass(stereo_scene(), stereo_camera()).quad_material();
    anaglyph.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "anaglyph",
        fixture: "webgpu_display_stereo_anaglyph_m06_anaglyph.wgsl",
        material: anaglyph,
    });

    // webgpu_display_stereo `m06` with the effect set to ParallaxBarrier:
    // `parallaxBarrierPass( scene, camera )`'s interleaving quad.
    let mut barrier = parallax_barrier_pass(stereo_scene(), stereo_camera()).quad_material();
    barrier.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "parallax_barrier",
        fixture: "webgpu_display_stereo_parallax_barrier_m06_parallax_barrier.wgsl",
        material: barrier,
    });

    // webgpu_postprocessing_3dlut `m06`: `lut3D( renderOutput( scenePass ),
    // texture3D( lut.texture3D ), lut.texture3D.image.width, uniform( 1 ) )`
    // as the `RenderPipeline`'s output with `outputColorTransform = false`.
    // The table is a 2³ identity `.CUBE`; its size is a uniform either way.
    let identity = (0..8)
        .map(|i| format!("{} {} {}\n", i & 1, (i >> 1) & 1, i >> 2))
        .collect::<String>();
    let lut = LutCubeLoader::new()
        .parse(&format!("LUT_3D_SIZE 2\n{identity}"))
        .expect("a 2³ table");
    quads.push(quad(
        "lut_3d",
        "webgpu_postprocessing_3dlut_m06_lut_3d.wgsl",
        lut_3d(
            render_output(texture_uv(&input(), uv()), ToneMapping::None),
            &texture_3d_sampled(&lut.texture_3d),
            f64::from(lut.size),
            uniform_value(Type::F32, vec![1.0]),
        )
        .node(),
    ));

    // webgpu_color_grading `m08`: the exported table after ACES and the sRGB
    // transfer, with the page's plain number for an intensity. The table is
    // `FloatType`, which is still sampled through its `LinearFilter`.
    let lut = LutCubeLoader::new()
        .set_type(TextureType::Float)
        .unwrap()
        .parse("LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n")
        .unwrap();
    quads.push(quad(
        "lut_3d_aces",
        "webgpu_color_grading_m08_lut_3d.wgsl",
        lut_3d(
            render_output(texture_uv(&input(), uv()), ToneMapping::AcesFilmic),
            &texture_3d_sampled(&lut.texture_3d),
            f64::from(lut.size),
            float(1.0),
        )
        .node(),
    ));

    // tools/dump-pages/outline_selected.html — webgpu_postprocessing_outline
    // with the torus selected before the first frame — `m01` to `m09`:
    // `OutlineNode`'s depth and prepare-mask scene materials and its quads,
    // with the page's `edgeGlow` and `edgeThickness` uniforms. The sprite
    // variants are not in the dump: the page has no sprites.
    // The X and Y draws of each blur are one module in three; the port's Y
    // materials differ only in the texture and the baked direction.
    let outline_pass = outline(
        Rc::new(RefCell::new(Scene::new())),
        Rc::new(RefCell::new(PerspectiveCamera::new(45.0, 1.6, 0.1, 100.0))),
        OutlineParams {
            selected_objects: Vec::new(),
            edge_glow: uniform_value(Type::F32, vec![0.0]),
            edge_thickness: uniform_value(Type::F32, vec![1.0]),
            ..OutlineParams::default()
        },
    );
    let materials = outline_pass.materials();
    for (label, fixture, material, is_quad) in [
        (
            "outline_depth",
            "outline_selected_m01_outline_depth.wgsl",
            materials[0],
            false,
        ),
        (
            "outline_prepare_mask",
            "outline_selected_m03_outline_prepare_mask.wgsl",
            materials[2],
            false,
        ),
        (
            "outline_copy",
            "outline_selected_m05_outline_copy.wgsl",
            materials[4],
            true,
        ),
        (
            "outline_edge_detection",
            "outline_selected_m06_outline_edge_detection.wgsl",
            materials[5],
            true,
        ),
        (
            "outline_separable_blur",
            "outline_selected_m07_outline_separable_blur.wgsl",
            materials[6],
            true,
        ),
        (
            "outline_separable_blur2",
            "outline_selected_m08_outline_separable_blur2.wgsl",
            materials[8],
            true,
        ),
        (
            "outline_composite",
            "outline_selected_m09_outline_composite.wgsl",
            materials[10],
            true,
        ),
    ] {
        let mut material = material.clone();
        if is_quad {
            material.vertex_node = Some(quad_vertex_node());
        }
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }

    // webgpu_materials_toon `m03`: `toonOutlinePass( scene, camera )`'s
    // outline material, with no alpha.
    quads.push(DisplayQuad {
        label: "toon_outline",
        fixture: "webgpu_materials_toon_m03_toon_outline.wgsl",
        material: toon_outline_pass().outline_material().clone(),
    });

    // webgpu_postprocessing_sss `m05`: `sss( prePassDepth, camera, dirLight
    // )`'s quad, `SSS`. The page turns temporal filtering on before its first
    // frame, and three bakes the frame id the material is built on into the
    // shader: 2 in the dump.
    let sss_node = sss(
        &DepthTexture::new(),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            45.0, 1.0, 0.1, 100.0,
        ))),
        &three_rs::DirectionalLight::new(three_rs::Color::from_hex(0xffffff), 3.0),
    );
    let mut sss_quad = sss_node.quad_material(2);
    sss_quad.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "sss",
        fixture: "webgpu_postprocessing_sss_m05_sss.wgsl",
        material: sss_quad,
    });

    // webgpu_postprocessing_ao `m16`: `ao( prePassDepth, prePassNormal,
    // camera )`'s quad, `GTAO`, at the page's 16 samples (three slices of
    // six steps). The depth and normal are the pre-pass's attachments.
    let gtao = ao(
        &DepthTexture::new(),
        &input(),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            45.0, 1.0, 0.1, 50.0,
        ))),
    );
    let mut gtao_quad = gtao.quad_material();
    gtao_quad.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "gtao",
        fixture: "webgpu_postprocessing_ao_m16_gtao.wgsl",
        material: gtao_quad,
    });

    // webgpu_postprocessing_godrays `m09`: `godrays( scenePassDepth, camera,
    // pointLight )`'s raymarch quad, over the shadow-casting point light's
    // cube depth map.
    let camera = std::rc::Rc::new(std::cell::RefCell::new(PerspectiveCamera::new(
        60.0, 1.6, 0.1, 1000.0,
    )));
    let point_light = PointLight::new(Color::from_hex(0xf6287d), 10000.0, 0.0);
    point_light.borrow_mut().cast_shadow = true;
    let scene_depth = DepthTexture::new();
    let godrays_pass = godrays(&scene_depth, camera.clone(), &point_light);
    let mut raymarch = godrays_pass.quad_material().clone();
    raymarch.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "godrays",
        fixture: "webgpu_postprocessing_godrays_m09_godrays.wgsl",
        material: raymarch,
    });

    // …`m11`: `bilateralBlur( godraysPassColor, 4, 0.1 )`. Three caches one
    // module for both directions — the direction is a uniform — so `m11` is
    // the horizontal and vertical pass alike.
    let bilateral = bilateral_blur(&godrays_pass.texture(), None, 4, 0.1);
    for (label, material) in ["bilateral_blur_horizontal", "bilateral_blur_vertical"]
        .into_iter()
        .zip(bilateral.quad_materials())
    {
        let mut material = material.clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture: "webgpu_postprocessing_godrays_m11_bilateral_blur.wgsl",
            material,
        });
    }

    // …`m13`: the `RenderPipeline`'s output, `depthAwareBlend(
    // scenePassColor, blurPassColor, scenePassDepth, camera, { blendColor,
    // edgeRadius, edgeStrength } )` under `renderOutput()` with no tone
    // mapping.
    let mut options = DepthAwareBlendOptions::default();
    options.blend_color = uniform_value(Type::Vec3, vec![1.0, 0.0, 0.5]);
    options.edge_radius = uniform_value(Type::F32, vec![2.0]);
    options.edge_strength = uniform_value(Type::F32, vec![2.0]);
    quads.push(quad(
        "depth_aware_blend",
        "webgpu_postprocessing_godrays_m13_depth_aware_blend.wgsl",
        render_output(
            depth_aware_blend(
                &input(),
                &bilateral.texture(),
                &scene_depth,
                &camera,
                options,
            ),
            ToneMapping::None,
        ),
    ));

    // webgpu_postprocessing_lensflare `m23`: `convertToTexture( bloomPass )`,
    // the `RTTNode` quad — the input sampled and written out as it is.
    let bloom_texture = rtt(texture_uv(&input(), uv()));
    let mut copy = bloom_texture.quad_material().clone();
    copy.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "rtt",
        fixture: "webgpu_postprocessing_lensflare_m23_rtt.wgsl",
        material: copy,
    });

    // …`m24`: `lensflare( bloomPass, { threshold, ghostAttenuationFactor,
    // ghostSpacing } )`, the three overridden params uniforms.
    let mut params = LensflareParams::default();
    params.threshold = uniform_value(Type::F32, vec![0.5]);
    params.ghost_attenuation_factor = uniform_value(Type::F32, vec![25.0]);
    params.ghost_spacing = uniform_value(Type::F32, vec![0.25]);
    let flare = lensflare(&bloom_texture.texture(), params);
    let mut ghosts = flare.quad_material().clone();
    ghosts.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "lensflare",
        fixture: "webgpu_postprocessing_lensflare_m24_lensflare.wgsl",
        material: ghosts,
    });

    // …`m25`/`m26`: `gaussianBlur( flarePass, 8 )` — the plain number `8`,
    // which `vec2( directionNode )` makes the constant `vec2( 8, 8 )`, and the
    // default sigma of 4, so not the procedural_texture modules.
    let flare_blur = gaussian_blur(
        &input(),
        Some(vec2(8.0, 8.0)),
        4,
        GaussianBlurOptions::default(),
    );
    for ((label, fixture), material) in [
        (
            "lensflare_gaussian_blur_horizontal",
            "webgpu_postprocessing_lensflare_m25_gaussian_blur_horizontal.wgsl",
        ),
        (
            "lensflare_gaussian_blur_vertical",
            "webgpu_postprocessing_lensflare_m26_gaussian_blur_vertical.wgsl",
        ),
    ]
    .into_iter()
    .zip(flare_blur.quad_materials())
    {
        let mut material = material.clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }

    // …`m27`: the `RenderPipeline`'s output, `outputPass.add( bloomPass
    // ).add( blurPass )` under `renderOutput()` with ACES filmic.
    quads.push(quad(
        "lensflare_composite",
        "webgpu_postprocessing_lensflare_m27_composite.wgsl",
        render_output(
            texture_uv(&input(), uv())
                .add(texture_uv(&input(), uv()))
                .add(texture_uv(&input(), uv())),
            ToneMapping::AcesFilmic,
        ),
    ));

    // webgpu_postprocessing_dof: `dof( scenePassColor, scenePassViewZ,
    // uniform( 500 ), uniform( 200 ), uniform( 10 ) )`'s quads, in draw order
    // (`m04`, the near field's `gaussianBlur( _CoCTextureNode, 1, 2 )`
    // horizontal pass `m05` — `float` taps of the red CoC texture, summed into
    // a `vec4` splat — and its vertical pass `m06`, which reads the horizontal
    // pass's RGBA target: `vec4` taps, a `( 0, 1 )` direction; both merge
    // their taps in pairs; then `m07`, `m08`, `m09`, `m10`;
    // `m08` is the blur64 module both fields share). The viewZ is the scene pass's
    // `perspectiveDepthToViewZ( depth, near, far )`.
    let view_z = perspective_depth_to_view_z(
        pass_depth_texture(&DepthTexture::new()),
        uniform_value(Type::F32, vec![1.0]),
        uniform_value(Type::F32, vec![3500.0]),
    );
    let dof = dof(
        &input(),
        view_z,
        uniform_value(Type::F32, vec![500.0]),
        uniform_value(Type::F32, vec![200.0]),
        uniform_value(Type::F32, vec![10.0]),
    );
    let dof_quads = [
        ("dof_coc", "webgpu_postprocessing_dof_m04_coc.wgsl", 0),
        (
            "dof_coc_gaussian_horizontal",
            "webgpu_postprocessing_dof_m05_coc_gaussian_horizontal.wgsl",
            1,
        ),
        (
            "dof_coc_gaussian_vertical",
            "webgpu_postprocessing_dof_m06_coc_gaussian_vertical.wgsl",
            2,
        ),
        (
            "dof_coc_blurred",
            "webgpu_postprocessing_dof_m07_coc_blurred.wgsl",
            3,
        ),
        ("dof_blur64", "webgpu_postprocessing_dof_m08_blur64.wgsl", 4),
        ("dof_blur16", "webgpu_postprocessing_dof_m09_blur16.wgsl", 6),
        (
            "dof_composite",
            "webgpu_postprocessing_dof_m10_composite.wgsl",
            7,
        ),
    ];
    for (label, fixture, index) in dof_quads {
        let mut material = dof.quad_materials()[index].clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }

    ssr_quads(&mut quads);
    ssgi_page_quads(&mut quads);

    // webgpu_postprocessing_bloom `m04`: `BloomNode`'s high pass over the
    // scene pass, its threshold and smooth width as object uniforms.
    let mut material = bloom(texture_uv(&input(), uv())).quad_materials()[0].clone();
    material.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "bloom_high_pass",
        fixture: "webgpu_postprocessing_bloom_m04_high_pass.wgsl",
        material,
    });

    // webgpu_postprocessing_smaa `m06`, `m08`, `m10`: `smaa( … )`'s edges,
    // weights and blend passes over the page's scene pass.
    let smaa_node = smaa(&input());
    for (label, fixture, material) in [
        (
            "smaa_edges",
            "webgpu_postprocessing_smaa_m06_smaa_edges.wgsl",
            smaa_node.edges_material(),
        ),
        (
            "smaa_weights",
            "webgpu_postprocessing_smaa_m08_smaa_weights.wgsl",
            smaa_node.weights_material(),
        ),
        (
            "smaa_blend",
            "webgpu_postprocessing_smaa_m10_smaa_blend.wgsl",
            smaa_node.blend_material(),
        ),
    ] {
        let mut material = material.clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }

    // webgpu_postprocessing_ssgi `m07`: `ssgi( rtt( … ), prePassDepth,
    // prePassNormal, camera )` with `stepCount = 8` (a uniform, so the shader
    // is the default's), whose `fragmentNode` is `outputStruct( result.w,
    // result.xyz )` of the `gi` `Fn()`.
    let camera = std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
        40.0, 1.0, 0.1, 100.0,
    )));
    let scene_color = input();
    let ssgi_node = ssgi(&scene_color, &DepthTexture::new(), &input(), camera.clone());
    let mut gi = ssgi_node.quad_material();
    gi.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "ssgi",
        fixture: "webgpu_postprocessing_ssgi_m07_ssgi.wgsl",
        material: gi,
    });

    // `m12`: the page's `TRAA / Resolve`, the same material as the TRAA
    // page's — checked against this page's dump too.
    let ssgi_traa =
        three_rs::nodes::display::traa(&input(), &DepthTexture::new(), &input(), camera);
    let mut resolve = ssgi_traa.quad_material().clone();
    resolve.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "ssgi_traa",
        fixture: "webgpu_postprocessing_ssgi_m12_traa_resolve.wgsl",
        material: resolve,
    });

    // webgpu_postprocessing_outline `m08`: the page's `renderPipeline.outputNode
    // = outlinePulse.add( scenePass )`, through the default output transform.
    let color_uniform = |hex| {
        let c = Color::from_hex(hex);
        uniform_value(Type::Vec3, vec![c.r, c.g, c.b])
    };
    let pulse_period = uniform_value(Type::F32, vec![0.0]);
    let period = time().div(pulse_period.clone()).mul(float(2.0));
    let osc = osc_sine(period).mul(float(0.5)).add(float(0.5));
    let outline_color = outline_pass
        .visible_edge()
        .mul(color_uniform(0xffffff))
        .add(outline_pass.hidden_edge().mul(color_uniform(0x4e3636)))
        .mul(uniform_value(Type::F32, vec![3.0]));
    let outline_pulse = pulse_period
        .greater_than(float(0.0))
        .select(outline_color.clone().mul(osc), outline_color);
    quads.push(quad(
        "outline_output",
        "webgpu_postprocessing_outline_m08_output.wgsl",
        render_output(
            outline_pulse.add(texture_uv(&input(), uv())),
            ToneMapping::None,
        ),
    ));

    // webgpu_oit `m06`: `oitPass( scene, camera )` as the `RenderPipeline`'s
    // output, so under `renderOutput()` with no tone mapping — the composite
    // of the beauty, `accum` and `revealage` textures.
    let oit = three_rs::nodes::display::oit_pass(
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::Scene::new())),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            45.0, 1.6, 0.1, 100.0,
        ))),
    );
    quads.push(quad(
        "oit_composite",
        "webgpu_oit_m06_composite.wgsl",
        render_output(oit.node(), ToneMapping::None),
    ));

    // webgpu_postprocessing_retro `m08` and `m10`: the page's pipeline with
    // its initial uniforms. `m08` is the `RTT` that `colorBleeding()`'s
    // `convertToTexture()` makes of the retro pass read through
    // `replaceDefaultUV( barrelUV( curvature ) )`: an unfilterable (nearest)
    // texture, so a clamped `textureLoad`. `m10` is the `RenderPipeline`'s
    // output: the bleed taps of that texture, Bayer, posterize, vignette and
    // scanlines, under the sRGB output transform.
    let f32_uniform = |value: f64| uniform_value(Type::F32, vec![value]);
    let curvature = f32_uniform(0.02);
    let color_depth_steps = f32_uniform(32.0);
    let retro = retro_pass(
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::Scene::new())),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            25.0, 1.6, 0.1, 100.0,
        ))),
        RetroPassOptions::default().affine_distortion(f32_uniform(0.0)),
    );
    let distorted = replace_default_uv(barrel_uv(curvature.clone(), uv()), retro.node());
    quads.push(quad(
        "retro_barrel",
        "webgpu_postprocessing_retro_m08_retro_barrel.wgsl",
        distorted.clone(),
    ));
    let distorted_delta = circle(curvature.add(0.1).mul(10.0), float(1.0), uv())
        .mul(curvature)
        .mul(0.05);
    let mut crt = color_bleeding(distorted, f32_uniform(0.001).add(distorted_delta));
    crt = bayer_dither(crt, color_depth_steps.clone());
    crt = posterize(crt, color_depth_steps);
    crt = three_rs::nodes::display::vignette(crt, f32_uniform(0.3), float(0.6), uv());
    crt = scanlines(
        crt,
        f32_uniform(0.3),
        screen_size().y().mul(f32_uniform(1.0)),
        f32_uniform(0.0),
        uv(),
    );
    quads.push(quad(
        "retro_crt",
        "webgpu_postprocessing_retro_m10_retro_crt.wgsl",
        render_output(crt, ToneMapping::None),
    ));

    // `tools/dump-pages/film_sepia_bleach.html` `m03`, `m05`, `m07` and
    // `m09`: `bleach( scenePass, uniform( 0.8 ) )`, `sepia()` of its texture
    // and `film()` of that, with no intensity, each converted to a texture,
    // then `film( …, uniform( 0.5 ) )` as the `RenderPipeline`'s output. The two
    // `film()` files are r188's, where the page's identical vertex modules are
    // one and these are its `m05` and `m06`.
    quads.push(quad(
        "bleach_bypass",
        "film_sepia_bleach_m03_bleach_bypass.wgsl",
        bleach(texture_uv(&input(), uv()), f32_uniform(0.8)),
    ));
    quads.push(quad(
        "sepia",
        "film_sepia_bleach_m05_sepia.wgsl",
        sepia(texture_uv(&input(), uv())),
    ));
    quads.push(quad(
        "film_no_intensity",
        "film_sepia_bleach_m07_film_no_intensity.wgsl",
        film(texture_uv(&input(), uv()), None, None),
    ));
    quads.push(quad(
        "film",
        "film_sepia_bleach_m09_film.wgsl",
        render_output(
            film(texture_uv(&input(), uv()), Some(f32_uniform(0.5)), None),
            ToneMapping::None,
        ),
    ));

    // tools/dump-pages/temporal_reproject.html: `m03` is the seed quad
    // (`TemporalReproject.seed`) of the first node, `convertToTexture(
    // temporalReproject( scenePassColor, depth, normal, velocity, camera ) )`
    // with the defaults, and `m05` its resolve quad; `m07` is the resolve of
    // the page's configuration, `{ mode: 'specular', accumulate: false,
    // hitDistance }` with `setHistoryTexture()` given another target.
    let reproject_camera = || {
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            70.0, 1.0, 0.1, 10.0,
        )))
    };
    let diffuse = temporal_reproject(
        &input(),
        &DepthTexture::new(),
        &input(),
        &input(),
        reproject_camera(),
        TemporalReprojectOptions::default(),
    );
    let mut seed = diffuse.seed_material();
    seed.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "temporal_reproject_seed",
        fixture: "temporal_reproject_m03_seed.wgsl",
        material: seed,
    });
    let mut resolve = diffuse.quad_material();
    resolve.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "temporal_reproject_resolve",
        fixture: "temporal_reproject_m05_resolve.wgsl",
        material: resolve,
    });
    // The page's hit distance is the red channel of the velocity attachment,
    // one texture in both roles.
    let velocity = input();
    let specular = temporal_reproject(
        &input(),
        &DepthTexture::new(),
        &input(),
        &velocity,
        reproject_camera(),
        TemporalReprojectOptions {
            mode: TemporalReprojectMode::Specular,
            accumulate: false,
            hit_distance: Some(velocity.clone()),
            ..TemporalReprojectOptions::default()
        },
    );
    let history = three_rs::RenderTarget::new(1, 1);
    history.set_count(2);
    history.textures()[1].set_format(wgpu::TextureFormat::R16Float);
    specular.set_history_texture(Some(&history));
    let mut resolve = specular.quad_material();
    resolve.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "temporal_reproject_resolve_specular",
        fixture: "temporal_reproject_m07_resolve_specular.wgsl",
        material: resolve,
    });
    // `tools/dump-pages/sharpen.html` `m03` and `m05`: `sharpen( scenePass,
    // 0.2 )`'s RCAS quad, then `sharpen( a, 0.5, true )`'s over the `RTT`
    // three's `convertToTexture()` makes of the first.
    for (label, fixture, sharpness, denoise) in [
        ("sharpen_rcas", "sharpen_m03_rcas.wgsl", 0.2, false),
        (
            "sharpen_rcas_denoise",
            "sharpen_m05_rcas_denoise.wgsl",
            0.5,
            true,
        ),
    ] {
        let mut material = SharpenNode::new(&input(), float(sharpness), denoise)
            .quad_material()
            .clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
    recurrent_denoise_quads(&mut quads);
    specular_helpers_quads(&mut quads);
    ssr_denoise_page_quads(&mut quads);
    fsr1_quads(&mut quads);
    denoise_quads(&mut quads);
    ssao_quads(&mut quads);

    quads
}

/// webgpu_postprocessing_ssr_denoise `m24` and `m29`, of a page r188 removed:
/// the `RTT` of `applyGrading( vec4( color.rgb + vec4( denoise.rgb, ssr.a > 0
/// ).rgb, 1 ) )` that TRAA reads, and `sharpen( traa, 0 )`'s RCAS quad. The
/// page's SSR (`m20`) and denoiser (`m22`) were r187's and went when the port's
/// moved to r188; its TRAA resolve (`m26`) is `webgpu_postprocessing_traa`'s
/// and its last `RTT` (`m28`) is `webgpu_postprocessing_lensflare`'s.
fn ssr_denoise_page_quads(quads: &mut Vec<DisplayQuad>) {
    let scene_color = input();
    let ssr_tex = input();
    let denoised_tex = input();

    // `applyGrading( combinedOutputNode )` behind `convertToTexture()`.
    let color = texture_uv(&scene_color, uv());
    let denoised = texture_uv(&denoised_tex, uv());
    let reflected = texture_uv(&ssr_tex, uv());
    let blend = vec4_join(vec![
        denoised.rgb(),
        to_var(None, reflected.w().greater_than(0.0)),
    ]);
    let combined = vec4_join(vec![color.rgb().add(blend.rgb()), float(1.0)]);
    let contrast = uniform_value(Type::F32, vec![1.31]);
    let saturation_adjustment = uniform_value(Type::F32, vec![1.0]);
    let gamma = uniform_value(Type::F32, vec![0.89]);
    let rgb = render_output(
        vec4_join(vec![combined.rgb(), float(1.0)]),
        ToneMapping::AgX,
    )
    .rgb();
    let rgb = rgb.sub(0.5).mul(contrast).add(0.5);
    let rgb = saturation(rgb, saturation_adjustment);
    let rgb = rgb.max(0.0).pow(float(1.0).div(gamma));
    let graded = convert_to_texture(vec4_join(vec![rgb, float(1.0)]));
    let mut material = graded.quad_material().clone();
    material.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "ssr_denoise_page_grading",
        fixture: "ssr_denoise_grading_m01.wgsl",
        material,
    });

    // `sharpen( traa( … ), 0 )`.
    let mut material = SharpenNode::new(&input(), float(0.0), false)
        .quad_material()
        .clone();
    material.vertex_node = Some(quad_vertex_node());
    quads.push(DisplayQuad {
        label: "ssr_denoise_page_sharpen",
        fixture: "webgpu_postprocessing_ssr_denoise_m29_sharpen.wgsl",
        material,
    });
}

/// `tools/dump-pages/recurrent_denoise.html` `m07` and `m05`: the diffuse
/// denoiser over the scene pass (`alphaSource = 'ao'`, the beauty as its own
/// raw input, no frame weight) and a specular one reading the first's output
/// and frame weight, with every G-buffer and a hit distance bound.
fn recurrent_denoise_quads(quads: &mut Vec<DisplayQuad>) {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(35.0, 1.6, 0.1, 50.0)));
    let scene_color = input();
    let depth = DepthTexture::new();
    let normal_tex = input();
    let diffuse_tex = input();
    let normal: SampleFn = {
        let normal_tex = normal_tex.clone();
        Rc::new(move |coord| unpack_rgb_to_normal(texture_uv(&normal_tex, coord).rgb()))
    };

    let diffuse_denoise = recurrent_denoise(
        &scene_color,
        camera.clone(),
        RecurrentDenoiseOptions {
            depth: Some(depth.clone()),
            normal: Some(normal.clone()),
            raw: Some(scene_color.clone()),
            ..Default::default()
        },
    );
    diffuse_denoise.set_alpha_source(DenoiseAlphaSource::Ao);

    let metal_roughness: SampleFn = {
        let (diffuse_tex, normal_tex) = (diffuse_tex.clone(), normal_tex.clone());
        Rc::new(move |coord: three_rs::nodes::NodeRef| {
            vec2_join(vec![
                texture_uv(&diffuse_tex, coord.clone()).w(),
                texture_uv(&normal_tex, coord).w(),
            ])
        })
    };
    let diffuse: SampleFn = {
        let diffuse_tex = diffuse_tex.clone();
        Rc::new(move |coord| texture_uv(&diffuse_tex, coord))
    };
    let hit_distance: SampleFn = {
        let hit_distance_tex = input();
        Rc::new(move |coord| texture_uv(&hit_distance_tex, coord))
    };
    let specular_denoise = recurrent_denoise(
        &diffuse_denoise.texture(),
        camera,
        RecurrentDenoiseOptions {
            depth: Some(depth),
            normal: Some(normal),
            metal_roughness: Some(metal_roughness),
            diffuse: Some(diffuse),
            raw: Some(scene_color),
            hit_distance: Some(hit_distance),
            frame_weight: Some(diffuse_denoise.frame_weight_texture()),
            mode: DenoiseMode::Specular,
            accumulate: true,
        },
    );

    for (label, fixture, node) in [
        (
            "recurrent_denoise_diffuse",
            "recurrent_denoise_m07_diffuse.wgsl",
            &diffuse_denoise,
        ),
        (
            "recurrent_denoise_specular",
            "recurrent_denoise_m05_specular.wgsl",
            &specular_denoise,
        ),
    ] {
        let mut material = node.quad_material();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}

/// The `SSRNode` passes: `webgpu_postprocessing_ssr_mirror` `m20`–`m22`,
/// `webgpu_postprocessing_ssr_stochastic` `m17`, and
/// `tools/dump-pages/ssr_stochastic.html` `m05` and `m06`, which turn on the
/// two options neither page starts with.
///
/// Both examples hand `ssr()` the beauty of the previous frame, reprojected by
/// the pre-pass, whose octahedral normals are nearest-filtered (so read with
/// `textureLoad`) and whose metalness and roughness share one attachment.
fn ssr_quads(quads: &mut Vec<DisplayQuad>) {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(35.0, 1.6, 0.1, 50.0)));
    let scene = Rc::new(RefCell::new(Scene::new()));

    let beauty_pass = pass(scene.clone(), camera.clone());
    let beauty = beauty_pass.texture();
    let scene_color = sample(move |uv| texture_uv(&beauty, uv));
    // The pages' pre-pass. An attachment is a clone of the output, so one
    // asked for once the page has made the normals nearest-filtered is too:
    // `linear` is the one asked for before.
    let inputs = |linear: &str| {
        let pre_pass = pass(scene.clone(), camera.clone());
        let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
        pre_pass_mrt.set_deferred("output", || pack_normal_to_octahedral(normal_view()));
        pre_pass_mrt.set_deferred("metalrough", || vec2_join(vec![metalness(), roughness()]));
        pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
        pre_pass.set_mrt(pre_pass_mrt);
        let _ = pre_pass.texture_named(linear);
        let normal = pre_pass.texture_named("output");
        normal.set_min_filter(MinFilter::Nearest);
        normal.set_mag_filter(TextureFilter::Nearest);
        let scene_normal =
            sample(move |uv| unpack_octahedral_to_normal(texture_uv(&normal, uv).swizzle("rg")));
        let metal_rough = texture_uv(&pre_pass.texture_named("metalrough"), uv());
        let reprojected = reprojected_beauty(&beauty_pass, &pre_pass);
        (
            reprojected,
            pre_pass.depth_texture(),
            scene_normal,
            metal_rough,
        )
    };

    let (reprojected, depth, scene_normal, metal_rough) = inputs("metalrough");
    // `{ metalnessNode: prePassMetalRough.r, binaryRefine: false }`, with
    // `blurQuality = 1` as `updateParameters()` sets it.
    let mirror = ssr(
        &reprojected,
        &depth,
        &scene_normal,
        SsrOptions::new().with_metalness(metal_rough.x()),
        camera.clone(),
    );
    mirror.set_blur_quality(1);
    let (stochastic_color, stochastic_depth, stochastic_normal, stochastic_metal_rough) =
        inputs("velocity");
    // `{ stochastic: true, roughnessNode: prePassMetalRough.g, binaryRefine:
    // false }`, with `stepExponent = 3` as `applyParams()` sets it.
    let stochastic = ssr(
        &stochastic_color,
        &stochastic_depth,
        &stochastic_normal,
        SsrOptions::new()
            .with_stochastic(true)
            .with_roughness(stochastic_metal_rough.y()),
        camera.clone(),
    );
    stochastic.set_step_exponent(3.0);
    // The dump page's A: `{ stochastic: true, binaryRefine: true }`.
    let refine = ssr(
        &scene_color,
        &depth,
        &scene_normal,
        SsrOptions::new()
            .with_stochastic(true)
            .with_roughness(metal_rough.y())
            .with_binary_refine(true),
        camera.clone(),
    );
    // …and B: `{ reflectNonMetals: true }`.
    let non_metals = ssr(
        &scene_color,
        &depth,
        &scene_normal,
        SsrOptions::new()
            .with_metalness(metal_rough.x())
            .with_roughness(metal_rough.y())
            .with_reflect_non_metals(true),
        camera,
    );

    for (label, fixture, mut material) in [
        (
            "ssr",
            "webgpu_postprocessing_ssr_mirror_m20_ssr.wgsl",
            mirror.quad_material(),
        ),
        (
            "ssr_copy",
            "webgpu_postprocessing_ssr_mirror_m21_ssr_copy.wgsl",
            mirror.copy_material().clone(),
        ),
        (
            "ssr_blur",
            "webgpu_postprocessing_ssr_mirror_m22_ssr_blur.wgsl",
            mirror.blur_material(),
        ),
        (
            "ssr_stochastic",
            "webgpu_postprocessing_ssr_stochastic_m17_ssr.wgsl",
            stochastic.quad_material(),
        ),
        (
            "ssr_stochastic_refine",
            "ssr_stochastic_m05_ssr_stochastic_refine.wgsl",
            refine.quad_material(),
        ),
        (
            "ssr_reflect_non_metals",
            "ssr_stochastic_m06_ssr_reflect_non_metals.wgsl",
            non_metals.quad_material(),
        ),
    ] {
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}

/// `tools/dump-pages/specular_helpers.html`: one `convertToTexture()` quad
/// for each of the two functions `SpecularHelpers.js` exports.
fn specular_helpers_quads(quads: &mut Vec<DisplayQuad>) {
    // `m01`: `vec4( ggxReflectionSample( N, V, p.x, vec4( p, p.yx ) ), 1 )`.
    let p = uv();
    let n = vec3_join(vec![p.sub(0.5), float(1.0)]).normalize();
    let v = vec3_join(vec![p.swizzle("yx").sub(0.5), float(1.0)]).normalize();
    let xi = vec4_join(vec![p.clone(), p.swizzle("yx")]);
    quads.push(quad(
        "specular_ggx_reflection_sample",
        "specular_helpers_m01_ggx_reflection_sample.wgsl",
        vec4_join(vec![ggx_reflection_sample(n, v, p.x(), xi), float(1.0)]),
    ));

    // `m02`: `vec4( vec3( getSpecularDominantFactor( p.y, p.x ) ), 1 )`.
    let p = uv();
    quads.push(quad(
        "specular_dominant_factor",
        "specular_helpers_m02_specular_dominant_factor.wgsl",
        vec4_join(vec![
            vec3_join(vec![get_specular_dominant_factor(p.y(), p.x())]),
            float(1.0),
        ]),
    ));
}

/// `webgpu_upscaling_fsr1` `m35` and `m36`: `fsr1( scenePass )`'s EASU quad
/// over the half-resolution pass, then its RCAS quad over the EASU target,
/// at the default sharpness 0.2 without `denoise`.
fn fsr1_quads(quads: &mut Vec<DisplayQuad>) {
    let fsr1 = Fsr1Node::new(&input(), float(Fsr1Node::DEFAULT_SHARPNESS), false);
    for (label, fixture, material) in [
        (
            "fsr1_easu",
            "webgpu_upscaling_fsr1_m35_easu.wgsl",
            fsr1.easu_material(),
        ),
        (
            "fsr1_rcas",
            "webgpu_upscaling_fsr1_m36_rcas.wgsl",
            fsr1.rcas_material(),
        ),
    ] {
        let mut material = material.clone();
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}

/// The passes the r188 SSGI pages add to `ssgi()` and `traa()`.
///
/// webgpu_postprocessing_ssgi `m06` (and the ball pool's `m07`, the same
/// text): `rtt( reprojectedBeauty( beautyPass, prePass ) )` over a pre-pass of
/// 8-bit packed normals. webgpu_postprocessing_ssgi_ballpool `m09`, `m11` and
/// `m13`: `convertToTexture( vec4( gi.rgb, ao.r ) )`, and the first and last
/// passes of `temporalDenoise( …, { alpha: true } )` at the default quality.
/// Its `m12` is `denoise_temporal_cover_filter`'s text, and its `m08` and
/// `m18` are the SSGI page's `m07` and `m12`.
fn ssgi_page_quads(quads: &mut Vec<DisplayQuad>) {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(40.0, 1.6, 0.1, 100.0)));
    let scene = Rc::new(RefCell::new(Scene::new()));

    let pre_pass = pass(scene.clone(), camera.clone());
    pre_pass
        .texture_named("output")
        .set_texture_type(TextureType::UnsignedByte);
    let mut pre_pass_mrt = mrt(Vec::<(String, NodeRef)>::new());
    pre_pass_mrt.set_deferred("output", || pack_normal_to_rgb(normal_view()));
    pre_pass_mrt.set("velocity", vec3_join(vec![velocity(), velocity_view_z()]));
    pre_pass.set_mrt(pre_pass_mrt);
    let velocity_map = pre_pass.texture_named("velocity");
    velocity_map.set_texture_type(TextureType::HalfFloat);
    let normal_map = pre_pass.texture_named("output");
    let beauty_pass = pass(scene, camera.clone());
    let history = rtt(reprojected_beauty(&beauty_pass, &pre_pass).node());

    let gi = ssgi(
        &history.texture(),
        &pre_pass.depth_texture(),
        &normal_map,
        camera.clone(),
    );
    let noisy = rtt(vec4_join(vec![gi.gi_node(), gi.ao_node()]));
    let scene_normal: SampleFn =
        Rc::new(move |uv| unpack_rgb_to_normal(texture_uv(&normal_map, uv)));
    let denoised = temporal_denoise(
        &noisy.texture(),
        DenoiseOptions {
            depth: Some(pre_pass.depth_texture()),
            normal: Some(scene_normal.into()),
            camera: Some(camera),
            velocity: Some(Rc::new(move |uv| texture_uv(&velocity_map, uv))),
            alpha: true,
            ..Default::default()
        },
    );

    for (label, fixture, mut material) in [
        (
            "ssgi_history",
            "webgpu_postprocessing_ssgi_m06_rtt.wgsl",
            history.quad_material().clone(),
        ),
        (
            "ssgi_ballpool_noisy",
            "webgpu_postprocessing_ssgi_ballpool_m09_rtt.wgsl",
            noisy.quad_material().clone(),
        ),
        (
            "ssgi_ballpool_temporal",
            "webgpu_postprocessing_ssgi_ballpool_m11_temporal.wgsl",
            denoised.temporal_material(),
        ),
        (
            "ssgi_ballpool_final",
            "webgpu_postprocessing_ssgi_ballpool_m13_final.wgsl",
            denoised.filter_material(1),
        ),
    ] {
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}

/// `tools/dump-pages/denoise.html`: the passes of `denoise()` and
/// `temporalDenoise()` in the modes the page builds, in its order. The
/// `temporalAlpha` node's filter passes are the `screenAlpha` node's modules.
fn denoise_quads(quads: &mut Vec<DisplayQuad>) {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0)));
    let (color, normal, velocity, surface) = (input(), input(), input(), input());
    let sample = |map: &Texture, channel: &'static str| -> SampleFn {
        let map = map.clone();
        Rc::new(move |coord| texture_uv(&map, coord).swizzle(channel))
    };
    let screen = DenoiseOptions {
        depth: Some(DepthTexture::new()),
        normal: Some(normal.into()),
        camera: Some(camera),
        ..Default::default()
    };
    let temporal = DenoiseOptions {
        velocity: Some(sample(&velocity, "xy")),
        ..screen.clone()
    };
    let quality = DenoiseQuality::Quality;

    let screen_fast = denoise(&color, screen.clone());
    let screen_alpha = denoise(
        &color,
        DenoiseOptions {
            normal: None,
            alpha: true,
            quality,
            ..screen
        },
    );
    let temporal_fast = temporal_denoise(
        &color,
        DenoiseOptions {
            roughness: Some(sample(&surface, "x")),
            hit_distance: Some(sample(&surface, "y")),
            ..temporal.clone()
        },
    );
    let temporal_cover = temporal_denoise(
        &color,
        DenoiseOptions {
            coverage: true,
            ..temporal.clone()
        },
    );
    let temporal_alpha = temporal_denoise(
        &color,
        DenoiseOptions {
            alpha: true,
            quality,
            ..temporal.clone()
        },
    );
    let temporal_quality = temporal_denoise(
        &color,
        DenoiseOptions {
            quality,
            ..temporal
        },
    );

    // `DataTexture`'s own filters.
    let map = || {
        let map = Texture::data_rgba32float(8, 8, &[0.0; 8 * 8 * 4]);
        map.set_min_filter(MinFilter::Nearest);
        map.set_mag_filter(TextureFilter::Nearest);
        map
    };
    let map_color = map();
    let texture_space = DenoiseOptions {
        position: Some(map()),
        normal: Some(map().into()),
        ..Default::default()
    };
    let texture_fast = denoise(&map_color, texture_space.clone());
    let texture_quality = denoise(
        &map_color,
        DenoiseOptions {
            variance: Some(map()),
            coverage: true,
            quality,
            ..texture_space
        },
    );

    for (label, fixture, mut material) in [
        (
            "denoise_screen_fast_prepare",
            "denoise_m03_screen_fast_prepare.wgsl",
            screen_fast.prepare_material(),
        ),
        (
            "denoise_screen_fast_filter",
            "denoise_m04_screen_fast_filter.wgsl",
            screen_fast.filter_material(0),
        ),
        (
            "denoise_screen_fast_final",
            "denoise_m05_screen_fast_final.wgsl",
            screen_fast.filter_material(1),
        ),
        (
            "denoise_screen_alpha_prepare",
            "denoise_m06_screen_alpha_prepare.wgsl",
            screen_alpha.prepare_material(),
        ),
        (
            "denoise_screen_alpha_filter",
            "denoise_m07_screen_alpha_filter.wgsl",
            screen_alpha.filter_material(0),
        ),
        (
            "denoise_screen_alpha_final",
            "denoise_m08_screen_alpha_final.wgsl",
            screen_alpha.filter_material(2),
        ),
        (
            "denoise_temporal_fast_temporal",
            "denoise_m09_temporal_fast_temporal.wgsl",
            temporal_fast.temporal_material(),
        ),
        (
            "denoise_temporal_fast_filter",
            "denoise_m10_temporal_fast_filter.wgsl",
            temporal_fast.filter_material(0),
        ),
        (
            "denoise_temporal_fast_final",
            "denoise_m11_temporal_fast_final.wgsl",
            temporal_fast.filter_material(1),
        ),
        (
            "denoise_temporal_cover_temporal",
            "denoise_m12_temporal_cover_temporal.wgsl",
            temporal_cover.temporal_material(),
        ),
        (
            "denoise_temporal_cover_filter",
            "denoise_m13_temporal_cover_filter.wgsl",
            temporal_cover.filter_material(0),
        ),
        (
            "denoise_temporal_cover_final",
            "denoise_m14_temporal_cover_final.wgsl",
            temporal_cover.filter_material(1),
        ),
        (
            "denoise_temporal_alpha_temporal",
            "denoise_m15_temporal_alpha_temporal.wgsl",
            temporal_alpha.temporal_material(),
        ),
        (
            "denoise_temporal_alpha_prepare",
            "denoise_m16_temporal_alpha_prepare.wgsl",
            temporal_alpha.prepare_material(),
        ),
        (
            "denoise_temporal_quality_temporal",
            "denoise_m17_temporal_quality_temporal.wgsl",
            temporal_quality.temporal_material(),
        ),
        (
            "denoise_temporal_quality_filter",
            "denoise_m18_temporal_quality_filter.wgsl",
            temporal_quality.filter_material(0),
        ),
        (
            "denoise_temporal_quality_final",
            "denoise_m19_temporal_quality_final.wgsl",
            temporal_quality.filter_material(2),
        ),
        (
            "denoise_texture_quality_prepare",
            "denoise_m20_texture_quality_prepare.wgsl",
            texture_quality.prepare_material(),
        ),
        (
            "denoise_texture_quality_filter",
            "denoise_m21_texture_quality_filter.wgsl",
            texture_quality.filter_material(0),
        ),
        (
            "denoise_texture_quality_resolve",
            "denoise_m22_texture_quality_resolve.wgsl",
            texture_quality.resolve_material(),
        ),
        (
            "denoise_texture_fast_prepare",
            "denoise_m23_texture_fast_prepare.wgsl",
            texture_fast.prepare_material(),
        ),
        (
            "denoise_texture_fast_filter",
            "denoise_m24_texture_fast_filter.wgsl",
            texture_fast.filter_material(0),
        ),
        (
            "denoise_texture_fast_resolve",
            "denoise_m25_texture_fast_resolve.wgsl",
            texture_fast.resolve_material(),
        ),
    ] {
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}

/// `tools/dump-pages/ssao.html` `m03` / `m04`: `ssao( prePassDepth,
/// prePassNormal, camera )`'s `SSAO.AO` and `SSAO.Blur` quads, the normal
/// unpacked from the pre-pass's packed `output` as the AO page does.
fn ssao_quads(quads: &mut Vec<DisplayQuad>) {
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0)));
    let depth = DepthTexture::new();
    let packed = input();
    let pre_pass_normal: SampleFn =
        Rc::new(move |coord| unpack_rgb_to_normal(texture_uv(&packed, coord)));
    let ao = ssao(&depth, pre_pass_normal, &camera);
    for (label, fixture, mut material) in [
        ("ssao", "ssao_m03_ssao.wgsl", ao.quad_material()),
        (
            "ssao_blur",
            "ssao_m04_ssao_blur.wgsl",
            ao.blur_quad_material(),
        ),
    ] {
        material.vertex_node = Some(quad_vertex_node());
        quads.push(DisplayQuad {
            label,
            fixture,
            material,
        });
    }
}
