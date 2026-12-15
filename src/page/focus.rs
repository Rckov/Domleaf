use super::*;

// A live node in a repeated template can represent a different row after refresh.
struct Target {
    node: NodeId,
    rows: Vec<(u64, u64)>,
}

impl Target {
    fn new(document: &HtmlDocument, bindings: Option<&BindingRuntime>, node: NodeId) -> Self {
        let rows = bindings
            .map(|b| b.focus_context(document, node).collect())
            .unwrap_or_default();
        Self { node, rows }
    }

    fn current(&self, document: &HtmlDocument, bindings: Option<&BindingRuntime>) -> bool {
        document.get_node(self.node).is_some()
            && bindings.is_none_or(|b| {
                b.focus_context(document, self.node)
                    .eq(self.rows.iter().copied())
            })
    }
}

struct Layer {
    root: Target,
    visited: bool,
    waiting: bool,
    saved: Option<Target>,
}

#[derive(Default)]
pub(super) struct FocusScopes {
    layers: Vec<Layer>,
    background: Option<Target>,
    popup_sources: Vec<Target>,
    recovery_attempts: Vec<NodeId>,
}

impl FocusScopes {
    // Capture before bindings can reuse a live node. Never retain a model or SDK handle.
    pub(super) fn remember(&mut self, document: &HtmlDocument, bindings: Option<&BindingRuntime>) {
        if document.focus_invalidated() {
            return;
        }
        let saved = match self.layers.last_mut() {
            Some(layer) => &mut layer.saved,
            None => &mut self.background,
        };
        let current = document.focused_node();
        if current != saved.as_ref().map(|target| target.node) {
            *saved = current.map(|node| Target::new(document, bindings, node));
        }
    }

    pub(super) fn check_popup(
        &mut self,
        document: &mut HtmlDocument,
        controls: &mut Controls,
        bindings: Option<&BindingRuntime>,
    ) -> bool {
        if document.focus_boundary().is_none() {
            self.popup_sources.clear();
            return false;
        }
        let mut depth = 0;
        let mut stale = false;
        for node in controls.popup_sources() {
            let saved = self
                .popup_sources
                .get(depth)
                .filter(|target| target.node == node);
            // Submenus can be temporarily invisible while measuring the popup chain.
            if depth == 0 && (!document.inside_focus_boundary(node) || !available(document, node))
                || depth > 0
                    && (document.get_node(node).is_none() || controls::blocks(document, node))
                || saved.is_some_and(|target| !target.current(document, bindings))
            {
                stale = true;
                break;
            }
            if saved.is_none() {
                self.popup_sources.truncate(depth);
                self.popup_sources
                    .push(Target::new(document, bindings, node));
            }
            depth += 1;
        }
        if stale {
            controls.close_popups(document);
            depth = 0;
        }
        self.popup_sources.truncate(depth);
        stale
    }

    pub(super) fn sync(
        &mut self,
        document: &mut HtmlDocument,
        controls: &mut Controls,
        mut bindings: Option<&mut BindingRuntime>,
    ) -> bool {
        if self.check_popup(document, controls, bindings.as_deref()) {
            return true;
        }
        // A refresh can queue a blur for a replaced opener before styles are ready.
        if self.layers.is_empty()
            && controls.may_have_focus_scopes()
            && document.has_pending_focus_events()
            && let Some(target) = &self.background
            && !target.current(document, bindings.as_deref())
        {
            document.discard_focus_events(|_, node| node == target.node);
        }
        if !document.take_resolved_styles() {
            return false;
        }
        if self.layers.is_empty() && !controls.may_have_focus_scopes() {
            document.take_focus_invalidation();
            self.background = None;
            return false;
        }
        let previous = document.focus_boundary();
        let mut visible = document
            .query_selector_all(r#"[data-focus-scope="trap"]"#)
            .expect("valid focus scope selector");
        // An event or a DOM callback can arrive before the first shell poll.
        // Let controls establish their tabindex before choosing the first stop.
        if !visible.is_empty() && controls.sync(document, bindings.as_deref_mut()) {
            return true;
        }
        let bindings = bindings.as_deref();
        let lost = document.take_focus_invalidation();
        visible.retain(|id| available(document, *id));
        self.layers
            .retain(|layer| visible.contains(&layer.root.node));
        for root in visible {
            // New siblings stack in display order. A newly marked ancestor
            // belongs below any of its children that are already active.
            let position = self
                .layers
                .iter()
                .position(|layer| controls::within(document, layer.root.node, root))
                .unwrap_or(self.layers.len());
            if let Some(old) = self.layers.iter().position(|layer| layer.root.node == root) {
                if position < old {
                    let layer = self.layers.remove(old);
                    self.layers.insert(position, layer);
                }
            } else {
                let root = Target::new(document, bindings, root);
                self.layers.insert(
                    position,
                    Layer {
                        root,
                        visited: false,
                        waiting: false,
                        saved: None,
                    },
                );
            }
        }
        let next = self.layers.last().map(|layer| layer.root.node);
        let changed = next != previous;
        if changed || !lost {
            self.recovery_attempts.clear();
        }
        if changed {
            // A first scope can open in the very refresh that rebound its opener.
            if previous.is_none()
                && let Some(target) = &self.background
                && !target.current(document, bindings)
            {
                if document.focused_node() == Some(target.node) {
                    document.clear_focus();
                }
                document.discard_focus_events(|_, node| node == target.node);
            }
            controls.close_popups(document);
            self.popup_sources.clear();
            document.set_focus_boundary(next);
        }
        let Some(layer) = self.layers.last_mut() else {
            let saved = self.background.take();
            if changed {
                restore(document, bindings, saved);
            }
            return changed;
        };
        let root = layer.root.node;
        if !layer.root.current(document, bindings) {
            layer.root = Target::new(document, bindings, root);
            layer.waiting = false;
            layer.saved = None;
            layer.visited = true;
            // Active rows were cleared at rebind. Keep a subsequent explicit focus.
            if changed {
                document.clear_focus();
            }
            return true;
        }
        if changed && layer.visited {
            restore(document, bindings, layer.saved.take());
            return true;
        }

        let current = document.focused_node();
        let inside = current
            .is_some_and(|node| document.inside_focus_boundary(node) && available(document, node));
        if !layer.visited {
            layer.visited = true;
            if !inside {
                let initial = initial_target(document, root);
                layer.waiting = initial.is_none();
                document.set_focus_to(initial.unwrap_or(root));
            }
        } else if lost || current.is_some() && !inside {
            layer.waiting = false;
            // A :focus rule can hide each successive candidate on the next frame.
            let target = tab_target(document, root, None, false);
            if self.recovery_attempts.contains(&target) {
                document.set_focus_to(root);
            } else {
                self.recovery_attempts.push(target);
                document.set_focus_to(target);
            }
            return true;
        } else if layer.waiting {
            if current != Some(root) {
                layer.waiting = false;
            } else if let Some(target) = initial_target(document, root) {
                layer.waiting = false;
                return document.set_focus_to(target);
            }
        }
        changed
    }
}

fn available(document: &HtmlDocument, node: NodeId) -> bool {
    document.can_receive_focus(node) && !controls::blocks(document, node)
}

fn restore(document: &mut HtmlDocument, bindings: Option<&BindingRuntime>, saved: Option<Target>) {
    if let Some(target) = saved
        && target.current(document, bindings)
        && document.inside_focus_boundary(target.node)
        && available(document, target.node)
    {
        document.set_focus_to(target.node);
    } else if let Some(root) = document.focus_boundary() {
        document.set_focus_to(root);
    } else {
        document.clear_focus();
    }
}

// Walk only materialized descendants. A manual tabindex=-1 target still
// establishes a position even though it is not itself a Tab stop.
fn descendants(document: &HtmlDocument, root: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    let mut pending = vec![root];
    std::iter::from_fn(move || {
        while let Some(node) = pending.pop() {
            let Some(entry) = document.get_node(node) else {
                continue;
            };
            if node != root
                && (controls::is_popup(document, node)
                    || dom::attribute(document, node, "data-focus-scope") == Some("trap")
                        && available(document, node))
            {
                continue;
            }
            pending.extend(entry.children.iter().rev().copied());
            if node != root && entry.element_data().is_some() {
                return Some(node);
            }
        }
        None
    })
}

fn initial_target(document: &HtmlDocument, root: NodeId) -> Option<NodeId> {
    let mut first = None;
    for node in descendants(document, root) {
        if !available(document, node) {
            continue;
        }
        if dom::attribute(document, node, "data-initial-focus").is_some() {
            return Some(node);
        }
        if first.is_none()
            && document
                .get_node(node)
                .is_some_and(|node| node.is_focussable())
        {
            first = Some(node);
        }
    }
    first
}

pub(super) fn advance(document: &mut HtmlDocument, from: Option<NodeId>, backwards: bool) {
    let Some(root) = document.focus_boundary() else {
        return;
    };
    let target = tab_target(document, root, from, backwards);
    document.set_focus_to(target);
}

fn tab_target(
    document: &HtmlDocument,
    root: NodeId,
    from: Option<NodeId>,
    backwards: bool,
) -> NodeId {
    let mut first = None;
    let mut last = None;
    let mut passed = from.is_none() || from == Some(root);
    for node in descendants(document, root) {
        if Some(node) == from {
            if backwards && let Some(previous) = last {
                return previous;
            }
            passed = true;
        }
        if document
            .get_node(node)
            .is_none_or(|node| !node.is_focussable())
            || !available(document, node)
        {
            continue;
        }
        if !backwards && passed && Some(node) != from {
            return node;
        }
        first.get_or_insert(node);
        last = Some(node);
    }
    if backwards { last } else { first }.unwrap_or(root)
}
