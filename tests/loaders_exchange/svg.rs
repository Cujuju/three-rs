//! `SVGLoader`, against `tests/exchange/cases/svg.mjs`.

use serde_json::{json, Value};
use three_rs::core::TypedArray;
use three_rs::extras::Curve;
use three_rs::loaders::{
    points_to_stroke, SvgGradient, SvgGradientKind, SvgGradientUnits, SvgLoader, SvgPath,
    SvgSpreadMethod, SvgStyle, SvgUnit, DEFAULT_ARC_DIVISIONS, DEFAULT_MIN_DISTANCE,
};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::{ColorSpace, Vector2};
use three_rs::textures::{Texture, Wrapping};

use crate::describe::{array, number, numbers};
use crate::{check, text};

/// `path.getPoints()`'s default `divisions`.
const DIVISIONS: usize = 12;

fn xy(points: &[Vector2]) -> Vec<f64> {
    points.iter().flat_map(|p| [p.x, p.y]).collect()
}

fn f32s(values: impl IntoIterator<Item = f64>) -> Vec<f32> {
    values.into_iter().map(|v| v as f32).collect()
}

fn attribute(geometry: &three_rs::core::BufferGeometry, name: &str) -> Vec<f32> {
    match &*geometry.get_attribute(name).unwrap().data() {
        TypedArray::F32(v) => v.clone(),
        other => panic!("{name} is a {other:?}"),
    }
}

fn strokes(path: &SvgPath) -> Vec<Option<three_rs::core::BufferGeometry>> {
    let style = path.style.stroke_style();
    let stroke = |points: Vec<Vector2>| {
        points_to_stroke(&points, &style, DEFAULT_ARC_DIVISIONS, DEFAULT_MIN_DISTANCE)
    };
    let sub_paths = path.path.sub_paths.iter();
    sub_paths.map(|p| stroke(p.get_points(DIVISIONS))).collect()
}

fn style(s: &SvgStyle) -> Value {
    json!({
        "fill": s.fill,
        "fillOpacity": number(s.fill_opacity),
        "fillRule": s.fill_rule,
        "opacity": s.opacity.map(number),
        "stroke": s.stroke,
        "strokeOpacity": number(s.stroke_opacity),
        "strokeWidth": number(s.stroke_width),
        "strokeLineJoin": s.stroke_line_join,
        "strokeLineCap": s.stroke_line_cap,
        "strokeMiterLimit": number(s.stroke_miter_limit),
        "visibility": s.visibility,
    })
}

fn gradient(g: &SvgGradient) -> Value {
    let (kind, at) = match g.kind {
        SvgGradientKind::Linear { x1, y1, x2, y2 } => ("linearGradient", vec![x1, y1, x2, y2]),
        SvgGradientKind::Radial { cx, cy, r, fx, fy } => {
            ("radialGradient", vec![cx, cy, r, fx, fy])
        }
    };
    let stops = g.stops.iter();
    json!({
        "type": kind,
        "units": match g.units {
            SvgGradientUnits::ObjectBoundingBox => "objectBoundingBox",
            SvgGradientUnits::UserSpaceOnUse => "userSpaceOnUse",
        },
        "spreadMethod": match g.spread_method {
            SvgSpreadMethod::Pad => "pad",
            SvgSpreadMethod::Reflect => "reflect",
            SvgSpreadMethod::Repeat => "repeat",
        },
        "transform": g.transform.map(|m| numbers(&m.elements)),
        "stops": stops.map(|s| json!([number(s.offset), s.color, number(s.opacity)])).collect::<Vec<_>>(),
        "at": numbers(&at),
    })
}

fn material(m: &MeshBasicNodeMaterial) -> Value {
    json!({
        "color": m.color.get_hex(ColorSpace::Srgb),
        "opacity": number(m.opacity),
        "transparent": m.transparent,
        "side": if m.side == Side::Double { 2 } else { 0 },
        "depthWrite": m.depth_write,
    })
}

fn texels(texture: &Texture) -> Value {
    /// `step` in `svg.mjs`.
    const STEP: usize = 15;
    // three's constants for the wrapping modes.
    let wrap = |wrapping| match wrapping {
        Wrapping::Repeat => 1000,
        Wrapping::ClampToEdge => 1001,
        Wrapping::MirroredRepeat => 1002,
    };
    let inner = texture.borrow();
    let data = inner.data.as_ref().unwrap();
    let (width, height) = (inner.width as usize, inner.height as usize);
    let mut samples = Vec::new();
    for y in (0..height).step_by(STEP) {
        for x in (0..width).step_by(STEP) {
            samples.extend_from_slice(&data[(y * width + x) * 4..][..4]);
        }
    }
    json!({
        "width": width,
        "height": height,
        "step": STEP,
        "wrap": [wrap(inner.wrap_s), wrap(inner.wrap_t)],
        "matrix": numbers(&inner.matrix.elements),
        "samples": samples,
    })
}

fn describe(path: &SvgPath) -> Value {
    let sub_paths = path.path.sub_paths.iter().map(|p| {
        let types: Vec<&str> = p.curves.iter().map(|c| c.type_name()).collect();
        json!({
            "autoClose": p.auto_close,
            "curves": types.join(" "),
            "points": p.curves.iter().map(|c| numbers(&xy(&c.get_points(3)))).collect::<Vec<_>>(),
        })
    });
    let strokes = strokes(path).into_iter().map(|g| {
        let g = g?;
        let position: Vec<f64> = attribute(&g, "position")
            .iter()
            .map(|&v| v.into())
            .collect();
        Some(json!({
            "position": numbers(&position),
            "normal": array(&attribute(&g, "normal")),
            "uv": array(&attribute(&g, "uv")),
        }))
    });
    json!({
        "id": path.node.attribute("id"),
        "color": path.path.color.get_hex(ColorSpace::Srgb),
        "style": style(&path.style),
        "transform": numbers(&path.transform.elements),
        "subPaths": sub_paths.collect::<Vec<_>>(),
        "shapes": path.to_shapes().iter().map(|s| [s.curves.len(), s.holes.len()]).collect::<Vec<_>>(),
        "stroke": path.create_stroke_material().as_ref().map(material),
        "strokes": strokes.collect::<Vec<_>>(),
    })
}

fn hash(values: &[f32]) -> Value {
    array(values)["hash"].take()
}

fn summarize(path: &SvgPath) -> Value {
    let shapes: Vec<String> = path
        .to_shapes()
        .iter()
        .map(|s| (1 + s.holes.len()).to_string())
        .collect();
    let sub_paths = &path.path.sub_paths;
    let points = sub_paths.iter().flat_map(|p| xy(&p.get_points(DIVISIONS)));
    let strokes = strokes(path).into_iter().flatten();
    let positions: Vec<f32> = strokes.flat_map(|g| attribute(&g, "position")).collect();
    json!([
        path.path.color.get_hex(ColorSpace::Srgb),
        number(path.style.stroke_width),
        shapes.join(" "),
        sub_paths.iter().map(|p| p.curves.len()).sum::<usize>(),
        hash(&f32s(points)),
        hash(&positions),
    ])
}

#[test]
fn consecutive_arcs_preserve_exact_joins() {
    let svg = SvgLoader::new()
        .parse(
            r#"<svg>
                <path d="m60.246852,-100.75799
                a12,12 0 0 1 -14.485281,-1.90702
                 12,12 0 0 1 -1.907023,-14.48528
                 12,12 0 0 1 13.498133,-5.59111
                 12,12 0 0 1 8.894172,11.59111 h-12 z"/>
                <path d="M0 0 a2 2 0 0 1 3 2 2 2 0 0 1 3 2"/>
            </svg>"#,
        )
        .unwrap();
    let types = |path: &SvgPath| {
        path.path.sub_paths[0]
            .curves
            .iter()
            .map(|curve| curve.type_name())
            .collect::<Vec<_>>()
    };
    // Only the second join needs a connector, even though its gap is one ulp.
    assert_eq!(
        types(&svg.paths[0]),
        [
            "EllipseCurve",
            "EllipseCurve",
            "LineCurve",
            "EllipseCurve",
            "EllipseCurve",
            "LineCurve",
        ]
    );
    assert_eq!(types(&svg.paths[1]), ["EllipseCurve", "EllipseCurve"]);
}

#[test]
fn svg() {
    check("svg", |bytes, options, is_asset| {
        let mut loader = SvgLoader::new();
        if let Some(dpi) = options["defaultDPI"].as_f64() {
            loader.default_dpi = dpi;
        }
        loader.default_unit = match options["defaultUnit"].as_str() {
            Some("mm") => SvgUnit::Mm,
            Some("in") => SvgUnit::In,
            Some("pc") => SvgUnit::Pc,
            _ => SvgUnit::Px,
        };
        let svg = loader.parse(text(bytes))?;
        if options["baked"] == true {
            let fill = svg.paths[0].create_fill_material()?.unwrap();
            return Ok(json!({
                "material": material(&fill),
                "map": fill.map.as_ref().map(texels),
            }));
        }
        let path = if is_asset { summarize } else { describe };
        let gradients = svg.gradients.iter();
        Ok(json!({
            "paths": svg.paths.iter().map(path).collect::<Vec<_>>(),
            "gradients": gradients
                .map(|(id, g)| (id.clone(), gradient(g)))
                .collect::<serde_json::Map<_, _>>(),
        }))
    });
}
