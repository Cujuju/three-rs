//! MRT, drawn: that a second colour attachment reaches the pass descriptor and
//! the pipeline, that each material's `mrtNode` overrides the pass's default,
//! and that a draw with no MRT set writes every attachment all the same.
//!
//! This is the renderer half of the first sitting of
//! `webgpu_postprocessing_bloom_selective`. The WGSL half — the `OutputType`
//! struct and the two `output.mN` lines — is the `bloom_selective_scene`
//! section of `examples/dump_wgsl.rs`, diffed against three's own dump.
//!
//! The failure this guards against is silent: with a one-attachment pipeline
//! bound to a two-attachment pass, wgpu refuses the draw outright — but with
//! the *members* laid out by dictionary order rather than by attachment index,
//! or with the material's MRT losing to the pass's, every pixel is a plausible
//! wrong colour. So each assertion reads a value that could only have come
//! from the right attachment.
//!
//! Attachment 1 is read by sampling it into a second target: the readback API
//! takes a `RenderTarget` and gives attachment 0, and a quad that samples the
//! texture proves the attachment is bindable as well as writable, which is what
//! `BloomNode` will do with it.
//!
//! The sample override test checks both colour resolves and the depth
//! binding on a scene pass whose sample count differs from the renderer.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::tsl::{float, output_property, texture_uv, uniform_value, uv, vec4_join};
use three_rs::nodes::{mrt, NodeRef, Type};
use three_rs::renderer::{PassOptions, RenderTarget, RenderTargetOptions};
use three_rs::textures::TextureType;
use three_rs::{
    Color, Mesh, PassNode, PerspectiveCamera, QuadMesh, Renderer, RendererParameters, Scene,
    Vector3,
};

const SIZE: u32 = 8;

/// `PassNode`'s target: `rgba16float`, with a depth buffer, since the scene
/// pass of `webgpu_postprocessing_bloom_selective` is the only one of its
/// fourteen passes that has one.
fn pass_target() -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    let target = RenderTarget::new_with_options(SIZE, SIZE, options)
        .expect("HalfFloatType is a colour type");
    target.set_texture_name(0, "output");
    target
}

fn texel(pixels: &[f32], x: u32, y: u32) -> [f32; 4] {
    let i = ((y * SIZE + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// The texel at the centre, which every scene here covers.
fn centre(pixels: &[f32]) -> [f32; 4] {
    texel(pixels, SIZE / 2, SIZE / 2)
}

/// A camera and a scene of one plane filling the view, with `mrt_node` on the
/// plane's material.
fn scene_with(mrt_node: Option<three_rs::nodes::MrtNode>) -> (Scene, PerspectiveCamera) {
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    camera.look_at(&Vector3::ZERO);

    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(0.25, 0.5, 0.75);
    material.mrt_node = mrt_node;
    let mesh = Mesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), material);
    scene.add(&mesh);

    (scene, camera)
}

/// The pass's own MRT — `mrt( { output, bloomIntensity: float( 0 ) } )`, the
/// default each material overrides.
fn pass_mrt() -> three_rs::nodes::MrtNode {
    mrt(vec![
        ("output", output_property()),
        ("bloomIntensity", float(0.0)),
    ])
}

/// Render `scene` into `target` with `mrt` set, restoring both after, as
/// `PassNode.updateBefore()` does.
fn render_into(
    renderer: &mut Renderer,
    target: &RenderTarget,
    mrt_node: Option<three_rs::nodes::MrtNode>,
    scene: &mut Scene,
    camera: &mut PerspectiveCamera,
) {
    renderer.set_render_target(Some(target.clone()));
    renderer.set_mrt(mrt_node);
    renderer.render(scene, camera);
    renderer.set_mrt(None);
    renderer.set_render_target(None);
}

/// One colour attachment sampled into a fresh single-attachment target and read
/// back — the only way to see attachment 1, and a proof that it binds.
fn read_attachment(renderer: &mut Renderer, texture: &three_rs::Texture) -> Vec<f32> {
    read_node(renderer, texture_uv(texture, uv()))
}

fn read_node(renderer: &mut Renderer, node: NodeRef) -> Vec<f32> {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.depth_buffer = false;
    let probe = RenderTarget::new_with_options(SIZE, SIZE, options)
        .expect("HalfFloatType is a colour type");

    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    material.depth_test = false;
    material.depth_write = false;

    renderer.set_render_target(Some(probe.clone()));
    renderer.render_quad(&QuadMesh::new(material));
    renderer.set_render_target(None);

    renderer
        .read_target_pixels_rgba16f(&probe)
        .expect("the probe is rgba16float")
        .2
}

#[test]
fn mrt_writes_every_attachment() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    the_material_mrt_beats_the_pass_default(&mut renderer);
    a_pass_with_no_mrt_writes_every_attachment(&mut renderer);
    an_unnamed_target_takes_the_materials_output(&mut renderer);
    without_an_mrt_every_attachment_blends_as_the_material(&mut renderer);
    an_attachment_is_created_only_by_asking_for_it(&mut renderer);
}

/// The whole of selective bloom's scene pass: attachment 0 gets the material's
/// colour and attachment 1 gets `bloomIntensity`, which is the material's
/// `uniform( 0.75 )` and *not* the pass's `float( 0 )`.
///
/// 0.75 is exactly representable in binary16 and is neither of the values a
/// mistake would produce: 0 is the pass default winning the merge, and the
/// clear is `( 0, 0, 0, 1 )`.
fn the_material_mrt_beats_the_pass_default(renderer: &mut Renderer) {
    let target = pass_target();
    let bloom_texture = target.add_texture("bloomIntensity");
    assert_eq!(target.attachment_names(), ["output", "bloomIntensity"]);
    assert_eq!(target.textures().len(), 2);

    let (mut scene, mut camera) = scene_with(Some(mrt(vec![(
        "bloomIntensity",
        uniform_value(Type::F32, vec![0.75]),
    )])));
    render_into(renderer, &target, Some(pass_mrt()), &mut scene, &mut camera);

    // Attachment 0 is the material's colour, untouched by the MRT: three's own
    // `output.m0 = Output` is the standard flow's result.
    let colour = renderer
        .read_target_pixels_rgba16f(&target)
        .expect("the pass target is rgba16float")
        .2;
    assert_eq!(centre(&colour), [0.25, 0.5, 0.75, 1.0]);

    // Attachment 1 is `vec4<f32>( bloomIntensity )` — the scalar splat
    // `NodeBuilder.format()` puts on an `f32` member of a `vec4` output.
    let bloom = read_attachment(renderer, &bloom_texture);
    assert_eq!(centre(&bloom), [0.75, 0.75, 0.75, 0.75]);
}

/// With no MRT on the renderer the target's several textures are enough for
/// `NodeMaterial.setup()` to build one: a material's own `mrtNode` is honoured,
/// and an attachment nothing names is written zero over the clear's `( 0, 0, 0,
/// 1 )`.
fn a_pass_with_no_mrt_writes_every_attachment(renderer: &mut Renderer) {
    let material_mrt = mrt(vec![(
        "bloomIntensity",
        uniform_value(Type::F32, vec![0.75]),
    )]);
    for (mrt_node, expected) in [(Some(material_mrt), [0.75; 4]), (None, [0.0; 4])] {
        let target = pass_target();
        let bloom_texture = target.add_texture("bloomIntensity");
        let (mut scene, mut camera) = scene_with(mrt_node);
        render_into(renderer, &target, None, &mut scene, &mut camera);

        let colour = renderer
            .read_target_pixels_rgba16f(&target)
            .expect("the pass target is rgba16float")
            .2;
        assert_eq!(centre(&colour), [0.25, 0.5, 0.75, 1.0]);

        let bloom = read_attachment(renderer, &bloom_texture);
        assert_eq!(centre(&bloom), expected);
    }
}

/// A plain `RenderTarget`'s textures are named `''`, so the MRT's `output` is
/// not what its first attachment gets: the material's output is.
fn an_unnamed_target_takes_the_materials_output(renderer: &mut Renderer) {
    for (name, expected) in [("", [0.25, 0.5, 0.75, 1.0]), ("output", [0.5; 4])] {
        let target = pass_target();
        target.set_texture_name(0, name);
        let (mut scene, mut camera) = scene_with(None);
        let node = mrt(vec![("output", float(0.5))]);
        render_into(renderer, &target, Some(node), &mut scene, &mut camera);

        let colour = renderer
            .read_target_pixels_rgba16f(&target)
            .expect("the pass target is rgba16float")
            .2;
        assert_eq!(centre(&colour), expected, "attachment 0 named {name:?}");
    }
}

/// `renderObject.context.mrt === null` gives every attachment the material's
/// blending; with an MRT an attachment it sets no blend mode for has none.
///
/// The material is half transparent, so a `NormalBlending` of its `glow`,
/// `vec4( 0.5 )`, over the clear's `( 0, 0, 0, 1 )` is `( 0.25, 0.25, 0.25, 1 )`.
fn without_an_mrt_every_attachment_blends_as_the_material(renderer: &mut Renderer) {
    let cases = [
        (None, [0.25, 0.25, 0.25, 1.0]),
        (Some(mrt(vec![("output", output_property())])), [0.5; 4]),
    ];
    for (renderer_mrt, expected) in cases {
        let target = pass_target();
        let glow = target.add_texture("glow");
        let (_, mut camera) = scene_with(None);
        let mut material = MeshBasicNodeMaterial::new();
        material.transparent = true;
        material.opacity = 0.5;
        material.mrt_node = Some(mrt(vec![("glow", float(0.5))]));
        let mut scene = Scene::new();
        scene.add(&Mesh::new(
            Rc::new(plane_geometry(20.0, 20.0, 1, 1)),
            material,
        ));
        render_into(renderer, &target, renderer_mrt, &mut scene, &mut camera);
        assert_eq!(centre(&read_attachment(renderer, &glow)), expected);
    }
}

/// `MRTNode.setup()` reads only the outputs its attachments are named after, so a pass whose MRT names an output nothing ever asked
/// `getTextureNode()` for renders single-attachment — in three.js too.
fn an_attachment_is_created_only_by_asking_for_it(renderer: &mut Renderer) {
    let target = pass_target();
    assert_eq!(target.attachment_names(), ["output"]);

    let (mut scene, mut camera) = scene_with(Some(mrt(vec![(
        "bloomIntensity",
        uniform_value(Type::F32, vec![0.75]),
    )])));
    render_into(renderer, &target, Some(pass_mrt()), &mut scene, &mut camera);

    let colour = renderer
        .read_target_pixels_rgba16f(&target)
        .expect("the pass target is rgba16float")
        .2;
    assert_eq!(centre(&colour), [0.25, 0.5, 0.75, 1.0]);
}

/// A 3×3 plane turned 45° about the view axis, five units from the camera: a
/// diamond whose diagonal edges cross texels, so a 4× MSAA render resolves
/// some of them to partial coverage and a single-sampled one cannot.
///
/// `pass( scene, camera, { samples } )` over it with selective bloom's
/// two-attachment MRT, `bloomIntensity` a constant 0.75 over the clear's 0.
fn diamond_pass(samples: Option<u32>) -> PassNode {
    let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 5.0);
    camera.look_at(&Vector3::ZERO);

    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(0.25, 0.5, 0.75);
    let mesh = Mesh::new(Rc::new(plane_geometry(3.0, 3.0, 1, 1)), material);
    mesh.borrow_mut()
        .set_rotation(0.0, 0.0, std::f64::consts::FRAC_PI_4);
    scene.add(&mesh);

    let mut options = PassOptions::default();
    options.samples = samples;
    let pass = PassNode::new_with_options(options);
    pass.set_scene(Rc::new(RefCell::new(scene)), Rc::new(RefCell::new(camera)));
    pass.set_mrt(mrt(vec![
        ("output", output_property()),
        ("bloomIntensity", float(0.75)),
    ]));
    pass
}

/// One frame of `pass`, composited into a probe as `( output.r,
/// bloomIntensity.r, -viewZ, 1 )`, checked against what a pass with or
/// without 4× MSAA draws.
///
/// The composite binds the depth attachment through `getViewZNode()`, so it
/// is built — its `texture_depth_2d` or `texture_depth_multisampled_2d` fixed
/// — before the pass's `updateBefore()` has rendered anything; a binding that
/// disagrees with the attachment fails validation. A fresh material is a
/// fresh build, which is when `PassNode.setup()` reads `options.samples`.
fn assert_draws(renderer: &mut Renderer, pass: &PassNode, msaa: bool) {
    let node = vec4_join(vec![
        pass.texture_node("output").x(),
        pass.texture_node("bloomIntensity").x(),
        pass.view_z_node("depth").negate(),
        float(1.0),
    ]);
    let pixels = read_node(renderer, node);
    assert_eq!(
        pass.depth_texture().is_multisample(),
        msaa,
        "depth attachment"
    );

    // Inside the diamond every sample is covered, so the resolve is exact.
    let [red, bloom, depth, _] = centre(&pixels);
    assert_eq!((red, bloom), (0.25, 0.75), "centre of both attachments");
    assert!(
        (depth - 5.0).abs() < 0.02,
        "-viewZ at the centre is {depth}, not 5"
    );

    // An edge texel between clear and full in *both* attachments: only a
    // multisampled render resolves to that.
    let partial = |value: f32, full: f32| value > 0.0 && value < full;
    let partial_coverage = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| partial(p[0], 0.25) && partial(p[1], 0.75));
    assert_eq!(partial_coverage, msaa, "partially covered edge texels");
}

fn renderer(antialias: bool) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.antialias = antialias;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer
}

/// `None` inherits either renderer's count. An explicit zero disables MSAA
/// even on an antialiased renderer.
#[test]
fn pass_samples_override_the_renderer() {
    for antialias in [false, true] {
        let mut renderer = renderer(antialias);
        assert_draws(&mut renderer, &diamond_pass(None), antialias);
        assert_draws(&mut renderer, &diamond_pass(Some(4)), true);
        assert_draws(&mut renderer, &diamond_pass(Some(0)), false);
    }
}
