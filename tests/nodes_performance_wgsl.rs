//! The WGSL gate for the r188 performance pages, against three's own dumps of
//! them (`tests/fixtures/<page>/`, `tools/dump-webgpu.mjs` at r188). The
//! canonicaliser in `tests/wgsl/canonical.rs` lists what is normalised.
//!
//! A lit fragment stage is compared after [`fold`] as well. Three puts a value
//! in a temp where the builder counts a second reader for it, and the port
//! counts fewer: for an `Fn` it inlines, and for the arguments of a texture
//! read. `fold` writes every temp with one reader where it is read, in both
//! texts, so what is left is the arithmetic and its order.

use three_rs::lights::LightKind;
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, SetupContext, Side};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Color, MeshBasicNodeMaterial, Texture};

#[path = "wgsl/canonical.rs"]
mod canonical;

use canonical::{assert_same, canonical, flow};

/// The numbered temps of `wgsl` that are read once, and its plain aliases,
/// written out where they are read. See the module comment.
fn fold(wgsl: &str) -> String {
    fold_read(wgsl, 1)
}

/// [`fold`] for the temps with up to `limit` readers.
fn fold_read(wgsl: &str, limit: usize) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let uses = |line: &str, name: &str| -> Vec<usize> {
        line.match_indices(name)
            .map(|(at, _)| at)
            .filter(|&at| !line[..at].ends_with(word) && !line[at + name.len()..].starts_with(word))
            .collect()
    };
    let numbered = |name: &str| {
        name.strip_prefix('t')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };

    let mut lines: Vec<String> = canonical(wgsl).lines().map(str::to_string).collect();
    // The aliases first: what one names may have had no other reader.
    for aliases in [true, false] {
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at].trim().trim_end_matches(';').to_string();
            let Some((target, value)) = line.split_once(" = ") else {
                at += 1;
                continue;
            };
            let name = target.trim_start_matches("let ");
            let readers: usize = lines[at + 1..]
                .iter()
                .map(|line| uses(line, name).len())
                .sum();
            let folds = if aliases {
                target.starts_with("let ") && value.chars().all(word)
            } else {
                (numbered(name) || name == "NORMAL_normalView") && readers <= limit
            };
            if !folds {
                at += 1;
                continue;
            }
            for line in &mut lines[at + 1..] {
                for start in uses(line, name).into_iter().rev() {
                    line.replace_range(start..start + name.len(), value);
                }
            }
            lines.remove(at);
        }
    }

    // Number what is left again, in the order it is written.
    let mut text = lines.join("\n");
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some((name, _)) = line.trim().split_once(" = ") {
            if numbered(name) && !names.iter().any(|seen| seen == name) {
                names.push(name.to_string());
            }
        }
    }
    for (index, name) in names.iter().enumerate() {
        text = text
            .lines()
            .map(|line| {
                let mut line = line.to_string();
                for start in uses(&line, name).into_iter().rev() {
                    line.replace_range(start..start + name.len(), &format!("temp{index}"));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    text
}

#[track_caller]
fn assert_same_fragment(ours: &str, three: &str, what: &str) {
    assert_same(&fold(flow(ours)), &fold(flow(three)), what);
}

/// [`assert_same_fragment`] for a material under a light, whose loop leaves two
/// more differences `docs/nodes.md` §8 lists: three zeroes the light
/// accumulators together where the port zeroes each ahead of its first use, and
/// three repeats what `fwidth()` reads where the port keeps it in a temp. So
/// every temp is written out, and the initial values come first, sorted.
#[track_caller]
fn assert_same_lit_fragment(ours: &str, three: &str, what: &str) {
    let normal = |wgsl: &str| {
        let text = fold_read(flow(wgsl), usize::MAX);
        let initial = |line: &&str| {
            line.trim()
                .split_once(" = ")
                .is_some_and(|(_, value)| value == "1.0;" || value == "vec3<f32>( 0.0, 0.0, 0.0 );")
                && !line.contains(".w = ")
        };
        let (mut first, rest): (Vec<&str>, Vec<&str>) = text.lines().partition(initial);
        first.sort_unstable();
        first.extend(rest);
        first.join("\n")
    };
    assert_same(&normal(ours), &normal(three), what);
}

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    NodeBuilder::new().build(&setup(material, context, None))
}

/// `webgpu_performance`'s two programs: the dungeon's materials with ambient
/// occlusion, metalness and roughness maps, one double-sided and one not,
/// under an environment and no light.
#[test]
fn the_dungeon_matches_three() {
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(2, 1, Some(vec![0; 8])));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };

    let map = || Some(Texture::new(2, 2, Some(vec![0; 16])));
    let program = |side: Side| {
        let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 1.0);
        material.ao_map = map();
        material.metalness_map = map();
        material.roughness_map = map();
        material.side = side;
        build(&material, &context)
    };

    let wall = program(Side::Double);
    assert_same(
        flow(&wall.vertex_wgsl),
        flow(include_str!("fixtures/webgpu_performance/wall.vertex.wgsl")),
        "the wall's vertex stage",
    );
    assert_same_fragment(
        &wall.fragment_wgsl,
        include_str!("fixtures/webgpu_performance/wall.fragment.wgsl"),
        "the wall's fragment stage",
    );
    assert_same_fragment(
        &program(Side::Front).fragment_wgsl,
        include_str!("fixtures/webgpu_performance/floor.fragment.wgsl"),
        "the floor's fragment stage",
    );
}

/// `webgpu_performance_renderbundle`'s two pairs: a double-sided toon mesh and
/// the instanced one, under a directional light. The bundle itself leaves no
/// trace in the shaders.
#[test]
fn the_bundled_meshes_match_three() {
    let context = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            shadow_map: None,
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
        }],
        ..SetupContext::default()
    };

    let mut material = MeshBasicNodeMaterial::toon(Color::from_hex(0xff8800), None);
    material.side = Side::Double;
    let mesh = build(&material, &context);
    assert_same(
        flow(&mesh.vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_performance_renderbundle/mesh.vertex.wgsl"
        )),
        "the mesh's vertex stage",
    );
    assert_same_lit_fragment(
        &mesh.fragment_wgsl,
        include_str!("fixtures/webgpu_performance_renderbundle/mesh.fragment.wgsl"),
        "the mesh's fragment stage",
    );

    let material = MeshBasicNodeMaterial::toon(Color::from_hex(0xffffff), None);
    let instanced = build(
        &material,
        &SetupContext {
            instance: Some(InstanceEntry::new(10, 2, false, false)),
            ..context
        },
    );
    // The instance matrix, which the normal reads again, in a temp here and
    // written twice there, and its columns by an unsigned index.
    let vertex = |wgsl: &str| fold_read(flow(wgsl), usize::MAX).replace("u ]", " ]");
    assert_same(
        &vertex(&instanced.vertex_wgsl),
        &vertex(include_str!(
            "fixtures/webgpu_performance_renderbundle/instanced.vertex.wgsl"
        )),
        "the instanced mesh's vertex stage",
    );
    assert_same_lit_fragment(
        &instanced.fragment_wgsl,
        include_str!("fixtures/webgpu_performance_renderbundle/instanced.fragment.wgsl"),
        "the instanced mesh's fragment stage",
    );
}
