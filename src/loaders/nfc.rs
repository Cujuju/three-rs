//! `String.prototype.normalize( 'NFC' )`, which `LoadingManager.resolveURL()`
//! applies to every URL. Rust's standard library has no normalization.

use std::borrow::Cow;

use super::nfc_table::{COMBINING_CLASSES, COMPOSITIONS, DECOMPOSITIONS};

/// Every character below this is NFC and never combines with the one before.
const FIRST_COMBINING_MARK: char = '\u{300}';

// The Unicode Standard, section 3.12: conjoining jamo behaviour.
const S_BASE: u32 = 0xac00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11a7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const S_COUNT: u32 = L_COUNT * V_COUNT * T_COUNT;

/// `text.normalize( 'NFC' )`.
pub(super) fn to_nfc(text: &str) -> Cow<'_, str> {
    if text.chars().all(|c| c < FIRST_COMBINING_MARK) {
        return Cow::Borrowed(text);
    }
    let mut chars = Vec::with_capacity(text.len());
    for c in text.chars() {
        decompose(c, &mut chars);
    }
    // Canonical ordering: each run of marks, stably, by class.
    for run in chars.chunk_by_mut(|_, next| next.1 != 0) {
        let marks = usize::from(run[0].1 == 0);
        run[marks..].sort_by_key(|&(_, class)| class);
    }
    Cow::Owned(compose(&chars))
}

fn decompose(c: char, out: &mut Vec<(char, u8)>) {
    let syllable = (c as u32).wrapping_sub(S_BASE);
    if syllable < S_COUNT {
        let trailing = syllable % T_COUNT;
        let jamo = [
            L_BASE + syllable / (V_COUNT * T_COUNT),
            V_BASE + syllable % (V_COUNT * T_COUNT) / T_COUNT,
            T_BASE + trailing,
        ];
        let count = if trailing == 0 { 2 } else { 3 };
        out.extend(jamo[..count].iter().map(|&jamo| (hangul(jamo), 0)));
        return;
    }
    match DECOMPOSITIONS.binary_search_by_key(&c, |&(from, _)| from) {
        Ok(index) => out.extend(DECOMPOSITIONS[index].1.chars().map(|c| (c, class(c)))),
        Err(_) => out.push((c, class(c))),
    }
}

/// The canonical composition algorithm: each character joins the last starter
/// unless one of its own class or higher stands between them.
fn compose(chars: &[(char, u8)]) -> String {
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut starter = None;
    let mut last_class = 0;
    for &(c, class) in chars {
        if let Some(index) = starter {
            let adjacent = index + 1 == out.len();
            if adjacent || (last_class != 0 && last_class < class) {
                if let Some(composed) = compose_pair(out[index], c) {
                    out[index] = composed;
                    continue;
                }
            }
        }
        if class == 0 {
            starter = Some(out.len());
        }
        last_class = class;
        out.push(c);
    }
    out.into_iter().collect()
}

fn compose_pair(first: char, second: char) -> Option<char> {
    let (a, b) = (first as u32, second as u32);
    let (leading, vowel) = (a.wrapping_sub(L_BASE), b.wrapping_sub(V_BASE));
    if leading < L_COUNT && vowel < V_COUNT {
        return Some(hangul(S_BASE + (leading * V_COUNT + vowel) * T_COUNT));
    }
    let (syllable, trailing) = (a.wrapping_sub(S_BASE), b.wrapping_sub(T_BASE));
    if syllable < S_COUNT && syllable.is_multiple_of(T_COUNT) && (1..T_COUNT).contains(&trailing) {
        return Some(hangul(a + trailing));
    }
    COMPOSITIONS
        .binary_search_by_key(&(first, second), |&(pair, _)| pair)
        .ok()
        .map(|index| COMPOSITIONS[index].1)
}

fn class(c: char) -> u8 {
    let index = COMBINING_CLASSES.partition_point(|&(_, last, _)| last < c);
    match COMBINING_CLASSES.get(index) {
        Some(&(first, _, class)) if first <= c => class,
        _ => 0,
    }
}

fn hangul(c: u32) -> char {
    char::from_u32(c).expect("three-rs: Hangul arithmetic stays in the Hangul blocks")
}

#[cfg(test)]
mod tests {
    use super::to_nfc;

    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!("../../tests/fixtures/loaders/nfc.json")).unwrap()
    }

    /// `tools/nfc_table.mjs` hashes the same strings under node.
    #[test]
    fn every_scalar_matches_node() {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for c in '\0'..=char::MAX {
            for byte in to_nfc(c.encode_utf8(&mut [0; 4])).bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(format!("{hash:x}"), fixture()["scalars_fnv1a"]);
    }

    #[test]
    fn mixed_strings_match_node() {
        for pair in fixture()["strings"].as_array().unwrap() {
            let input = pair[0].as_str().unwrap();
            assert_eq!(to_nfc(input), pair[1].as_str().unwrap(), "{input:?}");
        }
    }
}
