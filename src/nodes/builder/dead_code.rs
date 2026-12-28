//! Dead-code elimination: `NodeBuilder.isDeadNode()`, every node's
//! `isDeadCode()`, and the order `StackNode.build()` analyses statements in.
//!
//! Three asks each statement of a stack whether anything reads what it
//! produces: a var nobody reads, an assignment to one, an `If` whose two arms
//! are dead, a `Loop` whose body is. Whether a var is read is only known once
//! its readers were analysed, so a stack analyses its result first and then
//! its statements last to first, skipping the ones that are dead so far, until
//! a pass finds nothing new. What is dead at the end is not generated.
//!
//! The port has no implicit current stack: its statement lists are the ones
//! [`Node::Block`], [`Node::If`], [`Node::IfVar`], [`Node::Loop`] and the
//! flows hold. A var that is in none of them is generated where it is first
//! read, so it is dead simply by never being reached.
//!
//! Three phases, as three's `setup`, `analyze` and `generate`:
//! [`prepare`](NodeBuilder::prepare) expands every inline `Fn()` and
//! [`CustomNode`](super::CustomNode) in source order, so which isolate owns an
//! expansion does not depend on the order statements are analysed in;
//! [`analyze`](NodeBuilder::analyze) counts; generation asks
//! [`is_dead`](NodeBuilder::is_dead).

use super::*;

/// Where the walk stands relative to the loops around it, which decides
/// whether a dead statement may be skipped. `StackNode` skips when no loop is
/// open, or in the outermost loop's own body, where its passes repeat until
/// nothing new is found. A block nested deeper is analysed once, before a later
/// iteration's reads are known, so all of it counts.
#[derive(Clone, Copy, Default, PartialEq)]
enum LoopDepth {
    #[default]
    None,
    Body,
    Nested,
}

/// A statement skipped as dead, with what it takes to analyse it later: a read
/// found in another block or the other stage can revive it.
struct Pending {
    statement: NodeRef,
    stage: Stage,
    in_varying: bool,
    data_cache: usize,
    context: BuildContext,
    depth: LoopDepth,
}

/// One stage's instance of an `Fn()` with a layout: its body, built once so
/// that a caller can ask what it does before the `fn` is written, and the usage
/// counts of its own scope.
pub(super) struct FnBuild {
    pub(super) body: NodeRef,
    /// [`Origin::function`] of what the body creates.
    pub(super) function: usize,
    /// The variables the body uses, or a function it calls does, without
    /// declaring them.
    pub(super) captured: Rc<Vec<(NodeRef, Rc<VarDef>)>>,
    usage: HashMap<(usize, usize), u32>,
    pub(super) data_cache: usize,
    analyzed: bool,
}

/// What dead-code elimination knows about the build.
#[derive(Default)]
pub(super) struct DeadCode {
    /// `readUsageCount > 0` of a var, by node.
    reads: HashSet<usize>,
    /// The same of a `PropertyNode`, by name: every `property( 'x' )` is one
    /// variable.
    property_reads: HashSet<String>,
    /// `writeUsageCount > 0`.
    writes: HashSet<usize>,
    /// `builder.context.assign`: the walk is in an assignment's target.
    assigning: bool,
    depth: LoopDepth,
    /// The walk is below a varying, whose value the vertex stage computes.
    in_varying: bool,
    fn_depth: usize,
    /// Vars that are a statement of some list.
    pub(super) statement_vars: HashSet<usize>,
    prepared: HashSet<(usize, usize)>,
    /// `callsFunction`, memoised per node.
    impure: HashMap<usize, bool>,
    pending: Vec<Pending>,
    pub(super) fns: HashMap<(usize, usize), FnBuild>,
    /// The keys of `fns` in the order they were built.
    pub(super) fn_order: Vec<(usize, usize)>,
    /// `FunctionNode.isPure`, by the key of `fns`.
    pure_fns: HashMap<(usize, usize), bool>,
}

impl NodeBuilder {
    // -- setup -----------------------------------------------------------

    /// The setup stage: expand every node that builds others, in source order.
    #[inline(never)]
    pub(super) fn prepare(&mut self, node: &NodeRef) {
        let key = node.key();
        if self
            .data_owner(|b, id| b.dead_code.prepared.contains(&(id, key)))
            .is_some()
        {
            return;
        }
        self.dead_code.prepared.insert((self.data_cache, key));
        self.note_statements(node);
        match node.node() {
            Node::Isolate { node: inner } => {
                let outer = self.enter_isolate(node);
                self.prepare(inner);
                self.data_cache = outer;
            }
            Node::Context { node: inner, value } => {
                let _context = push_context_value(value);
                self.prepare(inner);
            }
            Node::Custom(custom) => {
                let custom = custom.clone();
                let output = self.output_of(node, |builder| custom.setup(builder));
                self.prepare(&output);
            }
            Node::Varying(v) | Node::InterpolatedVarying(v, _) => {
                let _main = Origin::enter(0);
                let outer = std::mem::replace(&mut self.dead_code.in_varying, true);
                self.prepare(&v.value);
                self.dead_code.in_varying = outer;
            }
            // The value belongs to the function that declares the variable.
            Node::Var(v) => {
                let _owner = Origin::enter(v.origin.function);
                self.prepare(&v.value);
            }
            _ => {
                if let Node::Call { def, .. } = node.node() {
                    if def.layout {
                        self.fn_build(def);
                    }
                }
                for child in self.children(node) {
                    self.prepare(&child);
                }
            }
        }
    }

    /// Record which vars `node`'s statement lists hold.
    fn note_statements(&mut self, node: &NodeRef) {
        match node.node() {
            Node::Block { statements, .. } => self.note_statement_list(statements),
            Node::Loop { body, .. } => self.note_statement_list(body),
            Node::If {
                body, else_body, ..
            } => {
                self.note_statement_list(body);
                self.note_statement_list(else_body);
            }
            Node::IfVar { pre, body, .. } => {
                self.note_statement_list(pre);
                self.note_statement_list(body);
            }
            _ => {}
        }
    }

    /// Record which vars a flow's or a block's `statements` hold.
    pub(super) fn note_statement_list(&mut self, statements: &[NodeRef]) {
        for stmt in statements {
            if is_declaration(stmt) {
                self.dead_code.statement_vars.insert(stmt.key());
            }
        }
    }

    /// The stage the walk's nodes are generated in.
    fn code_stage(&self) -> Stage {
        if self.dead_code.in_varying {
            Stage::Vertex
        } else {
            self.stage
        }
    }

    /// `FunctionNode.getNodeFunction()`'s body for this stage, built on first
    /// use: the map key.
    pub(super) fn fn_build(&mut self, def: &Rc<FnDef>) -> (usize, usize) {
        let stage = self.code_stage();
        let key = (stage.index(), Rc::as_ptr(def) as *const u8 as usize);
        if self.dead_code.fns.contains_key(&key) {
            return key;
        }
        let params: Vec<NodeRef> = def
            .params
            .iter()
            .map(|(n, t)| NodeRef::new(Node::Param { name: n, ty: *t }))
            .collect();
        let function = Origin::unique();
        let _origin = Origin::enter(function);
        let body = (def.body)(&params);
        self.dead_code.fns.insert(
            key,
            FnBuild {
                body: body.clone(),
                function,
                captured: Rc::default(),
                usage: HashMap::new(),
                data_cache: self.data_cache,
                analyzed: false,
            },
        );
        let outer_stage = std::mem::replace(&mut self.stage, stage);
        let in_varying = std::mem::replace(&mut self.dead_code.in_varying, false);
        self.prepare(&body);
        let captured = self.find_captured(&body);
        if let Some(build) = self.dead_code.fns.get_mut(&key) {
            build.captured = Rc::new(captured);
        }
        self.dead_code.fn_order.push(key);
        self.stage = outer_stage;
        self.dead_code.in_varying = in_varying;
        key
    }

    /// Analyse a layout `fn`'s body in its own scope, at the first call the
    /// analysis reaches: what the body reads outside it (a property) has to be
    /// known before the caller's statements are judged.
    fn analyze_fn(&mut self, def: &Rc<FnDef>) -> (usize, usize) {
        let key = self.fn_build(def);
        let stage = self.code_stage();
        let build = self
            .dead_code
            .fns
            .get_mut(&key)
            .expect("three-rs: fn_build() has just stored this entry");
        if build.analyzed {
            return key;
        }
        build.analyzed = true;
        let (body, cache) = (build.body.clone(), build.data_cache);
        let _origin = Origin::enter(build.function);

        let usage = std::mem::take(&mut self.usage);
        let pending = std::mem::take(&mut self.dead_code.pending);
        let outer_stage = std::mem::replace(&mut self.stage, stage);
        let outer_cache = std::mem::replace(&mut self.data_cache, cache);
        let in_varying = std::mem::replace(&mut self.dead_code.in_varying, false);
        let assigning = std::mem::replace(&mut self.dead_code.assigning, false);
        let depth = std::mem::take(&mut self.dead_code.depth);
        self.dead_code.fn_depth += 1;

        self.analyze(&body);
        self.analyze_pending();

        self.dead_code.fn_depth -= 1;
        self.dead_code.depth = depth;
        self.dead_code.assigning = assigning;
        self.dead_code.in_varying = in_varying;
        self.data_cache = outer_cache;
        self.stage = outer_stage;
        self.dead_code.pending = pending;
        let body_usage = std::mem::replace(&mut self.usage, usage);
        if let Some(build) = self.dead_code.fns.get_mut(&key) {
            build.usage = body_usage;
        }
        key
    }

    /// Run `write` over a layout `fn`'s body with the body's usage counts and
    /// data cache in force.
    pub(super) fn with_fn_body<R>(
        &mut self,
        def: &Rc<FnDef>,
        write: impl FnOnce(&mut Self, &NodeRef) -> R,
    ) -> R {
        let key = self.analyze_fn(def);
        let build = self
            .dead_code
            .fns
            .get_mut(&key)
            .expect("three-rs: analyze_fn() has just filled this entry");
        let (body, cache) = (build.body.clone(), build.data_cache);
        let _origin = Origin::enter(build.function);
        let body_usage = std::mem::take(&mut build.usage);
        let usage = std::mem::replace(&mut self.usage, body_usage);
        let outer_cache = std::mem::replace(&mut self.data_cache, cache);
        let result = write(self, &body);
        self.data_cache = outer_cache;
        let body_usage = std::mem::replace(&mut self.usage, usage);
        if let Some(build) = self.dead_code.fns.get_mut(&key) {
            build.usage = body_usage;
        }
        result
    }

    // -- analyze ---------------------------------------------------------

    /// `Node.increaseUsage()`'s read and write halves, at every reach.
    pub(super) fn note_usage(&mut self, node: &NodeRef) {
        let assigning = self.dead_code.assigning;
        match node.node() {
            Node::Property { name, .. } if !assigning => {
                if !self.dead_code.property_reads.contains(*name) {
                    self.dead_code.property_reads.insert(name.to_string());
                }
            }
            _ if is_declaration(node) => {
                let set = if assigning {
                    &mut self.dead_code.writes
                } else {
                    &mut self.dead_code.reads
                };
                set.insert(node.key());
            }
            _ => {}
        }
    }

    /// A node reached again: its children are not walked a second time, so a
    /// read through `v.x` that was first reached as an assignment's target (or
    /// the other way round) is recorded on the variable here.
    pub(super) fn note_usage_through(&mut self, node: &NodeRef) {
        let mut node = node.clone();
        while let Some(inner) = self.scope_step(&node) {
            node = inner;
            self.note_usage(&node);
        }
    }

    /// The children of `node`, walked in the order and under the flags
    /// `StackNode`, `AssignNode`, `ConditionalNode`, `LoopNode` and
    /// `VaryingNode` build theirs in the analyze stage. `false`: `node` is
    /// none of those.
    #[inline(never)]
    pub(super) fn analyze_scoped(&mut self, node: &NodeRef) -> bool {
        match node.node() {
            Node::Assign { target, value } => {
                let outer = self.dead_code.assigning;
                self.analyze(value);
                self.dead_code.assigning = true;
                self.analyze(target);
                self.dead_code.assigning = outer;
            }
            // The target's index is a value the assignment reads.
            Node::Element { node, index, .. } => {
                self.analyze(node);
                self.analyze_read(index);
            }
            Node::Block { statements, result } => {
                self.analyze(result);
                self.analyze_statements(statements);
            }
            Node::IfVar {
                pre,
                result,
                cond,
                body,
            } => {
                self.analyze(result);
                self.analyze_nested(body);
                self.analyze_read(cond);
                self.analyze_statements(pre);
            }
            Node::If {
                cond,
                body,
                else_body,
            } => {
                self.analyze_read(cond);
                self.analyze_nested(body);
                self.analyze_nested(else_body);
            }
            Node::Loop {
                start,
                count,
                update,
                body,
                ..
            } => {
                let outer = self.dead_code.depth;
                self.dead_code.depth = match outer {
                    LoopDepth::None => LoopDepth::Body,
                    _ => LoopDepth::Nested,
                };
                self.analyze_statements(body);
                self.dead_code.depth = outer;
                for bound in start
                    .iter()
                    .chain(std::iter::once(count))
                    .chain(update.iter().filter_map(LoopUpdate::node))
                {
                    self.analyze_read(bound);
                }
            }
            Node::Varying(v) | Node::InterpolatedVarying(v, _) => {
                // Another stage's flow: no loop of this one is around it.
                let _main = Origin::enter(0);
                let depth = std::mem::take(&mut self.dead_code.depth);
                let in_varying = std::mem::replace(&mut self.dead_code.in_varying, true);
                self.analyze_read(&v.value);
                self.dead_code.in_varying = in_varying;
                self.dead_code.depth = depth;
            }
            // A function refers to it, its caller computes the value.
            Node::Var(v) if v.is_global() => {}
            Node::Var(v) | Node::Let(v) | Node::Assignable(v) => self.analyze_read(&v.value),
            Node::Call { def, args } if def.layout => {
                let key = self.analyze_fn(def);
                let captured = self.dead_code.fns[&key].captured.clone();
                for (node, v) in captured.iter() {
                    if !v.is_global() && !self.is_unread(node) {
                        self.analyze_read(node);
                    }
                }
                for arg in args {
                    self.analyze_read(arg);
                }
            }
            _ => return false,
        }
        true
    }

    fn analyze_read(&mut self, node: &NodeRef) {
        let outer = std::mem::replace(&mut self.dead_code.assigning, false);
        self.analyze(node);
        self.dead_code.assigning = outer;
    }

    /// An arm of a conditional: a block of its own, so inside a loop it is
    /// deeper than the loop's body.
    fn analyze_nested(&mut self, statements: &[NodeRef]) {
        let outer = self.dead_code.depth;
        if outer != LoopDepth::None {
            self.dead_code.depth = LoopDepth::Nested;
        }
        self.analyze_statements(statements);
        self.dead_code.depth = outer;
    }

    /// `StackNode.build()` in the analyze stage: last statement first, dead
    /// ones left out, until a pass revives none.
    pub(super) fn analyze_statements(&mut self, statements: &[NodeRef]) {
        let outer_assigning = std::mem::replace(&mut self.dead_code.assigning, false);
        let outer_depth = self.dead_code.depth;
        let skips = outer_depth != LoopDepth::Nested;
        let mut rest: Vec<&NodeRef> = statements.iter().rev().collect();
        loop {
            let before = rest.len();
            let mut dead = Vec::new();
            for stmt in rest {
                if skips && self.is_dead(stmt) {
                    dead.push(stmt);
                    continue;
                }
                // A block inside a statement of a loop's body is nested.
                self.dead_code.depth = match (outer_depth, stmt.node()) {
                    (LoopDepth::None, _) => LoopDepth::None,
                    _ => LoopDepth::Nested,
                };
                self.analyze(stmt);
                self.dead_code.depth = outer_depth;
            }
            rest = dead;
            if rest.is_empty() || rest.len() == before {
                break;
            }
        }
        for stmt in rest {
            self.dead_code.pending.push(Pending {
                statement: stmt.clone(),
                stage: self.stage,
                in_varying: self.dead_code.in_varying,
                data_cache: self.data_cache,
                context: current_context(BuildContext::clone),
                depth: outer_depth,
            });
        }
        self.dead_code.assigning = outer_assigning;
    }

    /// Analyse the skipped statements that something analysed since has
    /// revived — a read in the other stage, or in an enclosing block.
    pub(super) fn analyze_pending(&mut self) {
        loop {
            let pending = std::mem::take(&mut self.dead_code.pending);
            let mut revived = false;
            for entry in pending {
                if self.is_dead(&entry.statement) {
                    self.dead_code.pending.push(entry);
                    continue;
                }
                revived = true;
                let _context = push_context(|cx| *cx = entry.context.clone());
                let stage = std::mem::replace(&mut self.stage, entry.stage);
                let cache = std::mem::replace(&mut self.data_cache, entry.data_cache);
                let varying = std::mem::replace(&mut self.dead_code.in_varying, entry.in_varying);
                let depth = std::mem::replace(
                    &mut self.dead_code.depth,
                    match entry.depth {
                        LoopDepth::None => LoopDepth::None,
                        _ => LoopDepth::Nested,
                    },
                );
                self.analyze(&entry.statement);
                self.dead_code.depth = depth;
                self.dead_code.in_varying = varying;
                self.data_cache = cache;
                self.stage = stage;
            }
            if !revived {
                break;
            }
        }
    }

    // -- isDeadCode ------------------------------------------------------

    /// One step of `AssignNode.getScope()`: what `node` is a part of.
    fn scope_step(&mut self, node: &NodeRef) -> Option<NodeRef> {
        match node.node() {
            Node::Swizzle { node, .. }
            | Node::Element { node, .. }
            | Node::Context { node, .. }
            | Node::Isolate { node }
            | Node::Debug { node, .. } => Some(node.clone()),
            Node::StructGet { value, .. } => Some(value.clone()),
            Node::Block { result, .. } | Node::IfVar { result, .. } => Some(result.clone()),
            Node::Call { def, args } if !def.layout => Some(self.call_body(node, def, args)),
            _ => None,
        }
    }

    /// `AssignNode.getScope( node )`: the variable an assignment writes.
    fn scope_of(&mut self, node: &NodeRef) -> NodeRef {
        let mut node = node.clone();
        while let Some(inner) = self.scope_step(&node) {
            node = inner;
        }
        node
    }

    /// `VarNode.isDeadCode()` / `PropertyNode.isDeadCode()`: never read.
    pub(super) fn is_unread(&self, node: &NodeRef) -> bool {
        match node.node() {
            // A property is module-scope: what a `fn` leaves in one is read
            // by code the `fn`'s own analysis does not see.
            Node::Property { name, .. } => {
                self.dead_code.fn_depth == 0
                    && self.fn_scopes.is_empty()
                    && !self.dead_code.property_reads.contains(*name)
            }
            // It can be read after the function that is being built.
            Node::Var(v) if v.is_global() => false,
            Node::Var(v) | Node::Let(v) | Node::Assignable(v) => {
                !self.dead_code.reads.contains(&node.key())
                    && v.name
                        .as_deref()
                        .is_none_or(|n| !self.dead_code.property_reads.contains(n))
            }
            Node::ArrayVar { .. } => !self.dead_code.reads.contains(&node.key()),
            _ => false,
        }
    }

    /// `data.assign`.
    pub(super) fn is_assigned(&self, node: &NodeRef) -> bool {
        self.dead_code.writes.contains(&node.key())
    }

    pub(super) fn all_dead(&mut self, statements: &[NodeRef]) -> bool {
        statements.iter().all(|stmt| self.is_dead(stmt))
    }

    /// `NodeBuilder.isDeadNode()`: whether the statement `node` can be left
    /// out. It is not enough that nothing reads what it stores: a statement
    /// that calls an inline `Fn()` with effects of its own stays
    /// (`properties.callsFunction`).
    pub(super) fn is_dead(&mut self, node: &NodeRef) -> bool {
        match node.node() {
            Node::Var(v) | Node::Let(v) | Node::Assignable(v) => {
                self.is_unread(node) && !self.calls_impure(&v.value)
            }
            Node::Property { .. } | Node::ArrayVar { .. } => self.is_unread(node),
            Node::Assign { target, value } => {
                let scope = self.scope_of(target);
                self.is_unread(&scope) && !self.calls_impure(value) && !self.calls_impure(target)
            }
            Node::If {
                cond,
                body,
                else_body,
            } => self.all_dead(body) && self.all_dead(else_body) && !self.calls_impure(cond),
            Node::Loop {
                start,
                count,
                update,
                body,
                ..
            } => {
                self.all_dead(body)
                    && !start
                        .iter()
                        .chain(std::iter::once(count))
                        .chain(update.iter().filter_map(LoopUpdate::node))
                        .any(|bound| self.calls_impure(bound))
            }
            // `ShaderCallNodeInternal.isDeadCode()` is its output stack's.
            Node::Block { statements, result } => {
                self.all_dead(statements) && self.is_dead_result(result)
            }
            Node::IfVar {
                pre,
                result,
                cond,
                body,
            } => {
                self.is_unread(result)
                    && self.all_dead(pre)
                    && self.all_dead(body)
                    && !self.calls_impure(cond)
            }
            Node::Call { def, args } if !def.layout => {
                let body = self.call_body(node, def, args);
                self.is_dead_result(&body)
            }
            // A call nothing else reads, of a function that changes nothing.
            // What a `wgslFn` does is not analysed, so its call stays.
            Node::Call { def, .. } => self.is_pure_fn(def),
            Node::Context { node, .. } => self.is_dead(node),
            _ => false,
        }
    }

    /// `FunctionNode.isPure` of an `Fn()` with a layout: its body's.
    fn is_pure_fn(&mut self, def: &Rc<FnDef>) -> bool {
        let key = self.fn_build(def);
        if let Some(pure) = self.dead_code.pure_fns.get(&key) {
            return *pure;
        }
        let build = &self.dead_code.fns[&key];
        let (body, cache) = (build.body.clone(), build.data_cache);
        let _origin = Origin::enter(build.function);
        let outer_cache = std::mem::replace(&mut self.data_cache, cache);
        let pure = !self.is_impure_call(&body) && !self.calls_impure(&body);
        self.data_cache = outer_cache;
        self.dead_code.pure_fns.insert(key, pure);
        pure
    }

    /// Whether `node`, what a function returns, is itself the call of a
    /// function that is not pure: `StackNode`'s `callsFunction( outputNode )`.
    fn is_impure_call(&mut self, node: &NodeRef) -> bool {
        match node.node() {
            Node::Call { def, .. } if def.layout => !self.is_pure_fn(def),
            Node::CodeCall { .. } => true,
            _ => false,
        }
    }

    /// What an inline `Fn()` returns, when nothing reads the call: dead unless
    /// evaluating it has effects. An arrow function that returns an
    /// assignment, `() => x.assign( 1 )`, put a statement on its stack.
    fn is_dead_result(&mut self, node: &NodeRef) -> bool {
        match node.node() {
            Node::CodeCall { .. } => false,
            Node::Call { def, .. } if def.layout => self.is_dead(node),
            Node::Assign { .. }
            | Node::If { .. }
            | Node::Loop { .. }
            | Node::Block { .. }
            | Node::Call { .. } => self.is_dead(node) || !self.calls_impure(node),
            _ => !self.calls_impure(node),
        }
    }

    /// `callsFunction`: whether evaluating `node` runs an inline `Fn()` that
    /// is not pure. The walk stops at a varying, which another stage's flow
    /// computes, and at a var that is a statement itself, which answers for its
    /// own value. A `fn` with a layout does not count, as it does not in
    /// three: only a call that is a statement of its own is kept for its
    /// effects. The port's atomics and storage writes do count: three adds
    /// each to the stack where it is created, the port only where it is used.
    fn calls_impure(&mut self, node: &NodeRef) -> bool {
        if let Some(impure) = self.dead_code.impure.get(&node.key()) {
            return *impure;
        }
        let impure = self.calls_impure_uncached(node);
        self.dead_code.impure.insert(node.key(), impure);
        impure
    }

    #[inline(never)]
    fn calls_impure_uncached(&mut self, node: &NodeRef) -> bool {
        match node.node() {
            Node::Varying(_) | Node::InterpolatedVarying(..) => false,
            Node::Atomic { .. }
            | Node::TextureStore { .. }
            | Node::Assign { .. }
            | Node::IfVar { .. } => true,
            Node::Var(v) if v.is_global() => false,
            Node::Var(v) | Node::Let(v) | Node::Assignable(v) => {
                !self.dead_code.statement_vars.contains(&node.key()) && self.calls_impure(&v.value)
            }
            Node::Block { statements, result } => !self.is_pure(statements, result),
            Node::Call { def, args } if !def.layout => {
                let body = self.call_body(node, def, args);
                self.is_impure_call(&body) || self.calls_impure(&body)
            }
            Node::Isolate { node: inner } => {
                let outer = self.enter_isolate(node);
                let impure = self.calls_impure(inner);
                self.data_cache = outer;
                impure
            }
            Node::Custom(custom) => {
                let custom = custom.clone();
                let output = self.output_of(node, |builder| custom.setup(builder));
                self.calls_impure(&output)
            }
            _ => self
                .children(node)
                .iter()
                .any(|child| self.calls_impure(child)),
        }
    }

    /// `StackNode.isPure`: the stack only declares variables and computes a
    /// value.
    fn is_pure(&mut self, statements: &[NodeRef], result: &NodeRef) -> bool {
        statements.iter().all(|stmt| match stmt.node() {
            Node::Var(v) | Node::Let(v) => !self.calls_impure(&v.value),
            Node::ArrayVar { .. } => true,
            _ => false,
        }) && !self.is_impure_call(result)
            && !self.calls_impure(result)
    }

    // -- generate --------------------------------------------------------

    /// `StackNode.build()` in the generate stage: every statement that is not
    /// dead, in order.
    pub(super) fn generate_statements(&mut self, statements: &[NodeRef]) {
        for stmt in statements {
            if !self.is_dead(stmt) {
                self.generate_statement(stmt);
            }
        }
    }

    /// A var that is read was found read by the analysis: otherwise its
    /// assignments have been dropped.
    pub(super) fn debug_assert_analyzed(&self, node: &NodeRef) {
        debug_assert!(
            !is_declaration(node)
                || self.dead_code.reads.contains(&node.key())
                || self.dead_code.writes.contains(&node.key())
                || !self.fn_scopes.is_empty(),
            "three-rs: generating {:?}, which the analyze stage did not reach",
            node.node()
        );
    }
}

/// `VarNode`s: what a statement list can declare.
fn is_declaration(node: &NodeRef) -> bool {
    matches!(
        node.node(),
        Node::Var(_) | Node::Let(_) | Node::Assignable(_) | Node::ArrayVar { .. }
    )
}
