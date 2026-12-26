//! Which variables outlive the block or the function they are used in, and
//! where they are assigned: `NodeBuilder.isGlobalVariable()`,
//! `declareBeforeBlock()` and `Node._checkFlowBlock()`.
//!
//! Three knows a variable's place from the stack it was created on. The port's
//! variables carry an [`Origin`] instead: the layout `fn` whose body was being
//! built, and the time, which tells whether a loop's body created it.
//!
//! * A `fn` that uses a variable another function declares shares it: the
//!   variable is `var<private>` in module scope, the `fn` only names it, and
//!   the caller assigns its initial value ahead of the outermost block the
//!   call is in.
//! * A variable created outside of a loop and first used in it is evaluated
//!   once, before the loop.
//! * A variable first used in an arm of a conditional is evaluated there, and
//!   a later arm of the same immutable condition reuses it.

use super::*;

impl VarDef {
    /// `NodeBuilder.isGlobalVariable()`, for a [`Node::Var`]: the function
    /// being built or generated uses the variable without declaring it.
    pub(super) fn is_global(&self) -> bool {
        let function = Origin::function();
        function != 0 && self.origin.function != function
    }
}

impl NodeBuilder {
    /// `getVarFromNode()` with an address space: the variable's module-scope
    /// name in this stage, declared on first use. An unnamed one is numbered
    /// by the counter the main function's vars use.
    pub(super) fn private_var(&mut self, node: &NodeRef, v: &VarDef) -> String {
        let key = (self.stage.index(), node.key());
        if let Some(name) = self.private_vars.get(&key) {
            return name.clone();
        }
        let name = match &v.name {
            Some(name) => name.clone(),
            None => {
                let name = format!("privateVar{}", self.var_counter);
                self.var_counter += 1;
                name
            }
        };
        let ty = match struct_layout_of(&v.value) {
            Some(layout) if v.ty == Type::Void => layout.name.to_string(),
            _ => wgsl::type_name(v.ty).to_string(),
        };
        let stage = &mut self.stages[self.stage.index()];
        stage.private.insert(name.clone());
        if stage.declared.insert(name.clone()) {
            stage.decls.push((name.clone(), ty));
        }
        self.private_vars.insert(key, name.clone());
        name
    }

    /// Whether a function of this stage shares the variable `node`.
    pub(super) fn is_captured(&self, node: &NodeRef) -> bool {
        self.private_vars
            .contains_key(&(self.stage.index(), node.key()))
    }

    /// Name the variables the functions share. Three builds a function's code
    /// when its call is set up, before the flow of the caller is generated, so
    /// they take the first numbers.
    pub(super) fn declare_captured(&mut self) {
        let outer = self.stage;
        for key in self.dead_code.fn_order.clone() {
            for (node, v) in self.dead_code.fns[&key].captured.clone().iter() {
                if !self.is_unread(node) {
                    self.stage = Stage::from_index(key.0);
                    self.private_var(node, v);
                }
            }
        }
        self.stage = outer;
    }

    /// The variables `body`, the `fn` being built, uses without declaring
    /// them.
    pub(super) fn find_captured(&mut self, body: &NodeRef) -> Vec<(NodeRef, Rc<VarDef>)> {
        let mut captured = Vec::new();
        self.walk_scope(body, &mut HashSet::new(), &mut |builder, node| {
            let mut add = |node: &NodeRef, v: &Rc<VarDef>| {
                if v.is_global()
                    && !captured
                        .iter()
                        .any(|(seen, _): &(NodeRef, _)| seen.key() == node.key())
                {
                    captured.push((node.clone(), v.clone()));
                }
            };
            match node.node() {
                Node::Var(v) if v.is_global() => {
                    add(node, v);
                    return false;
                }
                Node::Call { def, .. } if def.layout => {
                    let key = builder.fn_build(def);
                    for (node, v) in builder.dead_code.fns[&key].captured.iter() {
                        add(node, v);
                    }
                }
                _ => {}
            }
            true
        });
        captured
    }

    /// Assign the variables `def` shares with this function, unless a
    /// statement here declares them or they are the caller's in turn.
    pub(super) fn generate_captured(&mut self, def: &Rc<FnDef>) {
        let key = self.fn_build(def);
        for (node, v) in self.dead_code.fns[&key].captured.clone().iter() {
            if !v.is_global()
                && !self.is_unread(node)
                && !self.dead_code.statement_vars.contains(&node.key())
            {
                self.generate(node);
            }
        }
    }

    /// [`generate_captured`](Self::generate_captured) for every call in the
    /// block statement `node`: what a call in one arm or one iteration assigns
    /// must have its initial value before the block.
    pub(super) fn generate_captured_in(&mut self, node: &NodeRef) {
        if self
            .dead_code
            .fns
            .values()
            .all(|build| build.captured.is_empty())
        {
            return;
        }
        let mut calls = Vec::new();
        self.walk_scope(node, &mut HashSet::new(), &mut |_, node| {
            if let Node::Call { def, .. } = node.node() {
                if def.layout {
                    calls.push(def.clone());
                }
            }
            true
        });
        for def in calls {
            self.generate_captured(&def);
        }
    }

    /// `declareBeforeBlock()`: generate the variables the loop `body` uses
    /// that were created before the loop `opened`, so an iteration does not
    /// repeat them. One that a statement declares is where that statement is.
    pub(super) fn generate_outside_loop(&mut self, body: &[NodeRef], opened: u64) {
        let mut external = Vec::new();
        let mut visited = HashSet::new();
        for node in body {
            self.walk_scope(node, &mut visited, &mut |builder, node| {
                let v = match node.node() {
                    // A value under another context or cache is not the one
                    // this flow would compute.
                    Node::Context { .. } | Node::Isolate { .. } => return false,
                    Node::Var(v) => v,
                    Node::Let(v) | Node::Assignable(v) => v,
                    _ => return true,
                };
                if builder.cache_get(CacheKey::node(node)).is_some()
                    || matches!(node.node(), Node::Var(_)) && v.is_global()
                {
                    return false;
                }
                if v.origin.time >= opened
                    || builder.dead_code.statement_vars.contains(&node.key())
                    || builder.is_unread(node)
                {
                    return true;
                }
                external.push(node.clone());
                false
            });
        }
        for node in external {
            self.generate(&node);
        }
    }

    /// `ConditionalNode.generate()`'s `guard`: the snippet of a condition that
    /// is held in a variable nothing assigns.
    pub(super) fn block_guard(&self, cond: &NodeRef, snippet: &str) -> Option<String> {
        let held = self.cache_get(CacheKey::node(cond))?;
        let is_name = held.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        (is_name && held == snippet && !self.is_assigned(cond)).then_some(held)
    }

    /// Visit what `node` is computed from in this stage's flow, each node
    /// once; `visit` says whether to go on below.
    fn walk_scope(
        &mut self,
        node: &NodeRef,
        visited: &mut HashSet<usize>,
        visit: &mut dyn FnMut(&mut Self, &NodeRef) -> bool,
    ) {
        if !visited.insert(node.key()) || !visit(self, node) {
            return;
        }
        match node.node() {
            // The vertex stage's flow computes it.
            Node::Varying(_) | Node::InterpolatedVarying(..) if self.stage != Stage::Vertex => {}
            Node::Isolate { node: inner } => {
                let outer = self.enter_isolate(node);
                self.walk_scope(inner, visited, visit);
                self.data_cache = outer;
            }
            Node::Context { node: inner, value } => {
                let _context = push_context_value(value);
                self.walk_scope(inner, visited, visit);
            }
            _ => {
                for child in self.children(node) {
                    self.walk_scope(&child, visited, visit);
                }
            }
        }
    }
}
