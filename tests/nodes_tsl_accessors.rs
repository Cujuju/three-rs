//! The camera, view-frame and batch accessors, and the compute ids and storage
//! barrier, against three.js' own WGSL.
//!
//! `tests/fixtures/tsl_accessors/<probe>.wgsl` is three's fragment shader for
//! a probe of `tools/tsl_accessors_reference.mjs`, `.vertex.wgsl` its vertex
//! shader and `.compute.wgsl` a kernel. Counter-made names are renumbered,
//! and a `let nodeConstN` reads as the port's `nodeVarN` (`docs/nodes.md` §8).
//!
//! No GPU: this reads the generated WGSL.

use std::collections::HashMap;

use three_rs::geometries::plane_geometry;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext, Side};
use three_rs::math::Matrix4;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{ComputeFlow, NodeBuilder, NodeProgram, NodeRef, Type};
use three_rs::objects::BatchedMesh;

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/tsl_accessors/{name}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn build(material: &MeshBasicNodeMaterial, ctx: &SetupContext) -> NodeProgram {
    NodeBuilder::new()
        .with_array_cameras(ctx.array_cameras)
        .build(&setup(material, ctx, None))
}

fn with_fragment(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    material
}

/// `text` on one line, comments and `let`s dropped, and each counter-made
/// name renumbered by first appearance.
fn canonical(text: &str) -> String {
    const COUNTED: [(&str, &str); 6] = [
        ("nodeVarying", "nodeVarying"),
        ("nodeVar", "local"),
        ("nodeConst", "local"),
        ("nodeUniform", "nodeUniform"),
        ("nodeAttribute", "nodeAttribute"),
        ("NodeBuffer_", "NodeBuffer_"),
    ];
    let mut seen: HashMap<&str, Vec<String>> = HashMap::new();
    let mut out = String::new();
    let mut rename = |word: &str| -> String {
        for (prefix, name) in COUNTED {
            let Some(tail) = word.strip_prefix(prefix) else {
                continue;
            };
            let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                continue;
            }
            let id = word[..prefix.len() + digits].to_string();
            let ids = seen.entry(name).or_default();
            let n = ids.iter().position(|i| *i == id).unwrap_or_else(|| {
                ids.push(id);
                ids.len() - 1
            });
            return format!("{name}{n}{}", &tail[digits..]);
        }
        word.to_string()
    };
    for line in text.lines() {
        let line = line.split("//").next().unwrap().trim();
        let line = line.strip_prefix("let ").unwrap_or(line);
        let mut word = String::new();
        for c in line.chars().chain([' ']) {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                out.push_str(&rename(&std::mem::take(&mut word)));
                out.push(c);
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn between<'a>(wgsl: &'a str, from: &str, to: &str) -> &'a str {
    let start = wgsl
        .find(from)
        .unwrap_or_else(|| panic!("no {from:?}\n{wgsl}"));
    let end = wgsl[start..]
        .find(to)
        .unwrap_or_else(|| panic!("no {to:?}\n{wgsl}"));
    &wgsl[start..start + end]
}

/// The statements of a fragment `main`.
fn body(wgsl: &str) -> String {
    canonical(between(wgsl, "// flow", "return output;"))
}

#[track_caller]
fn assert_fragment(name: &str, program: &NodeProgram) {
    let ours = &program.fragment_wgsl;
    assert_eq!(body(ours), body(&fixture(name)), "{name}\n{ours}");
}

/// The `// uniforms` section and `main` together, so the binding's type, its
/// address space and every read of it are three's.
#[track_caller]
fn assert_uniforms_and_fragment(name: &str, program: &NodeProgram) {
    // Which group and binding a buffer lands on is the port's own (§8).
    let section = |wgsl: &str| {
        let uniforms = between(wgsl, "// uniforms", "// vars")
            .lines()
            .filter(|line| !line.starts_with("@binding"))
            .collect::<Vec<_>>()
            .join("\n");
        canonical(&(uniforms + "\n" + between(wgsl, "// flow", "return output;")))
    };
    let ours = &program.fragment_wgsl;
    assert_eq!(section(ours), section(&fixture(name)), "{name}\n{ours}");
}

#[test]
fn view_frames_match_three() {
    for (name, node) in [
        ("tangent_view_frame", tangent_view_frame()),
        ("bitangent_view_frame", bitangent_view_frame()),
    ] {
        let material = with_fragment(vec4_join(vec![node, float(1.0)]));
        assert_fragment(name, &build(&material, &SetupContext::default()));
    }
}

/// Both at once share one frame. Three writes the second product's scale
/// without the `vec3<f32>( … )` the first has; WGSL gives both one meaning.
#[test]
fn both_view_frames_share_their_derivatives() {
    let material = with_fragment(vec4_join(vec![
        tangent_view_frame().add(bitangent_view_frame()),
        float(1.0),
    ]));
    let ours = build(&material, &SetupContext::default()).fragment_wgsl;
    let bare = |wgsl: &str| {
        let body = body(wgsl);
        let (head, tail) = body
            .split_once("bitangentViewFrame = ")
            .expect("a bitangentViewFrame statement");
        let (statement, tail) = tail.split_once(';').unwrap();
        let statement = match statement.split_once("vec3<f32>( ") {
            Some((a, b)) => format!("{a}{}", b.replacen(" )", "", 1)),
            None => statement.to_string(),
        };
        format!("{head}bitangentViewFrame = {statement};{tail}")
    };
    assert_eq!(bare(&ours), bare(&fixture("view_frames")), "{ours}");
}

#[test]
fn camera_index_matches_three() {
    let material = with_fragment(vec4_join(vec![
        camera_index().to(Type::F32),
        float(0.0),
        float(0.0),
        float(1.0),
    ]));
    let mut ctx = SetupContext::default();
    assert_fragment("camera_index", &build(&material, &ctx));

    ctx.array_cameras = 2;
    let program = build(&material, &ctx);
    assert_fragment("camera_index", &program);
    let statement = "varyings.v_cameraIndex = cameraIndex.u_cameraIndex;";
    for wgsl in [&fixture("camera_index_array.vertex"), &program.vertex_wgsl] {
        assert_eq!(wgsl.matches(statement).count(), 1, "{wgsl}");
    }
}

#[test]
fn camera_viewport_matches_three() {
    let viewport = camera_viewport();
    let material = with_fragment(vec4_join(vec![viewport.xy(), viewport.zw()]));
    let mut ctx = SetupContext::default();
    assert_fragment("camera_viewport", &build(&material, &ctx));
    ctx.array_cameras = 2;
    assert_uniforms_and_fragment("camera_viewport_array", &build(&material, &ctx));
}

#[test]
fn batch_indirect_index_matches_three() {
    let mesh = BatchedMesh::new(2, 16, 24, MeshBasicNodeMaterial::new());
    let entry = {
        let mut object = mesh.borrow_mut();
        let batch = object.payload.batched_mesh_mut().unwrap();
        let id = batch.add_geometry(&plane_geometry(0.5, 0.5, 1, 1));
        for _ in 0..2 {
            let instance = batch.add_instance(id);
            batch.set_matrix_at(instance, &Matrix4::identity());
        }
        batch.batch_entry(1)
    };
    let material = with_fragment(vec4_join(vec![
        batch_indirect_index().to(Type::F32),
        float(0.0),
        float(0.0),
        float(1.0),
    ]));
    let ctx = SetupContext {
        batch: Some(entry),
        ..SetupContext::default()
    };
    let program = build(&material, &ctx);
    assert_fragment("batch_indirect_index", &program);
    // The varying's declaration: flat, as an integer must be.
    for wgsl in [&fixture("batch_indirect_index"), &program.fragment_wgsl] {
        assert!(
            wgsl.contains("@interpolate(flat, either) vBatchIndirectId : u32"),
            "{wgsl}"
        );
    }
}

/// Three writes `enable subgroups;` and `subgroupSize` into every kernel on a
/// device with the feature; the port only where one is used (§84.2).
fn canonical_kernel(wgsl: &str) -> String {
    canonical(
        &wgsl
            .replace("enable subgroups;", "")
            .replace(",\n\t@builtin( subgroup_size ) subgroupSize : u32", ""),
    )
}

#[test]
fn compute_ids_and_storage_barrier_match_three() {
    let out = || instanced_array(64, Type::U32).element(instance_index());
    let sum = |id: NodeRef| id.x().add(id.y()).add(id.z());
    for (name, statements) in [
        ("global_id", vec![out().assign(sum(global_id()))]),
        ("local_id", vec![out().assign(sum(local_id()))]),
        (
            "storage_barrier",
            vec![out().assign(instance_index()), storage_barrier()],
        ),
    ] {
        let mut flow = ComputeFlow::new(statements, 64);
        flow.name = Some(name.to_string());
        let program = NodeBuilder::new().build_compute(&flow);
        assert!(!program.subgroups, "{name} must work without subgroups");
        let ours = program.wgsl;
        let theirs = fixture(&format!("{name}.compute"));
        assert_eq!(
            canonical_kernel(&ours),
            canonical_kernel(&theirs),
            "{name}\n{ours}"
        );
    }
}

/// `BuiltinNode.generate()` returns the name and `negateOnBackSide()` picks
/// its arm from the side.
#[test]
fn builtin_and_back_side_write_what_three_writes() {
    let value = builtin("fragCoord.x");
    assert_eq!(value.ty(), Type::F32);
    for (side, wanted) in [
        (Side::Front, "vec4<f32>( fragCoord.x )"),
        (Side::Back, "vec4<f32>( ( fragCoord.x * -1.0 ) )"),
    ] {
        let material = with_fragment(negate_on_back_side(value.clone(), side).to(Type::Vec4));
        let wgsl = build(&material, &SetupContext::default()).fragment_wgsl;
        assert!(body(&wgsl).contains(wanted), "{wgsl}");
    }
    let material = with_fragment(negate_on_back_side(value, Side::Double).to(Type::Vec4));
    let wgsl = build(&material, &SetupContext::default()).fragment_wgsl;
    assert!(body(&wgsl).contains("isFront"), "{wgsl}");
}

#[test]
fn bitcast_widens_a_scalar_type_to_the_values_length() {
    assert_eq!(bitcast(vec3(1.0, 2.0, 3.0), Type::U32).ty(), Type::UVec3);
    assert_eq!(bitcast(float(1.0), Type::I32).ty(), Type::I32);
}

#[test]
#[should_panic(expected = "three-rs: bitcast from")]
fn bitcast_refuses_another_length() {
    bitcast(vec3(1.0, 2.0, 3.0), Type::UVec2);
}
