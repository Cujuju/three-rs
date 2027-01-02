//! `Color.setStyle()` and `Color.setColorName()`, the CSS colour strings of
//! `three.js/src/math/Color.js`.

use super::{Color, ColorSpace};

/// `Color.NAMES`, sorted for the binary search of [`Color::set_color_name`].
#[rustfmt::skip]
const COLOR_KEYWORDS: [(&str, u32); 148] = [
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4), ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4),
    ("black", 0x000000), ("blanchedalmond", 0xffebcd), ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a), ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e),
    ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c), ("cyan", 0x00ffff), ("darkblue", 0x00008b), ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b), ("darkgray", 0xa9a9a9), ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f), ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3), ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff), ("dimgray", 0x696969), ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff), ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22), ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080),
    ("green", 0x008000), ("greenyellow", 0xadff2f), ("grey", 0x808080), ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa), ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3), ("lightgreen", 0x90ee90), ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1), ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00),
    ("limegreen", 0x32cd32), ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa), ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db), ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970), ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080), ("oldlace", 0xfdf5e6),
    ("olive", 0x808000), ("olivedrab", 0x6b8e23), ("orange", 0xffa500), ("orangered", 0xff4500),
    ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee), ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9), ("peru", 0xcd853f), ("pink", 0xffc0cb), ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399),
    ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee), ("sienna", 0xa0522d), ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb), ("slateblue", 0x6a5acd), ("slategray", 0x708090),
    ("slategrey", 0x708090), ("snow", 0xfffafa), ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3),
    ("white", 0xffffff), ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

/// `\d+`.
fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `\d+(?:\.\d+)?|\.\d+`.
fn is_decimal(s: &str) -> bool {
    let (int, frac) = s.split_once('.').unwrap_or(("", s));
    is_digits(frac) && (int.is_empty() || is_digits(int))
}

/// What a channel has to look like.
#[derive(Clone, Copy)]
enum Channel {
    Digits,
    /// A decimal and a percent sign.
    Percent,
    /// A decimal that may have a sign.
    Hue,
}

impl Channel {
    fn parse(self, part: &str) -> Option<f64> {
        let (number, is_valid) = match self {
            Self::Digits => (part, is_digits(part)),
            Self::Percent => {
                let number = part.strip_suffix('%')?;
                (number, is_decimal(number))
            }
            Self::Hue => (
                part,
                is_decimal(part.strip_prefix(['+', '-']).unwrap_or(part)),
            ),
        };
        is_valid.then(|| number.parse().ok())?
    }
}

/// The three channels of `rgb()`, `rgba()`, `hsl()` or `hsla()`. A fourth, the
/// alpha, is ignored.
fn channels(components: &str, kinds: [Channel; 3]) -> Option<[f64; 3]> {
    let parts: Vec<&str> = components.split(',').map(str::trim).collect();
    if !(3..=4).contains(&parts.len()) || parts.get(3).is_some_and(|a| !is_decimal(a)) {
        return None;
    }
    let mut values = [0.0; 3];
    for ((value, kind), part) in values.iter_mut().zip(kinds).zip(&parts) {
        *value = kind.parse(part)?;
    }
    Some(values)
}

impl Color {
    /// `Color.setStyle( style, colorSpace )`: `rgb(255,0,0)`,
    /// `rgb(100%,0%,0%)`, `hsl(120,50%,50%)`, their alpha forms with the
    /// alpha ignored, `#f00`, `#ff0000` or a colour keyword. Any other string
    /// is logged and leaves the color as it is.
    pub fn set_style(&mut self, style: &str, color_space: ColorSpace) -> &mut Self {
        if !self.try_set_style(style, color_space) && !style.is_empty() {
            eprintln!("THREE.Color: Unknown color {style}");
        }
        self
    }

    /// `Color.setColorName( style, colorSpace )`: a CSS colour keyword, in any
    /// case.
    pub fn set_color_name(&mut self, style: &str, color_space: ColorSpace) -> &mut Self {
        if !self.try_set_color_name(style, color_space) {
            eprintln!("THREE.Color: Unknown color {style}");
        }
        self
    }

    /// [`set_style`](Self::set_style), returning whether `style` is a color.
    pub(crate) fn try_set_style(&mut self, style: &str, color_space: ColorSpace) -> bool {
        if let Some(hex) = style.strip_prefix('#') {
            // `from_str_radix` alone also takes a sign.
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return false;
            }
            let Ok(value) = u32::from_str_radix(hex, 16) else {
                return false;
            };
            match hex.len() {
                3 => {
                    let digit = |shift: u32| f64::from(value >> shift & 0xf) / 15.0;
                    self.set_rgb(digit(8), digit(4), digit(0), color_space);
                }
                6 => {
                    self.set_hex(value, color_space);
                }
                _ => return false,
            }
            return true;
        }
        let function = style.split_once('(').and_then(|(model, rest)| {
            let (components, _) = rest.split_once(')')?;
            Some((model, components))
        });
        let Some((model, components)) = function else {
            return self.try_set_color_name(style, color_space);
        };
        match model {
            "rgb" | "rgba" => {
                let (max, color) = match channels(components, [Channel::Digits; 3]) {
                    Some(color) => (255.0, color),
                    None => match channels(components, [Channel::Percent; 3]) {
                        Some(color) => (100.0, color),
                        None => return false,
                    },
                };
                let [r, g, b] = color.map(|c: f64| c.min(max) / max);
                self.set_rgb(r, g, b, color_space);
            }
            "hsl" | "hsla" => {
                let kinds = [Channel::Hue, Channel::Percent, Channel::Percent];
                let Some([h, s, l]) = channels(components, kinds) else {
                    return false;
                };
                self.set_hsl(h / 360.0, s / 100.0, l / 100.0, color_space);
            }
            _ => return false,
        }
        true
    }

    fn try_set_color_name(&mut self, style: &str, color_space: ColorSpace) -> bool {
        let name = style.to_lowercase();
        let Ok(index) = COLOR_KEYWORDS.binary_search_by_key(&name.as_str(), |(key, _)| key) else {
            return false;
        };
        self.set_hex(COLOR_KEYWORDS[index].1, color_space);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(style: &str) -> u32 {
        let mut color = Color::from_hex(0x123456);
        color.set_style(style, ColorSpace::Srgb);
        color.get_hex(ColorSpace::Srgb)
    }

    #[test]
    fn keywords_are_sorted() {
        assert!(COLOR_KEYWORDS.is_sorted());
    }

    // The `setStyle*` cases of test/unit/src/math/Color.tests.js.
    #[test]
    fn set_style_reads_the_css_forms() {
        for (style, want) in [
            ("rgb(255,0,0)", 0xff0000),
            ("rgba(255,0,0,0.5)", 0xff0000),
            ("rgb( 255 , 0,   0 )", 0xff0000),
            ("rgba( 255, 0, 0, 1 )", 0xff0000),
            ("rgb(300,0,0)", 0xff0000),
            ("rgb(100%,0%,0%)", 0xff0000),
            ("rgba(100%,0%,0%,0.5)", 0xff0000),
            ("rgb(50.5%,0%,.5%)", 0x810001),
            ("hsl(360,100%,50%)", 0xff0000),
            ("hsla(360,100%,50%,0.5)", 0xff0000),
            ("hsl(-120,100%,50%)", 0x0000ff),
            ("#F8F8FF", 0xf8f8ff),
            ("#fff", 0xffffff),
            ("powderblue", 0xb0e0e6),
            ("PowderBlue", 0xb0e0e6),
        ] {
            assert_eq!(hex(style), want, "{style}");
        }
    }

    #[test]
    fn set_style_leaves_the_color_when_the_string_is_not_one() {
        for style in [
            "",
            "nope",
            "#12",
            "#ff00ff00",
            "#+12",
            "rgb(1.5,0,0)",
            "lab(1,2,3)",
            "rgb(1,2)",
            "rgb(-1,0,0)",
            "hsl(0,-5%,0%)",
        ] {
            assert_eq!(hex(style), 0x123456, "{style}");
        }
    }
}
