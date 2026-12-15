use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::{BindingRuntime, Block, EachSpec, Entry, List, Target};
use crate::binding::eval::{Context, Evaluator, ScopeNode};
use crate::binding::expression::Expr;
use crate::binding::value::Value;
use crate::dom;

#[derive(Clone, Eq, Hash, PartialEq)]
enum Key {
    Object(u64),
    Value(String),
}

impl Key {
    fn of(item: &Value) -> Self {
        match item.object_id() {
            Some(id) => Self::Object(id),
            None => Self::Value(format!("{item:?}")),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct RowState {
    pub(crate) depth: usize,
    pub(crate) branch: bool,
    pub(crate) expanded: bool,
}

pub(super) struct TreeRow {
    item: Value,
    row: RowState,
}

pub(super) struct TreeEntry {
    block: usize,
    state: RowState,
}

#[derive(Default)]
pub(super) struct Tree {
    expanded: HashSet<Key>,
}

impl Tree {
    pub(super) fn rows(
        &self,
        evaluator: &mut Evaluator<'_>,
        spec: &EachSpec,
        children: &Expr,
        context: &Context,
        list: Option<List>,
    ) -> Result<Vec<TreeRow>, String> {
        let mut rows = Vec::new();
        let mut ancestors = HashSet::new();
        if let Some(list) = list {
            for index in 0..list.length {
                let item = list.item(index)?;
                self.visit(
                    evaluator,
                    spec,
                    children,
                    context,
                    item,
                    &mut ancestors,
                    &mut rows,
                )?;
            }
        }
        Ok(rows)
    }

    #[allow(clippy::too_many_arguments)]
    fn visit(
        &self,
        evaluator: &mut Evaluator<'_>,
        spec: &EachSpec,
        children: &Expr,
        context: &Context,
        item: Value,
        ancestors: &mut HashSet<Key>,
        rows: &mut Vec<TreeRow>,
    ) -> Result<(), String> {
        let scope = Context {
            scope: Some(Rc::new(ScopeNode {
                id: 0,
                revision: Default::default(),
                name: Rc::clone(&spec.variable),
                value: RefCell::new(item.clone()),
                parent: context.scope.clone(),
            })),
            ..context.clone()
        };
        let collection = evaluator.evaluate(children, &scope)?;
        let list = evaluator.list(&collection)?;
        let branch = list.as_ref().is_some_and(|list| list.length > 0);
        let key = Key::of(&item);
        let expanded = branch && self.expanded.contains(&key);
        rows.push(TreeRow {
            item,
            row: RowState {
                depth: ancestors.len(),
                branch,
                expanded,
            },
        });
        if let Some(list) = list.filter(|_| expanded) {
            if !ancestors.insert(key.clone()) {
                return Err("Tree children contain a cycle.".into());
            }
            for index in 0..list.length {
                let child = list.item(index)?;
                self.visit(evaluator, spec, children, context, child, ancestors, rows)?;
            }
            ancestors.remove(&key);
        }
        Ok(())
    }
}

impl BindingRuntime {
    pub(super) fn refresh_tree(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        id: usize,
        spec: &EachSpec,
        rows: Vec<TreeRow>,
    ) {
        let kept = rows.len().min(block.entries.len());
        for entry in block.entries.split_off(kept) {
            self.remove_entry(document, entry);
        }
        for (index, TreeRow { item, row }) in rows.into_iter().enumerate() {
            if let Some(entry) = block.entries.get(index) {
                self.rebind(document, entry, item);
                let node = entry.nodes[0];
                let state = &mut self
                    .templates
                    .rows
                    .get_mut(&node)
                    .expect("tree entry is indexed")
                    .state;
                if *state != row {
                    show_row(document, node, row);
                    *state = row;
                }
            } else {
                let entry = self.create_row(document, spec, &block.context, item, block.anchor);
                show_row(document, entry.nodes[0], row);
                self.templates.rows.insert(
                    entry.nodes[0],
                    TreeEntry {
                        block: id,
                        state: row,
                    },
                );
                block.entries.push(entry);
            }
        }
    }

    fn create_row(
        &mut self,
        document: &mut HtmlDocument,
        spec: &EachSpec,
        parent: &Context,
        item: Value,
        before: NodeId,
    ) -> Entry {
        let context = self.item_scope(spec, parent, item);
        let scope = context.scope.clone();
        let mut mutator = document.mutate();
        let row = mutator.create_element(dom::html_name("tree-item"), Vec::new());
        let toggle = mutator.create_element(dom::html_name("tree-toggle"), Vec::new());
        let content: Vec<NodeId> = spec
            .blueprint
            .roots
            .iter()
            .map(|root| mutator.deep_clone_node(*root))
            .collect();
        mutator.append_children(row, &[toggle]);
        mutator.append_children(row, &content);
        mutator.insert_nodes_before(before, &[row]);
        drop(mutator);
        if let Some(scope) = &scope {
            self.templates.items.insert(row, Rc::clone(scope));
        }
        let targets = self.instantiate(document, &spec.blueprint, &content, &context);
        self.changes.subtrees.insert(row);
        Entry {
            scope,
            nodes: vec![row],
            targets,
        }
    }

    pub(crate) fn tree_row(&self, row: NodeId) -> Option<RowState> {
        self.templates.rows.get(&row).map(|entry| entry.state)
    }

    pub(crate) fn expand(&mut self, row: NodeId, expanded: bool) {
        let Some(entry) = self.templates.rows.get(&row) else {
            return;
        };
        let id = entry.block;
        let Some(block) = self.templates.blocks.get_mut(id).and_then(Option::as_mut) else {
            return;
        };
        let Some(scope) = self.templates.items.get(&row) else {
            return;
        };
        let key = Key::of(&scope.value.borrow());
        let Some(tree) = block.tree.as_mut() else {
            return;
        };
        let changed = if expanded {
            tree.expanded.insert(key)
        } else {
            tree.expanded.remove(&key)
        };
        if changed {
            self.dirty.push(Target::Block(id));
        }
    }
}

fn show_row(document: &mut HtmlDocument, node: NodeId, row: RowState) {
    let mut mutator = document.mutate();
    mutator.set_attribute(node, dom::attribute_name("role"), "treeitem");
    mutator.set_attribute(
        node,
        dom::attribute_name("aria-level"),
        &(row.depth + 1).to_string(),
    );
    mutator.set_attribute(
        node,
        dom::attribute_name("style"),
        &format!("--level:{}", row.depth),
    );
    if row.branch {
        let expanded = if row.expanded { "true" } else { "false" };
        mutator.set_attribute(node, dom::attribute_name("aria-expanded"), expanded);
    } else {
        mutator.clear_attribute(node, dom::attribute_name("aria-expanded"));
    }
}
