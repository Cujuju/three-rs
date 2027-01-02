//! The WGSL gate for issue #166's two rungs: what the node system generates
//! for `webgpu_compute_texture`'s kernel and material and for
//! `webgpu_volume_perlin`'s raymarch — and since, for `webgpu_texturegrad`'s
//! gradient taps and `webgpu_textures_2d-array`'s layer — against three.js' own dumps of the same
//! pages (`tests/fixtures/textures/`, verbatim output of
//! `tools/dump-webgpu.mjs`: `volume_perlin`, `volume_cloud` and `textures_2d_array` at r188, where `hitBox` is a
//! function, the others at 5f610f5).
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8:
//!
//! - the banner line, and the compute template's `enable subgroups;` and
//!   `@builtin( subgroup_size )` parameter;
//! - the numbers in `nodeUniformN` / `nodeVarN` / `nodeVaryingN` /
//!   `nodeConstN` / `fnN`, renumbered on both sides by order of first appearance;
//! - lines that are empty or only whitespace. Three leaves an indented blank
//!   line after the last statement of every `If` body and an empty
//!   `// directives` block in a render stage; the port leaves neither.
//!
//! The render stages are compared from `// flow` to `DiffuseColor = …`, the
//! part the page's `colorNode` generates, plus the whole uniform block; the
//! rest is the material tail every rung already shares, whose one difference
//! here (three's `let nodeConstN` for the output value where the port has a
//! var) is §8's "Usage-promoted temps".

use std::collections::HashMap;

#[path = "wgsl/functions.rs"]
mod functions;
use functions::{functions, missing};

use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::wgsl::TextureKind;
use three_rs::nodes::{BindingDesc, NodeBuilder};
use three_rs::Texture;

#[path = "../examples/webgpu_compute_texture.rs"]
#[allow(dead_code)]
mod compute_texture;
#[path = "../examples/webgpu_compute_texture_3d.rs"]
#[allow(dead_code)]
mod compute_texture_3d;
#[path = "../examples/webgpu_compute_texture_pingpong.rs"]
#[allow(dead_code)]
mod compute_texture_pingpong;
#[path = "../examples/webgpu_texturegather.rs"]
#[allow(dead_code)]
mod texturegather;
#[path = "../examples/webgpu_texturegrad.rs"]
#[allow(dead_code)]
mod texturegrad;
#[path = "../examples/webgpu_textures_2d-array.rs"]
#[allow(dead_code)]
mod textures_2d_array;
#[path = "../examples/webgpu_volume_cloud.rs"]
#[allow(dead_code)]
mod volume_cloud;
#[path = "../examples/webgpu_volume_perlin.rs"]
#[allow(dead_code)]
mod volume_perlin;

/// Apply the rules in the module comment.
fn canonical(wgsl: &str) -> String {
    let mut out: String = wgsl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| *line != "// directives" && *line != "enable subgroups;")
        .map(|line| {
            if line.ends_with("- Node System") {
                "// Node System"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    out = out.replace(
        ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
        " ) {",
    );

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar", "nodeConst", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// The lines of `wgsl` from the one starting with `from` up to and including
/// the first one after it starting with `to`.
fn section(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?}"));
    lines[start..=end].join("\n")
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    if a == b {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in a.lines().zip(b.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left:?}\n  three: {right:?}\n",
                i + 1
            ));
        }
    }
    if a.lines().count() != b.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            a.lines().count(),
            b.lines().count()
        ));
    }
    panic!("{what}: generated WGSL differs from three.js\n{report}");
}

/// `computeTexture( { storageTexture } ).compute( width * height )` — the
/// whole module, `texture_storage_2d<rgba8unorm, write>` and `textureStore`
/// included.
#[test]
fn compute_texture_kernel_matches_three() {
    let storage = Texture::storage(compute_texture::WIDTH, compute_texture::HEIGHT);
    let program = NodeBuilder::new().build_compute(&compute_texture::compute_texture(&storage));
    assert_same(
        &program.wgsl,
        include_str!("fixtures/textures/compute_texture.compute.wgsl"),
        "compute_texture kernel",
    );
    // `ceil( 512 * 512 / 64 )`.
    assert_eq!(program.dispatch, [4096, 1, 1]);

    // The storage binding reaches the layout as a write-only 2D storage
    // texture of the texture's own format, with no sampler beside it.
    let bindings: Vec<_> = program.groups.iter().flatten().collect();
    assert!(!bindings
        .iter()
        .any(|b| matches!(b, BindingDesc::Sampler { .. })));
    let kinds: Vec<TextureKind> = bindings
        .iter()
        .filter_map(|b| match b {
            BindingDesc::Texture { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        [TextureKind::Storage {
            format: wgpu::TextureFormat::Rgba8Unorm,
            access: three_rs::nodes::StorageAccess::WriteOnly,
            dimension: wgpu::TextureViewDimension::D2,
        }]
    );
}

/// The plane's `texture( storageTexture )`: an ordinary sampled
/// `texture_2d<f32>` with a sampler — the same texture, a different binding
/// from the kernel's.
#[test]
fn compute_texture_material_matches_three() {
    let storage = Texture::storage(compute_texture::WIDTH, compute_texture::HEIGHT);
    let material = compute_texture::material(&storage);
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/compute_texture.fragment.wgsl");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "compute_texture fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "compute_texture fragment flow",
    );
}

/// `webgpu_compute_texture_pingpong`'s two kernels as whole modules: the hash
/// noise with its `vec2` seed uniform, and the blur, which binds one
/// `rgba16float` storage texture to write and another to read, and loads five
/// texels through signed coordinates. The second direction is the same WGSL
/// over the swapped pair.
#[test]
fn compute_texture_pingpong_kernels_match_three() {
    use compute_texture_pingpong::{compute_init, compute_ping_pong, HEIGHT, WIDTH};
    use three_rs::nodes::node::TextureSource;
    use three_rs::nodes::{tsl::uniform_settable, StorageAccess, Type};

    let (ping, pong) = (
        Texture::storage(WIDTH, HEIGHT),
        Texture::storage(WIDTH, HEIGHT),
    );
    for texture in [&ping, &pong] {
        texture.set_texture_type(three_rs::TextureType::HalfFloat);
    }

    let (seed, _) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let program = NodeBuilder::new().build_compute(&compute_init(&ping, &seed));
    assert_same(
        &program.wgsl,
        include_str!("fixtures/textures/compute_texture_pingpong_init.compute.wgsl"),
        "compute_texture_pingpong init kernel",
    );
    assert_eq!(program.dispatch, [4096, 1, 1]);

    let name = "Ping-Pong Texture / Update, Ping to Pong";
    let mut programs = Vec::new();
    for (read, write) in [(&ping, &pong), (&pong, &ping)] {
        let program = NodeBuilder::new().build_compute(&compute_ping_pong(read, write, name));
        assert_same(
            &program.wgsl,
            include_str!("fixtures/textures/compute_texture_pingpong_update.compute.wgsl"),
            "compute_texture_pingpong update kernel",
        );
        let bound: Vec<_> = program
            .groups
            .iter()
            .flatten()
            .filter_map(|b| match b {
                BindingDesc::Texture {
                    kind,
                    source: TextureSource::Storage(texture, _),
                    ..
                } => Some((*kind, texture.id())),
                _ => None,
            })
            .collect();
        let storage = |access| TextureKind::Storage {
            format: wgpu::TextureFormat::Rgba16Float,
            access,
            dimension: wgpu::TextureViewDimension::D2,
        };
        assert_eq!(
            bound,
            [
                (storage(StorageAccess::WriteOnly), write.id()),
                (storage(StorageAccess::ReadOnly), read.id()),
            ]
        );
        programs.push(program.wgsl);
    }
    assert_eq!(programs[0], programs[1]);
}

/// `webgpu_compute_texture_3d`'s kernel: the MaterialX noise library, `time`
/// in the render group, and a `textureStore` into a
/// `texture_storage_3d<rgba8unorm, write>`. Its 125000 workgroups do not fit
/// one dimension.
#[test]
fn compute_texture_3d_kernel_matches_three() {
    let size = compute_texture_3d::SIZE;
    let volume = three_rs::Data3DTexture::storage(size, size, size);
    let program = NodeBuilder::new().build_compute(&compute_texture_3d::compute_cloud(&volume));
    let three = include_str!("fixtures/textures/compute_texture_3d.compute.wgsl");

    assert_eq!(program.dispatch, [65535, 2, 1]);
    assert_same(
        &section(&program.wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "compute_texture_3d kernel uniforms",
    );
    // The noise library comes out in another order, so its functions are
    // matched by their text and the flow's one call by its place.
    let flow = |wgsl: &str| {
        let main = wgsl.find("@compute").expect("an entry point");
        section(&wgsl[main..], "// system", "textureStore")
    };
    assert_same(
        &flow(&program.wgsl),
        &flow(three),
        "compute_texture_3d kernel flow",
    );
    let ours = functions(&program.wgsl, str::to_string);
    let theirs = functions(three, str::to_string);
    let failures = missing(&ours, &theirs);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(ours.len(), theirs.len());
}

/// `transparentRaymarchingTexture` over the volume the kernel writes: three
/// taps a step, the `rgb` and `a` accumulation, `Break()`, and `setRGB()`.
#[test]
fn compute_texture_3d_fragment_matches_three() {
    let size = compute_texture_3d::SIZE;
    let volume = three_rs::Data3DTexture::storage(size, size, size);
    let (material, _) = compute_texture_3d::material(&volume);
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/compute_texture_3d.fragment.wgsl");

    assert_same(&program.fragment_wgsl, three, "compute_texture_3d fragment");
}

/// `opaqueRaymarchingTexture` on a `texture3D()`: the `hitBox` slab test, the
/// float-stepped `Loop`, the four-step bisection with `select`, the
/// `Texture3DNode.normal()` chain, `Break()`, and the `bool` uniform stored
/// as a `u32`.
#[test]
fn volume_perlin_fragment_matches_three() {
    let texture = volume_perlin::volume_texture();
    let material = volume_perlin::material(&texture);
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/volume_perlin.fragment.wgsl");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "volume_perlin fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "volume_perlin fragment flow",
    );
    // `hitBox`, the one layout function of the program.
    let ours = functions(&program.fragment_wgsl, str::to_string);
    let theirs = functions(three, str::to_string);
    let failures = missing(&ours, &theirs);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!((ours.len(), theirs.len()), (1, 1));
}

/// `transparentRaymarchingTexture`: the density tap with its `smoothstep`
/// written back over it, the two shading taps, the under-compositing into the
/// `vec4` the loop exits on, and `setRGB()` on the way out. The two `0.25`
/// uniforms are distinct members.
#[test]
fn volume_cloud_fragment_matches_three() {
    let texture = volume_cloud::volume_texture();
    let (material, _) = volume_cloud::material(&texture);
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/volume_cloud.fragment.wgsl");
    validate(&program.fragment_wgsl, "volume_cloud fragment");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "volume_cloud fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "volume_cloud fragment flow",
    );
}

/// `RaymarchingBox`'s two varyings: the camera in the box's local space and
/// the direction to the vertex from it. Three's dump puts the first through a
/// `let` before the varying write (§8, "Property-assignment temps"); the
/// values are the same expressions.
#[test]
fn volume_perlin_vertex_writes_the_ray_varyings() {
    let texture = volume_perlin::volume_texture();
    let material = volume_perlin::material(&texture);
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/volume_perlin.vertex.wgsl");

    let origin = "( object.nodeUniform0 * vec4<f32>( render.cameraPosition, 1.0 ) ).xyz;";
    assert!(three.contains(origin));
    assert!(program
        .vertex_wgsl
        .contains(&format!("\tvaryings.nodeVarying0 = {origin}")));
    assert!(three.contains("( position - varyings.nodeVarying0 );"),);
    assert!(program
        .vertex_wgsl
        .contains("\tvaryings.nodeVarying1 = ( position - varyings.nodeVarying0 );"));
}

/// `ImprovedNoise` through the page's `Uint8Array` fill: a checksum of the
/// whole 128³ volume, and three texels, computed by running the page's loop
/// under Node against three's `ImprovedNoise.js`. The checksum is
/// `( sum * 31 + byte ) >>> 0` over the bytes in order.
#[test]
fn volume_data_matches_three() {
    let data = volume_perlin::volume_data();
    assert_eq!(data.len(), 128 * 128 * 128);
    assert_eq!(data[0], 128);
    assert_eq!(data[12345], 143);
    assert_eq!(data[2_000_000], 119);
    let checksum = data.iter().fold(0u32, |sum, &b| {
        sum.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    assert_eq!(checksum, 2_534_957_684);
}

/// The same checksum over `webgpu_volume_cloud`'s fill, from the page's loop
/// run under Node against r188's `ImprovedNoise.js` and `Vector3.js`.
#[test]
fn cloud_volume_data_matches_three() {
    let data = volume_cloud::volume_data();
    assert_eq!(data.len(), 128 * 128 * 128);
    let checksum = data.iter().fold(0u32, |sum, &b| {
        sum.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    assert_eq!(checksum, 2_649_864_333);
}

/// Parse and validate a generated module the way wgpu will, so a binding or
/// builtin the generator gets wrong fails here rather than at pipeline
/// creation.
fn validate(wgsl: &str, what: &str) {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(wgsl)
        .unwrap_or_else(|e| panic!("{what}: {}\n{wgsl}", e.emit_to_string(wgsl)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{what}: {e:?}\n{wgsl}"));
}

/// `Storage3DTexture` on its own, without a page: a kernel that `textureStore`s into it through a
/// `vec3<u32>` coordinate, and a material that samples the same texture with
/// `texture3D( t, null, 0 )`. Both modules must validate, the kernel's binding
/// must be a write-only 3D storage texture of the texture's format, and the
/// material's a filterable `texture_3d<f32>` with a sampler.
#[test]
fn storage_3d_texture_is_written_and_sampled() {
    use three_rs::nodes::tsl::{
        float, instance_index, storage_texture_3d, texture_3d, texture_store, to_const, uint,
        vec3_join, vec4_join,
    };
    use three_rs::nodes::{ComputeFlow, StorageAccess, Type};
    use three_rs::Data3DTexture;

    let volume = Data3DTexture::storage(8, 8, 8);
    let storage = storage_texture_3d(&volume);
    let i = instance_index();
    let x = to_const(None, i.modulo(uint(8)));
    let y = to_const(None, i.div(uint(8)).modulo(uint(8)));
    let z = to_const(None, i.div(uint(64)));
    let value = vec4_join(vec![
        x.to(Type::F32).div(8.0),
        y.to(Type::F32).div(8.0),
        z.to(Type::F32).div(8.0),
        float(1.0),
    ]);
    let store = texture_store(&storage, vec3_join(vec![x, y, z]), value);
    let kernel = NodeBuilder::new().build_compute(&ComputeFlow::new(vec![store], 512));
    validate(&kernel.wgsl, "storage 3D kernel");
    assert!(kernel
        .wgsl
        .contains("texture_storage_3d<rgba8unorm, write>;"));
    assert!(kernel.wgsl.contains("vec3<u32>( "));
    assert_eq!(kernel.dispatch, [8, 1, 1]);
    let kinds: Vec<TextureKind> = kernel
        .groups
        .iter()
        .flatten()
        .filter_map(|b| match b {
            BindingDesc::Texture { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        [TextureKind::Storage {
            format: wgpu::TextureFormat::Rgba8Unorm,
            access: StorageAccess::WriteOnly,
            dimension: wgpu::TextureViewDimension::D3,
        }]
    );

    let mut material = three_rs::MeshBasicNodeMaterial::new();
    material.color_node =
        Some(texture_3d(&volume, float(0.0)).sample(three_rs::nodes::tsl::vec3s(0.5)));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    validate(&program.fragment_wgsl, "storage 3D sampled fragment");
    validate(&program.vertex_wgsl, "storage 3D sampled vertex");
    assert!(program.fragment_wgsl.contains("texture_3d<f32>;"));
    assert!(program.fragment_wgsl.contains("textureSampleLevel( "));
}

/// `webgpu_texturegrad`'s `colorNode`: four `textureSampleGrad` taps whose
/// gradient is a var an `If` zeroes, the white seam, and the page's two
/// usage-promoted `let`s. The texture is a stand-in; only its being a
/// filterable 2-D texture reaches the WGSL.
#[test]
fn texturegrad_fragment_matches_three() {
    let map = Texture::new(4, 4, Some(vec![0; 4 * 4 * 4]));
    let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
    material.color_node = Some(texturegrad::color_node(&map));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/texturegrad.fragment.wgsl");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "texturegrad fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "texturegrad fragment flow",
    );
}

/// `webgpu_textures_2d-array`'s `colorNode`: one layer of a `RedFormat`
/// `DataArrayTexture` at its default `NearestFilter`s, so `textureLoad` with
/// the layer before the level, no sampler, and the fetch narrowed to `.x`.
#[test]
fn textures_2d_array_fragment_matches_three() {
    let format = wgpu::TextureFormat::R8Unorm;
    let map = Texture::data_array(1, 1, 109, format, vec![0; 109]);
    let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
    material.color_node = Some(textures_2d_array::color_node(&map));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/textures_2d_array.fragment.wgsl");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "textures_2d_array fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "textures_2d_array fragment flow",
    );
}

/// `WGSLNodeBuilder.getNodeAccess()` keeps a read-write storage texture
/// read-write in the fragment stage (three.js e416bdcc36), and makes a
/// write-only one read-only there.
#[test]
fn a_read_write_storage_texture_stays_read_write_in_the_fragment_stage() {
    use three_rs::nodes::tsl::{storage_texture, uint, uvec2};
    use three_rs::nodes::StorageAccess;

    for (access, declared) in [
        (StorageAccess::ReadWrite, "read_write"),
        (StorageAccess::WriteOnly, "read"),
    ] {
        let storage = storage_texture(&Texture::storage(4, 4)).set_access(access);
        let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
        material.color_node = Some(storage.load(uvec2(uint(1), uint(2))));
        let flow = setup(&material, &SetupContext::default(), None);
        let program = NodeBuilder::new().build(&flow);
        assert!(
            program
                .fragment_wgsl
                .contains(&format!("texture_storage_2d<rgba8unorm, {declared}>;")),
            "{}",
            program.fragment_wgsl
        );
    }
}

/// `texture( map ).grad( dx, dy )` on a nearest-filtered map. The map is
/// unfilterable, so it has no sampler for `textureSampleGrad` to take, and
/// `generateTextureGrad()` falls back to `generateTexture()`'s `textureLoad`
/// (three.js 087f01f5d2).
#[test]
fn a_gradient_tap_of_an_unfilterable_map_is_a_texel_load() {
    use three_rs::nodes::tsl::{texture_grad, uv, vec2};
    use three_rs::textures::{MinFilter, TextureFilter};

    let map = Texture::new(4, 4, Some(vec![0; 4 * 4 * 4]));
    map.set_mag_filter(TextureFilter::Nearest);
    map.set_min_filter(MinFilter::Nearest);
    let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
    material.color_node = Some(texture_grad(&map, uv(), vec2(0.1, 0.0), vec2(0.0, 0.1)));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);

    validate(&program.fragment_wgsl, "unfilterable gradient fragment");
    assert!(program.fragment_wgsl.contains("textureLoad( "));
    assert!(!program.fragment_wgsl.contains("textureSampleGrad"));
    assert!(!program.fragment_wgsl.contains("_sampler"));
}

/// `webgpu_texturegather`'s `colorNode`: an `If`/`Else` between a
/// `textureGather` of the render target's colour and a `textureGatherCompare`
/// of its depth, both with an `ivec2( 0, 7 )` offset. The textures are
/// stand-ins; only their kinds reach the WGSL.
#[test]
fn texturegather_fragment_matches_three() {
    let color = Texture::new(4, 4, Some(vec![0; 4 * 4 * 4]));
    let depth = three_rs::DepthTexture::new();
    let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
    material.color_node = Some(texturegather::color_node(&color, &depth));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/textures/texturegather.fragment.wgsl");

    assert_same(
        &section(&program.fragment_wgsl, "// uniforms", "// vars"),
        &section(three, "// uniforms", "// vars"),
        "texturegather fragment uniforms",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(three, "// flow", "DiffuseColor = "),
        "texturegather fragment flow",
    );
}
