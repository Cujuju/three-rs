//! Arrays, buffer attributes, references, `builtin()`, `SetNode`,
//! `NormalMapNode` and `ToneMappingNode` against three.js' own WGSL.
//!
//! Every probe is one material of `tests/fixtures/nodes_foundation/
//! probe.html`; `<probe>.wgsl` is three's fragment shader for it and
//! `<probe>.vertex.wgsl` its vertex shader, where the probe has one of its own.
//!
//! [`canonical`] removes what legitimately differs between the two builders:
//! numbering, `let` against `var` for a shared value (`docs/nodes.md` §8), and
//! the `NORMAL_` prefix the port's `normal_map()` always has.
//!
//! No GPU: this reads the generated WGSL. `renderer_node_references.rs` draws.

#[path = "support/shader_flow.rs"]
mod shader_flow;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, InterleavedBuffer};
use three_rs::materials::{
    setup, tone_mapping_node, CustomToneMapping, MeshBasicNodeMaterial, NormalMapType,
    SetupContext, Side, ToneMapping,
};
use three_rs::nodes::node::TextureSource;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{BindingDesc, NodeBuilder, NodeProgram, NodeRef, Type};
use three_rs::renderer::UniformContext;
use three_rs::textures::Texture;

fn program(material: &MeshBasicNodeMaterial) -> NodeProgram {
    let program = NodeBuilder::new().build(&setup(material, &SetupContext::default(), None));
    validate(&program);
    program
}

fn validate(program: &NodeProgram) {
    for wgsl in [&program.vertex_wgsl, &program.fragment_wgsl] {
        let module = wgpu::naga::front::wgsl::parse_str(wgsl)
            .unwrap_or_else(|e| panic!("{}\n{wgsl}", e.emit_to_string(wgsl)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}\n{wgsl}"));
    }
}

#[test]
fn fog_and_linear_depth_share_sprite_position() {
    use three_rs::{Color, Fog, SceneFog};
    let mut material = MeshBasicNodeMaterial::sprite();
    material.opacity_node = Some(linear_depth());
    let fog = SceneFog::from(Fog::new(Color::default(), 1.0, 10.0)).node();
    let ctx = SetupContext {
        sprite: true,
        ..Default::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, Some(&fog)));
    validate(&program);
    assert_eq!(program.vertex_wgsl.matches("v_positionView :").count(), 1);
}

#[test]
fn sprite_position_constant_has_a_distinct_name_in_view_setup() {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.position_node = Some(to_const(Some("p"), position_world().mul(0.5)));
    let shader = program(&material).vertex_wgsl;
    assert!(shader.contains("let p ="), "{shader}");
    assert!(shader.contains("let p_1 ="), "{shader}");
}

#[test]
fn mesh_position_constant_is_recomputed_for_the_color_varying() {
    let mut material = MeshBasicNodeMaterial::new();
    let p = to_const(Some("p"), position_world().mul(0.5));
    material.position_node = Some(p.clone());
    material.color_node = Some(to_varying(Some("finalColor"), p));
    let shader = program(&material).vertex_wgsl;
    assert!(shader.contains("positionLocal = p;"), "{shader}");
    assert!(shader.contains("varyings.finalColor = p_1;"), "{shader}");
}

#[test]
fn sprite_position_varying_has_distinct_private_variables_per_layer() {
    let mut material = MeshBasicNodeMaterial::sprite();
    material.position_node = Some(to_varying(Some("pose"), position_world()));
    let shader = program(&material).vertex_wgsl;
    assert!(
        shader.contains("pose = POSITION_v_positionWorld;"),
        "{shader}"
    );
    assert!(shader.contains("pose_1 = v_positionWorld;"), "{shader}");
}

#[test]
fn distinct_varyings_with_the_same_name_have_distinct_slots() {
    let a = to_varying(Some("sharedName"), uv());
    let b = to_varying(Some("sharedName"), uv().flip_x());
    let shader = program(&material_for(vec4_join(vec![a, b]))).vertex_wgsl;
    assert!(shader.contains("varyings.sharedName ="), "{shader}");
    assert!(shader.contains("varyings.sharedName_1 ="), "{shader}");
}

fn directional_light_context() -> SetupContext {
    use three_rs::{lights::LightKind, materials::phong::LightDesc};
    SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: None,
        }],
        ..Default::default()
    }
}

#[test]
fn smooth_normals_ignore_position_overrides() {
    use three_rs::Color;
    let ctx = directional_light_context();
    let mut material = MeshBasicNodeMaterial::standard(Color::default(), 0.5, 0.0);
    material.color_node = Some(normal_view_geometry().add(normal_world_geometry()));
    let mut overrides = OverrideNodes::default();
    overrides.position_view = Some(vec3(0.0, 0.0, -1.0));
    material.context_overrides = Some(overrides);
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    validate(&program);
    let shader = &program.vertex_wgsl;
    assert_eq!(
        shader
            .lines()
            .filter(|line| line.contains("@location") && line.contains(" v_normalViewGeometry"))
            .count(),
        1,
        "{shader}"
    );
}

#[test]
fn car_paint_and_parallax_share_normal_view() {
    use three_rs::Color;
    let ctx = directional_light_context();
    let map = Texture::new(1, 1, Some(vec![128, 128, 255, 255]));
    let mut paint = MeshBasicNodeMaterial::physical(Color::default(), 0.5, 0.5);
    paint.clearcoat = 1.0;
    paint.normal_map = Some(map.clone());
    let mut ice = MeshBasicNodeMaterial::standard(Color::default(), 0.5, 0.0);
    let normal = normal_map(texture(&map));
    ice.color_node = Some(
        texture_uv(
            &map,
            parallax_uv_with_normal(uv(), float(0.1), normal.clone()).xy(),
        )
        .rgb(),
    );
    ice.normal_node = Some(normal);
    for material in [paint, ice] {
        let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
        validate(&program);
        let shader = &program.fragment_wgsl;
        assert_eq!(shader.matches(" normalView :").count(), 1, "{shader}");
        assert!(!shader.contains("var<private> normalView_"), "{shader}");
    }
}

fn material_for(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    material
}

fn fixture(name: &str) -> Option<String> {
    let path = format!(
        "{}/tests/fixtures/nodes_foundation/{name}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).ok()
}

/// Numbers every generated name by first appearance and drops `let`, the
/// `NORMAL_` prefix and whitespace.
fn canonical(wgsl: &str) -> String {
    const FAMILIES: [(&str, &str); 6] = [
        ("nodeConst", "temp"),
        ("nodeVarying", "varying"),
        ("nodeVar", "temp"),
        ("nodeUniform", "uniform"),
        ("nodeAttribute", "attribute"),
        ("NodeBuffer_", "buffer"),
    ];
    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut rename = |word: &str| {
        let word = word.trim_start_matches("NORMAL_");
        let family = FAMILIES.iter().find(|(prefix, _)| {
            word.strip_prefix(prefix)
                .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        });
        let Some((_, family)) = family else {
            return word.to_string();
        };
        names
            .entry(word.to_string())
            .or_insert_with(|| {
                let count = counts.entry(family).or_insert(0);
                *count += 1;
                format!("{family}{count}")
            })
            .clone()
    };
    let mut out = String::new();
    let mut word = String::new();
    for c in wgsl.chars().chain([' ']) {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(&rename(&std::mem::take(&mut word)));
        out.push(c);
    }
    out.split_whitespace()
        .filter(|token| *token != "let")
        .collect::<Vec<_>>()
        .join(" ")
}

/// The statements of `main`, canonical.
fn body(wgsl: &str, end: &str) -> String {
    let start = wgsl.find("// flow").expect("no // flow");
    let end = start + wgsl[start..].find(end).expect("no return");
    // Tangent frames differ in temporary reuse and scalar splats (§68.8).
    if wgsl.contains("bitangentViewFrame = ") {
        return canonical(&shader_flow::flow_lines(&wgsl[..end]).join("\n"));
    }
    let statements: Vec<_> = wgsl[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    canonical(&statements.join("\n"))
}

/// The sorted types declared for names starting with `prefix`.
fn declared_types(wgsl: &str, prefix: &str) -> Vec<String> {
    let mut types: Vec<String> = wgsl
        .lines()
        .filter_map(|line| {
            let at = line.find(prefix)?;
            let (_, ty) = line[at..].split_once(" : ")?;
            // An entry-point parameter may close the list on its line.
            let ty = ty.split(") ->").next().unwrap_or(ty);
            Some(ty.trim().trim_end_matches([',', ';']).trim().to_string())
        })
        .collect();
    types.sort();
    types
}

fn assert_material(name: &str, material: &MeshBasicNodeMaterial) -> NodeProgram {
    let ours = program(material);
    let theirs = fixture(name).unwrap_or_else(|| panic!("no fixture for {name}"));
    assert_eq!(
        body(&ours.fragment_wgsl, "return output;"),
        body(&theirs, "return output;"),
        "{name}: main differs\n--- port ---\n{}",
        ours.fragment_wgsl
    );
    for prefix in ["\tnodeUniform", "\tvalue"] {
        assert_eq!(
            declared_types(&ours.fragment_wgsl, prefix),
            declared_types(&theirs, prefix),
            "{name}: `{}` declarations differ",
            prefix.trim()
        );
    }
    if let Some(theirs) = fixture(&format!("{name}.vertex")) {
        assert_eq!(
            declared_types(&ours.vertex_wgsl, "nodeAttribute"),
            declared_types(&theirs, "nodeAttribute"),
            "{name}: attributes differ"
        );
    }
    ours
}

fn assert_probe(name: &str, node: NodeRef) -> NodeProgram {
    assert_material(name, &material_for(node))
}

fn x() -> NodeRef {
    uv().x()
}

fn y() -> NodeRef {
    uv().y()
}

fn index() -> NodeRef {
    x().mul(2.0).to_int()
}

fn vec4_of(parts: &[NodeRef]) -> NodeRef {
    vec4_join(parts.to_vec())
}

/// `vec4( value, 0, 0, 1 )`.
fn from_float(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(0.0), float(0.0), float(1.0)])
}

/// `vec4( value, 0, 1 )`.
fn from_vec2(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(0.0), float(1.0)])
}

/// `vec4( value, 1 )`.
fn from_vec3(value: NodeRef) -> NodeRef {
    vec4_of(&[value, float(1.0)])
}

/// `vec4( uv(), 0, 1 )`.
fn uv4() -> NodeRef {
    from_vec2(uv())
}

/// `vec3( uv(), 1 )`.
fn uv3() -> NodeRef {
    vec3_join(vec![uv(), float(1.0)])
}

/// `count` identity matrices of `size` columns, by column.
fn identities(size: usize, count: usize) -> Vec<f64> {
    (0..count * size * size)
        .map(|i| f64::from(u8::from((i % (size * size)).is_multiple_of(size + 1))))
        .collect()
}

fn settings() -> serde_json::Value {
    serde_json::json!({
        "level": 0.5,
        "tint": { "r": 0.25, "g": 0.5, "b": 0.75 },
        "nested": { "offset": { "x": 1, "y": 2 } },
        "weights": [1, 2, 3],
        "matrices": identities(4, 2).chunks(16).collect::<Vec<_>>(),
    })
}

/// The bytes `ctx` writes for `program`'s object or render uniforms, as `f32`.
fn uniform_floats(program: &NodeProgram, ctx: &UniformContext) -> Vec<f32> {
    bytemuck::cast_slice(&uniform_bytes(program, ctx)).to_vec()
}

fn uniform_bytes(program: &NodeProgram, ctx: &UniformContext) -> Vec<u8> {
    program
        .groups
        .iter()
        .flatten()
        .find_map(|binding| match binding {
            BindingDesc::Uniforms { members, size, .. }
                if members.iter().any(|m| m.name.starts_with("nodeUniform")) =>
            {
                Some(ctx.bytes(members, *size))
            }
            _ => None,
        })
        .expect("no uniform block")
}

#[test]
fn uniform_arrays() {
    let element = |ty, values: &[f64]| uniform_array(ty, values.to_vec()).element_node(index());
    assert_probe(
        "uniform_array_float",
        from_float(element(Type::F32, &[1.0, 2.0, 3.0])),
    );
    assert_probe(
        "uniform_array_int",
        from_float(element(Type::I32, &[1.0, -2.0, 3.0]).to_float()),
    );
    assert_probe(
        "uniform_array_uint",
        from_float(element(Type::U32, &[1.0, 2.0, 3.0]).to_float()),
    );
    assert_probe(
        "uniform_array_vec2",
        from_vec2(element(Type::Vec2, &[1.0, 2.0, 3.0, 4.0])),
    );
    assert_probe(
        "uniform_array_vec4",
        element(Type::Vec4, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]),
    );
    assert_probe(
        "uniform_array_color",
        from_vec3(element(Type::Vec3, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
    );
    assert_probe(
        "uniform_array_ivec2",
        from_vec2(element(Type::IVec2, &[1.0, 2.0, 3.0, 4.0]).to_vec2()),
    );
    assert_probe(
        "uniform_array_uvec3",
        from_vec3(element(Type::UVec3, &[1.0, 2.0, 3.0]).to_vec3()),
    );
    assert_probe(
        "uniform_array_mat2",
        from_vec2(element(Type::Mat2, &identities(2, 2)).mul(uv())),
    );
    assert_probe(
        "uniform_array_mat3",
        from_vec3(element(Type::Mat3, &identities(3, 2)).mul(uv3())),
    );
    assert_probe(
        "uniform_array_mat4",
        element(Type::Mat4, &identities(4, 2)).mul(uv4()),
    );
}

#[test]
fn array_nodes() {
    assert_probe(
        "array_nodes",
        from_float(array(vec![x(), y(), float(0.5)]).element_node(index())),
    );
    assert_probe(
        "array_vectors",
        from_vec3(array(vec![uv3(), vec3(1.0, 2.0, 3.0)]).element_node(index())),
    );
    let values = array(vec![x(), y()]);
    assert_probe(
        "array_shared",
        vec4_of(&[
            values.element(0),
            values.element(1),
            values.element_node(index()),
            float(1.0),
        ]),
    );
    assert_probe(
        "array_empty",
        from_vec3(array_of_type(Type::Vec3, 4).element_node(index())),
    );
    assert_probe(
        "array_splat",
        from_float(x().to_array(3).element_node(index())),
    );
    assert_probe(
        "array_mixed",
        from_float(array(vec![x(), int(2)]).element_node(index())),
    );
}

#[test]
fn set_nodes() {
    assert_probe("set_x", uv4().set_x(y()));
    assert_probe("set_xy", uv4().set("xy", vec2(1.0, 2.0)));
    assert_probe("set_yz", uv4().set("yz", x()));
    assert_probe("set_zy_sorted", uv4().set("zy", vec2(1.0, 2.0)));
    assert_probe("set_xz", uv4().set("xz", vec2(3.0, 4.0)));
    assert_probe("set_int_target", uv4().set_w(int(1)));
    let value = uv4().set_z(0.5);
    assert_probe("set_shared", value.clone().add(value));
}

#[test]
#[should_panic(expected = "runs past the end")]
fn set_past_the_end() {
    uv().set("yz", 1.0);
}

/// Stride, whether it steps per instance, and each attribute's offset and
/// format, of the vertex buffers `bufferAttribute()` nodes bind.
type Layout = (u64, bool, Vec<(u64, wgpu::VertexFormat)>);

fn node_buffers(program: &NodeProgram) -> Vec<Layout> {
    program
        .vertex_buffers()
        .into_iter()
        .filter(|desc| {
            matches!(
                desc.source,
                three_rs::nodes::builder::VertexBufferSource::Instance(_)
            )
        })
        .map(|desc| {
            let attributes = desc.attributes.iter().map(|a| (a.2, a.3)).collect();
            (desc.array_stride, desc.instanced, attributes)
        })
        .collect()
}

#[test]
fn buffer_attributes() {
    use wgpu::VertexFormat as F;
    let program = assert_probe(
        "buffer_attribute",
        from_vec3(buffer_attribute(&Rc::new(BufferAttribute::new(
            vec![0.0; 12],
            3,
        )))),
    );
    assert_eq!(
        node_buffers(&program),
        [(12, false, vec![(0, F::Float32x3)])]
    );

    let program = assert_probe(
        "buffer_attribute_object",
        from_vec3(buffer_attribute(&Rc::new(BufferAttribute::uint8(vec![0; 16], 4, true))).xyz()),
    );
    assert_eq!(node_buffers(&program), [(4, false, vec![(0, F::Unorm8x4)])]);

    let program = assert_probe(
        "buffer_attribute_int",
        from_float(
            buffer_attribute(&Rc::new(BufferAttribute::int32(vec![0; 4], 1, false))).to_float(),
        ),
    );
    assert_eq!(node_buffers(&program), [(4, false, vec![(0, F::Sint32)])]);

    // Two views of one interleaved buffer bind it once.
    let data = Rc::new(InterleavedBuffer::new(vec![0.0f32; 20], 5));
    let view = |offset| {
        buffer_attribute(&Rc::new(BufferAttribute::interleaved(
            data.clone(),
            2,
            offset,
            false,
        )))
    };
    let program = assert_probe("buffer_attribute_views", vec4_of(&[view(0), view(3)]));
    assert_eq!(
        node_buffers(&program),
        [(20, false, vec![(0, F::Float32x2), (12, F::Float32x2)])]
    );

    let program = assert_probe(
        "dynamic_buffer_attribute",
        from_vec2(dynamic_buffer_attribute(&Rc::new(BufferAttribute::new(
            vec![0.0; 8],
            2,
        )))),
    );
    assert_eq!(
        node_buffers(&program),
        [(8, false, vec![(0, F::Float32x2)])]
    );

    let program = assert_probe(
        "instanced_buffer_attribute",
        vec4_of(&[
            buffer_attribute(&Rc::new(BufferAttribute::new_instanced(vec![0.0; 3], 3))),
            float(0.5),
        ]),
    );
    assert_eq!(
        node_buffers(&program),
        [(12, true, vec![(0, F::Float32x3)])]
    );
}

#[test]
fn matrix_buffer_attributes() {
    use wgpu::VertexFormat as F;
    let matrix = |size: usize| {
        instanced_dynamic_buffer_attribute(&Rc::new(BufferAttribute::new(
            vec![0.0; size * size],
            size * size,
        )))
    };
    let program = assert_probe("instanced_dynamic_mat3", from_vec3(matrix(3).mul(uv3())));
    assert_eq!(
        node_buffers(&program),
        [(
            36,
            true,
            vec![(0, F::Float32x3), (12, F::Float32x3), (24, F::Float32x3)]
        )]
    );
    let program = assert_probe("instanced_dynamic_mat4", matrix(4).mul(uv4()));
    assert_eq!(
        node_buffers(&program),
        [(
            64,
            true,
            vec![
                (0, F::Float32x4),
                (16, F::Float32x4),
                (32, F::Float32x4),
                (48, F::Float32x4)
            ]
        )]
    );
}

#[test]
fn references() {
    let mesh = three_rs::Mesh::new(
        Rc::new(three_rs::box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        None,
    );
    {
        let mut object = mesh.borrow_mut();
        object.position.set(1.0, 2.0, 3.0);
        object.render_order = 4.0;
        object.user_data.insert("level".into(), 0.5.into());
    }
    let object = mesh.borrow();
    let ctx = UniformContext {
        object: Some(&*object),
        ..UniformContext::default()
    };

    let program = assert_probe(
        "reference_object",
        vec4_of(&[
            reference("position", Type::Vec3),
            reference("renderOrder", Type::F32),
        ]),
    );
    assert_eq!(uniform_floats(&program, &ctx)[..4], [1.0, 2.0, 3.0, 4.0]);
    let program = assert_probe(
        "reference_path",
        from_vec2_parts(
            reference("position.x", Type::F32),
            reference("userData.level", Type::F32),
        ),
    );
    assert_eq!(uniform_floats(&program, &ctx)[..2], [1.0, 0.5]);
}

/// `vec4( a, b, 0, 1 )`.
fn from_vec2_parts(a: NodeRef, b: NodeRef) -> NodeRef {
    vec4_of(&[a, b, float(0.0), float(1.0)])
}

#[test]
fn references_to_an_object() {
    let settings = Rc::new(RefCell::new(settings()));
    let program = assert_probe(
        "reference_explicit",
        vec4_of(&[
            reference_of("tint", Type::Vec3, settings.clone()),
            reference_of("level", Type::F32, settings.clone()).mul(2.0),
        ]),
    );
    let ctx = UniformContext::default();
    assert_eq!(uniform_floats(&program, &ctx)[..4], [0.25, 0.5, 0.75, 0.5]);
    settings.borrow_mut()["level"] = 0.875.into();
    assert_eq!(uniform_floats(&program, &ctx)[3], 0.875);

    assert_probe(
        "reference_nested",
        from_vec2(reference_of("nested.offset", Type::Vec2, settings.clone())),
    );
    assert_probe(
        "reference_array",
        from_float(reference_array("weights", Type::F32, settings.clone()).element_node(index())),
    );
    assert_probe(
        "reference_buffer",
        reference_buffer_of("matrices", Type::Mat4, 2, settings.clone())
            .element_node(index())
            .mul(uv4()),
    );
    let level = reference_of("level", Type::F32, settings);
    assert_probe(
        "reference_shared",
        vec4_of(&[level.clone(), level.clone(), level.mul(2.0), float(1.0)]),
    );
}

#[test]
#[should_panic(expected = "no such property")]
fn reference_to_a_missing_property() {
    reference_of("missing", Type::F32, settings());
}

/// `new DataTexture( new Uint8Array( 4 ), 1, 1 )`.
fn map() -> Texture {
    Texture::data_rgba8(1, 1, vec![0; 4])
}

/// `new DataTexture( new Uint8Array( 2 ), 1, 1, RGFormat )`. Only the format
/// reaches the shader.
fn rg_map() -> Texture {
    let map = map();
    map.set_format(wgpu::TextureFormat::Rg8Unorm);
    map
}

#[test]
fn texture_references() {
    let mut owner = MeshBasicNodeMaterial::new();
    owner.map = Some(map());
    assert_probe("reference_texture", reference_texture("map", &owner));

    // One node on two materials samples each one's own map.
    let shared = material_reference_texture("map").mul(0.5);
    for _ in 0..2 {
        let mut material = material_for(shared.clone());
        let map = map();
        material.map = Some(map.clone());
        let program = assert_material("material_reference_texture", &material);
        assert!(program.groups.iter().flatten().any(
            |binding| matches!(binding, BindingDesc::Texture { source: TextureSource::Texture2D(bound), .. } if bound.id() == map.id())
        ));
    }
}

#[test]
fn material_and_renderer_references() {
    let mut material = material_for(vec4_of(&[
        material_reference("color", Type::Vec3),
        material_reference("opacity", Type::F32).add(0.5),
    ]));
    material.color = three_rs::math::Color::new(0.25, 0.5, 0.75);
    material.opacity = 0.125;
    let program = assert_material("material_reference", &material);
    let ctx = UniformContext {
        material: Some(&material),
        ..UniformContext::default()
    };
    assert_eq!(
        uniform_floats(&program, &ctx)[..4],
        [0.25, 0.5, 0.75, 0.125]
    );
    assert_probe(
        "renderer_reference",
        from_float(renderer_reference("toneMappingExposure", Type::F32)),
    );
}

#[test]
fn builtin_name() {
    assert_probe("builtin_name", from_float(builtin("output.color.x")));
}

#[test]
fn normal_maps() {
    use NormalMapType::{ObjectSpace, TangentSpace};
    let scale = || Some(vec2(0.5, 0.25));
    let probe = |scale, ty, packing| from_vec3(normal_map_with(uv3(), scale, ty, packing));
    assert_probe(
        "normal_map_object",
        probe(None, ObjectSpace, NormalPacking::None),
    );
    assert_probe(
        "normal_map_object_scaled",
        probe(scale(), ObjectSpace, NormalPacking::None),
    );
    assert_probe(
        "normal_map_rg",
        probe(None, TangentSpace, NormalPacking::Rg),
    );
    assert_probe(
        "normal_map_rg_scaled",
        probe(scale(), TangentSpace, NormalPacking::Rg),
    );
    assert_probe(
        "normal_map_ga",
        from_vec3(normal_map_with(
            vec4_of(&[uv(), x(), float(1.0)]),
            None,
            TangentSpace,
            NormalPacking::Ga,
        )),
    );
}

/// `materialNormal` reads the material's `flatShading`, `side`,
/// `normalMapType` and the map's format.
#[test]
fn material_normals() {
    let probe = |name, configure: fn(&mut MeshBasicNodeMaterial)| {
        let mut material = MeshBasicNodeMaterial::new();
        material.normal_map = Some(map());
        configure(&mut material);
        material.fragment_node = Some(from_vec3(material_normal(&material)));
        assert_material(name, &material);
    };
    probe("material_normal_flat", |material| {
        material.flat_shading = true;
        material.side = Side::Double;
    });
    probe("material_normal_object", |material| {
        material.normal_map_type = NormalMapType::ObjectSpace;
    });
    probe("material_normal_rg", |material| {
        material.normal_map = Some(rg_map());
    });
}

#[test]
fn tone_mapping() {
    fn custom(color: NodeRef, exposure: NodeRef) -> NodeRef {
        color.mul(exposure).add(0.125)
    }
    assert_probe(
        "tone_mapping_none",
        tone_mapping_node(
            ToneMapping::None,
            float(1.0),
            vec4_of(&[uv(), float(0.25), float(1.0)]),
        ),
    );
    assert_probe(
        "tone_mapping_linear",
        tone_mapping_node(ToneMapping::Linear, float(2.0), uv4()),
    );
    let mode = ToneMapping::Custom(CustomToneMapping::new(custom));
    assert_probe(
        "tone_mapping_custom",
        tone_mapping_node(mode, float(2.0), uv4()),
    );
}

#[test]
fn integer_references_keep_low_bits() {
    // The first odd integer beyond the exact f32 range.
    let id = (1_i32 << f32::MANTISSA_DIGITS) + 1;
    for (ty, value) in [(Type::U32, id), (Type::I32, -id)] {
        let node = reference_of("id", ty, serde_json::json!({"id": value}));
        let shader = program(&material_for(from_float(node.to_float())));
        let bytes = uniform_bytes(&shader, &UniformContext::default());
        assert_eq!(bytes[..4], value.to_ne_bytes());
    }
}

#[test]
fn physical_material_references() {
    use three_rs::nodes::{ReferenceObject, ReferenceValue};
    let mut material = MeshBasicNodeMaterial::new();
    material.displacement_scale = 1.0;
    material.displacement_bias = 2.0;
    material.dispersion = 3.0;
    material.diffuse_roughness = 4.0;
    material.retroreflectivity = 5.0;
    material.polygon_offset_factor = 6.0;
    material.polygon_offset_units = 7.0;
    for (name, expected) in [
        ("displacementScale", 1.0),
        ("displacementBias", 2.0),
        ("dispersion", 3.0),
        ("diffuseRoughness", 4.0),
        ("retroreflectivity", 5.0),
        ("polygonOffsetFactor", 6.0),
        ("polygonOffsetUnits", 7.0),
    ] {
        assert!(
            matches!(material.reference_value(name),
            Some(ReferenceValue::Components(v)) if v == [expected]),
            "{name}"
        );
    }
    material.displacement_map = Some(map());
    material.matcap = Some(map());
    material.sheen_color_map = Some(map());
    material.sheen_roughness_map = Some(map());
    material.diffuse_roughness_map = Some(map());
    material.iridescence_map = Some(map());
    material.specular_intensity_map = Some(map());
    for (name, expected) in [
        ("displacementMap", &material.displacement_map),
        ("matcap", &material.matcap),
        ("sheenColorMap", &material.sheen_color_map),
        ("sheenRoughnessMap", &material.sheen_roughness_map),
        ("diffuseRoughnessMap", &material.diffuse_roughness_map),
        ("iridescenceMap", &material.iridescence_map),
        ("specularIntensityMap", &material.specular_intensity_map),
    ] {
        let expected = expected.as_ref().unwrap().id();
        material.fragment_node = Some(material_reference_texture(name));
        let shader = program(&material);
        assert!(shader.groups.iter().flatten().any(
            |binding| matches!(binding, BindingDesc::Texture { source: TextureSource::Texture2D(bound), .. } if bound.id() == expected)
        ), "{name}");
    }
}

#[test]
fn narrow_material_maps_are_widened_before_swizzling() {
    let mut material = material_for(from_vec3(material_reference_texture("normalMap").xyz()));
    material.normal_map = Some(rg_map());
    program(&material);
    material.normal_map_type = NormalMapType::ObjectSpace;
    material.fragment_node = Some(from_vec3(material_normal(&material)));
    program(&material);
}

#[test]
fn renderer_reference_shares_render_group_with_slotted_light() {
    use three_rs::nodes::{RendererProperty, UniformGroup, UniformSource};
    use three_rs::renderer::LightState;

    let distance = uniform(
        UniformSource::LightCutoffDistance(0),
        Type::F32,
        UniformGroup::Render,
        None,
    );
    let exposure = renderer_reference("toneMappingExposure", Type::F32);
    let shader = program(&material_for(from_vec2_parts(distance, exposure)));
    let scene = LightState {
        distance: 2.0,
        ..Default::default()
    };
    let selected = LightState {
        distance: 5.0,
        ..Default::default()
    };
    let mut ctx = UniformContext {
        lights: &[scene],
        slot_lights: &[(0, selected)],
        ..Default::default()
    };
    ctx.renderer_properties[RendererProperty::ToneMappingExposure as usize] = 0.5;
    assert_eq!(uniform_floats(&shader, &ctx)[..2], [5.0, 0.5]);
}

#[test]
fn instance_color_and_dynamic_attribute_keep_distinct_vertex_buffers() {
    use three_rs::objects::InstancedBufferAttribute;
    use wgpu::VertexFormat::Float32x3;

    let matrices = Rc::new(RefCell::new(InstancedBufferAttribute::new(
        vec![0.0; 16],
        16,
    )));
    let colors = Rc::new(RefCell::new(InstancedBufferAttribute::new(vec![1.0; 3], 3)));
    let tint = instanced_dynamic_buffer_attribute(&Rc::new(BufferAttribute::new(vec![0.5; 3], 3)));
    let color = varying_property("vInstanceColor", Type::Vec3, false);
    let mut material = material_for(from_vec3(color.mul(tint)));
    material.position_node = Some(block(
        vec![instance(matrices, Some(colors.into()))],
        position_local(),
    ));
    let layout = (12, true, vec![(0, Float32x3)]);
    assert_eq!(node_buffers(&program(&material)), [layout.clone(), layout]);
}

#[test]
fn live_viewport_override_precedes_array_camera_indexing() {
    use three_rs::nodes::NodeUpdateType;
    let settings = Rc::new(RefCell::new(serde_json::json!({
        "rect": {"x": 0, "y": 0, "z": 640, "w": 480}
    })));
    let rect = reference_of("rect", Type::Vec4, settings.clone()).set_group(uniform_group(
        "bounds",
        1,
        NodeUpdateType::Object,
    ));
    let viewport = camera_viewport();
    let material = material_for(override_node(viewport.clone(), rect, viewport.set_w(1.0)));
    let ctx = SetupContext {
        array_cameras: 2,
        ..Default::default()
    };
    let shader = NodeBuilder::new()
        .with_array_cameras(ctx.array_cameras)
        .build(&setup(&material, &ctx, None));
    assert!(!shader.fragment_wgsl.contains("cameraViewports"));
    assert!(shader.fragment_wgsl.contains("var<uniform> bounds :"));
    let (members, size) = shader
        .groups
        .iter()
        .flatten()
        .find_map(|binding| match binding {
            BindingDesc::Uniforms {
                group: three_rs::nodes::UniformGroup::Named(group),
                members,
                size,
                ..
            } if group.name() == "bounds" => Some((members, *size)),
            _ => None,
        })
        .expect("missing bounds group");
    let read = || {
        let bytes = UniformContext::default().bytes(members, size);
        bytemuck::cast_slice::<_, f32>(&bytes)[2]
    };
    assert_eq!(read(), 640.0);
    settings.borrow_mut()["rect"]["z"] = 800.into();
    assert_eq!(read(), 800.0);
}

#[test]
fn packed_normal_respects_overridden_tangent_frame() {
    let normal = normal_map_with(uv3(), None, NormalMapType::TangentSpace, NormalPacking::Rg);
    let frame = mat3(three_rs::math::Matrix3::identity());
    let shader = program(&material_for(from_vec3(override_node(
        tbn_view_matrix(),
        frame,
        normal,
    ))));
    assert!(!shader.fragment_wgsl.contains("TBNViewMatrix"));
    assert!(shader.fragment_wgsl.contains("sqrt("));
}

#[test]
fn shared_arrays_keep_their_cache_owner() {
    let values = array(vec![x(), y()]);
    let pair = || vec2_join(vec![values.element(0), values.element(1)]);
    let shader = program(&material_for(vec4_join(vec![pair(), isolate(pair())])));
    assert_eq!(
        shader.fragment_wgsl.matches("= array< f32, 2 >(").count(),
        1
    );
}

#[test]
#[allow(deprecated)]
fn array_indexing_preserves_the_whole_element() {
    let vectors = array(vec![uv(), vec2(1.0, 0.0)]);
    for values in [
        vectors.clone(),
        isolate(vectors.clone()),
        cache(vectors.clone(), false),
        vectors.context(Default::default()),
        vectors.to_var("points"),
        to_const(None, vectors.clone()),
    ] {
        assert_eq!(values.element(0).ty(), Type::Vec2);
        assert_eq!(values.element_node(index()).ty(), Type::Vec2);
        program(&material_for(vec4_join(vec![
            values.element(0),
            values.element_node(index()),
        ])));
    }
    let matrices = array(vec![mat3(three_rs::math::Matrix3::identity())]);
    for matrix in [matrices.element(0), matrices.element_node(uint(0))] {
        assert_eq!(matrix.ty(), Type::Mat3);
        assert_eq!(matrix.element(0).ty(), Type::Vec3);
        assert_eq!(matrix.element(0).element(0).ty(), Type::F32);
        program(&material_for(from_vec3(matrix.mul(uv3()))));
    }
}

#[test]
fn indexed_intent_declares_a_mutable_array() {
    let values = to_var_intent(array(vec![uv(), vec2(1.0, 0.0)]));
    let write = values.element(0).assign(vec2(0.5, 0.25));
    let result = block(vec![values.clone(), write], values.element_node(index()));
    let shader = program(&material_for(from_vec2(result)));
    assert!(shader.fragment_wgsl.contains(": array< vec2<f32>, 2 > ="));
}

#[test]
fn float_indices_are_converted_for_uniform_and_reference_buffers() {
    let weights = uniform_array(Type::F32, vec![1.0, 2.0]);
    let refs = reference_buffer_of("weights", Type::F32, 3, settings());
    let shader = program(&material_for(from_vec2_parts(
        weights.element_node(x()),
        refs.element_node(y()),
    )));
    assert_eq!(shader.fragment_wgsl.matches(".value[ u32(").count(), 2);
}
