//! Port of `three.js/examples/jsm/loaders/SVGLoader.js`.
//!
//! [`SvgLoader::parse`] turns the shapes of an SVG document into
//! [`ShapePath`]s with their style; [`ShapePath::to_shapes`] fills them and
//! [`points_to_stroke`] outlines them.
//!
//! What a browser does for three is done here for the properties the loader
//! reads: `<style>` sheets match by `.class` and `#id`, and values the CSSOM
//! would drop are dropped. Differences from three.js:
//!
//! - a document that is not well formed is an error, where the browser hands
//!   three what came before the fault;
//! - errors too: an element that uses itself, and more elements drawn through
//!   `use`, or levels of them, than the limits in `parser.rs`;
//! - what three warns of and leaves out (a filter, a `use` of nothing, a path
//!   command that is not one) is left out without a warning.

mod css;
mod gradient;
mod numbers;
mod parser;
mod path;
mod stroke;
mod transform;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use self::gradient::{gradient_id, parse_gradients, Gradients};
use super::loader::{decode_text, LoaderSettings};
use super::obj_loader::is_js_whitespace;
use super::xml::{self, XmlElement};
use crate::error::Error;
use crate::extras::{Shape, ShapePath};
use crate::materials::{MeshBasicNodeMaterial, Side};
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

/// `text.trim()`.
fn trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// `node.getAttributeNS( XLINK, 'href' ) || node.getAttribute( 'href' ) || ''`.
fn href(element: &XmlElement) -> &str {
    let href = element.attribute_ns(XLINK, "href");
    let href = href.filter(|href| !href.is_empty());
    href.or_else(|| element.attribute("href")).unwrap_or("")
}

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
    /// `color`, which a `currentColor` fill or stroke has been replaced with.
    pub color: String,
    /// `display`; what is under a `none` is not drawn.
    pub display: Option<String>,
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
            color: "#000".into(),
            display: None,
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
                gradient::build_texture(gradient, self).map_err(|e| Error::parse(LOADER, e))?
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
#[derive(Clone, Debug)]
pub struct SvgLoader {
    pub(super) settings: LoaderSettings,
    /// `loader.defaultDPI`.
    pub default_dpi: f64,
    /// `loader.defaultUnit`, which every length is converted to.
    pub default_unit: SvgUnit,
}

impl Default for SvgLoader {
    fn default() -> Self {
        Self {
            settings: LoaderSettings::default(),
            default_dpi: 90.0,
            default_unit: SvgUnit::Px,
        }
    }
}

impl SvgLoader {
    /// `new SVGLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Svg, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&decode_text(&bytes)))
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Svg, Error> {
        self.parse_document(text)
            .map_err(|reason| Error::parse(LOADER, reason))
    }

    fn parse_document(&self, text: &str) -> Result<Svg, String> {
        let xml = xml::parse(text)?;
        let lengths = Lengths {
            unit: self.default_unit,
            dpi: self.default_dpi,
        };
        let gradients = Rc::new(parse_gradients(&xml, &lengths)?);
        Ok(Svg {
            paths: parser::parse_paths(&xml, lengths, &gradients)?,
            gradients,
            xml,
        })
    }
}
