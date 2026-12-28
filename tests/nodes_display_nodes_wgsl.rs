//! The colour-space, viewport and depth nodes and the `TextureNode` binding
//! forms against three.js' own WGSL.
//!
//! `tests/fixtures/display_nodes/<probe>.wgsl` is three's fragment shader for
//! the probe of that name on `tools/dump-pages/display_nodes.html`
//! (`tools/dump-webgpu.mjs display_nodes --html …`). Each test builds the same
//! graph and compares `main`'s statements and the bindings they use. Names are
//! compared by order of first use, because the two builders number their
//! locals and uniforms differently (`docs/nodes.md` §8).
//!
//! Three makes one module of identical shaders, so a probe with the same
//! shader as an earlier one has no fixture. Its test names the earlier one.

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext, Side};
use three_rs::nodes::display::{
    barrel_mask, viewport_depth_texture, viewport_linear_depth, viewport_mip_texture_level,
    viewport_opaque_mip_texture, viewport_opaque_mip_texture_at, viewport_texture,
    viewport_texture_level,
};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{NodeBuilder, NodeProgram, NodeRef, Type};
use three_rs::textures::{DataArrayTexture, Wrapping};
use three_rs::{
    pass, pass_texture, ColorSpace, CubeTexture, DepthTexture, MinFilter, PerspectiveCamera, Scene,
    Texture, TextureFilter,
};

fn program(node: NodeRef, side: Side, orthographic: bool) -> NodeProgram {
    let mut material = MeshBasicNodeMaterial::new();
    material.side = side;
    material.fragment_node = Some(node);
    let ctx = SetupContext {
        orthographic,
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(&material, &ctx, None))
}

/// Renames every `{prefix}{digits}` by order of first appearance.
fn renumber(text: &str, prefixes: &[&str], to: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let name = prefixes.iter().find_map(|prefix| {
            let digits = rest.strip_prefix(prefix)?;
            let digits = digits.bytes().take_while(u8::is_ascii_digit).count();
            (digits > 0).then(|| &rest[..prefix.len() + digits])
        });
        let Some(name) = name else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        let index = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        out.push_str(&format!("{to}{index}"));
        rest = &rest[name.len()..];
    }
    out
}

/// `main`'s statements, then the type of each texture and sampler, in the
/// order `main` first uses them, and the output struct.
fn canonical(wgsl: &str) -> String {
    let start = wgsl.find("// flow").expect("a flow");
    let end = start + wgsl[start..].find("return output;").expect("a return");
    let mut text = wgsl[start..end]
        .replace("// flow", "")
        .replace("// code", "")
        .replace("// result", "")
        .replace("let nodeConst", "nodeConst");
    let mut bindings: Vec<(usize, String)> = wgsl
        .lines()
        .filter_map(|line| {
            let (name, ty) = line.split_once("var ")?.1.split_once(" : ")?;
            let used = text.find(&format!("{name},"))?;
            (line.starts_with("@binding")).then(|| (used, format!("\n{name} : {ty}")))
        })
        .collect();
    bindings.sort();
    text.extend(bindings.into_iter().map(|(_, binding)| binding));
    if wgsl.contains("@builtin( frag_depth ) depth : f32") {
        text.push_str(" writes frag_depth");
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = renumber(&text, &["nodeConst", "nodeVarying", "nodeVar"], "v");
    renumber(&text, &["nodeUniform"], "u")
}

fn assert_program(fixture: &str, program: &NodeProgram) {
    let path = format!(
        "{}/tests/fixtures/display_nodes/{fixture}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(
        canonical(&program.fragment_wgsl),
        canonical(&theirs),
        "{fixture}\n--- port ---\n{}",
        program.fragment_wgsl
    );
}

fn assert_matches(fixture: &str, node: NodeRef) {
    assert_program(fixture, &program(node, Side::Front, false));
}

/// The node under a perspective and under an orthographic camera.
fn assert_cameras(perspective: &str, orthographic: &str, node: impl Fn() -> NodeRef) {
    assert_program(perspective, &program(node(), Side::Front, false));
    assert_program(orthographic, &program(node(), Side::Front, true));
}

fn source() -> NodeRef {
    vec4_join(vec![uv(), float(0.0), float(1.0)])
}

fn grey(value: NodeRef) -> NodeRef {
    vec4_join(vec![value.to(three_rs::nodes::Type::Vec3), float(1.0)])
}

fn map() -> Texture {
    let map = Texture::new(16, 16, Some(vec![0; 16 * 16 * 4]));
    map.set_min_filter(MinFilter::LinearMipmapLinear);
    map.set_mag_filter(TextureFilter::Linear);
    map
}

#[test]
fn color_spaces_convert_as_three_does() {
    use ColorSpace::*;
    assert_matches(
        "color_space_srgb_to_working",
        color_space_to_working(source(), Srgb),
    );
    assert_matches(
        "color_space_working_to_srgb",
        working_to_color_space(source(), Srgb),
    );
    assert_matches(
        "color_space_p3_to_srgb",
        convert_color_space(source(), DisplayP3, Srgb),
    );
    assert_matches(
        "color_space_working_to_rec2020",
        working_to_color_space(source(), LinearRec2020),
    );
    // Equal spaces, and no space, convert nothing.
    for (from, to) in [(Srgb, Srgb), (NoColorSpace, Srgb), (Srgb, NoColorSpace)] {
        assert_matches(
            "color_space_convert_same",
            convert_color_space(source(), from, to),
        );
    }
}

/// The node is built before any material has it, and still sees that
/// material's side.
#[test]
fn negate_on_back_side_reads_the_material() {
    for (fixture, side) in [
        ("negate_on_back_side_front", Side::Front),
        ("negate_on_back_side_back", Side::Back),
        ("negate_on_back_side_double", Side::Double),
    ] {
        let node = vec4_join(vec![negate_on_back_side(normal_local()), float(1.0)]);
        assert_program(fixture, &program(node, side, false));
    }
}

#[test]
fn viewport_textures_match() {
    assert_matches("viewport_texture", viewport_texture());
    assert_matches(
        "viewport_texture_level",
        viewport_texture_level(uv(), float(2.0)),
    );
    // three: viewport_mip_texture, the same shader.
    assert_matches(
        "viewport_texture_level",
        viewport_mip_texture_level(uv(), float(2.0)),
    );
    assert_matches(
        "viewport_opaque_mip_texture",
        viewport_opaque_mip_texture_at(uv()).add(viewport_opaque_mip_texture()),
    );
    assert_matches("viewport_depth_texture", grey(viewport_depth_texture()));
}

/// `ViewportDepthNode` picks its formula from the camera. The second fixture
/// of each pair is the earlier probe three's orthographic one shares.
#[test]
fn depth_nodes_follow_the_camera() {
    assert_cameras("depth", "linear_depth", || grey(depth()));
    assert_cameras("linear_depth", "linear_depth", || grey(linear_depth()));
    assert_cameras("linear_depth_value", "linear_depth_value_ortho", || {
        grey(linear_depth_of(uv().x()))
    });
    assert_cameras("viewport_linear_depth", "viewport_depth_texture", || {
        grey(viewport_linear_depth())
    });
}

#[test]
fn depth_assign_writes_the_fragment_depth() {
    assert_matches(
        "depth_assign",
        block(vec![depth().assign(uv().x())], source()),
    );
}

#[test]
fn pass_texture_samples_the_pass() {
    let scene = std::rc::Rc::new(std::cell::RefCell::new(Scene::new()));
    let camera = std::rc::Rc::new(std::cell::RefCell::new(PerspectiveCamera::new(
        50.0, 1.0, 0.1, 100.0,
    )));
    let scene_pass = pass(scene, camera);
    let target = scene_pass.texture();
    assert_matches("pass_texture", pass_texture(&scene_pass, &target));
}

/// Two `uniformTexture()`s of one map are two bindings, and neither merges
/// with `texture( map )`; samples of one share its binding and its matrix.
#[test]
fn uniform_textures_do_not_merge() {
    let map = map();
    assert_matches(
        "texture_merged",
        texture(&map).add(texture_uv(&map, uv().mul(2.0))),
    );
    let (a, b) = (uniform_texture(&map), uniform_texture(&map));
    let node = a
        .node()
        .add(b.sample(uv().mul(2.0)))
        .add(a.sample(uv().mul(3.0)))
        .add(texture(&map));
    assert_matches("uniform_texture", node);
}

#[test]
fn cube_textures_default_to_the_reflection() {
    let map = CubeTexture::new(Vec::new());
    assert_matches("cube_texture_base", cube_texture_base(&map));
    let (a, b) = (uniform_cube_texture(&map), uniform_cube_texture(&map));
    let direction = vec3_join(vec![uv(), float(1.0)]);
    assert_matches(
        "uniform_cube_texture",
        a.node().add(b.node()).add(cube_texture(&map, direction)),
    );
}

#[test]
fn texture_load_takes_a_level() {
    let coord = || ivec2(1, 2);
    assert_matches("texture_load", texture_load(&map(), coord()));
    assert_matches(
        "texture_load_level",
        texture_load_level(&map(), coord(), int(3)),
    );
    let layers = DataArrayTexture::new(vec![0.0; 16 * 16 * 2 * 4], 16, 16, 2);
    assert_matches(
        "texture_load_array_level",
        texture_load_array_level(&layers, coord(), int(1), int(1)),
    );
}

#[test]
fn samplers_are_wgsl_arguments() {
    let sample = wgsl_fn(
        "fn sampleWith( tex : texture_2d<f32>, tex_sampler : sampler, coord : vec2<f32> ) -> vec4<f32> {
            return textureSample( tex, tex_sampler, coord );
        }",
        vec![],
    );
    let map = map();
    assert_matches(
        "sampler",
        call_wgsl(
            &sample,
            vec![
                ("tex", texture(&map)),
                ("tex_sampler", sampler(&map)),
                ("coord", uv()),
            ],
        ),
    );
    let compare = wgsl_fn(
        "fn compareWith( tex : texture_depth_2d, tex_sampler : sampler_comparison, coord : vec2<f32>, z : f32 ) -> vec4<f32> {
            return vec4<f32>( textureSampleCompare( tex, tex_sampler, coord, z ) );
        }",
        vec![],
    );
    let depth = sampler_comparison(&DepthTexture::new());
    assert_matches(
        "sampler_comparison",
        call_wgsl(
            &compare,
            vec![
                ("tex", depth.clone()),
                ("tex_sampler", depth),
                ("coord", uv()),
                ("z", uv().x()),
            ],
        ),
    );
}

/// `barrelMask()` of `examples/jsm/tsl/display/CRT.js`, which no example uses.
#[test]
fn barrel_mask_matches() {
    assert_matches("barrel_mask", barrel_mask(uv().mul(2.0)).to(Type::Vec4));
}

/// A two-channel texture's fetch is narrowed to the node's `vec2`.
#[test]
fn texture_load_narrows_two_channels() {
    let map = map();
    map.set_format(wgpu::TextureFormat::Rg16Float);
    let node = texture_load_level(&map, ivec2(1, 2), int(3));
    let wgsl = program(vec4_join(vec![node, vec2(0.0, 1.0)]), Side::Front, false).fragment_wgsl;
    assert!(wgsl.contains("u32( 3.0 ) ).xy;"), "{wgsl}");
}

/// With no sampler the wrapping is in the shader, so it cannot be swapped.
#[test]
#[should_panic(expected = "needs a different shader")]
fn uniform_texture_refuses_other_wrapping_without_a_sampler() {
    let nearest = |wrapping| {
        let map = map();
        map.set_min_filter(MinFilter::Nearest);
        map.set_mag_filter(TextureFilter::Nearest);
        map.set_wrapping(wrapping, wrapping);
        map
    };
    uniform_texture(&nearest(Wrapping::ClampToEdge)).set_value(&nearest(Wrapping::Repeat));
}

#[test]
#[should_panic(expected = "needs a different shader")]
fn uniform_texture_preserves_float32_fallback_wrapping() {
    let a = Texture::data_r32float(1, 1, &[0.]);
    let b = Texture::data_r32float(1, 1, &[1.]);
    b.set_wrapping(Wrapping::Repeat, Wrapping::ClampToEdge);
    uniform_texture(&a).set_value(&b);
}
