//! Compare named shader assignments independently of temporary reuse.

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Replace whole-identifier occurrences of `name`.
pub(super) fn substitute(text: &str, name: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(name) {
        let (before, after) = (&rest[..at], &rest[at + name.len()..]);
        let whole = !before.ends_with(is_ident) && !after.starts_with(is_ident);
        out.push_str(before);
        out.push_str(if whole { value } else { name });
        rest = after;
    }
    out + rest
}

/// `v * vec3<f32>( nodeVarN ) );` as `v * nodeVarN );`.
fn unwiden_scale(value: &str) -> String {
    match value.rsplit_once(" * vec3<f32>( nodeVar") {
        Some((head, tail)) => format!("{head} * nodeVar{}", tail.replacen(" ) ", " ", 1)),
        None => value.to_string(),
    }
}

/// Three writes `v.rgb = value` one component at a time; the port writes it as
/// `v = vec4<f32>( value, v.w )`.
fn collapse_rgb_writes(lines: &[String]) -> Vec<String> {
    let write = |line: &str, component: &str, index: usize| -> Option<(String, String)> {
        let (lhs, value) = line.split_once(" = ")?;
        let name = lhs.strip_suffix(component)?;
        let value = value.strip_suffix(&format!("[ {index} ];"))?;
        Some((name.to_string(), value.to_string()))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let [x, y, z, ..] = &lines[i..] {
            let writes = (write(x, ".x", 0), write(y, ".y", 1), write(z, ".z", 2));
            if let (Some(x), Some(y), Some(z)) = writes {
                if x == y && x == z {
                    let (name, value) = x;
                    out.push(format!("{name} = vec4<f32>( {value}, {name}.w );"));
                    i += 3;
                    continue;
                }
            }
        }
        out.push(lines[i].clone());
        i += 1;
    }
    out
}

/// The lines of `main` from `// flow`, single-assignment temps inlined.
pub(super) fn flow_lines(wgsl: &str) -> Vec<String> {
    let (_, flow) = wgsl.split_once("// flow").expect("a `// flow` block");
    // The sub-build prefixes name three's caches, not values (§8).
    let flow = flow.replace("NORMAL_", "").replace("VERTEX_", "");
    let mut lines: Vec<String> = flow
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .filter(|l| *l != "normalView = normalView;")
        .filter(|l| *l != "v_modelViewProjection = v_modelViewProjection;")
        .map(str::to_string)
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].clone();
        let Some((lhs, value)) = line.split_once(" = ") else {
            i += 1;
            continue;
        };
        let name = lhs.trim_start_matches("let ");
        let is_temp = lhs.starts_with("let ")
            || name
                .strip_prefix("nodeVar")
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
        // `v = ..`, `v.x = ..` and `v[ i ] = ..` all count as writes.
        let writes = lines
            .iter()
            .filter(|l| {
                l.split_once(" = ").is_some_and(|(l, _)| {
                    l.trim_start_matches("let ")
                        .strip_prefix(name)
                        .is_some_and(|rest| !rest.starts_with(is_ident))
                })
            })
            .count();
        if !is_temp || writes != 1 {
            i += 1;
            continue;
        }
        let value = value.trim_end_matches(';').to_string();
        let name = name.to_string();
        lines.remove(i);
        for later in &mut lines[i..] {
            *later = substitute(later, &name, &value);
        }
    }

    collapse_rgb_writes(&lines)
        .into_iter()
        // `TangentUtils`' scalar scale of the bitangent, which the port widens.
        .map(|l| match l.strip_prefix("bitangentViewFrame = ") {
            Some(value) => format!("bitangentViewFrame = {}", unwiden_scale(value)),
            None => l,
        })
        .collect()
}
