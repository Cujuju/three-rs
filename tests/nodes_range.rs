//! `range()` against three.js r188's own `webgpu_tsl_galaxy` modules.
//!
//! `RangeNode` hashes its values from the instance index, the object's id and a
//! per-node salt, so three things have to be three's for a frame to be three's:
//! the expression, the salts (a counter of `range()` calls) and the object ids
//! (a counter of `Object3D`s). The first two are checked against the fixtures in
//! `tests/fixtures/webgpu_tsl_galaxy/`, which are three's modules verbatim
//! (`tools/dump-webgpu.mjs webgpu_tsl_galaxy`, three.js r188); the third against
//! the page. No GPU is needed.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::{Vector2, Vector3, Vector4};
use three_rs::nodes::tsl::{range, InstanceEntry};
use three_rs::nodes::{NodeBuilder, NodeProgram, Type};
use three_rs::testing::reset_page;
use three_rs::{box_geometry, Color, InstancedMesh, PerspectiveCamera, Scene};

#[path = "../examples/webgpu_tsl_galaxy.rs"]
#[allow(dead_code)] // the example's own `main()` / `init()` are unused here
mod webgpu_tsl_galaxy;

const VERTEX: &str = include_str!("fixtures/webgpu_tsl_galaxy/galaxy.vertex.wgsl");
const FRAGMENT: &str = include_str!("fixtures/webgpu_tsl_galaxy/galaxy.fragment.wgsl");

/// Drop the number from every `prefix<digits>`.
fn unnumber(text: &str, prefix: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split(prefix);
    out.push_str(parts.next().unwrap());
    for part in parts {
        out.push_str(prefix);
        out.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    out
}

/// The parenthesised call that starts `text`.
fn call(text: &str) -> &str {
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &text[..=i];
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced: {text}")
}

/// Every distinct `RangeNode` expression in `main()`, with the temporary that
/// holds its hash index written out and the names that come from counters (the
/// function, the seed uniform, the instance-index varying) unnumbered.
///
/// The temporary itself is the difference this removes: three writes `let
/// nodeConstN`, the port assigns a `nodeVarN` (`docs/nodes.md` §8).
fn ranges(wgsl: &str) -> BTreeSet<String> {
    let main = &wgsl[wgsl.find("\nfn main(").expect("an entry point")..];
    let index: HashMap<&str, &str> = main
        .lines()
        .filter_map(|line| line.trim().strip_suffix(';')?.split_once(" = "))
        .map(|(name, value)| (name.trim_start_matches("let "), value))
        .collect();

    let mut found = BTreeSet::new();
    for (at, _) in main.match_indices("mix( vec4<f32>(") {
        let mix = call(&main[at..]);
        let name = mix.split("( node").nth(1).expect("a hash index");
        let name = format!("node{}", name.split(' ').next().unwrap());
        let mut mix = mix.replace(&name, index[name.as_str()]);
        for prefix in ["fn", "object.nodeUniform", "nodeVarying"] {
            mix = unnumber(&mix, prefix);
        }
        found.insert(mix);
    }
    found
}

/// The body of the only `fnN`, as statements, with `let`s and assigned `var`s
/// spelled alike.
fn hash_function(wgsl: &str) -> Vec<String> {
    let start = wgsl.find("\nfn fn").expect("an emitted hash()") + 1;
    let body = &wgsl[start..];
    let body = &body[..body.find("\n}").unwrap()];
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("var "))
        .map(|line| {
            unnumber(line, "fn fn")
                .replace("let ", "")
                .replace("nodeConst", "nodeVar")
        })
        .collect()
}

fn build(material: &MeshBasicNodeMaterial, count: usize) -> NodeProgram {
    let context = SetupContext {
        instance: Some(InstanceEntry::new(count, 3, false, false)),
        instanced: true,
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &context, None))
}

#[test]
fn galaxy_ranges_match_three() {
    reset_page();
    let program = build(
        &webgpu_tsl_galaxy::galaxy_material(),
        webgpu_tsl_galaxy::COUNT,
    );

    // All four `range()`s in the vertex stage, `radiusRatio` again in the
    // fragment stage.
    assert_eq!(ranges(VERTEX).len(), 4);
    assert_eq!(ranges(FRAGMENT).len(), 1);
    assert_eq!(ranges(&program.vertex_wgsl), ranges(VERTEX));
    assert_eq!(ranges(&program.fragment_wgsl), ranges(FRAGMENT));

    assert_eq!(hash_function(&program.vertex_wgsl), hash_function(VERTEX));
    assert_eq!(
        hash_function(&program.fragment_wgsl),
        hash_function(FRAGMENT)
    );
}

/// The galaxy page constructs its camera, its scene and its one mesh, and three
/// has constructed seven `Object3D`s of its own by then, so the ids are 7, 8, 9.
#[test]
fn a_page_numbers_its_objects_from_seven() {
    // A second page on the thread starts over.
    for _ in 0..2 {
        reset_page();
        let camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
        let scene = Scene::new();
        let mesh = InstancedMesh::new(
            Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
            MeshBasicNodeMaterial::new(),
            1,
        );
        assert_eq!(camera.node.borrow().id, 7);
        assert_eq!(scene.node.borrow().id, 8);
        assert_eq!(mesh.borrow().id, 9);
    }
}

/// `RangeNode.setup()` widens each end by its own rule, and the node's type is
/// the longer of the two.
#[test]
fn ends_widen_to_a_vec4() {
    let vec4 = Vector4::new(5.0, 6.0, 7.0, 8.0);
    for (node, ty, ends) in [
        (range(2.0, 3.0), Type::F32, "2.0, 2.0, 2.0, 2.0"),
        (
            range(Vector2::new(1.0, 2.0), 3.0),
            Type::Vec2,
            "1.0, 2.0, 0.0, 0.0",
        ),
        (
            range(Vector3::new(1.0, 2.0, 3.0), 3.0),
            Type::Vec3,
            "1.0, 2.0, 3.0, 0.0",
        ),
        (
            range(Color::new(0.25, 0.5, 0.75), 3.0),
            Type::Vec3,
            "0.25, 0.5, 0.75, 1.0",
        ),
        (range(vec4, 3.0), Type::Vec4, "5.0, 6.0, 7.0, 8.0"),
        (range(2.0, vec4), Type::Vec4, "2.0, 2.0, 2.0, 2.0"),
    ] {
        assert_eq!(node.ty(), ty);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(node);
        let wgsl = build(&material, 1).fragment_wgsl;
        assert!(
            wgsl.contains(&format!("mix( vec4<f32>( {ends} ), ")),
            "{ends}\n{wgsl}"
        );
    }
}

/// Two nodes with the same ends hash with different salts, and neither puts a
/// buffer or an attribute in the program, at one instance or at many.
#[test]
fn two_equal_ranges_differ_and_store_nothing() {
    for count in [1, 8192] {
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(range(0.0, 1.0).add(range(0.0, 1.0)));
        let with = build(&material, count);
        assert_eq!(ranges(&with.fragment_wgsl).len(), 2);

        let without = build(&MeshBasicNodeMaterial::new(), count);
        assert_eq!(with.vertex_buffers().len(), without.vertex_buffers().len());
        assert!(!with.fragment_wgsl.contains("NodeBuffer_"));
    }
}
