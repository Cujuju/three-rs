//! What a WGSL stage computes, whatever its builder cached or in what order.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

#[derive(Clone, PartialEq, Eq, Hash)]
enum Part {
    Text(String),
    Value(usize),
}

/// The values of a stage's `main()`, each expression held once.
///
/// Reading a variable is reading what it was assigned, so a value cached in a
/// `nodeVar`, in a `let` or not at all is the same value. The factors of a
/// product have no order. An assignment inside an `if` is a value that depends
/// on the condition.
struct Values {
    nodes: Vec<Vec<Part>>,
    ids: HashMap<Vec<Part>, usize>,
    /// A hash of each value that does not see the builder's numbering.
    shapes: Vec<u64>,
    variables: HashMap<String, usize>,
}

/// `name` and the builder's number in it: `fn12(`, `object.nodeUniform3` and
/// `nodeUniform3_sampler` have one, and `mix(` has not.
fn numbered(text: &str) -> Option<(&str, &str, &str)> {
    let start = ["nodeUniform", "nodeVarying", "nodeAttribute", "fn"]
        .iter()
        .find_map(|prefix| {
            let at = text.find(prefix)? + prefix.len();
            text[at..]
                .starts_with(|c: char| c.is_ascii_digit())
                .then_some(at)
        })?;
    let end = text[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(text.len(), |n| start + n);
    Some((&text[..start], &text[start..end], &text[end..]))
}

/// The variable `word` starts with, and the members it reads of it.
fn variable(word: &str) -> (&str, &str) {
    let skip = ["varyings.", "output."]
        .iter()
        .find(|prefix| word.starts_with(**prefix))
        .map_or(0, |prefix| prefix.len());
    match word[skip..].find(['.', '[']) {
        Some(at) => word.split_at(skip + at),
        None => (word, ""),
    }
}

impl Values {
    fn intern(&mut self, parts: Vec<Part>) -> usize {
        if let [Part::Value(id)] = parts[..] {
            return id;
        }
        if let Some(id) = self.ids.get(&parts) {
            return *id;
        }
        let mut hasher = DefaultHasher::new();
        for part in &parts {
            match part {
                Part::Text(text) => match numbered(text) {
                    Some((before, _, after)) => (before, after).hash(&mut hasher),
                    None => text.hash(&mut hasher),
                },
                Part::Value(id) => self.shapes[*id].hash(&mut hasher),
            }
        }
        let id = self.nodes.len();
        self.shapes.push(hasher.finish());
        self.ids.insert(parts.clone(), id);
        self.nodes.push(parts);
        id
    }

    fn atom(&mut self, word: &str) -> usize {
        let (name, members) = variable(word);
        match self.variables.get(name).copied() {
            Some(value) if members.is_empty() => value,
            Some(value) => self.intern(vec![Part::Value(value), Part::Text(members.to_string())]),
            // An index: `0u` and `0`.
            None if word.starts_with(|c: char| c.is_ascii_digit()) => {
                self.intern(vec![Part::Text(word.trim_end_matches('u').to_string())])
            }
            None => self.intern(vec![Part::Text(word.to_string())]),
        }
    }

    /// The value of the words up to a closing bracket, whose word is left.
    fn expression(
        &mut self,
        callee: &str,
        words: &mut std::iter::Peekable<std::str::SplitWhitespace>,
    ) -> usize {
        let mut arguments = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        loop {
            let word = words.peek().copied();
            let closing = word.is_none_or(|word| word.starts_with([')', ']']));
            if !closing {
                words.next();
            }
            let word = word.unwrap_or(")");
            let bare = word.trim_end_matches([',', ';']);
            let mut ends = closing || bare.len() < word.len();
            if closing {
            } else if ["+", "-", "*", "/", "&&", "||", "<", ">", "<=", ">=", "=="].contains(&bare) {
                parts.push(Part::Text(bare.to_string()));
            } else if bare.ends_with(['(', '[']) {
                let inner = self.expression(bare, words);
                let close = words.next().expect("a closing bracket");
                let members = close[1..].trim_end_matches([',', ';']);
                ends = close.len() > 1 + members.len();
                parts.push(Part::Value(if members.is_empty() {
                    inner
                } else {
                    self.intern(vec![Part::Value(inner), Part::Text(members.to_string())])
                }));
            } else {
                let atom = self.atom(bare);
                parts.push(Part::Value(atom));
            }
            if ends && !parts.is_empty() {
                let mut parts = std::mem::take(&mut parts);
                if let [Part::Value(a), Part::Text(operator), Part::Value(b)] = &parts[..] {
                    if operator == "*" && self.shapes[*a] > self.shapes[*b] {
                        parts.swap(0, 2);
                    }
                }
                let argument = self.intern(parts);
                arguments.push(Part::Value(argument));
            }
            if closing {
                break;
            }
        }
        if callee == "(" || callee.is_empty() {
            return self.intern(arguments);
        }
        // `nodeVar0[ 1u ]` reads a variable where `mix( … )` names a function.
        let head = match callee.strip_suffix('[') {
            Some(name) => Part::Value(self.atom(name)),
            None => Part::Text(callee.to_string()),
        };
        arguments.insert(0, head);
        self.intern(arguments)
    }

    fn of(wgsl: &str, opaque: &[&str]) -> Self {
        let mut values = Self {
            nodes: Vec::new(),
            ids: HashMap::new(),
            shapes: Vec::new(),
            variables: HashMap::new(),
        };
        let main = &wgsl[wgsl.find("// flow").expect("main() has a flow")..];
        let mut conditions: Vec<usize> = Vec::new();
        for line in main.lines().map(str::trim) {
            if let Some(condition) = line.strip_prefix("if ") {
                let mut words = condition
                    .trim_end_matches('{')
                    .split_whitespace()
                    .peekable();
                let condition = values.expression("", &mut words);
                conditions.push(condition);
            } else if line == "} else {" {
                let condition = conditions.pop().expect("an open if");
                let not = vec![Part::Text("not ".into()), Part::Value(condition)];
                conditions.push(values.intern(not));
            } else if line == "}" && conditions.pop().is_none() {
                break;
            }
            let Some((target, value)) = line.split_once(" = ") else {
                continue;
            };
            let target = target.strip_prefix("let ").unwrap_or(target);
            let (name, members) = variable(target);
            if opaque.contains(&name) {
                continue;
            }
            let mut value = values.expression("", &mut value.split_whitespace().peekable());
            let before = values.atom(name);
            if !members.is_empty() {
                value = values.intern(vec![
                    Part::Value(before),
                    Part::Text(format!(" with {members} = ")),
                    Part::Value(value),
                ]);
            }
            // A variable first assigned inside an `if` is only read there.
            let assigned = values.variables.contains_key(name);
            for condition in conditions.iter().rev().filter(|_| assigned) {
                value = values.intern(vec![
                    Part::Text("if ".into()),
                    Part::Value(*condition),
                    Part::Value(value),
                    Part::Text(" else ".into()),
                    Part::Value(before),
                ]);
            }
            values.variables.insert(name.to_string(), value);
        }
        values
    }

    /// The lines that compute `id`, operands first, and how the last reads.
    /// Functions and uniforms take the number of their first appearance.
    fn write(
        &self,
        id: usize,
        names: &mut HashMap<String, usize>,
        written: &mut HashMap<usize, String>,
        lines: &mut Vec<String>,
    ) -> String {
        if let Some(name) = written.get(&id) {
            return name.clone();
        }
        let mut text: Vec<String> = Vec::new();
        for part in &self.nodes[id] {
            text.push(match part {
                Part::Value(id) => self.write(*id, names, written, lines),
                Part::Text(word) => match numbered(word) {
                    Some((before, number, after)) => {
                        let prefix = before.rsplit('.').next().unwrap();
                        let next = names.len();
                        let n = names.entry(format!("{prefix}{number}")).or_insert(next);
                        format!("{before}{n}{after}")
                    }
                    None => word.clone(),
                },
            });
        }
        let name = if let [Part::Text(_)] = self.nodes[id][..] {
            text.concat()
        } else {
            let name = format!("v{}", lines.len());
            lines.push(format!("{name} = {}", text.join(" ")));
            name
        };
        written.insert(id, name.clone());
        name
    }
}

/// The computation of `outputs` in `wgsl`, one operation a line. An `opaque`
/// variable stands for itself: what it is assigned is not part of the answer.
pub fn computation(wgsl: &str, outputs: &[&str], opaque: &[&str]) -> Vec<String> {
    let values = Values::of(wgsl, opaque);
    let (mut names, mut written, mut lines) = (HashMap::new(), HashMap::new(), Vec::new());
    for output in outputs {
        let id = *values
            .variables
            .get(*output)
            .unwrap_or_else(|| panic!("the stage computes no {output}"));
        let name = values.write(id, &mut names, &mut written, &mut lines);
        lines.push(format!("{output}: {name}"));
    }
    lines
}

/// Both computations, or the first line they part at.
pub fn assert_same(ours: &[String], three: &[String]) {
    for (i, (ours, three)) in ours.iter().zip(three).enumerate() {
        assert_eq!(ours, three, "line {i}: the port's (left), three's");
    }
    assert_eq!(ours.len(), three.len(), "line count");
}
