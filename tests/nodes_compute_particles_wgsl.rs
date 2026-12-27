//! The compute particle pages' WGSL against three.js r188's own dumps of them
//! (`tools/dump-webgpu.mjs`), which are in `tests/fixtures/<page>/` verbatim.
//!
//! What a kernel stores is not visible in one graded frame at time zero, so
//! the text of each kernel is compared whole, declarations and bindings
//! included. [`canonical`] is all that stands between the two, and it covers
//! the divergences `tests/nodes_compute_wgsl.rs` lists: the banner, the
//! subgroup parameter, the counters in generated names, three's `let` for a
//! temp the port assigns to a var, and the order of the render struct's
//! members (`docs/nodes.md` section 8).

use std::collections::HashMap;

use three_rs::addons::controls::TransformControlsEvent;
use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::builder::with_alpha_to_coverage_samples;
use three_rs::nodes::{ComputeFlow, NodeBuilder, NodeProgram};

#[path = "../examples/webgpu_tsl_compute_attractors_particles.rs"]
#[allow(dead_code)]
mod attractors;
#[path = "../examples/webgpu_compute_particles.rs"]
#[allow(dead_code)]
mod particles;
#[path = "../examples/webgpu_compute_particles_rain.rs"]
#[allow(dead_code)]
mod rain;
#[path = "../examples/webgpu_compute_particles_snow.rs"]
#[allow(dead_code)]
mod snow;

/// The render struct with its members in the order the flow reads them, which
/// is what is left once they are ordered by type and renumbered.
fn sort_render_members(wgsl: &str) -> String {
    let Some(start) = wgsl.find("struct renderStruct {\n") else {
        return wgsl.to_string();
    };
    let start = start + "struct renderStruct {\n".len();
    let end = start
        + wgsl[start..]
            .find("\n}")
            .expect("three-rs: a closed struct");
    let mut members: Vec<&str> = wgsl[start..end]
        .lines()
        .map(|line| {
            let (name, ty) = line.split_once(" : ").expect("three-rs: a member");
            // An unnamed one is told apart by where the flow reads it.
            match name.trim().strip_prefix("nodeUniform") {
                Some(_) => ty.trim_end_matches(','),
                None => line.trim().trim_end_matches(','),
            }
        })
        .collect();
    members.sort_unstable();
    format!("{}{}{}", &wgsl[..start], members.join("\n"), &wgsl[end..])
}

/// Renumber the generated names by first appearance and drop what the port
/// does not write. Declarations of temps go, and with them the blank lines, as
/// a `let` has none.
fn canonical(wgsl: &str) -> String {
    let mut out = sort_render_members(wgsl)
        .replace("Three.js r188 - Node System", "three-rs - Node System")
        .replace("enable subgroups;\n", "")
        .replace(
            ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
            " ) {",
        )
        .replace("\tlet nodeConst", "\tnodeConst")
        // `modelViewMatrix`' operator node, assigned into by `billboarding()`.
        .replace("\tvar nodeVar1 : mat4x4<f32> = ", "\tnodeVar1 = ")
        .lines()
        .map(str::trim_end)
        .filter(|line| {
            let line = line.trim_start();
            !line.is_empty()
                && !line.starts_with("var<private> nodeVar")
                && !line.starts_with("var nodeVar")
        })
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        // Kept apart from the vars three numbers from 0 beside them.
        .replace("nodeConst", "nodeVar9999");

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            // A function's temps are its own, and three numbers each
            // function's constants from 0.
            if prefix == "nodeVar" && rest[..at].contains("\nfn ") {
                seen.clear();
            }
            result.push_str(&rest[..at + prefix.len()]);
            rest = &rest[at + prefix.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                let next = seen.len();
                result.push_str(&seen.entry(digits.clone()).or_insert(next).to_string());
                rest = &rest[digits.len()..];
            }
        }
        result.push_str(rest);
        out = result;
    }
    out
}

#[track_caller]
fn assert_same(ours: &str, three: &str, what: &str) {
    let (a, b) = (canonical(ours), canonical(three));
    assert!(
        a == b,
        "{what}: generated WGSL differs from three.js r188\n--- port\n{a}\n--- three\n{b}"
    );
}

#[track_caller]
fn assert_kernel(flow: &ComputeFlow, three: &str, dispatch: u32) {
    let name = flow.name.as_deref().expect("three-rs: a named kernel");
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, name);
    assert_eq!(program.dispatch, [dispatch, 1, 1], "{name}");
}

/// The statements of `main`, one a line, without the declarations around them.
fn flow_lines(wgsl: &str) -> String {
    let wgsl = canonical(wgsl);
    let at = wgsl.find("\t// code\n").expect("three-rs: a main flow");
    wgsl[at..].to_string()
}

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    NodeBuilder::new().build(&setup(material, context, None))
}

/// The rain page's two lights, which an unlit material does not read.
fn lit() -> SetupContext {
    lit_by([LightKind::Directional, LightKind::Ambient])
}

fn lit_by(kinds: [LightKind; 2]) -> SetupContext {
    let lights = kinds
        .into_iter()
        .enumerate()
        .map(|(index, kind)| LightDesc {
            color_node: None,
            ies_map: None,
            projection: None,
            probe_grid: None,
            index,
            kind,
            shadow_map: None,
        })
        .collect();
    SetupContext {
        lights,
        ..SetupContext::default()
    }
}

#[test]
fn particles_kernels_match_three() {
    let particles = particles::particles();
    // `ceil( 200000 / 64 )`.
    assert_kernel(
        &particles.compute_init,
        include_str!("fixtures/webgpu_compute_particles/init_particles.compute.wgsl"),
        3125,
    );
    assert_kernel(
        &particles.compute_particles,
        include_str!("fixtures/webgpu_compute_particles/update_particles.compute.wgsl"),
        3125,
    );
}

/// The sprite's fragment: the colour buffer read at the flat instance varying,
/// and `shapeCircle()`'s smooth edge under `alphaToCoverage`. Its vertex stage
/// is `webgpu_sprites`' with `positions.toAttribute()` for `positionLocal`.
#[test]
fn particles_sprite_matches_three() {
    let particles = particles::particles();
    let material = particles::material(&particles);
    let program =
        with_alpha_to_coverage_samples(true, || build(&material, &SetupContext::default()));
    assert_eq!(
        flow_lines(&program.fragment_wgsl),
        flow_lines(include_str!(
            "fixtures/webgpu_compute_particles/sprite.frag.wgsl"
        ))
    );
    // The attribute, the colour index and what they feed; the rest is the
    // sprite expansion `webgpu_sprites` already gates.
    for wgsl in [
        program.vertex_wgsl.as_str(),
        include_str!("fixtures/webgpu_compute_particles/sprite.vert.wgsl"),
    ] {
        assert!(
            wgsl.contains("\tpositionLocal = position;\n\tpositionLocal = nodeAttribute0;\n"),
            "{wgsl}"
        );
        assert!(wgsl.contains(" = instanceIndex;\n"), "{wgsl}");
    }
}

#[test]
fn rain_kernels_match_three() {
    let rain = rain::rain(&rain::collision_target().texture());
    assert_kernel(
        &rain.compute_init,
        include_str!("fixtures/webgpu_compute_particles_rain/initialize_particles.compute.wgsl"),
        782,
    );
    assert_kernel(
        &rain.compute_particles,
        include_str!("fixtures/webgpu_compute_particles_rain/update_particles.compute.wgsl"),
        782,
    );
}

#[track_caller]
fn assert_flow(ours: &str, three: &str) {
    let (a, b) = (flow_lines(ours), flow_lines(three));
    assert!(a == b, "--- port\n{a}\n--- three\n{b}");
}

/// The flow of a `MeshBasicMaterial` in a scene with lights, less what
/// `BasicLightingModel` adds to it.
///
/// three runs the model for its indirect term, which for an unlit material
/// with no maps is `vec3( 0 ) + vec3( 1 )` times `DiffuseColor`; the port
/// writes the `DiffuseColor` it comes to (`docs/nodes.md` section 61.4). The
/// lines are matched whole, so a model that did anything else would not be
/// taken for this one.
fn without_unlit_model(three: &str) -> String {
    let model = "\
\tdirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
\tdirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
\tindirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
\tindirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
\tambientOcclusion = 1.0;
\tindirectDiffuse = vec4<f32>( 0.0, 0.0, 0.0, 0.0 ).xyz;
\tindirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + vec4<f32>( 1.0, 1.0, 1.0, 0.0 ) ).xyz;
\tindirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
\tindirectDiffuse = ( indirectDiffuse * DiffuseColor.xyz );
\ttotalDiffuse = ( directDiffuse + indirectDiffuse );
\ttotalSpecular = ( directSpecular + indirectSpecular );
\toutgoingLight = ( totalDiffuse + totalSpecular );
";
    let three = three.replace("\n\n", "\n");
    assert_eq!(three.matches(model).count(), 1, "{three}");
    three
        .replace(model, "")
        .replace("outgoingLight", "DiffuseColor.xyz")
}

#[test]
fn rain_materials_match_three() {
    let rain = rain::rain(&rain::collision_target().texture());

    // The drop: `billboarding( { horizontalRotation: true } )` over the
    // `positionNode`, which moves the centre it turns about.
    let program = build(&rain::rain_material(&rain), &lit());
    // The port keeps a `vertexNode` in a var before it is returned.
    let (flow, tail) = flow_lines(&program.vertex_wgsl)
        .split_once("\tnodeVar8 = ")
        .map(|(flow, tail)| (flow.to_string(), tail.to_string()))
        .expect("three-rs: the billboard's clip position");
    let clip = tail.lines().next().unwrap();
    let ours = format!(
        "{flow}{}",
        tail[clip.len() + 1..].replace("nodeVar8;", clip)
    );
    let three = include_str!("fixtures/webgpu_compute_particles_rain/rain.vert.wgsl");
    assert_eq!(ours, flow_lines(three));
    assert_flow(
        &program.fragment_wgsl,
        &without_unlit_model(include_str!(
            "fixtures/webgpu_compute_particles_rain/rain.frag.wgsl"
        )),
    );

    // The ripple.
    let program = build(&rain::ripple_material(&rain), &lit());
    assert_flow(
        &program.vertex_wgsl,
        &include_str!("fixtures/webgpu_compute_particles_rain/ripple.vert.wgsl")
            .replace("VERTEX_", ""),
    );
    assert_flow(
        &program.fragment_wgsl,
        &without_unlit_model(include_str!(
            "fixtures/webgpu_compute_particles_rain/ripple.frag.wgsl"
        )),
    );
}

/// What the collision pass writes. The one line three's lacks is
/// `setupDiffuseColor()`'s opaque clamp: `renderObject()` sets the override's
/// `transparent` to a chain of `||` that ends in `null` for an opaque source,
/// and `isOpaque()` asks for `=== false`. The opacity is 1 either way.
#[test]
fn rain_collision_material_matches_three() {
    let program = build(&rain::collision_pos_material(), &lit());
    let ours = flow_lines(&program.fragment_wgsl);
    assert_eq!(ours.matches("\tDiffuseColor.w = 1.0;\n").count(), 1);
    assert_eq!(
        ours.replace("\tDiffuseColor.w = 1.0;\n", ""),
        flow_lines(include_str!(
            "fixtures/webgpu_compute_particles_rain/collision.frag.wgsl"
        ))
    );
}

#[test]
fn snow_kernels_match_three() {
    let snow = snow::snow(&snow::collision_target().texture());
    // `ceil( 100000 / 64 )`.
    assert_kernel(
        &snow.compute_init,
        include_str!("fixtures/webgpu_compute_particles_snow/init_particles.compute.wgsl"),
        1563,
    );
    assert_kernel(
        &snow.compute_particles,
        include_str!("fixtures/webgpu_compute_particles_snow/update_particles.compute.wgsl"),
        1563,
    );
}

/// The settled flakes in the collision pass: the override's fragment into the
/// red target, with the flakes' `positionNode` as `Renderer.renderObject()`
/// gives it.
#[test]
fn snow_collision_material_matches_three() {
    let snow = snow::snow(&snow::collision_target().texture());
    let mut material = snow::collision_pos_material();
    material.position_node = snow::particle_material(&snow, true).position_node;
    let program =
        NodeBuilder::new()
            .with_output_components(1)
            .build(&setup(&material, &lit(), None));
    assert_flow(
        &program.vertex_wgsl,
        &include_str!("fixtures/webgpu_compute_particles_snow/collision_flakes.vert.wgsl")
            .replace("VERTEX_", ""),
    );
    assert_flow(
        &program.fragment_wgsl,
        &without_unlit_model(include_str!(
            "fixtures/webgpu_compute_particles_snow/collision_flakes.frag.wgsl"
        )),
    );
}

/// `DiffuseColor` of the flakes and of the floor: the opaque clamp on the one,
/// the `opacityNode` on the other. The standard model after it is the port's
/// own order of three's statements, which the material tests gate.
#[test]
fn snow_diffuse_colors_match_three() {
    let diffuse = |wgsl: &str| -> Vec<String> {
        flow_lines(wgsl)
            .lines()
            .filter(|line| line.starts_with("\tDiffuseColor"))
            .map(str::to_string)
            .collect()
    };
    let snow = snow::snow(&snow::collision_target().texture());
    let context = lit_by([LightKind::Directional, LightKind::Hemisphere]);
    for (material, three, count) in [
        (
            snow::particle_material(&snow, false),
            include_str!("fixtures/webgpu_compute_particles_snow/flakes.frag.wgsl"),
            3,
        ),
        (
            snow::floor_material(),
            include_str!("fixtures/webgpu_compute_particles_snow/floor.frag.wgsl"),
            2,
        ),
    ] {
        let three = diffuse(three);
        assert_eq!(three.len(), count, "{three:?}");
        assert_eq!(diffuse(&build(&material, &context).fragment_wgsl), three);
    }
}

#[test]
fn attractors_kernels_match_three() {
    let particles = attractors::particles();
    // `2 ** 18 / 64`.
    assert_kernel(
        &particles.init_compute,
        include_str!("fixtures/webgpu_tsl_compute_attractors_particles/initialize.compute.wgsl"),
        4096,
    );
    // In the kernel three writes `particleMassMultiplier` to a function-local
    // var first and copies that into the shared one. The local has that one
    // reader; the port assigns the shared var directly.
    let three =
        include_str!("fixtures/webgpu_tsl_compute_attractors_particles/update.compute.wgsl");
    let copy = "\tnodeVar3 = nodeVar2;\n";
    assert_eq!(three.matches(copy).count(), 1);
    assert_eq!(three.matches("nodeVar2").count(), 2);
    let three = three
        .replace(copy, "")
        .replace("\tvar nodeVar2 : f32 = ", "\tnodeVar3 = ");
    assert_kernel(&particles.update_compute, &three, 4096);
}

/// The sprite: the speed colour from the velocity attribute's varying, and in
/// the vertex stage the kernel's own mass var for the scale. The rest of the
/// vertex stage is `webgpu_sprites`' and `InstanceNode`'s.
#[test]
fn attractors_sprite_matches_three() {
    let particles = attractors::particles();
    let program = build(
        &attractors::material(&particles),
        &lit_by([LightKind::Ambient, LightKind::Directional]),
    );
    assert_flow(
        &program.fragment_wgsl,
        include_str!("fixtures/webgpu_tsl_compute_attractors_particles/particles.frag.wgsl"),
    );
    let mass = "= ( ( ( ( fn0( ( instanceIndex + 2952395u ) ) - 0.25 ) / ( 1.0 - 0.25 ) ) * ( 1.0 - 0.0 ) ) + 0.0 );";
    for wgsl in [
        program.vertex_wgsl.as_str(),
        include_str!("fixtures/webgpu_tsl_compute_attractors_particles/particles.vert.wgsl"),
    ] {
        assert!(canonical(wgsl).contains(mass), "{wgsl}");
    }
}

/// The page's `change` listener writes the moved attractor's own elements of
/// the two `uniformArray`s, and no others.
#[test]
fn an_attractor_writes_its_own_uniform_elements() {
    let particles = attractors::particles();
    let mut attractors = attractors::attractors(&particles);
    let positions = particles.attractors_positions.get();
    let axes = particles.attractors_rotation_axes.get();

    {
        let mut reference = attractors[1].reference.borrow_mut();
        reference.position.set(7.0, 8.0, 9.0);
        reference.set_rotation(0.0, 0.0, std::f64::consts::FRAC_PI_2);
    }
    attractors[1].on_events(&[TransformControlsEvent::Change]);

    let mut expected = positions.clone();
    expected[3..6].copy_from_slice(&[7.0, 8.0, 9.0]);
    assert_eq!(particles.attractors_positions.get(), expected);

    // `+Y` turned a quarter about `Z`.
    let mut expected = axes.clone();
    expected[3..6].copy_from_slice(&[-1.0, 0.0, 0.0]);
    for (got, want) in particles
        .attractors_rotation_axes
        .get()
        .iter()
        .zip(&expected)
    {
        assert!((got - want).abs() < 1e-12, "{got} {want}");
    }
}
