//! Port of `three.js/examples/jsm/loaders/SVGLoader.js`.
//!
//! [`SvgLoader::parse`] turns the shapes of an SVG document into
//! [`ShapePath`]s with their style; [`ShapePath::to_shapes`] fills them and
//! [`points_to_stroke`] outlines them.
//!
//! What a browser does for three is done here for the properties the loader
//! reads: `<style>` sheets match by `.class` and `#id`, and values the CSSOM
//! would drop are dropped. Three differs in one thing: a document that is not
//! well formed is an error, where the browser hands three what came before
//! the fault.

mod css;
mod gradient;
mod numbers;
mod path;
mod stroke;
mod transform;

use super::loader::{decode_text, LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use self::css::{parse_declarations, parse_sheet, Declarations, Property};
use self::gradient::{gradient_id, parse_gradients, Gradients};
use self::path::Outline;
use self::transform::{parse_transform, transform_scale};
use super::xml::{self, XmlElement};
use crate::error::Error;
use crate::extras::{FillRule, Shape, ShapePath};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::math_utils::{clamp, js_max};
use crate::math::{Color, ColorSpace, Matrix3};

pub use self::gradient::{
    SvgGradient, SvgGradientKind, SvgGradientUnits, SvgSpreadMethod, SvgStop,
};
pub use self::stroke::{
    points_to_stroke, points_to_stroke_with_buffers, StrokeBuffers, StrokeLineCap, StrokeLineJoin,
    StrokeStyle, DEFAULT_ARC_DIVISIONS, DEFAULT_MIN_DISTANCE,
};

const LOADER: &str = "SVGLoader";
const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// A length unit: `loader.defaultUnit`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum SvgUnit {
    Mm,
    Cm,
    In,
    Pt,
    Pc,
    #[default]
    Px,
}

/// `parseFloatWithUnits()` with the loader's settings.
struct Lengths {
    unit: SvgUnit,
    dpi: f64,
}

impl Lengths {
    fn parse(&self, text: &str) -> f64 {
        numbers::parse_float_with_units(text, self.unit, self.dpi)
    }
}

/// `path.userData.style`. The strings are as the document has them, or as
/// CSS writes them for those out of a `style` attribute or a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgStyle {
    /// `fill`.
    pub fill: String,
    /// `fillOpacity`.
    pub fill_opacity: f64,
    /// `fillRule`.
    pub fill_rule: Option<String>,
    /// `opacity`, of the element alone or the nearest ancestor with one.
    pub opacity: Option<f64>,
    /// `stroke`.
    pub stroke: Option<String>,
    /// `strokeOpacity`.
    pub stroke_opacity: f64,
    /// `strokeWidth`, scaled by the path's transform.
    pub stroke_width: f64,
    /// `strokeLineJoin`.
    pub stroke_line_join: String,
    /// `strokeLineCap`.
    pub stroke_line_cap: String,
    /// `strokeMiterLimit`.
    pub stroke_miter_limit: f64,
    /// `visibility`.
    pub visibility: Option<String>,
}

impl Default for SvgStyle {
    fn default() -> Self {
        Self {
            fill: "#000".into(),
            fill_opacity: 1.0,
            fill_rule: None,
            opacity: None,
            stroke: None,
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            stroke_line_join: "miter".into(),
            stroke_line_cap: "butt".into(),
            stroke_miter_limit: 4.0,
            visibility: None,
        }
    }
}

impl SvgStyle {
    /// The part [`points_to_stroke`] reads.
    pub fn stroke_style(&self) -> StrokeStyle {
        StrokeStyle {
            width: self.stroke_width,
            line_join: match self.stroke_line_join.as_str() {
                "bevel" => StrokeLineJoin::Bevel,
                "round" => StrokeLineJoin::Round,
                "miter-clip" => StrokeLineJoin::MiterClip,
                _ => StrokeLineJoin::Miter,
            },
            line_cap: match self.stroke_line_cap.as_str() {
                "round" => StrokeLineCap::Round,
                "square" => StrokeLineCap::Square,
                _ => StrokeLineCap::Butt,
            },
            miter_limit: self.stroke_miter_limit,
        }
    }

    /// `alpha * ( style.opacity || 1 )`.
    fn with_opacity(&self, alpha: f64) -> f64 {
        match self.opacity {
            Some(opacity) if opacity != 0.0 && !opacity.is_nan() => alpha * opacity,
            _ => alpha,
        }
    }
}

/// One of `data.paths`: a `ShapePath` and its `userData`.
#[derive(Clone, Debug)]
pub struct SvgPath {
    /// The path, transformed, with its fill color and rule.
    pub path: ShapePath,
    /// `userData.node`.
    pub node: Rc<XmlElement>,
    /// `userData.style`.
    pub style: SvgStyle,
    /// `userData.transform`, already applied to the path.
    pub transform: Matrix3,
    /// `userData.gradients`.
    gradients: Gradients,
}

impl SvgPath {
    /// `SVGLoader.createShapes( shapePath )`.
    pub fn to_shapes(&self) -> Vec<Shape> {
        self.path.to_shapes()
    }

    /// `SVGLoader.createFillMaterial( shapePath )`: `None` without a fill. A
    /// gradient becomes the material's map, for a geometry whose UVs are its
    /// positions. A stop with a color CSS does not know is an error.
    pub fn create_fill_material(&self) -> Result<Option<MeshBasicNodeMaterial>, Error> {
        if self.style.fill == "none" {
            return Ok(None);
        }
        let map = match gradient_id(&self.style.fill).and_then(|id| self.gradients.get(id)) {
            Some(gradient) => {
                gradient::build_texture(gradient, self).map_err(|e| Error::model(LOADER, e))?
            }
            None => None,
        };
        let mut material = path_material(self.style.with_opacity(self.style.fill_opacity));
        if map.is_none() {
            material.color = self.path.color;
        }
        material.map = map;
        Ok(Some(material))
    }

    /// `SVGLoader.createStrokeMaterial( shapePath )`: `None` without a
    /// stroke. A gradient stroke is white, as in three.
    pub fn create_stroke_material(&self) -> Option<MeshBasicNodeMaterial> {
        let stroke = self.style.stroke.as_deref().filter(|s| *s != "none")?;
        let mut material = path_material(self.style.with_opacity(self.style.stroke_opacity));
        let mut color = Color::default();
        color.set_style(stroke, ColorSpace::Srgb);
        material.color = color;
        Some(material)
    }
}

/// The settings the fill and stroke materials share.
fn path_material(opacity: f64) -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial {
        opacity,
        transparent: true,
        side: Side::Double,
        depth_write: false,
        ..MeshBasicNodeMaterial::new()
    }
}

/// What [`SvgLoader::parse`] returns.
#[derive(Clone, Debug)]
pub struct Svg {
    /// `data.paths`, in drawing order.
    pub paths: Vec<SvgPath>,
    /// `data.gradients`, by id.
    pub gradients: Rc<HashMap<String, SvgGradient>>,
    /// `data.xml`, the document element.
    pub xml: Rc<XmlElement>,
}

/// `new SVGLoader()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgLoader {
    /// `loader.defaultDPI`.
    pub default_dpi: f64,
    /// `loader.defaultUnit`, which every length is converted to.
    pub default_unit: SvgUnit,
}

impl Default for SvgLoader {
    fn default() -> Self {
        Self {
            default_dpi: 90.0,
            default_unit: SvgUnit::Px,
        }
    }
}

impl ConfigureLoader for SvgLoader {
    type Output = Svg;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Svg, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| {
            self.parse(&decode_text(bytes))
        })
    }
}

impl SvgLoader {
    /// `new SVGLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url )`.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Svg, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Svg, Error> {
        self.parse_document(text)
            .map_err(|reason| Error::model(LOADER, reason))
    }

    fn parse_document(&self, text: &str) -> Result<Svg, String> {
        let xml = xml::parse(text)?;
        let lengths = Lengths {
            unit: self.default_unit,
            dpi: self.default_dpi,
        };
        let gradients = Rc::new(parse_gradients(&xml, &lengths)?);
        let mut parser = Parser {
            lengths,
            gradients: Rc::clone(&gradients),
            sheets: HashMap::new(),
            transforms: Vec::new(),
            used: Vec::new(),
            paths: Vec::new(),
        };
        parser.node(&xml, &SvgStyle::default(), None)?;
        Ok(Svg {
            paths: parser.paths,
            gradients,
            xml,
        })
    }
}

/// `node.style`'s text: only an SVG element has one.
fn element_style(node: &XmlElement) -> &str {
    match node.namespace.as_deref() {
        Some(SVG) => node.attribute("style").unwrap_or(""),
        _ => "",
    }
}

/// `viewport.getElementById( id )`, with the element's own viewport.
fn find_by_id<'a>(
    viewport: &'a Rc<XmlElement>,
    id: &str,
) -> Option<(&'a Rc<XmlElement>, &'a Rc<XmlElement>)> {
    fn find<'a>(
        parent: &'a Rc<XmlElement>,
        viewport: &'a Rc<XmlElement>,
        id: &str,
    ) -> Option<(&'a Rc<XmlElement>, &'a Rc<XmlElement>)> {
        let viewport = if parent.local_name() == "svg" {
            parent
        } else {
            viewport
        };
        parent.elements().find_map(|child| {
            if child.attribute("id") == Some(id) {
                return Some((child, viewport));
            }
            find(child, viewport, id)
        })
    }
    find(viewport, viewport, id)
}

/// The variables `parse()` shares with its inner functions.
struct Parser {
    lengths: Lengths,
    gradients: Gradients,
    /// `stylesheets`.
    sheets: HashMap<String, Declarations>,
    /// `transformStack`, whose top is `currentTransform`.
    transforms: Vec<Matrix3>,
    /// The elements being drawn through a `use`.
    used: Vec<Rc<XmlElement>>,
    paths: Vec<SvgPath>,
}

impl Parser {
    /// A length attribute, 0 when it is missing or empty.
    fn length(&self, node: &XmlElement, name: &str) -> f64 {
        match node.attribute(name) {
            None | Some("") => 0.0,
            Some(text) => self.lengths.parse(text),
        }
    }

    /// `parseNode( node, style )`. `viewport` is the nearest `svg` around it.
    fn node(
        &mut self,
        node: &Rc<XmlElement>,
        style: &SvgStyle,
        viewport: Option<&Rc<XmlElement>>,
    ) -> Result<(), String> {
        let transform = self.node_transform(node)?;
        let has_transform = transform.is_some();
        self.transforms.extend(transform);

        let mut style = style.clone();
        if matches!(
            node.name.as_str(),
            "svg"
                | "g"
                | "path"
                | "rect"
                | "polygon"
                | "polyline"
                | "circle"
                | "ellipse"
                | "line"
                | "use"
        ) {
            self.style(node, &mut style);
        }
        let outline = match node.name.as_str() {
            "style" => {
                // Only an SVG `style` holds a sheet, and only of CSS.
                let is_css = matches!(node.attribute("type"), None | Some("" | "text/css"));
                if is_css && node.namespace.as_deref() == Some(SVG) {
                    parse_sheet(&node.text_content(), &mut self.sheets);
                }
                None
            }
            "use" => {
                self.use_node(node, &style, viewport)?;
                None
            }
            _ => self.outline(node)?,
        };
        if let Some(outline) = outline {
            self.push_path(node, &style, outline);
        }

        let is_defs = node.name == "defs";
        let viewport = if node.local_name() == "svg" {
            Some(node)
        } else {
            viewport
        };
        for child in node.elements() {
            // By the standard, defs may hold CSS and further defs.
            if is_defs && !matches!(child.name.as_str(), "style" | "defs") {
                continue;
            }
            self.node(child, &style, viewport)?;
        }
        if has_transform {
            self.transforms.pop();
        }
        Ok(())
    }

    fn push_path(&mut self, node: &Rc<XmlElement>, style: &SvgStyle, outline: Outline) {
        let transform = self.current_transform();
        let mut path = outline.into_shape_path(&transform);
        if style.fill != "none" && !style.fill.starts_with("url") {
            path.color.set_style(&style.fill, ColorSpace::Srgb);
        }
        if style.fill_rule.as_deref() == Some("evenodd") {
            path.fill_rule = FillRule::EvenOdd;
        }
        let mut style = style.clone();
        style.stroke_width *= transform_scale(&transform);
        self.paths.push(SvgPath {
            path,
            node: Rc::clone(node),
            style,
            transform,
            gradients: Rc::clone(&self.gradients),
        });
    }

    fn current_transform(&self) -> Matrix3 {
        self.transforms
            .last()
            .copied()
            .unwrap_or_else(Matrix3::identity)
    }

    fn use_node(
        &mut self,
        node: &Rc<XmlElement>,
        style: &SvgStyle,
        viewport: Option<&Rc<XmlElement>>,
    ) -> Result<(), String> {
        let viewport = viewport
            .filter(|_| node.namespace.as_deref() == Some(SVG))
            .ok_or("A use is outside an svg")?;
        let href = node.attribute_ns(XLINK, "href").unwrap_or("");
        let id: String = href.chars().skip(1).collect();
        // three warns and goes on.
        let Some((target, target_viewport)) = find_by_id(viewport, &id).filter(|_| !id.is_empty())
        else {
            return Ok(());
        };
        if self.used.iter().any(|used| Rc::ptr_eq(used, target)) {
            return Err(format!("The element {id} uses itself"));
        }
        self.used.push(Rc::clone(target));
        self.node(target, style, Some(target_viewport))?;
        self.used.pop();
        Ok(())
    }

    /// `getNodeTransform( node )`: `None` when it has none.
    fn node_transform(&self, node: &XmlElement) -> Result<Option<Matrix3>, String> {
        let is_placed =
            node.name == "use" && (node.attribute("x").is_some() || node.attribute("y").is_some());
        let text = node.attribute("transform");
        if text.is_none() && !is_placed {
            return Ok(None);
        }
        let mut transform = Matrix3::identity();
        if is_placed {
            transform.make_translation(self.length(node, "x"), self.length(node, "y"));
        }
        if let Some(text) = text {
            parse_transform(text, &mut transform)?;
        }
        transform.premultiply(&self.current_transform());
        Ok(Some(transform))
    }

    /// The curves of a shape element, `None` for any other.
    fn outline(&self, node: &XmlElement) -> Result<Option<Outline>, String> {
        let length = |name| self.length(node, name);
        Ok(Some(match node.name.as_str() {
            "path" => match node.attribute("d") {
                Some(d) => return Outline::path_data(d),
                None => return Ok(None),
            },
            "rect" => {
                // Either radius stands in for the other.
                let radius = |name, other| match node.attribute(name) {
                    None | Some("") => length(other),
                    Some(_) => length(name),
                };
                // Without a size the rect is NaN.
                let size = |name| {
                    let text = node.attribute(name);
                    text.map_or(f64::NAN, |text| self.lengths.parse(text))
                };
                Outline::rect([
                    length("x"),
                    length("y"),
                    radius("rx", "ry"),
                    radius("ry", "rx"),
                    size("width"),
                    size("height"),
                ])?
            }
            "polygon" | "polyline" => {
                let points = node.attribute("points").ok_or("A polygon has no points")?;
                Outline::polyline(&self.point_list(points), node.name == "polygon")?
            }
            "circle" => {
                let r = length("r");
                Outline::full_ellipse(length("cx"), length("cy"), r, r)
            }
            "ellipse" => {
                Outline::full_ellipse(length("cx"), length("cy"), length("rx"), length("ry"))
            }
            "line" => {
                let ends = [(length("x1"), length("y1")), (length("x2"), length("y2"))];
                Outline::polyline(&ends, false)?
            }
            _ => return Ok(None),
        }))
    }

    /// The matches of `/(number)(?:,|\s)(number)/g`: one separator, no more,
    /// joins a pair.
    fn point_list(&self, text: &str) -> Vec<(f64, f64)> {
        let mut points = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let matched = number_length(&text[at..]).and_then(|a| {
                let second = &text[at + a..];
                let separator = second.chars().next()?;
                if separator != ',' && !super::js_text::is_js_whitespace(separator) {
                    return None;
                }
                let second = &second[separator.len_utf8()..];
                let b = number_length(second)?;
                let x = self.lengths.parse(&text[at..at + a]);
                let y = self.lengths.parse(&second[..b]);
                Some((x, y, a + separator.len_utf8() + b))
            });
            match matched {
                Some((x, y, length)) => {
                    points.push((x, y));
                    at += length;
                }
                None => at += text[at..].chars().next().map_or(1, char::len_utf8),
            }
        }
        points
    }

    /// `parseStyle( node, style )`.
    fn style(&self, node: &XmlElement, style: &mut SvgStyle) {
        let mut sheet = Declarations::new();
        let mut apply = |selector: String| {
            if let Some(found) = self.sheets.get(&selector) {
                sheet.extend(found.clone());
            }
        };
        let classes = node.attribute("class").unwrap_or("");
        for class in super::js_text::split_whitespace_runs(classes) {
            if !class.is_empty() {
                apply(format!(".{class}"));
            }
        }
        if let Some(id) = node.attribute("id") {
            apply(format!("#{id}"));
        }
        let inline = parse_declarations(element_style(node));
        // The attribute, the sheet and the `style` attribute, last wins.
        let read = |property: Property| {
            inline
                .get(&property)
                .or_else(|| sheet.get(&property))
                .map(String::as_str)
                .or_else(|| node.attribute(property.name()))
        };
        let string = |property| read(property).map(str::to_owned);
        let unit = |property| Some(clamp(self.lengths.parse(read(property)?), 0.0, 1.0));
        let positive = |property| Some(js_max(0.0, self.lengths.parse(read(property)?)));
        fn set<T>(field: &mut T, value: Option<T>) {
            if let Some(value) = value {
                *field = value;
            }
        }
        set(&mut style.fill, string(Property::Fill));
        set(&mut style.fill_opacity, unit(Property::FillOpacity));
        style.fill_rule = string(Property::FillRule).or(style.fill_rule.take());
        style.opacity = unit(Property::Opacity).or(style.opacity);
        style.stroke = string(Property::Stroke).or(style.stroke.take());
        set(&mut style.stroke_opacity, unit(Property::StrokeOpacity));
        set(&mut style.stroke_width, positive(Property::StrokeWidth));
        set(
            &mut style.stroke_line_join,
            string(Property::StrokeLineJoin),
        );
        set(&mut style.stroke_line_cap, string(Property::StrokeLineCap));
        set(
            &mut style.stroke_miter_limit,
            positive(Property::StrokeMiterLimit),
        );
        style.visibility = string(Property::Visibility).or(style.visibility.take());
    }
}

/// The length of `[+-]?\d*\.?\d+(?:e[+-]?\d+)?` at the start of `text`.
fn number_length(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes[from.min(bytes.len())..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let int = digits(sign);
    let mut end = sign + int;
    if bytes.get(end) == Some(&b'.') && digits(end + 1) > 0 {
        end += 1 + digits(end + 1);
    } else if int == 0 {
        return None;
    }
    if bytes.get(end) == Some(&b'e') {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    Some(end)
}
