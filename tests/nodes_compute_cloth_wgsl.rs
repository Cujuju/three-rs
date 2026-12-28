//! `webgpu_compute_cloth`'s WGSL against three's own dump
//! (`tools/dump-webgpu.mjs`, three.js r188) of
//! `tools/dump-pages/compute_cloth_steps.html`: both kernels, and both stages
//! of the cloth, of the ball and of the two wireframe helpers.
//!
//! The dump page is the example's own text with steps owed and the wireframe
//! shown. The graded frame has neither: its clock is at 0, so the example
//! itself never builds the kernels there.
//!
//! The fixtures are three's modules verbatim; `tests/wgsl/canonical.rs` says
//! what is normalised before they are compared.

use three_rs::materials::environment::Environment;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::textures::Texture;
use three_rs::ObjectRef;

#[path = "wgsl/canonical.rs"]
mod canonical;
#[path = "../examples/webgpu_compute_cloth.rs"]
#[allow(dead_code)]
mod example;

use canonical::{assert_same, flow};

fn cloth() -> example::Cloth {
    example::Cloth::new(&example::VerletGeometry::new())
}

/// The object under the page's `scene.environment`, which only the lit
/// materials read.
fn build(object: &ObjectRef) -> NodeProgram {
    let object = object.borrow();
    let geometry = object.geometry().unwrap();
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(1, 1, None));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        geometry_attributes: geometry.attribute_descs(),
        geometry_missing_normal: geometry.normal().is_none(),
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(object.material().unwrap(), &context, None))
}

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/webgpu_compute_cloth/", $name, ".wgsl"))
    };
}

/// A lit fragment stage down to the normal and the view direction, which is
/// what the material's own nodes and fields decide. Below is the image based
/// lighting every standard material shares, where three names temps the port
/// writes out (`docs/nodes.md` §8).
///
/// The uniforms lose their numbers: three reads `specularIntensity` twice
/// through one uniform, the port through two.
fn surface(wgsl: &str) -> String {
    let flow = flow(wgsl);
    let end = "positionViewDirection = normalize( v_positionViewDirection );";
    let (head, _) = flow.split_once(end).expect("the view direction");
    let mut parts = head.split("nodeUniform");
    let mut out = parts.next().unwrap().to_string();
    for part in parts {
        out.push_str("nodeUniform");
        out.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    out
}

#[test]
fn spring_forces_matches_three() {
    let program = NodeBuilder::new().build_compute(&cloth().compute_spring_forces);
    assert_same(
        &program.wgsl,
        fixture!("spring_forces.compute"),
        "Spring Forces",
    );
    // 3660 springs
    assert_eq!(program.dispatch, [58, 1, 1]);
}

/// `If( isFixed, () => { Return(); } )` over a `uint`: `if ( bool( … ) )`
/// around a bare `return;`.
#[test]
fn vertex_forces_matches_three() {
    let program = NodeBuilder::new().build_compute(&cloth().compute_vertex_forces);
    // Three writes the object's uniforms ahead of the clock's, the port after.
    let three = fixture!("vertex_forces.compute");
    let at = three.find("struct renderStruct").expect("the clock");
    let (before, clock) = three.split_at(at);
    let (clock, after) = clock.split_once("// vars\n").expect("the vars");
    let object = before.find("struct objectStruct").expect("the uniforms");
    let (before, object) = before.split_at(object);
    let three = format!("{before}{clock}{object}// vars\n{after}");
    // The noise's functions and the kernel number their temps apart: three's
    // `let`s and vars are two counters, the port's are one.
    let (port_head, port_main) = program.wgsl.split_once("@compute").expect("main");
    let (three_head, three_main) = three.split_once("@compute").expect("main");
    assert_same(port_head, three_head, "Vertex Forces' declarations");
    assert_same(port_main, three_main, "Vertex Forces");
    // 31 * 31 vertices
    assert_eq!(program.dispatch, [16, 1, 1]);
}

/// The normal is a varying computed from the same four corners the position is.
#[test]
fn the_cloth_matches_three() {
    let program = build(&cloth().mesh());
    assert_same(
        flow(&program.vertex_wgsl),
        flow(fixture!("cloth.vertex")),
        "the cloth's vertex stage",
    );
    assert_same(
        &surface(&program.fragment_wgsl),
        &surface(fixture!("cloth.fragment")),
        "the cloth's surface",
    );
}

#[test]
fn the_ball_matches_three() {
    let program = build(&example::sphere_mesh());
    assert_same(
        flow(&program.vertex_wgsl),
        flow(fixture!("ball.vertex")),
        "the ball's vertex stage",
    );
    assert_same(
        &surface(&program.fragment_wgsl),
        &surface(fixture!("ball.fragment")),
        "the ball's surface",
    );
}

#[test]
fn the_wireframe_matches_three() {
    let (vertices, springs) = cloth().wireframe();

    let program = build(&vertices);
    // The sprite's rotation, which three holds in a `let` because it is read
    // twice.
    let rotation = "\tlet nodeConst1 = object.nodeUniform6;\n";
    let three = fixture!("vertices.vertex");
    assert!(three.contains(rotation));
    let three = three
        .replace(rotation, "")
        .replace("( nodeConst1 )", "( object.nodeUniform6 )");
    assert_same(
        flow(&program.vertex_wgsl),
        flow(&three),
        "the vertices' vertex stage",
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(fixture!("vertices.fragment")),
        "the vertices' fragment stage",
    );

    let program = build(&springs);
    assert_same(
        flow(&program.vertex_wgsl),
        flow(fixture!("springs.vertex")),
        "the springs' vertex stage",
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(fixture!("springs.fragment")),
        "the springs' fragment stage",
    );
}
