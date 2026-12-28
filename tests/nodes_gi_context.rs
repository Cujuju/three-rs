//! `builtinGIContext( ao, gi )` on a lit material, against three.js' own WGSL.
//!
//! `tests/fixtures/tsl_batch/gi_opaque.wgsl` and `gi_transparent.wgsl` (and
//! `gi_standard.wgsl`) are three's dumped fragment shaders for `gi_probe.html` in the same directory:
//! a `MeshLambertNodeMaterial` under an ambient light. The checks read the
//! statements the context adds and their order, and run on three's shader too.
//!
//! No GPU: this reads the generated WGSL. `tests/gi_context_frames.rs` renders
//! it through a `PassNode`.

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, AoContext, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, uv, vec3_join};
use three_rs::nodes::NodeBuilder;

/// `builtinGIContext`'s floor on `ao`.
const MIN_AO: f64 = 1e-3;

fn lambert(transparent: bool) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    material.transparent = transparent;
    material
}

fn fragment(material: MeshBasicNodeMaterial) -> String {
    let ao = uv().x().max(MIN_AO);
    let gi = vec3_join(vec![uv(), float(0.5)]).div(&ao);
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Ambient,
            spot: Default::default(),
            shadow_map: None,
        }],
        ambient_occlusion: Some(AoContext { node: ao }),
        indirect_light: Some(AoContext { node: gi }),
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/tsl_batch/{name}.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The statements of `main`, with the uv varying's number taken out.
fn statements(wgsl: &str) -> Vec<String> {
    let main = &wgsl[wgsl.find("fn main(").expect("no main")..];
    main.lines()
        .map(|line| {
            let line = line.trim();
            match line.find("nodeVarying") {
                None => line.to_owned(),
                Some(at) => {
                    let (head, tail) = line.split_at(at + "nodeVarying".len());
                    format!(
                        "{head}{}",
                        tail.trim_start_matches(|c: char| c.is_ascii_digit())
                    )
                }
            }
        })
        .collect()
}

#[test]
fn gi_joins_the_irradiance_divided_by_the_occlusion() {
    for (whose, wgsl) in [
        ("three", fixture("gi_opaque")),
        ("port", fragment(lambert(false))),
    ] {
        let lines = statements(&wgsl);
        let at = |wanted: &str| {
            lines
                .iter()
                .position(|l| l == wanted)
                .unwrap_or_else(|| panic!("{whose}: no `{wanted}` in\n{wgsl}"))
        };
        // The name `ao` got: a `let` in three, a hoisted var in the port.
        let property = lines
            .iter()
            .position(|l| l.starts_with("AmbientOcclusion = "))
            .unwrap_or_else(|| panic!("{whose}: no AmbientOcclusion in\n{wgsl}"));
        let ao = lines[property]
            .trim_start_matches("AmbientOcclusion = ")
            .trim_end_matches(';');
        let declared = lines[..property]
            .iter()
            .any(|l| l.ends_with(&format!("{ao} = max( nodeVarying.x, 0.001 );")));
        assert!(declared, "{whose}: {ao} is not the floored ao\n{wgsl}");

        let occlusion = at("ambientOcclusion = ( ambientOcclusion * AmbientOcclusion );");
        let gi = at(&format!(
            "irradiance = ( irradiance + ( vec3<f32>( nodeVarying, 0.5 ) / vec3<f32>( {ao} ) ) );"
        ));
        let diffuse = at("indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );");
        assert!(property < occlusion && occlusion < gi && gi < diffuse);
    }
}

/// The Physical lighting model reads `irradiance` once, in `indirectDiffuse()`.
#[test]
fn gi_reaches_a_standard_material_before_its_diffuse() {
    let standard = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    for (whose, wgsl) in [
        ("three", fixture("gi_standard")),
        ("port", fragment(standard)),
    ] {
        let lines = statements(&wgsl);
        let at = |found: &dyn Fn(&str) -> bool| {
            lines
                .iter()
                .position(|l| found(l))
                .unwrap_or_else(|| panic!("{whose}: a statement is missing in\n{wgsl}"))
        };
        let gi =
            at(&|l| l.starts_with("irradiance = ( irradiance + ( vec3<f32>( nodeVarying, 0.5 )"));
        let read = at(&|l| l.contains("irradiance * ") && !l.contains("iblIrradiance *"));
        assert!(gi < read, "{whose}: gi added after it is read\n{wgsl}");
    }
}

#[test]
fn a_transparent_material_ignores_the_context() {
    for (whose, wgsl) in [
        ("three", fixture("gi_transparent")),
        ("port", fragment(lambert(true))),
    ] {
        assert!(!wgsl.contains("0.001"), "{whose}: ao applied\n{wgsl}");
        assert!(
            !wgsl.contains("AmbientOcclusion :"),
            "{whose}: occlusion declared\n{wgsl}"
        );
    }
}
