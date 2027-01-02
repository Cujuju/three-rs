//! `SVGLoader`'s walk over the elements: styles, transforms and shapes.

use std::collections::HashMap;
use std::rc::Rc;

use super::css::{parse_declarations, parse_sheet, Declarations, Property};
use super::gradient::Gradients;
use super::path::Outline;
use super::transform::{parse_transform, transform_scale};
use super::{href, Lengths, SvgPath, SvgStyle, SVG};
use crate::extras::FillRule;
use crate::loaders::obj_loader::{is_js_whitespace, split_whitespace_runs};
use crate::loaders::xml::XmlElement;
use crate::math::math_utils::{clamp, js_max};
use crate::math::{ColorSpace, Matrix3};

/// The most elements drawn through a `use`. Each level of them can double the
/// next, so a short file could ask for any number.
const MAX_COPIES: usize = 1 << 18;
/// The most elements inside each other, those a `use` draws included: drawing
/// them recurses. The XML parser allows as many.
const MAX_DEPTH: usize = 512;

/// `data.paths` of the document.
pub(super) fn parse_paths(
    xml: &Rc<XmlElement>,
    lengths: Lengths,
    gradients: &Gradients,
) -> Result<Vec<SvgPath>, String> {
    let mut sheets = HashMap::new();
    for element in xml.descendants() {
        // Only an SVG `style` holds a sheet, and only of CSS.
        let is_css = matches!(element.attribute("type"), None | Some("" | "text/css"));
        let is_svg = element.namespace.as_deref() == Some(SVG);
        if element.local_name() == "style" && is_svg && is_css {
            parse_sheet(&element.text_content(), &mut sheets);
        }
    }
    let mut parser = Parser {
        lengths,
        gradients: Rc::clone(gradients),
        sheets,
        transforms: Vec::new(),
        used: Vec::new(),
        copies: 0,
        depth: 0,
        paths: Vec::new(),
    };
    parser.node(xml, &SvgStyle::default(), None)?;
    Ok(parser.paths)
}

/// `node.style`'s text: only an SVG element has one.
pub(super) fn element_style(node: &XmlElement) -> &str {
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
    /// How many elements were drawn through a `use` so far.
    copies: usize,
    /// How many elements the one being drawn is in.
    depth: usize,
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
        if !self.used.is_empty() {
            self.copies += 1;
        }
        if self.copies > MAX_COPIES || self.depth == MAX_DEPTH {
            return Err("The uses draw too many elements".into());
        }
        let mut style = style.clone();
        self.style(node, &mut style);
        if style.display.as_deref() == Some("none") {
            return Ok(());
        }
        let transform = self.node_transform(node)?;
        let has_transform = transform.is_some();
        self.transforms.extend(transform);
        self.depth += 1;

        if node.name == "use" {
            self.use_node(node, &style, viewport)?;
        } else {
            self.shape(node, &mut style)?;
        }

        let viewport = if node.local_name() == "svg" {
            Some(node)
        } else {
            viewport
        };
        let is_drawn_here = !matches!(
            node.name.as_str(),
            "defs" | "clipPath" | "mask" | "pattern" | "marker"
        );
        for child in node.elements().filter(|_| is_drawn_here) {
            // Drawn only by a `use`.
            if child.name != "symbol" {
                self.node(child, &style, viewport)?;
            }
        }
        self.depth -= 1;
        if has_transform {
            self.transforms.pop();
        }
        Ok(())
    }

    /// Adds the path of a shape element; any other draws nothing.
    fn shape(&mut self, node: &Rc<XmlElement>, style: &mut SvgStyle) -> Result<(), String> {
        let Some(outline) = self.outline(node)? else {
            return Ok(());
        };
        // It resolves to the element's own color, or the inherited one.
        let is_current = |paint: &str| super::trim(paint).eq_ignore_ascii_case("currentcolor");
        if is_current(&style.fill) {
            style.fill.clone_from(&style.color);
        }
        if style.stroke.as_deref().is_some_and(is_current) {
            style.stroke = Some(style.color.clone());
        }
        self.push_path(node, style, outline);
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
        let id: String = href(node).chars().skip(1).collect();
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
                return Outline::rect([
                    length("x"),
                    length("y"),
                    radius("rx", "ry"),
                    radius("ry", "rx"),
                    size("width"),
                    size("height"),
                ]);
            }
            "polygon" | "polyline" => {
                let points = node.attribute("points").ok_or("A polygon has no points")?;
                Outline::polyline(&self.point_list(points), node.name == "polygon")?
            }
            "circle" => {
                let r = length("r");
                return Ok(Outline::full_ellipse(length("cx"), length("cy"), r, r));
            }
            "ellipse" => {
                let (rx, ry) = (length("rx"), length("ry"));
                return Ok(Outline::full_ellipse(length("cx"), length("cy"), rx, ry));
            }
            "line" => {
                let ends = [(length("x1"), length("y1")), (length("x2"), length("y2"))];
                Outline::polyline(&ends, false)?
            }
            _ => return Ok(None),
        }))
    }

    /// The matches of `/(number)(?:\s*,\s*|\s+)(number)/g`.
    fn point_list(&self, text: &str) -> Vec<(f64, f64)> {
        let mut points = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let matched = number_length(&text[at..]).and_then(|a| {
                let second = &text[at + a..];
                let rest = second.trim_start_matches(is_js_whitespace);
                let rest = match rest.strip_prefix(',') {
                    Some(rest) => rest.trim_start_matches(is_js_whitespace),
                    None if rest.len() == second.len() => return None,
                    None => rest,
                };
                let separator = second.len() - rest.len();
                let second = rest;
                let b = number_length(second)?;
                let x = self.lengths.parse(&text[at..at + a]);
                let y = self.lengths.parse(&second[..b]);
                Some((x, y, a + separator + b))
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
        for class in split_whitespace_runs(classes) {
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
        set(&mut style.color, string(Property::Color));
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
        style.display = string(Property::Display).or(style.display.take());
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
