//! three.js' own code-generation cases: `test/unit/tsl/cases.js`, compiled
//! here and compared with `test/unit/tsl/reference.wgsl`, the reference
//! three's unit tests compare with.
//!
//! `tests/fixtures/tsl_reference/reference.wgsl` is that file copied verbatim
//! from r188; regenerate it by copying it from the pinned checkout again. The
//! cases ported are the ones about what the builder leaves out and where it
//! puts a variable: dead code, calls that are statements, variables declared
//! outside the block or the function that reads them.
//!
//! What the comparison does not see, because the port writes it another way
//! throughout (`docs/nodes.md` §8): a stage's vars are `var<private>` in module
//! scope where three declares them in `main`; `let nodeConstN` is an assigned
//! `var`; a storage buffer's `NodeBuffer_N` is a `nodeUniformN`; numbering,
//! which is compared by first appearance.

use three_rs::nodes::tsl::{
    block, boolean, call, call_wgsl, float, if_else, if_then, inline_fn, int, loop_n, shader_fn,
    storage_f32, texture_grad, to_assignable, to_private_var, to_var, uint, uniform_value, uv,
    vec2, vec2_join, vec3, vec4, wgsl_fn, workgroup_barrier,
};
use three_rs::nodes::{ComputeFlow, MaterialFlow, NodeBuilder, NodeRef, Type};
use three_rs::textures::Texture;

/// `parseReferences()`: the section headed `// name`.
fn reference(name: &str) -> String {
    let source = include_str!("fixtures/tsl_reference/reference.wgsl");
    let head = format!("// {name}\n");
    let at = source
        .find(&format!("\n{head}"))
        .unwrap_or_else(|| panic!("no reference for `{name}`"));
    let body = &source[at + 1 + head.len()..];
    let end = body.find("\n// ").unwrap_or(body.len());
    body[..end].to_string()
}

/// Rename `nodeVarN`, `nodeConstN` and `nodeUniformN` by first appearance and
/// `fnN` by first appearance in the whole program.
fn renumber(text: &str) -> String {
    let mut out = String::new();
    let mut seen: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut flush = |word: &mut String, out: &mut String| {
        let stem = word.trim_end_matches(|c: char| c.is_ascii_digit());
        let kind = match stem {
            "nodeVar" | "nodeConst" => "v",
            "nodeUniform" | "NodeBuffer_" => "u",
            "fn" => "f",
            _ => "",
        };
        if kind.is_empty() || stem.len() == word.len() {
            out.push_str(word);
        } else {
            let key = format!("{kind}:{word}");
            let index = seen.iter().position(|s| *s == key).unwrap_or_else(|| {
                seen.push(key);
                seen.len() - 1
            });
            out.push_str(&format!("{kind}{index}"));
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A program in the form compared: the named module-scope or `main`-scope
/// variables, sorted, then every function and the flow, one trimmed line each.
fn canonical(declarations: &str, code: &str) -> Vec<String> {
    let mut named: Vec<String> = declarations
        .lines()
        .map(|line| line.trim().replace("var<private> ", "var "))
        .filter(|line| !line.is_empty() && !line.starts_with("var nodeVar"))
        .collect();
    named.sort();
    let code: Vec<&str> = code
        .lines()
        .map(str::trim)
        .map(|line| line.strip_prefix("let ").unwrap_or(line))
        .filter(|line| !line.is_empty())
        .collect();
    named.extend(renumber(&code.join("\n")).lines().map(str::to_string));
    named
}

/// The reference in [`canonical`] form: its declarations are the unindented
/// `var` lines with no value.
fn expected(name: &str) -> Vec<String> {
    let text = reference(name);
    let (declarations, code): (Vec<&str>, Vec<&str>) = text
        .lines()
        .partition(|line| line.starts_with("var") && !line.contains('='));
    canonical(&declarations.join("\n"), &code.join("\n"))
}

/// Compile `output` as the fragment flow's result, in [`canonical`] form.
fn compiled(output: &NodeRef) -> Vec<String> {
    let mut flow = MaterialFlow::new(output.clone(), vec4(0.0, 0.0, 0.0, 1.0));
    flow.emit_output_property = false;
    let channels = match output.ty() {
        Type::F32 => 1,
        Type::Vec2 => 2,
        _ => 4,
    };
    let wgsl = NodeBuilder::new()
        .with_output_components(channels)
        .build(&flow)
        .fragment_wgsl;
    let between = |from: &str, to: &str| {
        let rest = &wgsl[wgsl.find(from).expect(from) + from.len()..];
        rest[..rest.find(to).expect(to)].to_string()
    };
    let flow = between("// code\n", "return output;");
    let (flow, result) = flow
        .rsplit_once("output.color = ")
        .expect("the entry point writes its result");
    // A target of one or two channels takes the result as it is; the entry
    // point widens anything else to `vec4`.
    let result = result.trim().trim_end_matches(';');
    let result = match output.ty() {
        Type::Vec3 => unwrap(result, "vec4<f32>( ", ", 1.0 )"),
        Type::I32 => unwrap(result, "vec4<f32>( f32( ", " ) )"),
        _ => result,
    };
    let flow = flow.trim_end().trim_end_matches("// result");
    let codes = between("// codes\n", "@fragment");
    canonical(
        &between("// vars\n", "// codes"),
        &format!("{codes}\n{flow}\n{result}"),
    )
}

fn unwrap<'a>(text: &'a str, head: &str, tail: &str) -> &'a str {
    text.strip_prefix(head)
        .and_then(|text| text.strip_suffix(tail))
        .unwrap_or_else(|| panic!("`{text}` is not `{head}…{tail}`"))
}

#[track_caller]
fn check(name: &str, output: &NodeRef) {
    let (ours, three) = (compiled(output), expected(name));
    assert!(
        ours == three,
        "{name}\n--- three-rs\n{}\n--- three.js\n{}",
        ours.join("\n"),
        three.join("\n")
    );
}

fn var(name: &'static str, value: NodeRef) -> NodeRef {
    to_var(Some(name), value)
}

// ---------------------------------------------------------------------------
// dead code
// ---------------------------------------------------------------------------

#[test]
fn removes_unused_variables() {
    let unused = var("unused", float(1.0));
    let result = var("result", float(2.0));
    check(
        "dead code removes unused variable",
        &block(
            vec![unused.clone(), result.clone(), unused.add_assign(1.0)],
            result,
        ),
    );

    let a = var("a", float(1.0));
    let b = var("b", a.mul(2.0));
    let c = var("c", b.add(3.0));
    check(
        "dead code removes chain of unused variables",
        &block(vec![a.clone(), b, c.clone(), c.add_assign(a)], float(0.0)),
    );
}

#[test]
fn removes_unused_branches() {
    let vars = || (var("result", float(0.0)), var("unused", float(0.0)));
    let cond = || uv().x().greater_than(0.5);

    let (result, unused) = vars();
    check(
        "dead code removes unused branch",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                if_then(cond(), vec![unused.assign(1.0)]),
            ],
            result,
        ),
    );

    let (result, unused) = vars();
    check(
        "dead code removes assignment in a branch",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                if_else(
                    cond(),
                    vec![result.assign(1.0), unused.assign(2.0)],
                    vec![unused.assign(3.0)],
                ),
            ],
            result,
        ),
    );

    let (result, unused) = vars();
    check(
        "dead code removes assignment in the if branch",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                if_else(cond(), vec![unused.assign(1.0)], vec![result.assign(2.0)]),
            ],
            result,
        ),
    );
}

#[test]
fn removes_unused_loops() {
    let result = var("result", float(0.0));
    let unused = var("unused", float(0.0));
    check(
        "dead code removes unused loop",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                loop_n("i", int(4), |i| vec![unused.add_assign(i.to(Type::F32))]),
            ],
            result,
        ),
    );

    let sum = var("sum", float(0.0));
    let unused = var("unused", float(0.0));
    check(
        "dead code removes assignment in a loop",
        &block(
            vec![
                sum.clone(),
                unused.clone(),
                loop_n("i", int(4), |i| {
                    vec![sum.add_assign(i.to(Type::F32)), unused.assign(sum.clone())]
                }),
            ],
            sum.clone(),
        ),
    );
}

#[test]
fn removes_calls_of_pure_functions() {
    let square = inline_fn(1, Type::F32, |args| {
        let local = var("local", args[0].clone());
        block(vec![local.clone()], local.mul(local.clone()))
    });
    let unused = var("unused", float(0.0));
    check(
        "dead code removes call of pure function",
        &block(
            vec![unused.clone(), unused.assign(call(&square, vec![uv().x()]))],
            float(1.0),
        ),
    );
}

#[test]
fn keeps_what_a_loop_reads() {
    let count = var("count", int(1));
    let sum = var("sum", int(0));
    check(
        "dead code keeps loop bound",
        &block(
            vec![
                count.clone(),
                sum.clone(),
                count.assign(int(3)),
                loop_n("i", count.clone(), |_| vec![sum.add_assign(int(1))]),
            ],
            sum.clone(),
        ),
    );

    let sum = var("sum", int(0));
    let carried = var("carried", int(7));
    let next = var("next", int(0));
    check(
        "dead code keeps loop carried value in a branch",
        &block(
            vec![
                sum.clone(),
                carried.clone(),
                next.clone(),
                loop_n("i", int(3), |i| {
                    vec![
                        sum.add_assign(carried.clone()),
                        next.assign(int(2)),
                        if_then(
                            i.less_than(int(2)),
                            vec![carried.assign(next.clone()), sum.add_assign(int(1))],
                        ),
                    ]
                }),
            ],
            sum.clone(),
        ),
    );
}

#[test]
fn keeps_a_texture_gradient() {
    let grad = var("grad", vec2(1.0, 1.0));
    check(
        "dead code keeps texture gradient",
        &block(
            vec![
                grad.clone(),
                if_then(
                    uv().y().greater_than(0.5),
                    vec![grad.assign(float(0.0).to(Type::Vec2))],
                ),
            ],
            texture_grad(&Texture::new(1, 1, None), uv(), grad.clone(), grad),
        ),
    );
}

#[test]
fn keeps_side_effects() {
    let (result, unused) = (var("result", int(0)), var("unused", int(0)));
    let source = {
        let result = result.clone();
        inline_fn(0, Type::I32, move |_| {
            block(vec![result.add_assign(int(2))], int(1))
        })
    };
    check(
        "dead code keeps assignment with side effects",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                unused.assign(call(&source, vec![])),
            ],
            result,
        ),
    );

    let (result, unused) = (var("result", int(0)), var("unused", int(0)));
    let condition = {
        let result = result.clone();
        inline_fn(0, Type::Bool, move |_| {
            block(vec![result.add_assign(int(4))], boolean(true))
        })
    };
    check(
        "dead code keeps condition with side effects",
        &block(
            vec![
                result.clone(),
                unused.clone(),
                if_then(call(&condition, vec![]), vec![unused.assign(int(3))]),
            ],
            result,
        ),
    );
}

// ---------------------------------------------------------------------------
// calls whose value is not used
// ---------------------------------------------------------------------------

/// `const res = uv().x.toVar( 'res' )` and an inline `Fn()` that adds 1 to it.
fn increment() -> (NodeRef, NodeRef) {
    let res = var("res", uv().x());
    let def = {
        let res = res.clone();
        inline_fn(0, Type::Void, move |_| res.add_assign(1.0))
    };
    (res, call(&def, vec![]))
}

#[test]
fn generates_inline_calls_as_statements() {
    let (res, call_increment) = increment();
    check(
        "inline call without return value",
        &block(vec![res.clone(), call_increment], res),
    );

    let (res, call_increment) = increment();
    check(
        "inline call in loop",
        &block(
            vec![res.clone(), loop_n("i", int(3), |_| vec![call_increment])],
            res,
        ),
    );

    let (res, call_increment) = increment();
    check(
        "inline call in conditional",
        &block(
            vec![
                res.clone(),
                if_then(res.greater_than(0.5), vec![call_increment]),
            ],
            res,
        ),
    );

    let res = var("res", uv().x());
    let double = {
        let res = res.clone();
        inline_fn(0, Type::F32, move |_| {
            block(vec![res.add_assign(1.0)], res.mul(2.0))
        })
    };
    check(
        "inline call with unread return value",
        &block(vec![res.clone(), call(&double, vec![])], res),
    );
}

#[test]
fn removes_inline_calls_without_effect() {
    let res = var("res", uv().x());
    let double = {
        let res = res.clone();
        inline_fn(0, Type::F32, move |_| res.mul(2.0))
    };
    check(
        "dead code removes inline call of pure function",
        &block(vec![res.clone(), call(&double, vec![])], res),
    );

    let res = var("res", uv().x());
    let unread = var("unread", float(0.0));
    let write = {
        let unread = unread.clone();
        inline_fn(0, Type::Void, move |_| unread.assign(3.0))
    };
    check(
        "dead code removes inline call that assigns unread variable",
        &block(vec![res.clone(), unread, call(&write, vec![])], res),
    );
}

/// `storage( new StorageBufferAttribute( new Float32Array( 4 ), 1 ), 'float' )`,
/// its first element.
fn first_value() -> NodeRef {
    storage_f32(&[0.0; 4], Type::F32).element(uint(0))
}

#[test]
fn generates_layout_calls_as_statements() {
    let write = {
        let first = first_value();
        shader_fn(None, vec![("value", Type::F32)], Type::Void, move |args| {
            first.assign(args[0].clone())
        })
    };
    check(
        "layout call without return value",
        &block(vec![call(&write, vec![uv().x()])], float(1.0)),
    );

    let accumulate = {
        let first = first_value();
        shader_fn(None, vec![("value", Type::F32)], Type::Void, move |args| {
            first.add_assign(args[0].clone())
        })
    };
    check(
        "layout call without return value in loop",
        &block(
            vec![loop_n("i", int(2), |i| {
                vec![call(&accumulate, vec![i.to(Type::F32)])]
            })],
            float(1.0),
        ),
    );

    let write = {
        let first = first_value();
        shader_fn(None, vec![], Type::F32, move |_| {
            block(vec![first.assign(1.0)], float(0.0))
        })
    };
    check(
        "layout call with unread return value",
        &block(vec![call(&write, vec![])], float(1.0)),
    );
}

#[test]
fn removes_layout_calls_of_pure_functions() {
    let square = || {
        shader_fn(None, vec![("value", Type::F32)], Type::F32, |args| {
            args[0].mul(args[0].clone())
        })
    };
    check(
        "dead code removes layout call of pure function",
        &block(vec![call(&square(), vec![uv().x()])], float(1.0)),
    );

    let unread = var("unread", float(0.0));
    check(
        "dead code removes layout call of pure function assigned to unread variable",
        &block(
            vec![
                unread.clone(),
                unread.assign(call(&square(), vec![uv().x()])),
            ],
            float(1.0),
        ),
    );
}

#[test]
fn generates_native_calls_as_statements() {
    let increment = || {
        wgsl_fn(
            "fn increment( value : ptr<function, f32> ) -> void { *value = *value + 1.0; }",
            vec![],
        )
    };
    let twice = || {
        wgsl_fn(
            "fn twice( value : f32 ) -> f32 { return value * 2.0; }",
            vec![],
        )
    };

    let res = var("res", uv().x());
    check(
        "native call without return value",
        &block(
            vec![
                res.clone(),
                call_wgsl(&increment(), vec![("value", res.clone())]),
            ],
            res,
        ),
    );

    let res = var("res", uv().x());
    let def = increment();
    check(
        "native call without return value in loop",
        &block(
            vec![
                res.clone(),
                loop_n("i", int(2), |_| {
                    vec![call_wgsl(&def, vec![("value", res.clone())])]
                }),
            ],
            res,
        ),
    );

    let res = var("res", uv().x());
    check(
        "native call with unread return value",
        &block(
            vec![
                res.clone(),
                call_wgsl(&twice(), vec![("value", res.clone())]),
            ],
            res,
        ),
    );

    let res = var("res", uv().x());
    let value = var("value", float(0.0));
    check(
        "native call assigned",
        &block(
            vec![
                res.clone(),
                value.clone(),
                value.assign(call_wgsl(&twice(), vec![("value", res)])),
            ],
            value,
        ),
    );
}

// ---------------------------------------------------------------------------
// variables used outside the block they were created in
// ---------------------------------------------------------------------------

/// `uniform( value )`.
fn knob(value: f64) -> NodeRef {
    uniform_value(Type::F32, vec![value])
}

/// `select( uv().x.greaterThan( 0.5 ), float( 2 ), float( 3 ) ).toVar( 'externalValue' )`
fn external_value() -> NodeRef {
    var(
        "externalValue",
        uv().x().greater_than(0.5).select(float(2.0), float(3.0)),
    )
}

#[test]
fn assigns_an_external_variable_before_a_loop() {
    let value = var("externalValue", float(2.0).add(3.0));
    let sum = to_assignable(float(0.0));
    let add = |count| loop_n("i", int(count), |_| vec![sum.add_assign(value.clone())]);
    check(
        "external variable in loop",
        &block(vec![add(0), add(2)], sum.add(value.clone())),
    );
}

#[test]
fn assigns_an_external_variable_in_the_branch_that_uses_it() {
    let value = external_value();
    let result = var("result", float(0.0));
    check(
        "external variable in branch",
        &block(
            vec![
                result.clone(),
                result.assign(knob(1.0).greater_than(0.5).select(value, float(0.0))),
            ],
            result,
        ),
    );

    let value = external_value();
    let result = var("result", float(0.0));
    check(
        "external variable in nested branches",
        &block(
            vec![
                result.clone(),
                if_then(
                    knob(1.0).greater_than(0.5),
                    vec![
                        result.assign(value.clone()),
                        if_then(knob(2.0).greater_than(0.5), vec![result.add_assign(value)]),
                    ],
                ),
            ],
            result,
        ),
    );
}

#[test]
fn shares_an_external_variable_between_branches_of_one_condition() {
    let value = external_value();
    let condition = knob(1.0).greater_than(0.5);
    let first = var("first", float(0.0));
    let second = var("second", float(0.0));
    check(
        "external variable in branches",
        &block(
            vec![
                first.clone(),
                first.assign(condition.select(value.clone(), float(0.0))),
                second.clone(),
                second.assign(condition.select(value.mul(2.0), float(0.0))),
            ],
            first.add(second),
        ),
    );

    let march = |scale: f64| {
        let sum = to_var(None, float(0.0));
        block(
            vec![
                sum.clone(),
                loop_n("i", int(4), |i| {
                    vec![sum.add_assign(float(scale).mul(i.to(Type::F32)))]
                }),
            ],
            sum.to(Type::Vec4),
        )
    };
    let room = var(
        "room",
        uv().x().greater_than(0.5).select(march(1.0), march(2.0)),
    );
    let is_glazing = knob(1.0).greater_than(0.5);
    let color = is_glazing.select(room.xyz(), vec3(0.0, 0.0, 0.0));
    let emission = is_glazing.select(room.xyz().mul(room.w()), vec3(0.0, 0.0, 0.0));
    let diffuse = var("diffuse", vec3(1.0, 1.0, 1.0));
    let emissive = var("emissive", vec3(0.0, 0.0, 0.0));
    check(
        "external variable in branches of the same condition",
        &block(
            vec![
                diffuse.clone(),
                diffuse.assign(color),
                emissive.clone(),
                emissive.assign(emission),
            ],
            diffuse.add(emissive),
        ),
    );
}

// ---------------------------------------------------------------------------
// variables a function shares with its caller
// ---------------------------------------------------------------------------

/// `Fn( () => …, { return: ty } )`.
fn layout(ty: Type, body: impl Fn() -> NodeRef + 'static) -> NodeRef {
    call(&shader_fn(None, vec![], ty, move |_| body()), vec![])
}

/// Calls of one function that adds `amount` to `value` and returns it.
fn add_to(value: &NodeRef, amount: impl Into<NodeRef>) -> impl Fn() -> NodeRef {
    let (value, amount) = (value.clone(), amount.into());
    let def = shader_fn(None, vec![], value.ty(), move |_| {
        block(vec![value.add_assign(amount.clone())], value.clone())
    });
    move || call(&def, vec![])
}

#[test]
fn shares_a_variable_with_a_function() {
    let value = var("value", float(0.0));
    let set = {
        let value = value.clone();
        layout(Type::F32, move || {
            block(vec![value.assign(4.0)], float(0.0))
        })
    };
    check(
        "global variable assigned in layout",
        &block(vec![value.clone()], set.add(value)),
    );

    let value = var("value", float(3.0));
    let add = {
        let value = value.clone();
        shader_fn(None, vec![("amount", Type::F32)], Type::F32, move |args| {
            block(vec![value.add_assign(args[0].clone())], value.clone())
        })
    };
    let result = var("result", call(&add, vec![float(5.0)]));
    check(
        "global variable created outside of function",
        &block(vec![result.clone()], result.add(value)),
    );

    let value = var("value", float(3.0));
    check(
        "global variable without stack",
        &add_to(&value, 1.0)().add(value),
    );

    let counter = var("counter", uint(0));
    let next = add_to(&counter, uint(1));
    check(
        "global variable keeps state between calls",
        &block(vec![counter], next().add(next()).add(next()).to(Type::F32)),
    );

    let value = var("value", float(1.0));
    let double = var("double", value.mul(2.0));
    let result = var("result", add_to(&value, 10.0)());
    check(
        "global variable read before call",
        &block(
            vec![value.clone(), double.clone(), result.clone()],
            double.add(result).add(value),
        ),
    );

    let state = to_var(None, float(7.0));
    let read = {
        let state = state.clone();
        layout(Type::F32, move || {
            let local = to_var(None, float(2.0));
            block(vec![local.clone()], state.add(local))
        })
    };
    check("global variable unnamed", &block(vec![state], read));

    let value = var("value", uv().x());
    let read = {
        let value = value.clone();
        layout(Type::F32, move || value.mul(2.0).isolate())
    };
    check(
        "global variable in isolate",
        &block(vec![value.clone()], read.add(value.isolate())),
    );
}

#[test]
fn shares_a_variable_with_nested_functions() {
    let counter = var("counter", uint(0));
    let next = add_to(&counter, uint(1));
    let pair = shader_fn(None, vec![], Type::U32, move |_| next().add(next()));
    check(
        "global variable in nested layouts",
        &block(
            vec![counter],
            call(&pair, vec![]).add(call(&pair, vec![])).to(Type::F32),
        ),
    );

    let step = var("step", uv().x());
    let sum_steps = {
        let step = step.clone();
        layout(Type::F32, move || {
            let total = var("total", float(0.0));
            block(
                vec![
                    total.clone(),
                    loop_n("i", int(3), |_| vec![total.add_assign(step.clone())]),
                ],
                total,
            )
        })
    };
    check(
        "global variable in loop of layout",
        &block(vec![step], sum_steps),
    );

    let outer = shader_fn(None, vec![], Type::F32, |_| {
        let value = var("value", float(5.0));
        block(vec![value.clone()], add_to(&value, 1.0)())
    });
    check(
        "global variable declared in layout",
        &call(&outer, vec![]).add(call(&outer, vec![])),
    );
}

#[test]
fn declares_a_private_variable() {
    let private = |name, value| to_private_var(name, value);

    let state = private(Some("state"), float(1.0));
    check(
        "private variable",
        &block(vec![state.clone(), state.add_assign(uv().x())], state),
    );

    let outer = shader_fn(None, vec![], Type::F32, |_| {
        let value = to_private_var(Some("value"), float(5.0));
        let read = {
            let value = value.clone();
            layout(Type::F32, move || value.clone())
        };
        block(vec![value], read)
    });
    check(
        "private variable declared in layout",
        &call(&outer, vec![]).add(call(&outer, vec![])),
    );

    let sum = private(Some("sum"), float(0.0));
    check(
        "private variable in loop",
        &block(
            vec![
                sum.clone(),
                loop_n("i", int(4), |i| vec![sum.add_assign(i.to(Type::F32))]),
            ],
            sum.clone(),
        ),
    );

    let value = private(Some("value"), float(0.0));
    let write = {
        let value = value.clone();
        layout(Type::Void, move || value.assign(2.0))
    };
    let read = {
        let value = value.clone();
        layout(Type::F32, move || value.mul(3.0))
    };
    check(
        "private variable shared by layouts",
        &block(vec![value, write], read),
    );

    let value = private(None, float(1.0));
    let read = {
        let value = value.clone();
        layout(Type::F32, move || value.clone())
    };
    check(
        "private variable unnamed",
        &block(vec![value.clone()], read.add(value)),
    );
}

#[test]
fn calls_functions_for_the_variables_they_assign() {
    let value = var("value", float(1.0));
    let set = {
        let value = value.clone();
        shader_fn(
            None,
            vec![("newValue", Type::F32)],
            Type::Void,
            move |args| value.assign(args[0].clone()),
        )
    };
    let get = {
        let value = value.clone();
        shader_fn(None, vec![], Type::F32, move |_| value.clone())
    };
    let before = var("before", call(&get, vec![]));
    check(
        "layout without return value",
        &block(
            vec![value, before.clone(), call(&set, vec![float(7.0)])],
            before.add(call(&get, vec![])),
        ),
    );

    let total = var("total", float(0.0));
    let accumulate = {
        let total = total.clone();
        shader_fn(None, vec![("value", Type::F32)], Type::Void, move |args| {
            total.add_assign(args[0].clone())
        })
    };
    check(
        "layout without return value in loop",
        &block(
            vec![
                total.clone(),
                loop_n("i", int(4), |i| {
                    vec![call(&accumulate, vec![i.to(Type::F32).add(1.0)])]
                }),
            ],
            total,
        ),
    );

    let state = var("randomState", uint(12345));
    let random = {
        let state = state.clone();
        shader_fn(None, vec![], Type::F32, move |_| {
            block(
                vec![state.assign(state.mul(uint(1664525)).add(uint(1013904223)))],
                state.shift_right(uint(24)).to(Type::F32).div(255.0),
            )
        })
    };
    let a = var("a", call(&random, vec![]));
    let b = var("b", call(&random, vec![]));
    check(
        "layout random state",
        &block(vec![state, a.clone(), b.clone()], vec2_join(vec![a, b])),
    );
}

/// `canonical()` reads every stage var as `var`; what a function shares has to
/// be in module scope even in a kernel with a barrier, whose other vars are
/// `main`'s own.
#[test]
fn keeps_a_shared_variable_in_module_scope() {
    let own = var("own", float(1.0));
    let shared = var("shared", float(3.0));
    let result = add_to(&shared, 1.0)();
    let kernel = ComputeFlow::kernel(vec![
        own.clone(),
        workgroup_barrier(),
        first_value().assign(result.add(own)),
    ]);
    let wgsl = NodeBuilder::new().build_compute(&kernel).wgsl;
    let main = wgsl.find("fn main").expect("an entry point");
    let at = |text: &str| wgsl.find(text).unwrap_or_else(|| panic!("{text}\n{wgsl}"));
    assert!(at("var<private> shared : f32;") < main);
    assert!(at("var own : f32;") > main);
    assert!(at("shared = 3.0;") > main);
}
