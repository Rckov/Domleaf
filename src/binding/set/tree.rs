use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::{BindingSet, Block, EachSpec, Entry, List, Target};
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

#[derive(Default)]
pub(super) struct Tree {
    expanded: HashSet<Key>,
    shown: Vec<RowState>,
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
        if let Some(list) = list {
            for index in 0..list.length {
                let item = list.item(index)?;
                self.visit(evaluator, spec, children, context, item, 0, &mut rows)?;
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
        depth: usize,
        rows: &mut Vec<TreeRow>,
    ) -> Result<(), String> {
        let scope = Context {
            root: context.root.clone(),
            scope: Some(Rc::new(ScopeNode {
                id: 0,
                name: Rc::clone(&spec.variable),
                value: RefCell::new(item.clone()),
                parent: context.scope.clone(),
            })),
        };
        let collection = evaluator.evaluate(children, &scope)?;
        let list = evaluator.list(&collection)?;
        let branch = list.as_ref().is_some_and(|list| list.length > 0);
        let expanded = branch && self.expanded.contains(&Key::of(&item));
        rows.push(TreeRow {
            item,
            row: RowState {
                depth,
                branch,
                expanded,
            },
        });
        if let Some(list) = list.filter(|_| expanded) {
            for index in 0..list.length {
                let child = list.item(index)?;
                self.visit(evaluator, spec, children, context, child, depth + 1, rows)?;
            }
        }
        Ok(())
    }
}

impl BindingSet {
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
        let Some(tree) = block.tree.as_mut() else {
            return;
        };
        tree.shown.truncate(kept);
        for (index, TreeRow { item, row }) in rows.into_iter().enumerate() {
            if let Some(entry) = block.entries.get(index) {
                self.rebind(entry, item);
                if tree.shown[index] != row {
                    show_row(document, entry.nodes[0], row);
                    tree.shown[index] = row;
                }
            } else {
                let entry = self.create_row(document, spec, &block.context, item, block.anchor);
                show_row(document, entry.nodes[0], row);
                self.rows.insert(entry.nodes[0], id);
                block.entries.push(entry);
                tree.shown.push(row);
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
            self.items.insert(row, Rc::clone(scope));
        }
        let targets = self.instantiate(document, &spec.blueprint, &content, &context);
        self.changed = true;
        Entry {
            scope,
            nodes: vec![row],
            targets,
        }
    }

    pub(crate) fn tree_row(&self, row: NodeId) -> Option<RowState> {
        let block = self.blocks.get(*self.rows.get(&row)?)?.as_ref()?;
        let index = block.entries.iter().position(|entry| entry.nodes[0] == row)?;
        block.tree.as_ref()?.shown.get(index).copied()
    }

    pub(crate) fn expand(&mut self, row: NodeId, expanded: bool) {
        let Some(&id) = self.rows.get(&row) else {
            return;
        };
        let Some(block) = self.blocks.get_mut(id).and_then(Option::as_mut) else {
            return;
        };
        let Some(scope) = block
            .entries
            .iter()
            .find(|entry| entry.nodes[0] == row)
            .and_then(|entry| entry.scope.as_ref())
        else {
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
