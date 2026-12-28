//! The JavaScript string semantics the text model loaders (`OBJLoader`,
//! `MTLLoader`, `STLLoader`, `PLYLoader`, `PCDLoader`, `XYZLoader`) lean on:
//! `\s`, `trim()`, `split( /\s+/ )`, `parseFloat()` and `parseInt()`.

/// ECMAScript `WhiteSpace` and `LineTerminator`: what `\s` and `trimStart()`
/// match.
pub(super) fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `string.split( /\s+/ )`: empty pieces at either end are kept.
pub(super) fn split_whitespace_runs(s: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if is_js_whitespace(c) {
            pieces.push(&s[start..i]);
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = chars.peek() {
                if !is_js_whitespace(d) {
                    break;
                }
                end = j + d.len_utf8();
                chars.next();
            }
            start = end;
        }
    }
    pieces.push(&s[start..]);
    pieces
}

/// The length of the longest prefix of `s` made of ASCII digits.
fn digit_run(s: &str) -> usize {
    s.bytes().take_while(u8::is_ascii_digit).count()
}

/// `parseFloat( s )`: leading whitespace skipped, then the longest prefix
/// that is a `StrDecimalLiteral` (`Infinity` included); NaN when there is
/// none.
pub(super) fn parse_float(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let (sign, body) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    if body.starts_with("Infinity") {
        return sign * f64::INFINITY;
    }
    let int = digit_run(body);
    let mut end = int;
    let mut frac = 0;
    if body[end..].starts_with('.') {
        frac = digit_run(&body[end + 1..]);
        if int > 0 || frac > 0 {
            end += 1 + frac;
        }
    }
    if int == 0 && frac == 0 {
        return f64::NAN;
    }
    let rest = &body[end..];
    if let Some(exponent) = rest.strip_prefix(['e', 'E']) {
        let digits_from = usize::from(exponent.starts_with(['+', '-']));
        let n = digit_run(&exponent[digits_from..]);
        if n > 0 {
            end += 1 + digits_from + n;
        }
    }
    sign * body[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt( s, 10 )`: leading whitespace and a sign, then the longest run of
/// digits; NaN when there is none.
pub(super) fn parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let (sign, body) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let n = digit_run(body);
    if n == 0 {
        return f64::NAN;
    }
    sign * body[..n].parse::<f64>().unwrap_or(f64::NAN)
}

/// `string.trim()`.
pub(super) fn trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// `parseInt( s )` with no radix: `0x` / `0X` after the sign reads base 16,
/// anything else base 10.
pub(super) fn parse_int_auto(s: &str) -> f64 {
    let trimmed = s.trim_start_matches(is_js_whitespace);
    let (sign, body) = match trimmed.as_bytes().first() {
        Some(b'-') => (-1.0, &trimmed[1..]),
        Some(b'+') => (1.0, &trimmed[1..]),
        _ => (1.0, trimmed),
    };
    let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) else {
        return parse_int(s);
    };
    let mut value = f64::NAN;
    for digit in hex.chars().map_while(|c| c.to_digit(16)) {
        value = if value.is_nan() { 0.0 } else { value } * 16.0 + f64::from(digit);
    }
    sign * value
}

/// A name that is a JavaScript array index: a canonical integer below 2³² − 1.
pub(super) fn array_index(name: &str) -> Option<u32> {
    let index: u32 = name.parse().ok()?;
    (index != u32::MAX && index.to_string() == name).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_float_reads_the_longest_numeric_prefix() {
        assert_eq!(parse_float("0.5"), 0.5);
        assert_eq!(parse_float("-1e2x"), -100.0);
        assert_eq!(parse_float("1e"), 1.0);
        assert_eq!(parse_float(".5"), 0.5);
        assert_eq!(parse_float("5."), 5.0);
        assert_eq!(parse_float("-Infinity"), f64::NEG_INFINITY);
        assert!(parse_float("abc").is_nan());
        assert!(parse_float(".").is_nan());
        assert!(parse_float("").is_nan());
    }

    #[test]
    fn parse_int_reads_a_run_of_digits() {
        assert_eq!(parse_int("12/3"), 12.0);
        assert_eq!(parse_int("-3"), -3.0);
        assert_eq!(parse_int("4.7"), 4.0);
        assert!(parse_int("").is_nan());
        assert!(parse_int("x1").is_nan());
    }

    #[test]
    fn parse_int_without_a_radix_reads_hexadecimal() {
        assert_eq!(parse_int_auto("0x1F"), 31.0);
        assert_eq!(parse_int_auto("-0Xag"), -10.0);
        assert_eq!(parse_int_auto("017"), 17.0);
        assert!(parse_int_auto("0x").is_nan());
        assert_eq!(parse_int("0x1F"), 0.0);
    }

    #[test]
    fn split_keeps_empty_ends_as_js_does() {
        assert_eq!(
            split_whitespace_runs("v 1  2\t3 "),
            vec!["v", "1", "2", "3", ""]
        );
        assert_eq!(split_whitespace_runs(""), vec![""]);
    }
}
