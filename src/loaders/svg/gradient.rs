//! `SVGLoader`'s gradients: `parseGradients()` and `buildGradientTexture()`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::css::{parse_declarations, Property};
use super::parser::element_style;
use super::transform::parse_transform;
use super::{href, trim, Lengths, SvgPath};
use crate::extras::Curve;
use crate::loaders::obj_loader::parse_float;
use crate::loaders::xml::XmlElement;
use crate::math::math_utils::clamp;
use crate::math::{Box2, Color, ColorSpace, Matrix3, Vector2};
use crate::textures::{MinFilter, Texture, Wrapping};

/// `buildGradientTexture()`'s default `resolution`, in texels.
const RESOLUTION: u32 = 256;

/// A `<stop>`.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgStop {
    /// `offset`, in 0..1.
    pub offset: f64,
    /// `stop-color`.
    pub color: String,
    /// `stop-opacity`, in 0..1.
    pub opacity: f64,
}

/// Where a gradient runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SvgGradientKind {
    /// `linearGradient`: from (`x1`, `y1`) to (`x2`, `y2`).
    #[allow(missing_docs)]
    Linear { x1: f64, y1: f64, x2: f64, y2: f64 },
    /// `radialGradient`: from the focus to the circle about (`cx`, `cy`).
    #[allow(missing_docs)]
    Radial {
        cx: f64,
        cy: f64,
        r: f64,
        fx: f64,
        fy: f64,
    },
}

/// `gradientUnits`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SvgGradientUnits {
    /// `objectBoundingBox`: fractions of the shape's bounding box.
    #[default]
    ObjectBoundingBox,
    /// `userSpaceOnUse`: the shape's own coordinates.
    UserSpaceOnUse,
}

/// `spreadMethod`: what is past the gradient's ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SvgSpreadMethod {
    /// `pad`: the end's color.
    #[default]
    Pad,
    /// `reflect`: the gradient, back and forth.
    Reflect,
    /// `repeat`: the gradient again.
    Repeat,
}

/// One of `data.gradients`.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgGradient {
    /// `type` and the coordinates.
    pub kind: SvgGradientKind,
    /// `gradientUnits`.
    pub units: SvgGradientUnits,
    /// `spreadMethod`.
    pub spread_method: SvgSpreadMethod,
    /// `gradientTransform`.
    pub transform: Option<Matrix3>,
    /// `stops`, by offset.
    pub stops: Vec<SvgStop>,
}

/// A gradient element before it inherits.
struct Entry {
    is_radial: bool,
    attributes: HashMap<&'static str, String>,
    stops: Option<Vec<SvgStop>>,
    href: Option<String>,
}

const ATTRIBUTES: [&str; 12] = [
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "fx",
    "fy",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
];

fn parse_stop(element: &XmlElement) -> SvgStop {
    let mut style = parse_declarations(element_style(element));
    let mut read = |property: Property| {
        let attribute = element.attribute(property.name()).unwrap_or("");
        if attribute.is_empty() {
            style.remove(&property).unwrap_or_default()
        } else {
            attribute.to_owned()
        }
    };
    let color = match read(Property::StopColor) {
        color if color.is_empty() => "#000".into(),
        color => color,
    };
    let opacity = match read(Property::StopOpacity) {
        opacity if opacity.is_empty() => 1.0,
        opacity => clamp(parse_float(&opacity), 0.0, 1.0),
    };
    let offset = match element.attribute("offset") {
        None | Some("") => 0.0,
        Some(offset) => {
            let scale = if trim(offset).ends_with('%') {
                100.0
            } else {
                1.0
            };
            clamp(parse_float(offset) / scale, 0.0, 1.0)
        }
    };
    SvgStop {
        offset,
        color,
        opacity,
    }
}

fn parse_entry(element: &XmlElement) -> Entry {
    let stops: Vec<SvgStop> = element
        .descendants()
        .into_iter()
        .filter(|e| e.local_name() == "stop")
        .map(|e| parse_stop(e))
        .collect();
    let attribute = |&name: &&'static str| Some((name, element.attribute(name)?.to_owned()));
    Entry {
        is_radial: element.name == "radialGradient",
        attributes: ATTRIBUTES.iter().filter_map(attribute).collect(),
        stops: (!stops.is_empty()).then_some(stops),
        href: href(element).strip_prefix('#').map(str::to_owned),
    }
}

/// `inherit( id, visited )`: takes what `id` leaves out from what it refers
/// to, which inherits first.
fn inherit(parsed: &mut HashMap<String, Entry>, id: &str, visited: &mut HashSet<String>) {
    if !visited.insert(id.to_owned()) {
        return;
    }
    let Some(href) = parsed.get(id).and_then(|entry| entry.href.clone()) else {
        return;
    };
    if !parsed.contains_key(&href) {
        return;
    }
    inherit(parsed, &href, visited);
    let parent = &parsed[&href];
    let (stops, attributes) = (parent.stops.clone(), parent.attributes.clone());
    if let Some(entry) = parsed.get_mut(id) {
        entry.stops = entry.stops.take().or(stops);
        for (name, value) in attributes {
            entry.attributes.entry(name).or_insert(value);
        }
    }
}

/// `parseGradients( xml )`.
pub(super) fn parse_gradients(
    root: &XmlElement,
    lengths: &Lengths,
) -> Result<HashMap<String, SvgGradient>, String> {
    let mut parsed = HashMap::new();
    for element in root.descendants() {
        if matches!(element.local_name(), "linearGradient" | "radialGradient") {
            if let Some(id) = element.attribute("id").filter(|id| !id.is_empty()) {
                parsed.insert(id.to_owned(), parse_entry(element));
            }
        }
    }
    let ids: Vec<String> = parsed.keys().cloned().collect();
    for id in &ids {
        inherit(&mut parsed, id, &mut HashSet::new());
    }
    let finish = |(id, entry)| Ok((id, finish(entry, lengths)?));
    parsed.into_iter().map(finish).collect()
}

fn finish(entry: Entry, lengths: &Lengths) -> Result<SvgGradient, String> {
    let attribute = |name| entry.attributes.get(name).map(String::as_str);
    let units = match attribute("gradientUnits") {
        Some("userSpaceOnUse") => SvgGradientUnits::UserSpaceOnUse,
        _ => SvgGradientUnits::ObjectBoundingBox,
    };
    let is_box = units == SvgGradientUnits::ObjectBoundingBox;
    let coordinate = |name, default| match attribute(name) {
        None => default,
        Some(text) if text.ends_with('%') => parse_float(text) / 100.0,
        Some(text) => lengths.parse(text),
    };
    let kind = if entry.is_radial {
        let default = if is_box { 0.5 } else { 0.0 };
        let (cx, cy) = (coordinate("cx", default), coordinate("cy", default));
        SvgGradientKind::Radial {
            cx,
            cy,
            r: coordinate("r", default),
            fx: coordinate("fx", cx),
            fy: coordinate("fy", cy),
        }
    } else {
        SvgGradientKind::Linear {
            x1: coordinate("x1", 0.0),
            y1: coordinate("y1", 0.0),
            x2: coordinate("x2", if is_box { 1.0 } else { 0.0 }),
            y2: coordinate("y2", 0.0),
        }
    };
    let transform = match attribute("gradientTransform") {
        None | Some("") => None,
        Some(text) => {
            let mut transform = Matrix3::identity();
            parse_transform(text, &mut transform)?;
            Some(transform)
        }
    };
    let mut stops = entry.stops.unwrap_or_default();
    stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    Ok(SvgGradient {
        kind,
        units,
        spread_method: match attribute("spreadMethod") {
            Some("reflect") => SvgSpreadMethod::Reflect,
            Some("repeat") => SvgSpreadMethod::Repeat,
            _ => SvgSpreadMethod::Pad,
        },
        transform,
        stops,
    })
}

/// A color stop of the canvas gradient: channels in 0..1, not premultiplied.
type CanvasStop = (f64, [f64; 4]);

/// `addStops( canvasGradient, stops )`.
fn canvas_stops(stops: &[SvgStop]) -> Result<Vec<CanvasStop>, String> {
    let parse = |stop: &SvgStop| {
        let mut color = Color::default();
        // The canvas reads CSS, of which `setStyle()` takes a part.
        let css = parse_declarations(&format!("stop-color:{}", stop.color));
        let style = css.get(&Property::StopColor).map_or("", String::as_str);
        if stop.offset.is_nan() || !color.try_set_style(style, ColorSpace::Srgb) {
            return Err(format!("A gradient stop is not a color: {}", stop.color));
        }
        let alpha = match style.strip_prefix("rgba(") {
            // Overridden by the stop's own opacity, as three does.
            Some(_) if stop.opacity < 1.0 => stop.opacity,
            Some(rgba) => rgba
                .trim_end_matches(')')
                .rsplit(',')
                .next()
                .map_or(1.0, parse_float),
            None => stop.opacity,
        };
        color.convert_linear_to_srgb();
        Ok((stop.offset, [color.r, color.g, color.b, alpha]))
    };
    stops.iter().map(parse).collect()
}

/// The canvas gradient's texel at `t`.
fn sample(stops: &[CanvasStop], t: f64) -> [u8; 4] {
    let after = stops.partition_point(|(offset, _)| *offset <= t);
    let color = if after == 0 {
        stops[0].1
    } else if after == stops.len() {
        stops[after - 1].1
    } else {
        let ((t0, a), (t1, b)) = (stops[after - 1], stops[after]);
        let mix = (t - t0) / (t1 - t0);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * mix)
    };
    if color[3] == 0.0 {
        return [0; 4]; // The canvas holds premultiplied texels.
    }
    color.map(|channel| (channel * 255.0).round() as u8)
}

/// `computeLocalBBox( shapePath, worldTransform )`: the path's bounding box
/// before its transform.
fn local_bounding_box(path: &SvgPath) -> Option<Box2> {
    let mut inverse = path.transform;
    inverse.invert();
    let mut bounds = Box2::default();
    for sub_path in &path.path.sub_paths {
        for mut point in sub_path.get_points(12) {
            point.apply_matrix3(&inverse);
            bounds.expand_by_point(&point);
        }
    }
    (!bounds.is_empty()).then_some(bounds)
}

/// `buildGradientTexture( gradient, shapePath )`: the gradient baked in its
/// own space, with the texture matrix taking the shape's positions, which its
/// UVs equal, there.
pub(super) fn build_texture(
    gradient: &SvgGradient,
    path: &SvgPath,
) -> Result<Option<Texture>, String> {
    if gradient.stops.is_empty() {
        return Ok(None);
    }
    let bounds = match gradient.units {
        SvgGradientUnits::UserSpaceOnUse => None,
        SvgGradientUnits::ObjectBoundingBox => match local_bounding_box(path) {
            None => return Ok(None),
            bounds => bounds,
        },
    };
    let size = bounds.map(|b| b.get_size());
    // Gradient space to the shape's own.
    let to_local = |x: f64, y: f64| {
        let mut point = Vector2::new(x, y);
        if let Some(transform) = &gradient.transform {
            point.apply_matrix3(transform);
        }
        if let (Some(bounds), Some(size)) = (&bounds, &size) {
            point.x = bounds.min.x + point.x * size.x;
            point.y = bounds.min.y + point.y * size.y;
        }
        point
    };
    let resolution = f64::from(RESOLUTION);
    let mut matrix = Matrix3::identity();
    let mut data = Vec::new();
    let height;
    match gradient.kind {
        SvgGradientKind::Linear { x1, y1, x2, y2 } => {
            // 1D bake along the gradient vector.
            height = 1;
            let stops = canvas_stops(&gradient.stops)?;
            for x in 0..RESOLUTION {
                data.extend(sample(&stops, (f64::from(x) + 0.5) / resolution));
            }
            let mut p1 = to_local(x1, y1);
            let mut p2 = to_local(x2, y2);
            p1.apply_matrix3(&path.transform);
            p2.apply_matrix3(&path.transform);
            let (dx, dy) = (p2.x - p1.x, p2.y - p1.y);
            let length_squared = match dx * dx + dy * dy {
                0.0 => 1e-20, // three's guard for a gradient with no length
                length_squared => length_squared,
            };
            let (a, b) = (dx / length_squared, dy / length_squared);
            let c = -(a * p1.x + b * p1.y);
            matrix.set(a, b, c, 0.0, 0.0, 0.5, 0.0, 0.0, 1.0);
        }
        SvgGradientKind::Radial { cx, cy, r, fx, fy } => {
            if r <= 0.0 {
                return Ok(None);
            }
            // Gradient space to world.
            let mut to_world = path.transform;
            if let (Some(bounds), Some(size)) = (&bounds, &size) {
                let (x, y) = (bounds.min.x, bounds.min.y);
                let mut to_box = Matrix3::identity();
                to_box.set(size.x, 0.0, x, 0.0, size.y, y, 0.0, 0.0, 1.0);
                to_world.multiply(&to_box);
            }
            if let Some(transform) = &gradient.transform {
                to_world.multiply(transform);
            }
            if to_world.determinant() == 0.0 {
                return Ok(None);
            }
            // 2D bake in gradient space, over the circle's square.
            height = RESOLUTION;
            let center = Vector2::new(cx, cy);
            let focus = Vector2::new(fx, fy);
            let stops = canvas_stops(&gradient.stops)?;
            let span = 2.0 * r;
            let min = Vector2::new(center.x - r, center.y - r);
            for y in 0..RESOLUTION {
                for x in 0..RESOLUTION {
                    let point = Vector2::new(
                        min.x + (f64::from(x) + 0.5) / resolution * span,
                        min.y + (f64::from(y) + 0.5) / resolution * span,
                    );
                    data.extend(match radial_offset(&point, &focus, &center, r) {
                        Some(t) => sample(&stops, t),
                        None => [0; 4],
                    });
                }
            }
            // World to gradient space to normalized canvas UV.
            let (sx, sy) = (1.0 / span, 1.0 / span);
            matrix
                .set(
                    sx,
                    0.0,
                    -min.x / span,
                    0.0,
                    sy,
                    -min.y / span,
                    0.0,
                    0.0,
                    1.0,
                )
                .multiply(to_world.invert());
        }
    }
    let texture = Texture::new(RESOLUTION, height, Some(data));
    texture.set_color_space(ColorSpace::Srgb);
    texture.set_flip_y(false);
    let wrap = match gradient.spread_method {
        SvgSpreadMethod::Pad => Wrapping::ClampToEdge,
        SvgSpreadMethod::Reflect => Wrapping::MirroredRepeat,
        SvgSpreadMethod::Repeat => Wrapping::Repeat,
    };
    texture.set_wrapping(wrap, wrap);
    texture.set_matrix(matrix);
    if matches!(gradient.kind, SvgGradientKind::Radial { .. }) {
        // Mipmaps would blur those squeezed into thin ellipses.
        texture.set_generate_mipmaps(false);
        texture.set_min_filter(MinFilter::Linear);
    }
    Ok(Some(texture))
}

/// `createRadialGradient( fx, fy, 0, cx, cy, r )`'s offset at `point`: the
/// largest `t >= 0` whose circle, `t * r` about `focus + t * ( center - focus
/// )`, passes through it. `None` where none does, which is left transparent.
fn radial_offset(point: &Vector2, focus: &Vector2, center: &Vector2, r: f64) -> Option<f64> {
    let mut d = *center;
    d.sub(focus);
    let mut p = *point;
    p.sub(focus);
    let a = d.dot(&d) - r * r;
    let b = p.dot(&d);
    let c = p.dot(&p);
    let t = if a == 0.0 {
        c / (2.0 * b)
    } else {
        let discriminant = b * b - a * c;
        if discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        f64::max((b + root) / a, (b - root) / a)
    };
    (t >= 0.0).then_some(t)
}

/// `GRADIENT_URL_RE`: the id in `url(#id)`, quoted or not.
pub(super) fn gradient_id(paint: &str) -> Option<&str> {
    let inner = trim(paint).strip_prefix("url(")?.strip_suffix(')')?;
    let inner = trim(inner);
    let inner = trim(inner.strip_prefix(['"', '\'']).unwrap_or(inner));
    let id = inner.strip_prefix('#')?;
    let id = trim(id.strip_suffix(['"', '\'']).unwrap_or(id));
    let is_id = !id.is_empty() && !id.contains([')', '\'', '"', ' ', '\t', '\n', '\r']);
    is_id.then_some(id)
}

/// The gradients of a document, shared by its paths.
pub(super) type Gradients = Rc<HashMap<String, SvgGradient>>;
