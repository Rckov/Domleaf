use blitz_dom::{BaseDocument, LocalName, Node, NodeId};
use blitz_html::HtmlDocument;

use crate::binding::Value;

use super::{Command, attribute, set, within};

pub(super) const TAB_CONTROL: &str = "tab-control";
pub(super) const TAB_ITEM: &str = "tab-item";
const TAB_LIST: &str = "tab-list";
const TAB_PANEL: &str = "tab-panel";

pub(super) struct Tabs {
    list: NodeId,
    items: Vec<(NodeId, Option<NodeId>)>,
    panels: Vec<NodeId>,
}

impl Tabs {
    pub(super) fn read(document: &HtmlDocument, control: NodeId) -> Option<Self> {
        let list = children(document, control, TAB_LIST).next()?;
        let panels: Vec<_> = children(document, control, TAB_PANEL).collect();
        let items = children(document, list, TAB_ITEM)
            .map(|item| {
                let panel = key(document, item).and_then(|key| {
                    panels
                        .iter()
                        .copied()
                        .find(|panel| attribute(document, *panel, "value") == Some(key))
                });
                (item, panel)
            })
            .collect();
        Some(Self {
            list,
            items,
            panels,
        })
    }

    pub(super) fn sync(
        &self,
        document: &mut HtmlDocument,
        control: NodeId,
        selection: Option<&Value>,
        bound: bool,
    ) -> bool {
        let requested = match selection {
            Some(Value::Text(value)) => Some(value.as_str()),
            None => attribute(document, control, "value"),
            _ => None,
        };
        let mut enabled = self.enabled(document);
        let first = enabled.next();
        let active = first
            .into_iter()
            .chain(enabled)
            .find(|(item, _)| key(document, *item) == requested)
            .or(if bound { None } else { first });
        let (active_item, active_panel) = match active {
            Some((item, panel)) => (Some(item), Some(panel)),
            None => (None, None),
        };

        let focus_item = active_item.or_else(|| first.map(|(item, _)| item));
        let mut changed = set(document, self.list, "role", Some("tablist"));
        for &(item, panel) in &self.items {
            let selected = Some(item) == active_item;
            let disabled = attribute(document, item, "disabled").is_some() || panel.is_none();
            changed |= set(document, item, "role", Some("tab"));
            changed |= set(
                document,
                item,
                "aria-selected",
                Some(if selected { "true" } else { "false" }),
            );
            changed |= set(
                document,
                item,
                "tabindex",
                Some(if Some(item) == focus_item { "0" } else { "-1" }),
            );
            changed |= set(document, item, "aria-disabled", disabled.then_some("true"));
            let controls = panel.map(|panel| element_id(document, panel));
            changed |= set(document, item, "aria-controls", controls.as_deref());
        }
        for &panel in &self.panels {
            let label = self
                .items
                .iter()
                .find(|(_, target)| *target == Some(panel))
                .map(|&(item, _)| element_id(document, item));
            changed |= set(document, panel, "role", Some("tabpanel"));
            changed |= set(document, panel, "aria-labelledby", label.as_deref());
            changed |= set(document, panel, "active", (Some(panel) == active_panel).then_some(""));
        }
        if let Some(focus) = document.get_focussed_node_id()
            && (within(document, focus, self.list) && Some(focus) != focus_item
                || self.panels.iter().any(|&panel| {
                    Some(panel) != active_panel && within(document, focus, panel)
                }))
        {
            if let Some(item) = focus_item {
                changed |= document.set_focus_to(item);
            } else {
                document.clear_focus();
                changed = true;
            }
        }
        changed
    }

    pub(super) fn value<'a>(&self, document: &'a HtmlDocument, item: NodeId) -> Option<&'a str> {
        self.enabled(document).find(|&(candidate, _)| candidate == item)?;
        key(document, item)
    }

    pub(super) fn navigate(
        &self,
        document: &HtmlDocument,
        focus: NodeId,
        command: Command,
    ) -> Option<NodeId> {
        if !matches!(
            command,
            Command::Left
                | Command::Right
                | Command::Home
                | Command::End
                | Command::Enter
                | Command::Space
        ) {
            return None;
        }
        let items: Vec<_> = self.enabled(document).map(|(item, _)| item).collect();
        let current = items.iter().position(|&item| item == focus)?;
        let index = match command {
            Command::Left => (current + items.len() - 1) % items.len(),
            Command::Right => (current + 1) % items.len(),
            Command::Home => 0,
            Command::End => items.len() - 1,
            _ => current,
        };
        Some(items[index])
    }

    fn enabled<'a>(
        &'a self,
        document: &'a HtmlDocument,
    ) -> impl Iterator<Item = (NodeId, NodeId)> + 'a {
        self.items.iter().filter_map(move |&(item, panel)| {
            let panel = panel?;
            (attribute(document, item, "disabled").is_none()
                && attribute(document, item, "hidden").is_none())
            .then_some((item, panel))
        })
    }
}

pub(super) fn owner(item: &Node) -> Option<NodeId> {
    if !is_tag(item, TAB_ITEM) {
        return None;
    }
    let list = parent_node(item)?;
    let control = parent_node(list)?;
    (is_tag(list, TAB_LIST) && is_tag(control, TAB_CONTROL)).then_some(control.id)
}

pub(crate) fn tab_click_target(
    document: &BaseDocument,
    target: NodeId,
) -> Option<(NodeId, NodeId)> {
    let mut node = document.get_node(target)?;
    loop {
        if let Some(control) = owner(node) {
            return Some((control, node.id));
        }
        node = parent_node(node)?;
    }
}

/// Redirects sequential focus when Blitz's DOM walk reaches a hidden tab panel.
pub(crate) fn redirect_tab_focus(document: &mut BaseDocument, backwards: bool) -> bool {
    let Some(start) = document
        .get_focussed_node_id()
        .and_then(|node| document.get_node(node))
    else {
        return false;
    };
    let mut skipped = false;
    let filter = |node: &Node| {
        if !node.is_focussable() {
            return false;
        }
        if inactive_panel(node) {
            skipped = true;
            return false;
        }
        true
    };
    let target = if backwards {
        document.prev_node(start, filter)
    } else {
        document.next_node(start, filter)
    };
    if skipped && let Some(target) = target {
        document.set_focus_to(target);
    }
    skipped
}

fn inactive_panel(mut node: &Node) -> bool {
    while let Some(parent) = parent_node(node) {
        if is_tag(node, TAB_PANEL)
            && is_tag(parent, TAB_CONTROL)
            && node.attr(LocalName::from("active")).is_none()
        {
            return true;
        }
        node = parent;
    }
    false
}

fn parent_node(node: &Node) -> Option<&Node> {
    node.parent.and_then(|id| node.tree().get(id))
}

fn children<'a>(
    document: &'a HtmlDocument,
    node: NodeId,
    tag: &'a str,
) -> impl Iterator<Item = NodeId> + 'a {
    document
        .get_node(node)
        .into_iter()
        .flat_map(|node| node.children.iter().copied())
        .filter(move |&child| document.get_node(child).is_some_and(|node| is_tag(node, tag)))
}

fn is_tag(node: &Node, tag: &str) -> bool {
    node.element_data().is_some_and(|element| &*element.name.local == tag)
}

fn key(document: &HtmlDocument, item: NodeId) -> Option<&str> {
    attribute(document, item, "value").filter(|value| !value.is_empty())
}

fn element_id(document: &mut HtmlDocument, node: NodeId) -> String {
    if let Some(id) = attribute(document, node, "id").filter(|id| !id.is_empty()) {
        return id.to_owned();
    }
    let id = format!("domleaf-tab-{}", node.as_u64());
    set(document, node, "id", Some(&id));
    id
}
