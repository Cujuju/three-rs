//! A lit fragment stage, compared beyond [`canonical`]. Three puts a value in a
//! temp where the builder counts a second reader for it, and the port counts
//! fewer: for an `Fn` it inlines, and for the arguments of a texture read.
//! [`fold`] writes every temp with one reader where it is read, in both texts,
//! so what is left is the arithmetic and its order.

#![allow(dead_code)]

use crate::canonical::{assert_same, canonical, flow};

/// The numbered temps of `wgsl` that are read once, and its plain aliases,
/// written out where they are read. See the module comment.
pub fn fold(wgsl: &str) -> String {
    fold_read(wgsl, 1)
}

/// [`fold`] for the temps with up to `limit` readers.
pub fn fold_read(wgsl: &str, limit: usize) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let uses = |line: &str, name: &str| -> Vec<usize> {
        line.match_indices(name)
            .map(|(at, _)| at)
            .filter(|&at| !line[..at].ends_with(word) && !line[at + name.len()..].starts_with(word))
            .collect()
    };
    let numbered = |name: &str| {
        name.strip_prefix('t')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };

    let mut lines: Vec<String> = canonical(wgsl).lines().map(str::to_string).collect();
    // The aliases first: what one names may have had no other reader.
    for aliases in [true, false] {
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at].trim().trim_end_matches(';').to_string();
            let Some((target, value)) = line.split_once(" = ") else {
                at += 1;
                continue;
            };
            let name = target.trim_start_matches("let ");
            let readers: usize = lines[at + 1..]
                .iter()
                .map(|line| uses(line, name).len())
                .sum();
            let folds = if aliases {
                target.starts_with("let ") && value.chars().all(word)
            } else {
                (numbered(name) || name == "NORMAL_normalView") && readers <= limit
            };
            if !folds {
                at += 1;
                continue;
            }
            for line in &mut lines[at + 1..] {
                for start in uses(line, name).into_iter().rev() {
                    line.replace_range(start..start + name.len(), value);
                }
            }
            lines.remove(at);
        }
    }

    // Number what is left again, in the order it is written.
    let mut text = lines.join("\n");
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some((name, _)) = line.trim().split_once(" = ") {
            if numbered(name) && !names.iter().any(|seen| seen == name) {
                names.push(name.to_string());
            }
        }
    }
    for (index, name) in names.iter().enumerate() {
        text = text
            .lines()
            .map(|line| {
                let mut line = line.to_string();
                for start in uses(&line, name).into_iter().rev() {
                    line.replace_range(start..start + name.len(), &format!("temp{index}"));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    text
}

#[track_caller]
pub fn assert_same_fragment(ours: &str, three: &str, what: &str) {
    assert_same(&fold(flow(ours)), &fold(flow(three)), what);
}

/// [`assert_same_fragment`] for a material under a light, whose loop leaves two
/// more differences `docs/nodes.md` §8 lists: three zeroes the light
/// accumulators together where the port zeroes each ahead of its first use, and
/// three repeats what `fwidth()` reads where the port keeps it in a temp. So
/// every temp is written out, and the initial values come first, sorted.
#[track_caller]
pub fn assert_same_lit_fragment(ours: &str, three: &str, what: &str) {
    assert_same(&fold_lit(ours), &fold_lit(three), what);
}

/// What [`assert_same_lit_fragment`] compares.
pub fn fold_lit(wgsl: &str) -> String {
    let text = fold_read(flow(wgsl), usize::MAX);
    let initial = |line: &&str| {
        line.trim()
            .split_once(" = ")
            .is_some_and(|(_, value)| value == "1.0;" || value == "vec3<f32>( 0.0, 0.0, 0.0 );")
            && !line.contains(".w = ")
    };
    let (mut first, rest): (Vec<&str>, Vec<&str>) = text.lines().partition(initial);
    first.sort_unstable();
    first.extend(rest);
    first.join("\n")
}
