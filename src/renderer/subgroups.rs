//! The subgroup calls naga 30 cannot take as three writes them, respelled on
//! the module a native device is given (`docs/nodes.md` §84.4). The builder's
//! WGSL stays three's.

/// Calls whose second argument is an invocation id. WGSL takes an `i32` or a
/// `u32`; `validate_subgroup_gather` (`naga-30.0.1/src/valid/function.rs`)
/// takes only a `u32`.
const GATHERS: [&str; 3] = ["subgroupBroadcast", "subgroupShuffle", "quadBroadcast"];

/// naga reserves the name and lowers no such call.
const ELECT: &str = "subgroupElect";

/// `subgroupElect()`'s definition: no active invocation is below this one.
const ELECTED: &str = "( subgroupExclusiveAdd( 1u ) == 0u )";

/// `wgsl` with `subgroupElect()` spelled out and every gather's id a `u32`.
pub(super) fn lower(wgsl: &str) -> String {
    let code = blank_comments(wgsl);
    // `( from, to, replacement )`, disjoint: an insertion has `from == to`.
    let mut edits: Vec<(usize, usize, &str)> = Vec::new();
    for (at, open) in calls(&code, ELECT) {
        if let Some((_, close)) = arguments(&code, open) {
            edits.push((at, close + 1, ELECTED));
        }
    }
    for name in GATHERS {
        for (_, open) in calls(&code, name) {
            let Some((commas, close)) = arguments(&code, open) else {
                continue;
            };
            let Some(&comma) = commas.first() else {
                continue;
            };
            let end = commas.get(1).copied().unwrap_or(close);
            edits.push((comma + 1, comma + 1, " u32("));
            edits.push((end, end, ")"));
        }
    }
    edits.sort_by_key(|&(from, ..)| from);

    let mut out = String::with_capacity(wgsl.len());
    let mut copied = 0;
    for (from, to, replacement) in edits {
        out.push_str(&wgsl[copied..from]);
        out.push_str(replacement);
        copied = to;
    }
    out.push_str(&wgsl[copied..]);
    out
}

/// Every call of `name`: where the name starts, and its `(`.
fn calls(code: &[u8], name: &str) -> Vec<(usize, usize)> {
    let name = name.as_bytes();
    (0..code.len().saturating_sub(name.len()))
        .filter(|&at| code[at..].starts_with(name) && (at == 0 || !is_word(code[at - 1])))
        .filter_map(|at| {
            let after = at + name.len();
            let open = after
                + code[after..]
                    .iter()
                    .position(|c| !c.is_ascii_whitespace())?;
            (code[open] == b'(').then_some((at, open))
        })
        .collect()
}

/// The commas between the arguments of the call whose `(` is at `open`, and
/// its `)`. `None` when the brackets do not balance.
fn arguments(code: &[u8], open: usize) -> Option<(Vec<usize>, usize)> {
    let mut commas = Vec::new();
    let mut depth = 0usize;
    // Open `<`s of templates, whose commas separate no arguments.
    let mut templates = 0usize;
    for at in open..code.len() {
        match code[at] {
            b'(' | b'[' => depth += 1,
            b')' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((commas, at));
                }
            }
            b'<' if opens_template(code, at) => templates += 1,
            b'>' if templates > 0 => templates -= 1,
            b',' if depth == 1 && templates == 0 => commas.push(at),
            _ => {}
        }
    }
    None
}

/// Whether the `<` at `at` follows a type generator rather than a value.
fn opens_template(code: &[u8], at: usize) -> bool {
    let start = code[..at]
        .iter()
        .rposition(|&c| !is_word(c))
        .map_or(0, |before| before + 1);
    let word = &code[start..at];
    word == b"array"
        || word == b"bitcast"
        || matches!(word, [b'v', b'e', b'c', b'2'..=b'4'])
        || matches!(word, [b'm', b'a', b't', b'2'..=b'4', b'x', b'2'..=b'4'])
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// The module's bytes with comments blanked out, every offset kept.
fn blank_comments(wgsl: &str) -> Vec<u8> {
    let mut code = wgsl.as_bytes().to_vec();
    let mut at = 0;
    while at < code.len() {
        let end = if code[at..].starts_with(b"//") {
            code[at..]
                .iter()
                .position(|&c| c == b'\n')
                .map_or(code.len(), |n| at + n)
        } else if code[at..].starts_with(b"/*") {
            block_comment_end(&code, at)
        } else {
            at += 1;
            continue;
        };
        code[at..end].fill(b' ');
        at = end;
    }
    code
}

/// Where the block comment at `start` ends; WGSL's nest.
fn block_comment_end(code: &[u8], start: usize) -> usize {
    let mut depth = 0usize;
    let mut at = start;
    while at < code.len() {
        if code[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if code[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    code.len()
}

#[cfg(test)]
mod tests {
    use super::lower;

    #[test]
    fn respells_the_calls_naga_cannot_take() {
        for (from, to) in [
            ("a = subgroupElect();", "a = ( subgroupExclusiveAdd( 1u ) == 0u );"),
            ("subgroupBroadcast( v, 3 )", "subgroupBroadcast( v, u32( 3 ))"),
            (
                "subgroupShuffle( max( a, b ), i32( c ) )",
                "subgroupShuffle( max( a, b ), u32( i32( c ) ))",
            ),
            (
                "quadBroadcast( array<f32, 2>( a, b )[ i ], 1 )",
                "quadBroadcast( array<f32, 2>( a, b )[ i ], u32( 1 ))",
            ),
            (
                "subgroupShuffle( select( a, b, c < d ), 1, )",
                "subgroupShuffle( select( a, b, c < d ), u32( 1), )",
            ),
            (
                "subgroupShuffle( subgroupShuffle( a, 1 ), subgroupShuffle( b, 2 ) )",
                "subgroupShuffle( subgroupShuffle( a, u32( 1 )), u32( subgroupShuffle( b, u32( 2 )) ))",
            ),
        ] {
            assert_eq!(lower(from), to);
        }
    }

    #[test]
    fn leaves_everything_else() {
        for same in [
            "subgroupBroadcastFirst( v )",
            "subgroupShuffleXor( v, 1u )",
            "mySubgroupElect(); my_subgroupElect();",
            "// é subgroupElect() ( \n/* /* subgroupShuffle( a, 1 ) */ ( */ x",
            "subgroupShuffle( a, 1",
        ] {
            assert_eq!(lower(same), same);
        }
    }
}
