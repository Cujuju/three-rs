//! Every export of `MaterialXNodes.js`, against three.js r188's own WGSL.
//!
//! `tests/fixtures/materialx_library/page.html` calls each export once, inside
//! a `Fn()` with a layout named `t_<case>`, so that three.js emits every call
//! as a `fn` of its own. The page's fragment program, dumped, is
//! `fragment.wgsl`. This test builds the same wrappers through the port and
//! compares every function, by its text (`tests/wgsl/functions.rs`: r188's own
//! functions have no names to match on).
//!
//! Regenerating the fixture, with `THREE_JS_DIR` at the pin:
//!
//! ```text
//! node tools/dump-webgpu.mjs materialx_library \
//!     --html tests/fixtures/materialx_library/page.html
//! cp target/dumps/materialx_library/m01_fragment_fragment.wgsl \
//!     tests/fixtures/materialx_library/fragment.wgsl
//! ```

use std::rc::Rc;

use three_rs::nodes::materialx as mx;
use three_rs::nodes::node::{FnDef, Type};
use three_rs::nodes::tsl::{
    call, float, int, position_local, shader_fn, to_varying, uv, vec2, vec3, vec4,
};
use three_rs::nodes::{MaterialFlow, NodeBuilder, NodeRef};

#[path = "wgsl/functions.rs"]
mod functions;
use functions::{functions, missing};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/materialx_library/fragment.wgsl"
);

/// What each wrapper's arguments are built from in `page.html`: `p2` is
/// `uv()`, `p3` is `positionLocal` and `f` is `positionLocal.x`.
#[derive(Clone, Copy)]
enum Arg {
    P2,
    P3,
    F,
}

struct Case {
    name: &'static str,
    def: Rc<FnDef>,
    args: &'static [Arg],
}

fn ty(arg: Arg) -> Type {
    match arg {
        Arg::P2 => Type::Vec2,
        Arg::P3 => Type::Vec3,
        Arg::F => Type::F32,
    }
}

/// `t( name, type, inputs, body )` from `page.html`.
fn case(
    name: &'static str,
    ret: Type,
    args: &'static [Arg],
    body: impl Fn(&[NodeRef]) -> NodeRef + 'static,
) -> Case {
    let wgsl_name: &'static str = Box::leak(format!("t_{name}").into_boxed_str());
    const NAMES: [&str; 5] = ["a0", "a1", "a2", "a3", "a4"];
    let params = args
        .iter()
        .enumerate()
        .map(|(i, a)| (NAMES[i], ty(*a)))
        .collect();
    Case {
        name: wgsl_name,
        def: shader_fn(Some(wgsl_name), params, ret, body),
        args,
    }
}

use Arg::{F, P2, P3};

fn cases() -> Vec<Case> {
    let uv = uv;
    vec![
        // noise
        case("noise_float_2", Type::F32, &[P2], |a| {
            mx::mx_noise_float(a[0].clone(), 1.0, 0.0)
        }),
        case("noise_float_3", Type::F32, &[P3], |a| {
            mx::mx_noise_float(a[0].clone(), 1.0, 0.0)
        }),
        case("noise_vec3_2", Type::Vec3, &[P2], |a| {
            mx::mx_noise_vec3(a[0].clone(), 1.0, 0.0)
        }),
        case("noise_vec3_3", Type::Vec3, &[P3], |a| {
            mx::mx_noise_vec3(a[0].clone(), 2.0, 0.5)
        }),
        case("noise_vec4_2", Type::Vec4, &[P2], |a| {
            mx::mx_noise_vec4(a[0].clone(), 1.0, 0.0)
        }),
        case("noise_vec4_3", Type::Vec4, &[P3], |a| {
            mx::mx_noise_vec4(a[0].clone(), 1.0, 0.0)
        }),
        case("cell_noise_float_2", Type::F32, &[P2], |a| {
            mx::mx_cell_noise_float(a[0].clone())
        }),
        case("cell_noise_float_3", Type::F32, &[P3], |a| {
            mx::mx_cell_noise_float(a[0].clone())
        }),
        case("cell_noise_vec3_2", Type::Vec3, &[P2], |a| {
            mx::mx_cell_noise_vec3(a[0].clone())
        }),
        case("cell_noise_vec3_3", Type::Vec3, &[P3], |a| {
            mx::mx_cell_noise_vec3(a[0].clone())
        }),
        // fractal
        case("fractal_noise_float_2d", Type::F32, &[P2], |a| {
            mx::mx_fractal_noise_float_2d(a[0].clone(), 3, 2.0, 0.5, 1.0)
        }),
        case("fractal_noise_float", Type::F32, &[P3], |a| {
            mx::mx_fractal_noise_float(a[0].clone(), 3, 2.0, 0.5, 1.0)
        }),
        case("fractal_noise_vec2", Type::Vec2, &[P3], |a| {
            mx::mx_fractal_noise_vec2(a[0].clone(), 3, 2.0, 0.5, 1.0)
        }),
        case("fractal_noise_vec3", Type::Vec3, &[P3], |a| {
            mx::mx_fractal_noise_vec3(a[0].clone(), 3, 2.0, 0.5, 1.0)
        }),
        case("fractal_noise_vec4", Type::Vec4, &[P3], |a| {
            mx::mx_fractal_noise_vec4(a[0].clone(), 4, 2.5, 0.25, 2.0)
        }),
    ]
    .into_iter()
    .chain(more_cases(uv))
    .collect()
}

fn more_cases(uv: fn() -> NodeRef) -> Vec<Case> {
    use mx::{MxChannel, Place2dOrder};
    vec![
        // helpers
        case("aastep", Type::F32, &[F, F], |a| {
            mx::mx_aastep(a[0].clone(), a[1].clone())
        }),
        case("ramplr", Type::Vec3, &[P3, P3, P2], |a| {
            mx::mx_ramplr(a[0].clone(), a[1].clone(), a[2].clone())
        }),
        case("ramptb", Type::Vec3, &[P3, P3], move |a| {
            mx::mx_ramptb(a[0].clone(), a[1].clone(), uv())
        }),
        case("ramp4", Type::Vec3, &[P3, P3, P3, P3, P2], |a| {
            mx::mx_ramp4(
                a[0].clone(),
                a[1].clone(),
                a[2].clone(),
                a[3].clone(),
                a[4].clone(),
            )
        }),
        case("splitlr", Type::Vec3, &[P3, P3, F, P2], |a| {
            mx::mx_splitlr(a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone())
        }),
        case("splittb", Type::Vec3, &[P3, P3, F], move |a| {
            mx::mx_splittb(a[0].clone(), a[1].clone(), a[2].clone(), uv())
        }),
        case("transform_uv", Type::Vec2, &[F, F, P2], |a| {
            mx::mx_transform_uv(a[0].clone(), a[1].clone(), a[2].clone())
        }),
        case("transform_uv_default", Type::Vec2, &[], move |_| {
            mx::mx_transform_uv(1.0, 0.0, uv())
        }),
        case("safepower", Type::F32, &[F, F], |a| {
            mx::mx_safepower(a[0].clone(), a[1].clone())
        }),
        case("contrast", Type::F32, &[F], |a| {
            mx::mx_contrast(a[0].clone(), 1.0, 0.5)
        }),
        case("contrast_args", Type::F32, &[F, F, F], |a| {
            mx::mx_contrast(a[0].clone(), a[1].clone(), a[2].clone())
        }),
        case("smoothstep", Type::F32, &[F, F, F], |a| {
            mx::mx_smoothstep(a[0].clone(), a[1].clone(), a[2].clone())
        }),
        case("add", Type::Vec3, &[P3, P3], |a| {
            mx::mx_add(a[0].clone(), a[1].clone())
        }),
        case("subtract", Type::Vec3, &[P3, P3], |a| {
            mx::mx_subtract(a[0].clone(), a[1].clone())
        }),
        case("multiply", Type::Vec3, &[P3, F], |a| {
            mx::mx_multiply(a[0].clone(), a[1].clone())
        }),
        case("divide", Type::Vec3, &[P3, F], |a| {
            mx::mx_divide(a[0].clone(), a[1].clone())
        }),
        case("modulo", Type::Vec3, &[P3, F], |a| {
            mx::mx_modulo(a[0].clone(), a[1].clone())
        }),
        case("modulo_default", Type::F32, &[F], |a| {
            mx::mx_modulo(a[0].clone(), 1.0)
        }),
        case("power", Type::F32, &[F, F], |a| {
            mx::mx_power(a[0].clone(), a[1].clone())
        }),
        case("atan2", Type::F32, &[F, F], |a| {
            mx::mx_atan2(a[0].clone(), a[1].clone())
        }),
        case("timer", Type::F32, &[], |_| mx::mx_timer()),
        case("invert", Type::F32, &[F], |a| {
            mx::mx_invert(a[0].clone(), 1.0)
        }),
        case("ifgreater", Type::Vec3, &[F, F, P3, P3], |a| {
            mx::mx_ifgreater(a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone())
        }),
        case("ifgreatereq", Type::Vec3, &[F, F, P3, P3], |a| {
            mx::mx_ifgreatereq(a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone())
        }),
        case("ifequal", Type::F32, &[F, F, F, F], |a| {
            mx::mx_ifequal(a[0].clone(), a[1].clone(), a[2].clone(), a[3].clone())
        }),
        case("separate", Type::F32, &[P3], |a| {
            mx::mx_separate(a[0].clone(), MxChannel::Name("outy"))
                .add(mx::mx_separate(a[0].clone(), MxChannel::Index(2)))
                .add(mx::mx_separate(a[0].clone(), MxChannel::Whole).x())
        }),
        case("place2d", Type::Vec2, &[P2, F], |a| {
            mx::mx_place2d(
                a[0].clone(),
                vec2(0.5, 0.5),
                vec2(2.0, 3.0),
                a[1].clone(),
                vec2(0.25, 0.0),
                Place2dOrder::Node(int(0)),
            )
        }),
        case("place2d_trs", Type::Vec2, &[P2, F], |a| {
            mx::mx_place2d(
                a[0].clone(),
                vec2(0.5, 0.5),
                vec2(2.0, 3.0),
                a[1].clone(),
                vec2(0.25, 0.0),
                Place2dOrder::Trs,
            )
        }),
        case("heighttonormal", Type::Vec3, &[F, P2], |a| {
            mx::mx_heighttonormal(a[0].clone(), 2.0, a[1].clone())
        }),
        // worley
        case("worley_noise_float_2", Type::F32, &[P2], |a| {
            mx::mx_worley_noise_float(a[0].clone(), 1.0, 0)
        }),
        case("worley_noise_float_3", Type::F32, &[P3], |a| {
            mx::mx_worley_noise_float(a[0].clone(), 0.5, 1)
        }),
        case("worley_noise_float_2d", Type::F32, &[P2], |a| {
            mx::mx_worley_noise_float_2d(a[0].clone(), 1.0, 0)
        }),
        case("worley_noise_float_3d", Type::F32, &[P3], |a| {
            mx::mx_worley_noise_float_3d(a[0].clone(), 1.0, 0)
        }),
        case("worley_noise_vec2_2", Type::Vec2, &[P2], |a| {
            mx::mx_worley_noise_vec2(a[0].clone(), 1.0)
        }),
        case("worley_noise_vec2_3", Type::Vec2, &[P3], |a| {
            mx::mx_worley_noise_vec2(a[0].clone(), 1.0)
        }),
        case("worley_noise_vec3_2", Type::Vec3, &[P2], |a| {
            mx::mx_worley_noise_vec3(a[0].clone(), 1.0, 1)
        }),
        case("worley_noise_vec3_3", Type::Vec3, &[P3], |a| {
            mx::mx_worley_noise_vec3(a[0].clone(), 1.0, 2)
        }),
        case("worley_noise_vec3_style_2", Type::Vec3, &[P2], |a| {
            mx::mx_worley_noise_vec3_style(a[0].clone(), 1.0, 0, 0)
        }),
        case("worley_noise_vec3_style_3", Type::Vec3, &[P3], |a| {
            mx::mx_worley_noise_vec3_style(a[0].clone(), 1.0, 1, 0)
        }),
        case("unifiednoise2d", Type::F32, &[P2], |a| {
            mx::mx_unifiednoise2d(mx::UnifiedNoise::new_2d(0, a[0].clone()))
        }),
        case("unifiednoise3d", Type::F32, &[P3], |a| {
            mx::mx_unifiednoise3d(mx::UnifiedNoise::new_3d(2, a[0].clone()))
        }),
        // colour
        case("hsvtorgb", Type::Vec3, &[P3], |a| {
            mx::mx_hsvtorgb(a[0].clone())
        }),
        case("rgbtohsv", Type::Vec3, &[P3], |a| {
            mx::mx_rgbtohsv(a[0].clone())
        }),
        case("srgb_texture_to_lin_rec709", Type::Vec3, &[P3], |a| {
            mx::mx_srgb_texture_to_lin_rec709(a[0].clone())
        }),
        // core
        case("rotate2d", Type::Vec2, &[P2, F], |a| {
            mx::mx_rotate2d(a[0].clone(), a[1].clone())
        }),
        case("rotate3d", Type::Vec3, &[P3, F], |a| {
            mx::mx_rotate3d(a[0].clone(), a[1].clone(), vec3(0.0, 1.0, 0.0))
        }),
        case("rotate3d_axis", Type::Vec3, &[P3, F], |a| {
            mx::mx_rotate3d(a[0].clone(), a[1].clone(), vec3(1.0, 0.0, 0.0))
        }),
    ]
}

/// The port's fragment program for every case, summed into the colour the
/// way `page.html` does.
fn generated(cases: &[Case]) -> String {
    let p3 = to_varying(Some("positionLocal"), position_local());
    let f = p3.x();
    let mut sum = float(0.0);
    for c in cases {
        let args = c
            .args
            .iter()
            .map(|a| match a {
                Arg::P2 => uv(),
                Arg::P3 => p3.clone(),
                Arg::F => f.clone(),
            })
            .collect();
        let value = call(&c.def, args);
        sum = sum.add(if value.ty() == Type::F32 {
            value
        } else {
            value.x()
        });
    }
    let flow = MaterialFlow::new(
        vec4(0.0, 0.0, 0.0, 1.0).add(sum.mul(1e-3)),
        vec4(0.0, 0.0, 0.0, 1.0),
    );
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// `mx_hsvtorgb`, whose statements deliberately differ from three's (see
/// `docs/nodes.md` §8, "The MaterialX library"): three reads f / p / q / t from
/// vars it assigned in a *sibling* `if` branch, so its WGSL is wrong for hue
/// sectors 2 to 5; the port hoists each value in the branch that reads it. Only
/// its signature and control flow are compared.
fn hsvtorgb_skeleton(function: &str) -> String {
    if !function.starts_with("fn ( hsv : vec3<f32> ) -> vec3<f32> {") {
        return function.to_string();
    }
    function
        .lines()
        .filter_map(|line| {
            ["fn ", "if ", "} else", "return"]
                .into_iter()
                .find(|start| line.starts_with(start))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_materialx_export_matches_three() {
    let cases = cases();
    let wgsl = generated(&cases);
    if std::env::var_os("MX_DUMP").is_some() {
        std::fs::write("target/mx_library_port.wgsl", &wgsl).unwrap();
    }
    let ours = functions(&wgsl, hsvtorgb_skeleton);
    let theirs = functions(
        &std::fs::read_to_string(FIXTURE).expect("fixture"),
        hsvtorgb_skeleton,
    );
    for case in &cases {
        for (module, functions) in [("three-rs", &ours), ("three.js", &theirs)] {
            assert!(
                functions.iter().any(|f| f.name == case.name),
                "{module} emitted no `fn {}`",
                case.name
            );
        }
    }
    let failures = missing(&ours, &theirs);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(ours.len(), theirs.len(), "the same functions, each once");
}
