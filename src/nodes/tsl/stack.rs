//! `StackNode.js` and the current-stack half of `TSLCore.js`: `stack()`,
//! `Stack` / `.toStack()`, `If` / `ElseIf` / `Else` and `Switch` / `Case` /
//! `Default`; and the pieces of a `Fn()` signature a caller can hold on their
//! own, `parameter()` and `overloadingFn()`.
//!
//! The rest of the port writes a body as a `Vec<NodeRef>` of statements. A
//! [`StackNode`] is that list with three's builder methods, and
//! [`stack_body`] collects one from a closure whose nodes are added with
//! [`to_stack`].

use std::cell::RefCell;
use std::rc::Rc;

use super::{block, call, expression, if_else};
use crate::nodes::node::{FnDef, Node, NodeRef, Type};

thread_local! {
    /// `TSLCore.js`' `currentStack`: the bodies being collected, innermost
    /// last. Empty outside [`stack_body`].
    static CURRENT: RefCell<Vec<Vec<NodeRef>>> = const { RefCell::new(Vec::new()) };
}

/// Drops the body [`stack_body`] opened if its closure panics.
struct OpenBody {
    depth: usize,
}

impl Drop for OpenBody {
    fn drop(&mut self) {
        CURRENT.with(|stacks| stacks.borrow_mut().truncate(self.depth));
    }
}

/// The statements `body` adds with [`to_stack`], and what it returns: a
/// `Fn()` or `If()` callback run with a `currentStack` of its own.
pub fn stack_body<R>(body: impl FnOnce() -> R) -> (Vec<NodeRef>, R) {
    let depth = CURRENT.with(|stacks| {
        let mut stacks = stacks.borrow_mut();
        stacks.push(Vec::new());
        stacks.len() - 1
    });
    let _open = OpenBody { depth };
    let result = body();
    let statements = CURRENT.with(|stacks| std::mem::take(&mut stacks.borrow_mut()[depth]));
    (statements, result)
}

/// `Stack( node )` / `node.toStack()`: adds `node` as a statement to the body
/// [`stack_body`] is collecting, if there is one, and returns it.
///
/// Three calls it from `assign()`, `toVar()` and the other statement makers.
/// The port's return the node for the caller to place, so it is called by
/// name — except by the `on_*` events, which a caller has no other use for.
pub fn to_stack(node: impl Into<NodeRef>) -> NodeRef {
    let node = node.into();
    CURRENT.with(|stacks| {
        if let Some(statements) = stacks.borrow_mut().last_mut() {
            statements.push(node.clone());
        }
    });
    node
}

impl NodeRef {
    /// `node.toStack()` — see [`to_stack`].
    pub fn to_stack(&self) -> NodeRef {
        to_stack(self)
    }
}

/// One `If` … `ElseIf` … `Else` chain.
#[derive(Clone, Debug, Default)]
struct Conditional {
    arms: Vec<(NodeRef, Vec<NodeRef>)>,
    otherwise: Vec<NodeRef>,
}

impl Conditional {
    /// `ConditionalNode`s hung off each other's `elseNode`.
    fn build(self) -> Option<NodeRef> {
        let mut arms = self.arms.into_iter().rev();
        let (cond, body) = arms.next()?;
        let last = if_else(cond, body, self.otherwise);
        Some(arms.fold(last, |rest, (cond, body)| if_else(cond, body, vec![rest])))
    }
}

/// A statement of a [`StackNode`].
#[derive(Clone, Debug)]
enum Entry {
    Node(NodeRef),
    Conditional(Conditional),
}

/// `StackNode` — an ordered list of statements and the value they produce.
/// Converted into a [`NodeRef`] it is that value; with no
/// [`output`](Self::output) it is a statement.
///
/// **Divergence** (`docs/nodes.md` §36): three's `Switch()` keeps the stack's
/// last conditional, so the first `Case` after an earlier `If` or `Switch`
/// becomes *its* `else`, over whatever `Else` or `Default` it had. Here each
/// `switch` starts a conditional of its own.
#[derive(Clone, Debug, Default)]
pub struct StackNode {
    entries: Vec<Entry>,
    expression: Option<NodeRef>,
    output: Option<NodeRef>,
    /// Whether the last entry is a conditional a `case` may extend.
    open: bool,
}

/// `stack()` — see [`StackNode`].
pub fn stack() -> StackNode {
    StackNode::default()
}

impl StackNode {
    fn push_conditional(&mut self, cond: NodeRef, body: Vec<NodeRef>) {
        self.entries.push(Entry::Conditional(Conditional {
            arms: vec![(cond, body)],
            otherwise: Vec::new(),
        }));
        self.open = true;
    }

    /// `_currentCond`: the conditional `ElseIf`, `Else` and `Case` extend.
    fn conditional(&mut self, method: &str) -> &mut Conditional {
        self.entries
            .iter_mut()
            .rev()
            .find_map(|entry| match entry {
                Entry::Conditional(conditional) => Some(conditional),
                Entry::Node(_) => None,
            })
            .unwrap_or_else(|| panic!("three-rs: StackNode::{method}() needs an if_() or case()"))
    }

    /// `stack.addToStack( node )`.
    pub fn add_to_stack(mut self, node: impl Into<NodeRef>) -> Self {
        self.entries.push(Entry::Node(node.into()));
        self
    }

    /// `stack.If( cond, () => { body } )`.
    pub fn if_(mut self, cond: impl Into<NodeRef>, body: Vec<NodeRef>) -> Self {
        self.push_conditional(cond.into(), body);
        self
    }

    /// `.ElseIf( cond, () => { body } )`: a nested `if` in the `else` of the
    /// conditional before it, which is the WGSL three writes.
    pub fn else_if(mut self, cond: impl Into<NodeRef>, body: Vec<NodeRef>) -> Self {
        self.conditional("else_if").arms.push((cond.into(), body));
        self
    }

    /// `.Else( () => { body } )`.
    pub fn else_(mut self, body: Vec<NodeRef>) -> Self {
        self.conditional("else_").otherwise = body;
        self
    }

    /// `stack.Switch( expression )`: what each [`case`](Self::case) after it
    /// compares with.
    pub fn switch(mut self, expression: impl Into<NodeRef>) -> Self {
        self.expression = Some(expression.into());
        self.open = false;
        self
    }

    /// `.Case( ...values, () => { body } )`: `body` when the switch's
    /// expression equals any of `values`. There is no fall-through.
    pub fn case<V: Into<NodeRef>>(
        mut self,
        values: impl IntoIterator<Item = V>,
        body: Vec<NodeRef>,
    ) -> Self {
        let expression = self
            .expression
            .clone()
            .expect("three-rs: StackNode::case() needs a switch()");
        let cond = values
            .into_iter()
            .map(|value| expression.equal(value))
            .reduce(|any, next| any.or(next))
            .expect("three-rs: StackNode::case() needs at least one value");
        if self.open {
            self.conditional("case").arms.push((cond, body));
        } else {
            self.push_conditional(cond, body);
        }
        self
    }

    /// `.Default( () => { body } )` — [`else_`](Self::else_).
    pub fn default_case(self, body: Vec<NodeRef>) -> Self {
        self.else_(body)
    }

    /// `stack.outputNode = node`.
    pub fn output(mut self, node: impl Into<NodeRef>) -> Self {
        self.output = Some(node.into());
        self
    }

    /// The statements, in order.
    pub fn into_statements(self) -> Vec<NodeRef> {
        self.entries
            .into_iter()
            .filter_map(|entry| match entry {
                Entry::Node(node) => Some(node),
                Entry::Conditional(conditional) => conditional.build(),
            })
            .collect()
    }
}

impl From<StackNode> for NodeRef {
    fn from(mut stack: StackNode) -> Self {
        let output = stack.output.take();
        block(
            stack.into_statements(),
            output.unwrap_or_else(|| expression("", Type::Void)),
        )
    }
}

/// `Switch( expression )` — `TSLCore.js`: a [`StackNode`] of one switch, to
/// follow with [`case`](StackNode::case) and [`default_case`](StackNode::default_case).
pub fn switch(expression: impl Into<NodeRef>) -> StackNode {
    stack().switch(expression)
}

/// `parameter( type, name )` — `ParameterNode.js`: a name already in scope,
/// such as a parameter of the `fn` being written or a named loop index.
pub fn parameter(ty: Type, name: &'static str) -> NodeRef {
    NodeRef::new(Node::Param { name, ty })
}

/// `overloadingFn( [ … ] )` — `FunctionOverloadingNode.js`: several
/// [`shader_fn`](super::shader_fn)s under one name, one of which each
/// [`call`](Self::call) picks by its arguments.
#[derive(Clone)]
pub struct OverloadedFn {
    functions: Vec<Rc<FnDef>>,
}

impl std::fmt::Debug for OverloadedFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.functions.iter().map(|def| (def.name, &def.params)))
            .finish()
    }
}

/// `overloadingFn( functions )` — see [`OverloadedFn`].
///
/// # Panics
///
/// If a function has no layout, as three throws.
pub fn overloading_fn(functions: Vec<Rc<FnDef>>) -> OverloadedFn {
    assert!(
        functions.iter().all(|def| def.layout),
        "three-rs: every function given to overloading_fn() must have a layout"
    );
    OverloadedFn { functions }
}

impl OverloadedFn {
    /// `getCandidateFn()`: of the functions taking as many parameters as
    /// there are arguments, the one most of whose types are the arguments'
    /// own; the first of equals. The rest of the arguments are converted.
    ///
    /// # Panics
    ///
    /// If no function takes that many parameters.
    pub fn call(&self, args: Vec<NodeRef>) -> NodeRef {
        let mut best: Option<(usize, &Rc<FnDef>)> = None;
        for def in self
            .functions
            .iter()
            .filter(|d| d.params.len() == args.len())
        {
            let score = def
                .params
                .iter()
                .zip(&args)
                .filter(|((_, ty), arg)| *ty == arg.ty())
                .count();
            if best.is_none_or(|(most, _)| score > most) {
                best = Some((score, def));
            }
        }
        let (_, def) = best.unwrap_or_else(|| {
            panic!(
                "three-rs: no function given to overloading_fn() takes {} parameters",
                args.len()
            )
        });
        call(def, args)
    }
}
