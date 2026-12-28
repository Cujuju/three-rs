//! The `fn`s of two WGSL modules, matched by what they compute.
//!
//! Since r188 a `Fn()` layout carries no name of its own: three calls it
//! `fnN`, from a counter that runs over the whole library as its modules are
//! evaluated, where the port counts the functions one program uses. A
//! function is therefore identified by its text, with every generated name in
//! it (`fnN` callees included) replaced by something that is the same in both.

use std::collections::{HashMap, HashSet};

/// A `fn` of a module.
pub struct Function {
    /// The name in the module's own text: `fn12`, or a name the page gave.
    pub name: String,
    /// The signature and body with every generated name taken out. Equal on
    /// two functions exactly when they, and all they call, are the same up to
    /// which temps are cached in a local (`docs/nodes.md` §8).
    pub text: String,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_generated(name: &str) -> bool {
    name.strip_prefix("fn")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// `text` with each identifier replaced by what `rename` returns for it.
fn map_words(text: &str, mut rename: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if !is_word(first) {
            out.push(first);
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        out.push_str(&rename(word).unwrap_or_else(|| word.to_string()));
        rest = &rest[end..];
    }
    out
}

/// A local the builder named: `nodeVarN` or `nodeConstN`.
fn is_local(word: &str) -> bool {
    ["nodeConst", "nodeVar"].iter().any(|prefix| {
        word.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    })
}

/// A line of a function: a local taking a value, or anything else.
enum Line<'a> {
    /// `let name = value;`: block scoped, so always a new local.
    Let(&'a str, &'a str),
    /// `name = value;`, or `var name : T = value;` where it is declared.
    Set(&'a str, &'a str),
    Other(&'a str),
}

fn parse(line: &str) -> Line<'_> {
    if let Some(rest) = line.strip_prefix("let ") {
        let (name, value) = rest.split_once(" = ").expect("let name = value;");
        return Line::Let(name, value);
    }
    let (declared, rest) = match line.strip_prefix("var ") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    match rest.split_once(" = ") {
        Some((target, value)) => {
            let name = target.split(" :").next().unwrap_or(target).trim();
            if is_local(name) && (declared || name == target) {
                Line::Set(name, value)
            } else {
                Line::Other(line)
            }
        }
        None => Line::Other(line),
    }
}

/// The locals that take one value, in a block that every read of them is in
/// and after. A read of such a local is a read of the expression.
fn single_valued(lines: &[&str]) -> HashSet<String> {
    // The line each block that is open began at, then the line it ends at.
    let mut open = vec![0];
    let mut block = vec![0; lines.len()];
    let mut end = vec![lines.len(); lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with('}') {
            end[open.pop().expect("a balanced block")] = i;
        }
        block[i] = *open.last().unwrap_or(&0);
        if line.ends_with('{') {
            open.push(i);
        }
    }
    let mut set: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut read: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let text = match parse(line) {
            Line::Let(_, value) => value,
            Line::Set(name, value) => {
                set.entry(name).or_default().push(i);
                value
            }
            Line::Other(text) => text,
        };
        map_words(text, |word| {
            if is_local(word) {
                read.entry(word.to_string()).or_default().push(i);
            }
            None
        });
    }
    set.into_iter()
        .filter(|(name, at)| {
            let [at] = at[..] else { return false };
            let inside = |&i: &usize| i > at && i < end[block[at]];
            read.get(*name).is_none_or(|reads| reads.iter().all(inside))
        })
        .map(|(name, _)| name.to_string())
        .collect()
}

/// A function with its locals taken out as far as they are only names.
///
/// The two builders cache different temps: three writes `let nodeConstN` for
/// any node read twice and declares some values in place, where the port
/// caches operators in hoisted `var`s and repeats the rest. So a local that
/// takes one value is replaced by that value, on both sides. What is left are
/// the variables that change. Each is numbered in order of appearance and
/// written `localN.V`, `V` counting the assignments above it (a loop's header
/// counts as one), so an expression that moved across an assignment to
/// something it reads does not compare equal.
fn canonical_locals(function: &str) -> String {
    let lines: Vec<&str> = function
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !(line.starts_with("var ") && !line.contains('=')))
        .collect();
    let single = single_valued(&lines);

    let mut values: HashMap<String, String> = HashMap::new();
    let mut variables: HashMap<String, (usize, usize)> = HashMap::new();
    let mut out = Vec::new();
    for line in &lines {
        let read = |text: &str, variables: &mut HashMap<String, (usize, usize)>| {
            map_words(text, |word| {
                if !is_local(word) {
                    return None;
                }
                if let Some(value) = values.get(word) {
                    return Some(value.clone());
                }
                let next = variables.len();
                let (n, version) = variables.entry(word.to_string()).or_insert((next, 0));
                Some(format!("local{n}.{version}"))
            })
        };
        match parse(line) {
            Line::Let(name, value) => {
                let value = read(value, &mut variables);
                values.insert(name.to_string(), value.trim_end_matches(';').to_string());
            }
            Line::Set(name, value) if single.contains(name) => {
                let value = read(value, &mut variables);
                values.insert(name.to_string(), value.trim_end_matches(';').to_string());
            }
            Line::Set(name, value) => {
                let value = read(value, &mut variables);
                let next = variables.len();
                let (n, version) = variables.entry(name.to_string()).or_insert((next, 0));
                *version += 1;
                out.push(format!("local{n}.{version} = {value}"));
            }
            Line::Other(text) => {
                if ["for ", "while ", "loop "]
                    .iter()
                    .any(|l| text.starts_with(l))
                {
                    for (_, version) in variables.values_mut() {
                        *version += 1;
                    }
                }
                out.push(read(text, &mut variables));
                // `name.x = value;`
                if let Some((target, _)) = text.split_once(" = ") {
                    let name = target.split(['.', '[']).next().unwrap_or(target).trim();
                    if let Some((_, version)) = variables.get_mut(name) {
                        *version += 1;
                    }
                }
            }
        }
    }
    out.join("\n")
}

/// Every `fn` of `wgsl` but its entry point, in the order they are declared,
/// each after `adjust` has had its canonical text.
pub fn functions(wgsl: &str, adjust: impl Fn(&str) -> String) -> Vec<Function> {
    let mut out: Vec<Function> = Vec::new();
    let mut lines = wgsl.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("fn ") else {
            continue;
        };
        let (name, rest) = rest.split_once(' ').expect("fn name (");
        if name.starts_with("main") {
            continue;
        }
        let mut function = format!("fn {rest}\n");
        for line in lines.by_ref() {
            function.push_str(line);
            function.push('\n');
            if line == "}" {
                break;
            }
        }
        // A function is declared before the ones that call it, so its callees
        // are in `out`: each is referred to by its own text.
        let text = map_words(&canonical_locals(&function), |word| {
            if !is_generated(word) {
                return None;
            }
            let callee = out
                .iter()
                .find(|f| f.name == word)
                .unwrap_or_else(|| panic!("{word} is called before it is declared"));
            Some(format!("fn_{:016x}", digest(&callee.text)))
        });
        out.push(Function {
            name: name.to_string(),
            text: adjust(&text),
        });
    }
    out
}

fn digest(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Each of `ours` that three's module does not have, beside the function of
/// three's with the same signature that is nearest to it.
pub fn missing(ours: &[Function], theirs: &[Function]) -> Vec<String> {
    let score = |t: &Function, f: &Function| {
        let same = t.text.lines().zip(f.text.lines());
        (t.name == f.name, same.take_while(|(a, b)| a == b).count())
    };
    let signature = |f: &Function| f.text.lines().next().unwrap_or("").to_string();
    ours.iter()
        .filter(|f| !theirs.iter().any(|t| t.text == f.text))
        .map(|f| {
            let nearest = theirs
                .iter()
                .filter(|t| t.name == f.name || signature(t) == signature(f))
                .max_by_key(|t| score(t, f));
            match nearest {
                Some(t) => format!(
                    "`{}` is not three's `{}`:\n--- port ---\n{}\n--- three ---\n{}",
                    f.name, t.name, f.text, t.text
                ),
                None => format!("three has no function like `{}`:\n{}", f.name, f.text),
            }
        })
        .collect()
}
