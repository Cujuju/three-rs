//! `SVGLoader`'s number parsing: lists of floats and lengths with units.

use super::SvgUnit;
use crate::loaders::obj_loader::parse_float;

/// Where a flag sits in the arguments of an arc, and how many there are.
pub(super) struct Flags {
    pub(super) positions: [usize; 2],
    pub(super) stride: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Separator,
    Int,
    Float,
    Exponent,
}

/// The number being read, and those already read.
#[derive(Default)]
struct Numbers {
    number: String,
    exponent: String,
    result: Vec<f64>,
}

/// `Number( text )`, for text made of a sign, digits and a point.
fn number(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

impl Numbers {
    /// `newNumber()`.
    fn finish(&mut self) {
        if !self.number.is_empty() {
            let mut value = number(&self.number);
            if !self.exponent.is_empty() {
                value *= 10f64.powf(number(&self.exponent));
            }
            self.result.push(value);
        }
        self.number.clear();
        self.exponent.clear();
    }
}

fn is_sign(c: char) -> bool {
    matches!(c, '+' | '-')
}

/// `parseFloats( input, flags, stride )`, from ppvg/svg-numbers: numbers
/// packed as SVG allows, such as `1-2.5.5`.
pub(super) fn parse_floats(input: &str, flags: Option<&Flags>) -> Result<Vec<f64>, String> {
    let mut state = State::Separator;
    let mut seen_comma = true;
    let mut numbers = Numbers::default();
    for (i, c) in input.chars().enumerate() {
        let unexpected = || format!("Unexpected character \"{c}\" at index {i}.");
        let is_flag = |flags: &Flags| {
            flags
                .positions
                .contains(&(numbers.result.len() % flags.stride))
        };
        if matches!(c, '0' | '1') && flags.is_some_and(is_flag) {
            state = State::Int;
            numbers.number = c.into();
            numbers.finish();
            continue;
        }
        match state {
            State::Separator => match c {
                ' ' | '\t' | '\r' | '\n' => continue,
                '0'..='9' | '+' | '-' => {
                    state = State::Int;
                    numbers.number = c.into();
                    continue;
                }
                '.' => {
                    state = State::Float;
                    numbers.number = c.into();
                    continue;
                }
                ',' if seen_comma => return Err(unexpected()),
                _ => {}
            },
            State::Int => match c {
                '0'..='9' => {
                    numbers.number.push(c);
                    continue;
                }
                '.' => {
                    numbers.number.push(c);
                    state = State::Float;
                    continue;
                }
                'e' | 'E' => {
                    state = State::Exponent;
                    continue;
                }
                _ if is_sign(c) && matches!(numbers.number.as_str(), "+" | "-") => {
                    return Err(unexpected());
                }
                _ => {}
            },
            State::Float => match c {
                '0'..='9' => {
                    numbers.number.push(c);
                    continue;
                }
                'e' | 'E' => {
                    state = State::Exponent;
                    continue;
                }
                '.' if numbers.number.ends_with('.') => return Err(unexpected()),
                _ => {}
            },
            State::Exponent => {
                if c.is_ascii_digit() || (is_sign(c) && numbers.exponent.is_empty()) {
                    numbers.exponent.push(c);
                    continue;
                }
                if is_sign(c) && matches!(numbers.exponent.as_str(), "+" | "-") {
                    return Err(unexpected());
                }
            }
        }
        // The end of a number.
        match c {
            ' ' | '\t' | '\r' | '\n' => {
                numbers.finish();
                state = State::Separator;
                seen_comma = false;
            }
            ',' => {
                numbers.finish();
                state = State::Separator;
                seen_comma = true;
            }
            '+' | '-' => {
                numbers.finish();
                state = State::Int;
                numbers.number = c.into();
            }
            '.' => {
                numbers.finish();
                state = State::Float;
                numbers.number = c.into();
            }
            _ => return Err(unexpected()),
        }
    }
    numbers.finish();
    Ok(numbers.result)
}

/// A unit in the order its suffix is looked for, and its length in inches;
/// a pixel's depends on the resolution.
const UNITS: [(&str, SvgUnit); 6] = [
    ("mm", SvgUnit::Mm),
    ("cm", SvgUnit::Cm),
    ("in", SvgUnit::In),
    ("pt", SvgUnit::Pt),
    ("pc", SvgUnit::Pc),
    ("px", SvgUnit::Px),
];

/// Units per inch, `None` for the pixel.
fn per_inch(unit: SvgUnit) -> Option<f64> {
    match unit {
        SvgUnit::Mm => Some(25.4),
        SvgUnit::Cm => Some(2.54),
        SvgUnit::In => Some(1.0),
        SvgUnit::Pt => Some(72.0),
        SvgUnit::Pc => Some(6.0),
        SvgUnit::Px => None,
    }
}

/// `parseFloatWithUnits( string )`: a length in `default_unit`.
pub(super) fn parse_float_with_units(text: &str, default_unit: SvgUnit, dpi: f64) -> f64 {
    let (text, unit) = UNITS
        .iter()
        .find_map(|&(suffix, unit)| Some((text.strip_suffix(suffix)?, unit)))
        .unwrap_or((text, SvgUnit::Px));
    let scale = if unit == default_unit {
        1.0
    } else {
        per_inch(default_unit).unwrap_or(dpi) / per_inch(unit).unwrap_or(dpi)
    };
    scale * parse_float(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_need_no_separator_where_their_text_ends_them() {
        let read = |text| parse_floats(text, None).unwrap();
        assert_eq!(read("1-2.5.5+3e1,4 , 5"), [1.0, -2.5, 0.5, 30.0, 4.0, 5.0]);
        assert_eq!(read(""), [0.0; 0]);
        let flags = Flags {
            positions: [3, 4],
            stride: 7,
        };
        let arc = parse_floats("1 1 0 0110 20", Some(&flags)).unwrap();
        assert_eq!(arc, [1.0, 1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
    }

    #[test]
    fn malformed_numbers_are_errors() {
        for text in [",1", "1,,2", "-+1", "1..2", "1e-+2", "1x"] {
            assert!(parse_floats(text, None).is_err(), "{text}");
        }
    }

    #[test]
    fn lengths_convert_to_the_default_unit() {
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
        close(parse_float_with_units("25.4mm", SvgUnit::Px, 90.0), 90.0);
        close(parse_float_with_units("90", SvgUnit::In, 90.0), 1.0);
        close(parse_float_with_units("1pc", SvgUnit::Pt, 90.0), 12.0);
        close(parse_float_with_units("7px", SvgUnit::Px, 90.0), 7.0);
    }
}
