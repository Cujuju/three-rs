//! `buffer()`, `instance()`, the camera and view-frame accessors, and the
//! compute ids and storage barrier, against three.js' own WGSL.
//!
//! `tests/fixtures/tsl_accessors/<probe>.wgsl` is three's fragment shader for
//! a probe of `tools/tsl_accessors_reference.mjs`, `.vertex.wgsl` its vertex
//! shader and `.compute.wgsl` a kernel. Counter-made names are renumbered,
//! and a `let nodeConstN` reads as the port's `nodeVarN` (`docs/nodes.md` §8).
//!
//! No GPU: this reads the generated WGSL.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::core::{ArrayKind, StorageBufferAttribute};
use three_rs::geometries::plane_geometry;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Matrix4;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{BindingDesc, ComputeFlow, NodeBuilder, NodeProgram, NodeRef, Type};
use three_rs::objects::{BatchedMesh, InstancedBufferAttribute, InstancedMesh};

/// Matrices of 64 bytes past `maxUniformBufferBindingSize`.
const OVER_UNIFORM_LIMIT: usize = 2000;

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
fn buffer_matches_three() {
    let palette = buffer(vec![0.0f32; 16], Type::Vec4, 4);
    let material = with_fragment(palette.element(uv().x().mul(4.0).to(Type::I32)));
    let program = build(&material, &SetupContext::default());
    assert_uniforms_and_fragment("buffer_vec4", &program);

    let matrices = buffer(vec![0.0f32; 32], Type::Mat4, 2);
    let point = vec4_join(vec![uv(), float(0.0), float(1.0)]);
    let material = with_fragment(matrices.element(int(1)).mul(point));
    let program = build(&material, &SetupContext::default());
    assert_uniforms_and_fragment("buffer_mat4", &program);
}

#[test]
#[should_panic(expected = "16-byte stride")]
fn buffer_refuses_a_type_a_uniform_array_cannot_hold() {
    buffer(vec![0.0f32; 4], Type::F32, 4);
}

#[test]
#[should_panic(expected = "three-rs: buffer()")]
fn buffer_refuses_a_short_array() {
    buffer(vec![0.0f32; 12], Type::Vec4, 4);
}

#[test]
fn previous_instance_transform_precedes_the_current_position_node() {
    use three_rs::materials::MrtContext;
    use three_rs::nodes::{mrt, velocity::velocity};

    let mut material = MeshBasicNodeMaterial::new();
    material.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)));
    let ctx = SetupContext {
        instance_count: Some(1),
        instanced: true,
        mrt: Some(MrtContext {
            node: mrt(vec![
                ("output", output_property()),
                ("velocity", velocity()),
            ]),
            attachments: vec!["output".into(), "velocity".into()],
            output_types: Vec::new(),
        }),
        ..SetupContext::default()
    };
    let vertex = build(&material, &ctx).vertex_wgsl;
    let assignments = |name: &str| {
        vertex
            .lines()
            .enumerate()
            .filter_map(|(i, line)| line.trim_start().starts_with(name).then_some(i))
            .collect::<Vec<_>>()
    };
    let current = assignments("positionLocal =");
    let previous = assignments("positionPrevious =");
    // Geometry, matrix, then the node only on the current position.
    assert_eq!(current.len(), 3, "{vertex}");
    assert_eq!(previous.len(), 2, "{vertex}");
    assert!(
        current[1] < previous[1] && previous[1] < current[2],
        "{vertex}"
    );
}

#[test]
fn shared_position_expression_reads_the_final_world_position() {
    let d = position_world().x().mul(0.5);
    let mut material = MeshBasicNodeMaterial::new();
    material.position_node =
        Some(position_local().add(vec3_join(vec![d.clone(), float(0.0), float(0.0)])));
    material.color_node = Some(vec3_join(vec![
        to_varying(Some("finalOffset"), d),
        float(0.0),
        float(0.0),
    ]));
    let vertex = build(&material, &SetupContext::default()).vertex_wgsl;
    let varying = vertex
        .lines()
        .find(|line| line.contains("varyings.finalOffset ="))
        .unwrap();
    assert!(
        varying.contains("v_positionWorld") && !varying.contains("POSITION_"),
        "{vertex}"
    );
    assert!(
        vertex.find("POSITION_v_positionWorld =").unwrap()
            < vertex.rfind("positionLocal =").unwrap()
    );
    assert!(vertex.rfind("positionLocal =").unwrap() < vertex.find("	v_positionWorld =").unwrap());
}

#[test]
fn sprite_and_points_read_the_position_expression_again_for_view_setup() {
    for mut material in [
        MeshBasicNodeMaterial::sprite(),
        MeshBasicNodeMaterial::points(),
    ] {
        material.position_node = Some(position_world().mul(0.5));
        let vertex = build(&material, &SetupContext::default()).vertex_wgsl;
        let assignment = vertex.rfind("positionLocal =").unwrap();
        assert!(
            vertex.find("POSITION_v_positionWorld =").unwrap() < assignment,
            "{vertex}"
        );
        assert!(
            vertex.find("	v_positionWorld =").unwrap() > assignment,
            "{vertex}"
        );
    }
}

#[test]
fn deferred_world_normal_in_position_uses_the_material_normal() {
    let mut material = MeshBasicNodeMaterial::lambert(three_rs::Color::new(1.0, 1.0, 1.0));
    material.normal_node = Some(to_var(Some("materialNormalProbe"), vec3(1.0, 0.0, 0.0)));
    material.position_node = Some(call(&inline_fn(0, Type::Vec3, |_| normal_world()), vec![]));
    let vertex = build(&material, &SetupContext::default()).vertex_wgsl;
    assert!(
        vertex.contains("normalView = materialNormalProbe;"),
        "{vertex}"
    );
    assert!(!vertex.contains("POSITION_normal"), "{vertex}");
}

#[test]
fn position_sub_build_keeps_the_final_view_and_world_positions_independent() {
    let mut material = with_fragment(position_world());
    material.position_node = Some(position_world().add(position_view()));
    let ctx = SetupContext {
        instance_count: Some(1),
        instanced: true,
        ..SetupContext::default()
    };
    let vertex = build(&material, &ctx).vertex_wgsl;
    let input = vertex.find("POSITION_v_positionWorld =").unwrap();
    let assignment = vertex.rfind("positionLocal =").unwrap();
    let output = vertex.find("varyings.v_positionWorld =").unwrap();
    assert!(input < assignment && assignment < output, "{vertex}");
    assert!(vertex.find("POSITION_v_positionView =").unwrap() < assignment);
    assert!(vertex.rfind("v_positionView =").unwrap() > assignment);
}

fn matrices(count: usize) -> Rc<RefCell<InstancedBufferAttribute>> {
    Rc::new(RefCell::new(InstancedBufferAttribute::new(
        vec![0.0; count * 16],
        16,
    )))
}

fn colors(count: usize) -> Rc<RefCell<InstancedBufferAttribute>> {
    Rc::new(RefCell::new(InstancedBufferAttribute::new(
        vec![0.0; count * 3],
        3,
    )))
}

/// The page's `instancedPosition( … )`.
fn placed_by(instances: NodeRef, fragment: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = with_fragment(fragment);
    material.position_node = Some(block(vec![instances], position_local()));
    material
}

/// What `instance()` runs, up to the `positionNode` it returns. After it come
/// the model-view statements, which other gates cover.
fn instance_statements(wgsl: &str) -> String {
    canonical(between(
        wgsl,
        "positionLocal = position;",
        "positionLocal = positionLocal;",
    ))
}

#[track_caller]
fn assert_instances(name: &str, program: &NodeProgram) {
    let ours = &program.vertex_wgsl;
    let theirs = fixture(&format!("{name}.vertex"));
    assert_eq!(
        instance_statements(ours),
        instance_statements(&theirs),
        "{name}\n{ours}"
    );
}

#[test]
fn instance_matches_three() {
    let white = || vec4(1.0, 1.0, 1.0, 1.0);
    let ctx = SetupContext::default();

    let material = placed_by(instance(matrices(4), None), white());
    assert_instances("instance_uniform", &build(&material, &ctx));

    let material = placed_by(instance(matrices(OVER_UNIFORM_LIMIT), None), white());
    assert_instances("instance_attribute", &build(&material, &ctx));

    let color = varying_property("vInstanceColor", Type::Vec3, false);
    let material = placed_by(
        instance(matrices(4), Some(colors(4).into())),
        vec4_join(vec![color, float(1.0)]),
    );
    let program = build(&material, &ctx);
    assert_instances("instance_color", &program);
    assert_fragment("instance_color", &program);

    let storage = StorageBufferAttribute::new_instanced(4, 16, ArrayKind::F32);
    let material = placed_by(instance(storage, None), white());
    let program = build(&material, &ctx);
    assert_instances("instance_storage", &program);
    for wgsl in [&fixture("instance_storage.vertex"), &program.vertex_wgsl] {
        assert!(wgsl.contains("var<storage, read> NodeBuffer_"), "{wgsl}");
    }
}

#[test]
fn instance_layout_follows_the_declaration_across_velocity_passes() {
    let ctx = SetupContext::default();
    let backing = matrices(1);
    let material = || placed_by(instance(backing.clone(), None), vec4(1.0, 1.0, 1.0, 1.0));
    let original = material();
    let uniform_counts = |program: &NodeProgram| {
        program
            .groups
            .iter()
            .flatten()
            .filter_map(|binding| match binding {
                BindingDesc::Buffer {
                    count,
                    element_ty: Type::Mat4,
                    ..
                } => Some(*count),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(uniform_counts(&build(&original, &ctx)), [1]);
    *backing.borrow_mut() = matrices(OVER_UNIFORM_LIMIT).borrow().clone();
    let mut flow = setup(&original, &ctx, None);
    flow.needs_previous_data = true;
    assert_eq!(uniform_counts(&NodeBuilder::new().build(&flow)), [1, 1]);

    // Building a new node declares the larger count and selects interleaved attributes.
    let grown = build(&material(), &ctx);
    assert!(uniform_counts(&grown).is_empty());
    assert_instances("instance_attribute", &grown);
}

#[test]
fn instance_leaves_a_missing_normal_alone() {
    let material = placed_by(instance(matrices(4), None), vec4(1.0, 1.0, 1.0, 1.0));
    let ctx = SetupContext {
        geometry_missing_normal: true,
        ..SetupContext::default()
    };
    assert_instances("instance_no_normal", &build(&material, &ctx));
}

/// `instancedMesh( mesh )` is `instance( mesh.instanceMatrix,
/// mesh.instanceColor )`, so its statements are the same fixtures'.
#[test]
fn instanced_mesh_matches_three() {
    let mesh = InstancedMesh::new(
        Rc::new(plane_geometry(0.5, 0.5, 1, 1)),
        MeshBasicNodeMaterial::new(),
        4,
    );
    let white = || vec4(1.0, 1.0, 1.0, 1.0);
    let ctx = SetupContext::default();
    let material = placed_by(instanced_mesh(&mesh), white());
    assert_instances("instance_uniform", &build(&material, &ctx));

    mesh.borrow_mut()
        .payload
        .instanced_mesh_mut()
        .unwrap()
        .set_color_at(0, &three_rs::Color::new(1.0, 0.0, 0.0));
    let material = placed_by(instanced_mesh(&mesh), white());
    assert_instances("instance_color", &build(&material, &ctx));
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
        batch.batch_entry()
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
