//! The CSS a browser reads for `SVGLoader`: `<style>` sheets, `style`
//! attributes, and what its CSSOM makes of the few properties the loader asks
//! for.

use std::collections::HashMap;

use self::Property::*;
use crate::math::ColorSpace;

/// The properties `parseStyle()` and `parseGradients()` read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Property {
    Color,
    Display,
    Fill,
    FillOpacity,
    FillRule,
    Opacity,
    Stroke,
    StrokeOpacity,
    StrokeWidth,
    StrokeLineJoin,
    StrokeLineCap,
    StrokeMiterLimit,
    Visibility,
    StopColor,
    StopOpacity,
}

impl Property {
    /// The name in an attribute or a declaration.
    pub(super) fn name(self) -> &'static str {
        match self {
            Color => "color",
            Display => "display",
            Fill => "fill",
            FillOpacity => "fill-opacity",
            FillRule => "fill-rule",
            Opacity => "opacity",
            Stroke => "stroke",
            StrokeOpacity => "stroke-opacity",
            StrokeWidth => "stroke-width",
            StrokeLineJoin => "stroke-linejoin",
            StrokeLineCap => "stroke-linecap",
            StrokeMiterLimit => "stroke-miterlimit",
            Visibility => "visibility",
            StopColor => "stop-color",
            StopOpacity => "stop-opacity",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        const ALL: [Property; 15] = [
            Color,
            Display,
            Fill,
            FillOpacity,
            FillRule,
            Opacity,
            Stroke,
            StrokeOpacity,
            StrokeWidth,
            StrokeLineJoin,
            StrokeLineCap,
            StrokeMiterLimit,
            Visibility,
            StopColor,
            StopOpacity,
        ];
        ALL.into_iter()
            .find(|property| property.name().eq_ignore_ascii_case(name))
    }
}

/// The declarations of a block, the last of each property.
pub(super) type Declarations = HashMap<Property, String>;

/// `text` with its comments taken out.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        out.push(' ');
        rest = rest[start..].split_once("*/").map_or("", |(_, rest)| rest);
    }
    out.push_str(rest);
    out
}

/// A CSS number, `None` for anything else.
fn number(text: &str) -> Option<f64> {
    let is_number = text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'));
    (is_number && !text.ends_with('.')).then_some(())?;
    text.parse().ok()
}

/// How the CSSOM writes the color `text`, `None` when it is not one.
fn color(text: &str) -> Option<String> {
    let text = text.to_ascii_lowercase();
    let mut alpha = 1.0;
    let style = if let Some(hex) = text.strip_prefix('#') {
        // The forms with an alpha digit pair, which `setStyle()` lacks.
        let (rgb, a) = match hex.len() {
            4 if hex.is_ascii() => (&hex[..3], Some(hex[3..].repeat(2))),
            8 if hex.is_ascii() => (&hex[..6], Some(hex[6..].into())),
            _ => (hex, None),
        };
        if let Some(a) = a {
            alpha = f64::from(u8::from_str_radix(&a, 16).ok()?) / 255.0;
        }
        format!("#{rgb}")
    } else if let Some((model, rest)) = text.split_once('(') {
        let components: Vec<&str> = rest
            .strip_suffix(')')?
            .split([' ', '\t', '\n', ',', '/'])
            .filter(|part| !part.is_empty())
            .collect();
        if let Some(a) = components.get(3) {
            alpha = match a.strip_suffix('%') {
                Some(percent) => number(percent)? / 100.0,
                None => number(a)?,
            };
        }
        let hue = components.first()?.trim_end_matches("deg");
        format!("{model}({hue},{})", components.get(1..3)?.join(","))
    } else {
        text.clone()
    };
    let mut color = crate::math::Color::default();
    if !color.try_set_style(&style, ColorSpace::Srgb) {
        return None;
    }
    if !text.starts_with('#') && !text.contains('(') {
        return Some(text); // A keyword is kept.
    }
    let hex = color.get_hex(ColorSpace::Srgb);
    let (r, g, b) = (hex >> 16, hex >> 8 & 0xff, hex & 0xff);
    Some(if alpha < 1.0 {
        // Two digits where they give the same byte, else three.
        let round = |scale: f64| (alpha.max(0.0) * scale).round() / scale;
        let byte = |alpha: f64| (alpha * 255.0).round();
        let two = round(100.0);
        let is_exact = byte(two) == byte(alpha);
        let alpha = if is_exact { two } else { round(1000.0) };
        format!("rgba({r}, {g}, {b}, {alpha})")
    } else {
        format!("rgb({r}, {g}, {b})")
    })
}

/// `url( … )` as the CSSOM writes it.
fn url(text: &str) -> Option<String> {
    let reference = text.strip_prefix("url(")?.split_once(')')?.0.trim();
    let reference = reference.trim_matches(['"', '\'']);
    Some(format!("url(\"{reference}\")"))
}

/// The value the CSSOM reports for a declaration, `None` when it drops it.
fn value(property: Property, text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return Some(lower);
    }
    let one_of = |keywords: &[&str]| keywords.contains(&lower.as_str()).then(|| lower.clone());
    match property {
        Fill | Stroke => one_of(&["none", "currentcolor", "context-fill", "context-stroke"])
            .or_else(|| url(text))
            .or_else(|| color(text)),
        Color | StopColor => one_of(&["currentcolor"]).or_else(|| color(text)),
        FillOpacity | Opacity | StrokeOpacity | StopOpacity => {
            let number = match text.strip_suffix('%') {
                Some(percent) => number(percent)? / 100.0,
                None => number(text)?,
            };
            Some(number.to_string())
        }
        Display => one_of(&[
            "none",
            "inline",
            "block",
            "inline-block",
            "list-item",
            "table",
            "inline-table",
            "table-cell",
            "table-row",
            "table-row-group",
            "table-header-group",
            "table-footer-group",
            "table-column",
            "table-column-group",
            "table-caption",
            "flex",
            "inline-flex",
            "grid",
            "inline-grid",
            "flow-root",
            "contents",
            "run-in",
        ]),
        FillRule => one_of(&["nonzero", "evenodd"]),
        StrokeWidth => {
            let digits = lower.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
            let width = number(digits)?;
            if width < 0.0 || !width.is_finite() {
                return None;
            }
            // CSSOM serializes lengths to six significant digits.
            const FRACTIONAL_MANTISSA_DIGITS: usize = 5;
            let serialized = format!("{width:.FRACTIONAL_MANTISSA_DIGITS$e}");
            let width: f64 = serialized.parse().ok()?;
            Some(format!("{width}{}", &lower[digits.len()..]))
        }
        StrokeLineJoin => one_of(&["miter", "round", "bevel"]),
        StrokeLineCap => one_of(&["butt", "round", "square"]),
        StrokeMiterLimit => (number(text)? >= 0.0).then_some(lower),
        Visibility => one_of(&["visible", "hidden", "collapse"]),
    }
}

/// The declarations of a `style` attribute or a rule's block.
pub(super) fn parse_declarations(text: &str) -> Declarations {
    let mut declarations = Declarations::new();
    let mut important = Vec::new();
    for declaration in without_comments(text).split(';') {
        let Some((name, text)) = declaration.split_once(':') else {
            continue;
        };
        let Some(property) = Property::from_name(name.trim()) else {
            continue;
        };
        let text = text.trim();
        let (text, is_important) = match text.rsplit_once('!') {
            Some((text, flag)) if flag.trim().eq_ignore_ascii_case("important") => {
                (text.trim(), true)
            }
            _ => (text, false),
        };
        if important.contains(&property) && !is_important {
            continue;
        }
        if let Some(value) = value(property, text) {
            if is_important {
                important.push(property);
            }
            declarations.insert(property, value);
        }
    }
    declarations
}

/// Adds the style rules of a `<style>` sheet to `sheets`, by selector. The
/// rules inside an at-rule are left out, as three leaves them.
pub(super) fn parse_sheet(text: &str, sheets: &mut HashMap<String, Declarations>) {
    let text = without_comments(text);
    let mut rest = text.as_str();
    while let Some(end) = rest.find(['{', ';']) {
        let prelude = rest[..end].trim();
        let is_at_rule = prelude.starts_with('@');
        if rest[end..].starts_with(';') {
            // `@import …;`. Outside an at-rule it belongs to a bad selector.
            rest = &rest[end + 1..];
            continue;
        }
        let mut depth = 0;
        let close = rest[end..].find(|c| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            depth == 0
        });
        let close = close.map_or(rest.len(), |i| end + i);
        let block = &rest[end + 1..close];
        rest = rest.get(close + 1..).unwrap_or("");
        if is_at_rule {
            continue;
        }
        let declarations = parse_declarations(block);
        for selector in prelude.split(',').map(str::trim) {
            if !selector.is_empty() {
                let known = sheets.entry(selector.into()).or_default();
                known.extend(declarations.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_as_the_cssom_writes_them() {
        let read = parse_declarations(
            "fill: #F00; stroke:url( '#a' ) ; stroke-width: 2PX; opacity: 50%; fill: nope; \
             fill-opacity: .5 !important; fill-opacity: 1; stroke-linecap: ROUND; color: RED; display: NONE; \
             display: nope; font-size: 1px",
        );
        assert_eq!(read[&Fill], "rgb(255, 0, 0)");
        assert_eq!(read[&Stroke], "url(\"#a\")");
        assert_eq!(read[&StrokeWidth], "2px");
        assert_eq!(read[&Opacity], "0.5");
        assert_eq!(read[&FillOpacity], "0.5");
        assert_eq!(read[&StrokeLineCap], "round");
        assert_eq!(read[&Color], "red");
        assert_eq!(read[&Display], "none");
        assert_eq!(read.len(), 8);
    }

    #[test]
    fn colors_take_the_forms_css_added() {
        assert_eq!(color("#0f08").unwrap(), "rgba(0, 255, 0, 0.533)");
        assert_eq!(color("rgb(1 2 3 / 50%)").unwrap(), "rgba(1, 2, 3, 0.5)");
        assert_eq!(color("hsl(120, 100%, 50%)").unwrap(), "rgb(0, 255, 0)");
        assert_eq!(color("Red").unwrap(), "red");
        assert_eq!(color("#12345"), None);
    }

    #[test]
    fn sheets_merge_by_selector_and_skip_at_rules() {
        let mut sheets = HashMap::new();
        parse_sheet(
            "@import 'x'; .a, #b { fill: red } /* .c{} */ @media print { .a { fill: blue } } \
             .a { stroke: lime; stroke-linejoin: round }",
            &mut sheets,
        );
        assert_eq!(sheets.len(), 2);
        assert_eq!(sheets[".a"][&Fill], "red");
        assert_eq!(sheets[".a"][&Stroke], "lime");
        assert_eq!(sheets[".a"][&StrokeLineJoin], "round");
        assert_eq!(sheets[".a"].len(), 3);
        assert_eq!(sheets["#b"].len(), 1);
    }
}
