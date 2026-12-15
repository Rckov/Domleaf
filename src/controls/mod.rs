use std::collections::HashMap;
use std::sync::LazyLock;

use blitz_dom::{LocalName, NodeId, ScrollBehavior, UserAgentStylesheet};
use blitz_html::HtmlDocument;
use keyboard_types::{Key, Modifiers, NamedKey};

use crate::binding::{BindingRuntime, EventKind, Problem, Value};
use crate::dom::{self, attribute, set_attribute as set};

mod popup;
mod tabs;

use popup::{Placement, Popup};
pub(crate) use tabs::tab_click_target;
use tabs::{TAB_CONTROL, TAB_ITEM, Tabs};

const LIST_BOX: &str = "list-box";
const LIST_ITEM: &str = "list-item";
const TREE_VIEW: &str = "tree-view";
const TREE_ITEM: &str = "tree-item";
const TREE_TOGGLE: &str = "tree-toggle";
const COMBO_BOX: &str = "combo-box";
const MENU_BAR: &str = "menu-bar";
const MENU_ITEM: &str = "menu-item";
const MENU_LIST: &str = "menu-list";
const CONTEXT_MENU: &str = "context-menu";

const KINDS: [&str; 12] = [
    LIST_BOX,
    LIST_ITEM,
    TREE_VIEW,
    TREE_ITEM,
    TREE_TOGGLE,
    COMBO_BOX,
    MENU_BAR,
    MENU_ITEM,
    MENU_LIST,
    CONTEXT_MENU,
    TAB_CONTROL,
    TAB_ITEM,
];
const CONTAINERS: [&str; 6] = [
    LIST_BOX,
    TREE_VIEW,
    MENU_BAR,
    MENU_LIST,
    CONTEXT_MENU,
    TAB_CONTROL,
];

static STYLE: LazyLock<UserAgentStylesheet> = LazyLock::new(|| {
    UserAgentStylesheet::parse(include_str!("controls.css").trim_start_matches('\u{feff}'))
});

pub(crate) fn install(document: &mut HtmlDocument) {
    document.add_user_agent_stylesheet(STYLE.clone());
}

/// Whether a click on `target` lands on a disabled item and must not run its command.
pub(crate) fn blocks(document: &blitz_dom::BaseDocument, target: NodeId) -> bool {
    let mut node = Some(target);
    while let Some(id) = node {
        let Some(entry) = document.get_node(id) else {
            break;
        };
        if let Some(element) = entry.element_data() {
            let control = matches!(
                &*element.name.local,
                MENU_ITEM | LIST_ITEM | TREE_ITEM | TAB_ITEM
            );
            if control && disabled(document, id)
                || element.can_be_disabled() && element.attr(LocalName::from("disabled")).is_some()
            {
                return true;
            }
        }
        node = entry.parent;
    }
    false
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Command {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Enter,
    Space,
    Escape,
    Tab,
    Toggle,
}

impl Command {
    fn of(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let alt = modifiers.contains(Modifiers::ALT);
        Some(match key {
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) if alt => Self::Toggle,
            Key::Named(NamedKey::ArrowUp) => Self::Up,
            Key::Named(NamedKey::ArrowDown) => Self::Down,
            Key::Named(NamedKey::ArrowLeft) => Self::Left,
            Key::Named(NamedKey::ArrowRight) => Self::Right,
            Key::Named(NamedKey::Home) => Self::Home,
            Key::Named(NamedKey::End) => Self::End,
            Key::Named(NamedKey::Enter) => Self::Enter,
            Key::Named(NamedKey::Escape) => Self::Escape,
            Key::Named(NamedKey::Tab) => Self::Tab,
            Key::Named(NamedKey::F4) => Self::Toggle,
            Key::Character(text) if text == " " => Self::Space,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ListCursor<'a> {
    Selection(Option<&'a Value>),
    Active(Option<NodeId>),
}

#[derive(Default)]
struct SelectionState {
    local: Option<Value>,
}

pub(crate) struct Controls {
    #[cfg(test)]
    pub(crate) list_syncs: usize,
    popups: Vec<Popup>,
    context_source: Option<NodeId>,
    has_focus_scopes: bool,
    selections: HashMap<NodeId, SelectionState>,
    dirty: bool,
}

impl Controls {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(test)]
            list_syncs: 0,
            popups: Vec::new(),
            context_source: None,
            has_focus_scopes: false,
            selections: HashMap::new(),
            dirty: true,
        }
    }

    pub(crate) fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub(crate) fn may_have_focus_scopes(&self) -> bool {
        self.has_focus_scopes || self.dirty
    }

    pub(crate) fn popup_sources(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.popups.iter().enumerate().map(|(level, popup)| {
            if level == 0 {
                self.context_source.unwrap_or(popup.owner)
            } else {
                popup.owner
            }
        })
    }

    pub(crate) fn close_popups(&mut self, document: &mut HtmlDocument) {
        self.close_from(document, 0);
    }

    fn close_orphaned(&mut self, document: &mut HtmlDocument, level: usize) {
        // A scoped menu chain belongs to its original trigger as a whole.
        let first = if document.focus_boundary().is_some() {
            0
        } else {
            level
        };
        self.close_from(document, first);
    }

    pub(crate) fn tab_origin(&self, document: &HtmlDocument) -> Option<NodeId> {
        let focus = document.focused_node()?;
        if self
            .popups
            .iter()
            .any(|popup| within(document, focus, popup.element))
        {
            self.popup_sources().next()
        } else {
            Some(focus)
        }
    }

    pub(crate) fn stale_popup_target(&self, document: &HtmlDocument, target: NodeId) -> bool {
        document.focus_boundary().is_some()
            && closest(document, target, &[MENU_LIST, CONTEXT_MENU, LIST_BOX])
                .is_some_and(|node| is_popup(document, node) && self.level_of(node).is_none())
    }

    pub(crate) fn prune_missing(&mut self, document: &mut HtmlDocument) {
        let selections = self.selections.len();
        self.selections
            .retain(|node, _| document.get_node(*node).is_some());
        if let Some(level) = self.popups.iter().position(|popup| {
            document.get_node(popup.owner).is_none() || document.get_node(popup.element).is_none()
        }) {
            self.close_orphaned(document, level);
        }
        self.dirty |= selections != self.selections.len();
    }

    /// Brings roles, selection and enabled state up to date; returns whether the document changed.
    pub(crate) fn sync(
        &mut self,
        document: &mut HtmlDocument,
        mut bindings: Option<&mut BindingRuntime>,
    ) -> bool {
        let changes = bindings
            .as_deref_mut()
            .map(BindingRuntime::take_changes)
            .unwrap_or_default();
        if changes.subtrees.is_empty() && !changes.all && !self.dirty {
            return false;
        }
        let full = changes.all || self.dirty;
        self.dirty = false;
        if full {
            self.has_focus_scopes = false;
        }
        self.selections
            .retain(|node, _| document.get_node(*node).is_some());
        let mut updates = Vec::new();
        let mut changed = false;
        let mut pending = if full {
            vec![document.root_node().id]
        } else {
            changes
                .subtrees
                .into_iter()
                .map(|node| {
                    let mut root = node;
                    let mut ancestor = parent(document, node);
                    while let Some(id) = ancestor {
                        if kind(document, id).is_some() {
                            root = id;
                        }
                        ancestor = parent(document, id);
                    }
                    root
                })
                .collect()
        };
        let mut visited = std::collections::HashSet::new();
        while let Some(node) = pending.pop() {
            if !full && !visited.insert(node) {
                continue;
            }
            let Some(entry) = document.get_node(node) else {
                continue;
            };
            pending.extend(entry.children.iter().copied());
            if !self.has_focus_scopes
                && attribute(document, node, "data-focus-scope") == Some("trap")
            {
                self.has_focus_scopes = true;
            }
            let Some(kind) = kind(document, node) else {
                continue;
            };
            match kind {
                TAB_CONTROL => {
                    if let Some(tabs) = Tabs::read(document, node) {
                        let selected = self.stored_selection(bindings.as_deref(), node);
                        let bound = authored_selection(document, bindings.as_deref(), node);
                        changed |= tabs.sync(document, node, selected.as_ref(), bound);
                    }
                }
                LIST_BOX | TREE_VIEW => {
                    #[cfg(test)]
                    {
                        self.list_syncs += 1;
                    }
                    let (role, item_kind) = if kind == LIST_BOX {
                        ("listbox", LIST_ITEM)
                    } else {
                        ("tree", TREE_ITEM)
                    };
                    updates.push((node, "role", Some(role)));
                    if closest(document, node, &[COMBO_BOX]).is_none()
                        && attribute(document, node, "tabindex").is_none()
                    {
                        updates.push((node, "tabindex", Some("0")));
                    }
                    let (owner, _) = selection_owners(document, bindings.as_deref(), node);
                    let selected = self.selected_item(document, bindings.as_deref(), owner);
                    let popup = self
                        .popups
                        .first()
                        .is_some_and(|popup| popup.element == node);
                    for item in items(document, node, item_kind) {
                        if item_kind == LIST_ITEM {
                            updates.push((item, "role", Some("option")));
                            if popup
                                && attribute(document, item, "active").is_some()
                                && disabled(document, item)
                            {
                                updates.push((item, "active", None));
                            }
                        }
                        let on = match selected.as_ref() {
                            None => Ok(false),
                            Some(selected) => item_value(document, bindings.as_deref(), item, node)
                                .equals(selected),
                        };
                        match on {
                            Ok(on) => updates.push((item, "aria-selected", on.then_some("true"))),
                            Err(message) => {
                                if let Some(bindings) = bindings.as_deref_mut() {
                                    bindings.problems.push(Problem {
                                        code: crate::DiagnosticCode::InvalidMarkup,
                                        component: None,
                                        source: "selection".to_owned(),
                                        markup: kind.to_owned(),
                                        message,
                                    });
                                }
                            }
                        }
                    }
                }
                COMBO_BOX => {
                    if let Some(bindings) = bindings.as_deref_mut() {
                        let list = combo_list(document, node);
                        bindings.sync_combo(
                            node,
                            attribute(document, node, "id").unwrap_or(COMBO_BOX),
                            selection_declarations(document, Some(bindings), node),
                            list.map_or([false; 2], |list| {
                                selection_declarations(document, Some(bindings), list)
                            }),
                        );
                    }
                    updates.push((node, "role", Some("combobox")));
                    if attribute(document, node, "tabindex").is_none() {
                        updates.push((node, "tabindex", Some("0")));
                    }
                    let open = attribute(document, node, "open").is_some();
                    updates.push((
                        node,
                        "aria-expanded",
                        Some(if open { "true" } else { "false" }),
                    ));
                }
                MENU_BAR => updates.push((node, "role", Some("menubar"))),
                MENU_LIST | CONTEXT_MENU => updates.push((node, "role", Some("menu"))),
                MENU_ITEM => {
                    updates.push((node, "role", Some("menuitem")));
                    let popup = submenu(document, node).is_some();
                    updates.push((node, "aria-haspopup", popup.then_some("menu")));
                }
                _ => {}
            }
        }
        for (node, name, value) in updates {
            changed |= set(document, node, name, value);
        }
        changed
    }

    /// Places the next measured popup and requests layout before placing its descendants.
    pub(crate) fn position(&mut self, document: &mut HtmlDocument) -> bool {
        let generation = document.tree().geometry_generation();
        let mut layout_pending = false;
        for level in 0..self.popups.len() {
            let popup = &mut self.popups[level];
            let Some(node) = document.get_node(popup.element) else {
                self.close_orphaned(document, level);
                return true;
            };
            if document.get_node(popup.owner).is_none() {
                self.close_orphaned(document, level);
                return true;
            }
            if popup.style_changed(document) {
                for popup in &mut self.popups[level..] {
                    popup.measure(document);
                }
                return true;
            }
            // Scrolling also advances the generation. The popup and its ancestors must
            // have consumed their style mutations before their boxes can be measured.
            layout_pending |= node.has_snapshot();
            let Some(measure_after) = popup.measure_after else {
                continue;
            };
            if generation == measure_after || layout_pending {
                return false;
            }
            if !popup.position(document) {
                self.close_from(document, level);
            }
            return true;
        }
        false
    }

    pub(crate) fn pointer_down(&mut self, document: &mut HtmlDocument, x: f32, y: f32) {
        let Some(root) = self.popups.first().map(|popup| popup.owner) else {
            return;
        };
        let host = match kind(document, root) {
            Some(MENU_ITEM) => closest(document, root, &[MENU_BAR]),
            Some(COMBO_BOX) => Some(root),
            _ => None,
        };
        let hit = document.hit(x, y).map(|hit| hit.node_id);
        let keep = hit.is_some_and(|hit| {
            self.popups
                .iter()
                .any(|popup| within(document, hit, popup.element))
                || host.is_some_and(|host| within(document, hit, host))
        });
        if !keep {
            self.close_from(document, 0);
        }
    }

    pub(crate) fn pointer_move(&mut self, document: &mut HtmlDocument, x: f32, y: f32) {
        let Some(root) = self.popups.first().map(|popup| popup.element) else {
            return;
        };
        if kind(document, root) == Some(LIST_BOX) {
            return;
        }
        let Some(item) = document
            .hit(x, y)
            .and_then(|hit| closest(document, hit.node_id, &[MENU_ITEM]))
        else {
            return;
        };
        let Some(container) = container(document, item) else {
            return;
        };
        if kind(document, container) == Some(MENU_BAR) {
            if document.inside_focus_boundary(item)
                && self.popups[0].owner != item
                && !disabled(document, item)
                && let Some(list) = submenu(document, item)
            {
                self.close_from(document, 0);
                self.open(
                    document,
                    item,
                    list,
                    Placement::Below {
                        anchor: item,
                        fit: false,
                    },
                );
            }
            return;
        }
        let Some(level) = self.level_of(container) else {
            return;
        };
        self.activate(document, level, Some(item));
        if self.popups.get(level + 1).map(|popup| popup.owner) == Some(item) {
            return;
        }
        self.close_from(document, level + 1);
        if !disabled(document, item)
            && let Some(list) = submenu(document, item)
        {
            self.open(document, item, list, Placement::Beside(item));
        }
    }

    pub(crate) fn wheel(&mut self, document: &mut HtmlDocument, x: f32, y: f32) {
        if self.popups.is_empty() {
            return;
        }
        let hit = document.hit(x, y).map(|hit| hit.node_id);
        let inside = hit.is_some_and(|hit| {
            self.popups
                .iter()
                .any(|popup| within(document, hit, popup.element))
        });
        if !inside {
            self.close_from(document, 0);
        }
    }

    pub(crate) fn click(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        target: NodeId,
    ) {
        if let Some((control, item)) = tab_click_target(document, target)
            && let Some(tabs) = Tabs::read(document, control)
        {
            self.select_tab(document, bindings, &tabs, control, item);
            return;
        }
        if let Some(toggle) = closest(document, target, &[TREE_TOGGLE]) {
            if let (Some(row), Some(bindings)) = (parent(document, toggle), bindings) {
                toggle_row(bindings, row, None);
            }
            return;
        }
        if let Some(item) = closest(document, target, &[LIST_ITEM, TREE_ITEM])
            && !disabled(document, item)
            && let Some(selection) = container(document, item)
                .filter(|node| matches!(kind(document, *node), Some(LIST_BOX | TREE_VIEW)))
        {
            self.select(document, bindings, selection, item);
            match closest(document, selection, &[COMBO_BOX]) {
                Some(combo) => {
                    self.close_from(document, 0);
                    document.set_focus_to(combo);
                }
                None => {
                    document.set_focus_to(selection);
                }
            }
            return;
        }
        if let Some(combo) = closest(document, target, &[COMBO_BOX]) {
            if !document.inside_focus_boundary(combo) {
                return;
            }
            let open = self
                .popups
                .first()
                .is_some_and(|popup| popup.owner == combo);
            self.close_from(document, 0);
            if !open {
                self.open_combo(document, bindings, combo);
            }
            document.set_focus_to(combo);
            return;
        }
        let Some(item) = closest(document, target, &[MENU_ITEM]) else {
            return;
        };
        if disabled(document, item) {
            return;
        }
        let Some(container) = container(document, item) else {
            return;
        };
        match submenu(document, item) {
            Some(list) if kind(document, container) == Some(MENU_BAR) => {
                if !document.inside_focus_boundary(item) {
                    return;
                }
                let open = self.popups.first().is_some_and(|popup| popup.owner == item);
                self.close_from(document, 0);
                if !open {
                    self.open(
                        document,
                        item,
                        list,
                        Placement::Below {
                            anchor: item,
                            fit: false,
                        },
                    );
                }
            }
            Some(list) => {
                if let Some(level) = self.level_of(container)
                    && self.popups.get(level + 1).map(|popup| popup.owner) != Some(item)
                {
                    self.close_from(document, level + 1);
                    self.open(document, item, list, Placement::Beside(item));
                }
            }
            None => self.close_from(document, 0),
        }
    }

    pub(crate) fn double_click(
        &mut self,
        document: &HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        target: NodeId,
    ) {
        if closest(document, target, &[TREE_TOGGLE]).is_none()
            && let Some(row) = closest(document, target, &[TREE_ITEM])
            && let Some(bindings) = bindings
        {
            toggle_row(bindings, row, None);
        }
    }

    pub(crate) fn context_menu(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        target: NodeId,
        x: f32,
        y: f32,
    ) {
        let Some(menu) = dom::closest_attribute(document, target, "context-menu")
            .and_then(|id| document.get_element_by_id(id))
        else {
            return;
        };
        if kind(document, menu) != Some(CONTEXT_MENU) || !document.inside_focus_boundary(target) {
            return;
        }
        if let Some(bindings) = bindings {
            let value = bindings.entry_value(document, target);
            bindings.set_menu_target(menu, value);
        }
        self.close_from(document, 0);
        self.context_source =
            std::iter::successors(Some(target), |&id| parent(document, id)).find(|&id| {
                document
                    .get_node(id)
                    .is_some_and(|node| node.element_data().is_some())
            });
        self.open(
            document,
            menu,
            menu,
            Placement::At(f64::from(x), f64::from(y)),
        );
    }

    /// Handles a key for an open popup or a focused control; returns whether the key was used.
    pub(crate) fn key(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        key: &Key,
        modifiers: Modifiers,
    ) -> bool {
        let Some(command) = Command::of(key, modifiers) else {
            return false;
        };
        if let Some(top) = self.popups.last() {
            let level = self.popups.len() - 1;
            return if kind(document, top.element) == Some(LIST_BOX) {
                self.open_combo_key(document, bindings, command)
            } else {
                self.menu_key(document, bindings, level, command)
            };
        }
        let Some(focus) = document.get_focussed_node_id() else {
            return false;
        };
        if let Some(control) = document.get_node(focus).and_then(tabs::owner) {
            if modifiers.intersects(
                Modifiers::ALT | Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT,
            ) {
                return false;
            }
            if let Some(tabs) = Tabs::read(document, control)
                && let Some(item) = tabs.navigate(document, focus, command)
            {
                return self.select_tab(document, bindings, &tabs, control, item);
            }
            return false;
        }
        let Some(control) = closest(document, focus, &[COMBO_BOX, LIST_BOX, TREE_VIEW]) else {
            return false;
        };
        match kind(document, control) {
            Some(COMBO_BOX) => self.combo_key(document, bindings, control, command),
            Some(TREE_VIEW) => self.tree_key(document, bindings, control, command),
            _ => self.list_key(document, bindings, control, command),
        }
    }

    fn combo_key(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        combo: NodeId,
        command: Command,
    ) -> bool {
        match command {
            Command::Toggle | Command::Enter | Command::Space => {
                self.open_combo(document, bindings, combo);
                true
            }
            Command::Up | Command::Down => {
                if let Some(list) = combo_list(document, combo) {
                    self.list_key(document, bindings, list, command);
                }
                true
            }
            _ => false,
        }
    }

    fn open_combo_key(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        command: Command,
    ) -> bool {
        let list = self.popups[0].element;
        let combo = self.popups[0].owner;
        match command {
            Command::Up | Command::Down | Command::Home | Command::End => {
                let cursor = ListCursor::Active(active(document, list, LIST_ITEM));
                if let Some(row) =
                    bindings.and_then(|b| b.virtual_navigation(document, list, cursor, command))
                {
                    if let Some(row) = row {
                        self.activate(document, 0, Some(row));
                    }
                } else {
                    self.move_active(document, 0, command);
                }
                true
            }
            Command::Enter | Command::Space => {
                if let Some(item) = active(document, list, LIST_ITEM)
                    && !disabled(document, item)
                {
                    self.select(document, bindings, list, item);
                }
                self.close_from(document, 0);
                document.set_focus_to(combo);
                true
            }
            Command::Escape | Command::Toggle => {
                self.close_from(document, 0);
                document.set_focus_to(combo);
                true
            }
            Command::Tab => {
                self.close_from(document, 0);
                false
            }
            Command::Left | Command::Right => false,
        }
    }

    fn menu_key(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        level: usize,
        command: Command,
    ) -> bool {
        let popup = self.popups[level].element;
        let bar = kind(document, self.popups[0].owner)
            .filter(|kind| *kind == MENU_ITEM)
            .and_then(|_| closest(document, self.popups[0].owner, &[MENU_BAR]));
        match command {
            Command::Up | Command::Down | Command::Home | Command::End => {
                self.move_active(document, level, command);
            }
            Command::Right => match active(document, popup, MENU_ITEM)
                .filter(|item| !disabled(document, *item))
                .and_then(|item| submenu(document, item).map(|list| (item, list)))
            {
                Some((item, list)) => {
                    self.close_from(document, level + 1);
                    self.open(document, item, list, Placement::Beside(item));
                    self.move_active(document, level + 1, Command::Home);
                }
                None => {
                    if let Some(bar) = bar {
                        self.switch_bar(document, bar, true);
                    }
                }
            },
            Command::Left => {
                if level > 0 {
                    self.close_from(document, level);
                } else if let Some(bar) = bar {
                    self.switch_bar(document, bar, false);
                }
            }
            Command::Enter | Command::Space => {
                let Some(item) =
                    active(document, popup, MENU_ITEM).filter(|item| !disabled(document, *item))
                else {
                    return true;
                };
                match submenu(document, item) {
                    Some(list) => {
                        self.close_from(document, level + 1);
                        self.open(document, item, list, Placement::Beside(item));
                        self.move_active(document, level + 1, Command::Home);
                    }
                    None => {
                        let prevented = bindings.is_some_and(|bindings| {
                            bindings.handle_event(document, item, EventKind::Click)
                        });
                        if !prevented {
                            self.close_from(document, 0);
                        }
                    }
                }
            }
            Command::Escape => self.close_from(document, level),
            Command::Tab => {
                self.close_from(document, 0);
                return false;
            }
            Command::Toggle => return false,
        }
        true
    }

    fn list_key(
        &mut self,
        document: &mut HtmlDocument,
        mut bindings: Option<&mut BindingRuntime>,
        list: NodeId,
        command: Command,
    ) -> bool {
        if matches!(
            command,
            Command::Up | Command::Down | Command::Home | Command::End
        ) {
            let (owner, _) = selection_owners(document, bindings.as_deref(), list);
            let selected = self.selected_item(document, bindings.as_deref(), owner);
            let cursor = ListCursor::Selection(selected.as_ref());
            if let Some(result) = bindings
                .as_deref_mut()
                .and_then(|runtime| runtime.virtual_navigation(document, list, cursor, command))
            {
                if let Some(row) = result {
                    self.select(document, bindings, list, row);
                }
                return true;
            }
        }
        let candidates = enabled_items(document, list, LIST_ITEM);
        let current = selected(document, &candidates);
        let Some(index) = step(current, candidates.len(), command) else {
            return false;
        };
        self.select(document, bindings, list, candidates[index]);
        reveal(document, candidates[index]);
        true
    }

    fn tree_key(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        tree: NodeId,
        command: Command,
    ) -> bool {
        let Some(bindings) = bindings else {
            return false;
        };
        let rows = enabled_items(document, tree, TREE_ITEM);
        let current = selected(document, &rows);
        let index = match (command, current) {
            (Command::Right, Some(index)) => {
                let Some(state) = bindings.tree_row(rows[index]) else {
                    return true;
                };
                if state.branch && !state.expanded {
                    bindings.expand(rows[index], true);
                    return true;
                }
                if !state.branch {
                    return true;
                }
                (index + 1).min(rows.len() - 1)
            }
            (Command::Left, Some(index)) => {
                let Some(state) = bindings.tree_row(rows[index]) else {
                    return true;
                };
                if state.branch && state.expanded {
                    bindings.expand(rows[index], false);
                    return true;
                }
                let parent = rows[..index].iter().rposition(|row| {
                    bindings
                        .tree_row(*row)
                        .is_some_and(|row| row.depth + 1 == state.depth)
                });
                match parent {
                    Some(parent) => parent,
                    None => return true,
                }
            }
            (Command::Enter, Some(index)) => {
                toggle_row(bindings, rows[index], None);
                return true;
            }
            _ => match step(current, rows.len(), command) {
                Some(index) => index,
                None => return false,
            },
        };
        self.select(document, Some(bindings), tree, rows[index]);
        reveal(document, rows[index]);
        true
    }

    fn select(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        selection: NodeId,
        item: NodeId,
    ) {
        let value = item_value(document, bindings.as_deref(), item, selection);
        self.write_selection(document, bindings, selection, value, true);
    }

    fn select_tab(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        tabs: &Tabs,
        control: NodeId,
        item: NodeId,
    ) -> bool {
        let Some(value) = tabs.value(document, item) else {
            return false;
        };
        let notify = authored_selection(document, bindings.as_deref(), control)
            || attribute(document, item, "aria-selected") != Some("true");
        self.write_selection(
            document,
            bindings,
            control,
            Value::Text(value.to_owned()),
            notify,
        );
        document.set_focus_to(item);
        true
    }

    fn write_selection(
        &mut self,
        document: &mut HtmlDocument,
        mut bindings: Option<&mut BindingRuntime>,
        selection: NodeId,
        value: Value,
        notify: bool,
    ) {
        let (owner, target) = selection_owners(document, bindings.as_deref(), selection);
        let previous = self
            .selected_item(document, bindings.as_deref(), owner)
            .unwrap_or(Value::Null);
        let accepted = match bindings.as_deref_mut() {
            Some(bindings) if bindings.selection(owner).is_some() => bindings.select(owner, value),
            _ => {
                self.selections.entry(owner).or_default().local = Some(value);
                true
            }
        };
        self.dirty = true;
        self.sync(document, bindings.as_deref_mut());
        if notify
            && accepted
            && let Some(bindings) = bindings
            && let Some(current) = self.stored_selection(Some(bindings), owner)
        {
            match previous.equals(&current) {
                Ok(false) => {
                    bindings.handle_event(document, target, EventKind::Input);
                }
                Ok(true) => {}
                Err(message) => bindings.problems.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: "selection".into(),
                    markup: "value".into(),
                    message,
                }),
            }
        }
    }

    fn stored_selection(&self, bindings: Option<&BindingRuntime>, node: NodeId) -> Option<Value> {
        bindings
            .and_then(|bindings| bindings.selection(node))
            .cloned()
            .or_else(|| self.selections.get(&node)?.local.clone())
    }

    fn selected_item(
        &self,
        document: &HtmlDocument,
        bindings: Option<&BindingRuntime>,
        owner: NodeId,
    ) -> Option<Value> {
        self.stored_selection(bindings, owner)
            .or_else(|| attribute(document, owner, "value").map(|v| Value::Text(v.to_owned())))
            .filter(|value| !matches!(value, Value::Null))
    }

    fn open_combo(
        &mut self,
        document: &mut HtmlDocument,
        bindings: Option<&mut BindingRuntime>,
        combo: NodeId,
    ) {
        let Some(list) = combo_list(document, combo) else {
            return;
        };
        self.close_from(document, 0);
        self.open(
            document,
            combo,
            list,
            Placement::Below {
                anchor: combo,
                fit: true,
            },
        );
        if let Some(bindings) = bindings {
            let (owner, _) = selection_owners(document, Some(bindings), list);
            let value = self.selected_item(document, Some(bindings), owner);
            let cursor = ListCursor::Selection(value.as_ref());
            if let Some(row) = bindings.virtual_navigation(document, list, cursor, Command::Toggle)
            {
                self.activate(document, 0, row);
                return;
            }
        }
        let candidates = enabled_items(document, list, LIST_ITEM);
        let current = selected(document, &candidates).or((!candidates.is_empty()).then_some(0));
        self.activate(document, 0, current.map(|index| candidates[index]));
    }

    fn switch_bar(&mut self, document: &mut HtmlDocument, bar: NodeId, forward: bool) {
        let entries: Vec<NodeId> = items(document, bar, MENU_ITEM)
            .into_iter()
            .filter(|item| !disabled(document, *item) && submenu(document, *item).is_some())
            .collect();
        let Some(index) = entries
            .iter()
            .position(|item| *item == self.popups[0].owner)
        else {
            return;
        };
        let next = if forward {
            (index + 1) % entries.len()
        } else {
            (index + entries.len() - 1) % entries.len()
        };
        let item = entries[next];
        let Some(list) = submenu(document, item) else {
            return;
        };
        self.close_from(document, 0);
        self.open(
            document,
            item,
            list,
            Placement::Below {
                anchor: item,
                fit: false,
            },
        );
        self.move_active(document, 0, Command::Home);
    }

    fn open(
        &mut self,
        document: &mut HtmlDocument,
        owner: NodeId,
        element: NodeId,
        placement: Placement,
    ) {
        let mut popup = Popup::new(owner, element, placement);
        set(document, element, "open", Some(""));
        set(document, owner, "open", Some(""));
        popup.measure(document);
        self.popups.push(popup);
        self.dirty = true;
    }

    fn close_from(&mut self, document: &mut HtmlDocument, level: usize) {
        if level >= self.popups.len() {
            return;
        }
        if level == 0 {
            self.context_source = None;
        }
        for popup in self.popups.drain(level..).rev() {
            set(document, popup.element, "open", None);
            set(document, popup.owner, "open", None);
            popup.restore_style(document);
            let item_kind = popup_items(document, popup.element);
            for item in items(document, popup.element, item_kind) {
                set(document, item, "active", None);
            }
        }
        self.dirty = true;
    }

    fn level_of(&self, element: NodeId) -> Option<usize> {
        self.popups
            .iter()
            .position(|popup| popup.element == element)
    }

    fn activate(&mut self, document: &mut HtmlDocument, level: usize, item: Option<NodeId>) {
        let element = self.popups[level].element;
        let item_kind = popup_items(document, element);
        for other in items(document, element, item_kind) {
            set(
                document,
                other,
                "active",
                (Some(other) == item).then_some(""),
            );
        }
        if let Some(item) = item {
            reveal(document, item);
        }
    }

    fn move_active(&mut self, document: &mut HtmlDocument, level: usize, command: Command) {
        let Some(element) = self.popups.get(level).map(|popup| popup.element) else {
            return;
        };
        let item_kind = popup_items(document, element);
        let candidates = enabled_items(document, element, item_kind);
        let current = candidates
            .iter()
            .position(|item| attribute(document, *item, "active").is_some());
        let next = match (command, current) {
            (Command::Down, Some(index)) => Some((index + 1) % candidates.len()),
            (Command::Up, Some(index)) => Some((index + candidates.len() - 1) % candidates.len()),
            _ => step(current, candidates.len(), command),
        };
        self.activate(document, level, next.map(|index| candidates[index]));
    }
}

fn step(current: Option<usize>, count: usize, command: Command) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (command, current) {
        (Command::Home, _) | (Command::Down, None) => 0,
        (Command::End, _) | (Command::Up, None) => count - 1,
        (Command::Down, Some(index)) => (index + 1).min(count - 1),
        (Command::Up, Some(index)) => index.saturating_sub(1),
        _ => return None,
    })
}

fn toggle_row(bindings: &mut BindingRuntime, row: NodeId, expanded: Option<bool>) {
    if let Some(state) = bindings.tree_row(row)
        && state.branch
    {
        bindings.expand(row, expanded.unwrap_or(!state.expanded));
    }
}

fn item_value(
    document: &HtmlDocument,
    bindings: Option<&BindingRuntime>,
    item: NodeId,
    selection: NodeId,
) -> Value {
    match bindings {
        Some(bindings) => bindings.item_value(document, item, selection),
        None => dom::value(document, item),
    }
}

fn kind(document: &HtmlDocument, node: NodeId) -> Option<&'static str> {
    let name = &document.get_node(node)?.element_data()?.name.local;
    KINDS.into_iter().find(|kind| **name == **kind)
}

fn parent(document: &HtmlDocument, node: NodeId) -> Option<NodeId> {
    document.get_node(node)?.parent
}

fn closest(document: &HtmlDocument, node: NodeId, kinds: &[&str]) -> Option<NodeId> {
    let mut current = Some(node);
    while let Some(id) = current {
        if kind(document, id).is_some_and(|kind| kinds.contains(&kind)) {
            return Some(id);
        }
        current = parent(document, id);
    }
    None
}

pub(crate) fn is_popup(document: &HtmlDocument, node: NodeId) -> bool {
    match kind(document, node) {
        Some(MENU_LIST | CONTEXT_MENU) => true,
        Some(LIST_BOX) => {
            parent(document, node).is_some_and(|p| kind(document, p) == Some(COMBO_BOX))
        }
        _ => false,
    }
}

pub(crate) fn within(document: &HtmlDocument, node: NodeId, ancestor: NodeId) -> bool {
    let mut current = Some(node);
    while let Some(id) = current {
        if id == ancestor {
            return true;
        }
        current = parent(document, id);
    }
    false
}

fn container(document: &HtmlDocument, item: NodeId) -> Option<NodeId> {
    closest(document, parent(document, item)?, &CONTAINERS)
}

fn items(document: &HtmlDocument, container: NodeId, item_kind: &str) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut pending: Vec<NodeId> = document
        .get_node(container)
        .map(|node| node.children.iter().rev().copied().collect())
        .unwrap_or_default();
    while let Some(node) = pending.pop() {
        let Some(entry) = document.get_node(node) else {
            continue;
        };
        let kind = kind(document, node);
        if kind == Some(item_kind) {
            found.push(node);
        }
        if kind.is_some_and(|kind| CONTAINERS.contains(&kind)) {
            continue;
        }
        pending.extend(entry.children.iter().rev().copied());
    }
    found
}

fn enabled_items(document: &HtmlDocument, container: NodeId, item_kind: &str) -> Vec<NodeId> {
    items(document, container, item_kind)
        .into_iter()
        .filter(|item| !disabled(document, *item))
        .collect()
}

fn popup_items(document: &HtmlDocument, element: NodeId) -> &'static str {
    if kind(document, element) == Some(LIST_BOX) {
        LIST_ITEM
    } else {
        MENU_ITEM
    }
}

fn selected(document: &HtmlDocument, items: &[NodeId]) -> Option<usize> {
    items
        .iter()
        .position(|item| attribute(document, *item, "aria-selected") == Some("true"))
}

fn active(document: &HtmlDocument, container: NodeId, item_kind: &str) -> Option<NodeId> {
    items(document, container, item_kind)
        .into_iter()
        .find(|item| attribute(document, *item, "active").is_some())
}

fn submenu(document: &HtmlDocument, item: NodeId) -> Option<NodeId> {
    document
        .get_node(item)?
        .children
        .iter()
        .copied()
        .find(|child| kind(document, *child) == Some(MENU_LIST))
}

pub(crate) fn combo_list(document: &HtmlDocument, combo: NodeId) -> Option<NodeId> {
    let mut pending = vec![combo];
    while let Some(node) = pending.pop() {
        let entry = document.get_node(node)?;
        if node != combo && kind(document, node) == Some(LIST_BOX) {
            return Some(node);
        }
        if node != combo && kind(document, node) == Some(COMBO_BOX) {
            continue;
        }
        pending.extend(entry.children.iter().rev().copied());
    }
    None
}

fn authored_selection(
    document: &HtmlDocument,
    bindings: Option<&BindingRuntime>,
    node: NodeId,
) -> bool {
    attribute(document, node, "value").is_some()
        || bindings.and_then(|b| b.selection(node)).is_some()
}

fn selection_owners(
    document: &HtmlDocument,
    bindings: Option<&BindingRuntime>,
    list: NodeId,
) -> (NodeId, NodeId) {
    let Some(combo) = closest(document, list, &[COMBO_BOX])
        .filter(|combo| combo_list(document, *combo) == Some(list))
    else {
        return (list, list);
    };
    let [value, handler] = BindingRuntime::selection_owners(
        combo,
        list,
        selection_declarations(document, bindings, combo),
        selection_declarations(document, bindings, list),
    );
    (value, handler)
}

fn selection_declarations(
    document: &HtmlDocument,
    bindings: Option<&BindingRuntime>,
    node: NodeId,
) -> [bool; 2] {
    [
        authored_selection(document, bindings, node),
        bindings.is_some_and(|b| b.has_input_handler(node)),
    ]
}

fn disabled(document: &blitz_dom::BaseDocument, node: NodeId) -> bool {
    attribute(document, node, "disabled").is_some()
        || attribute(document, node, "aria-disabled") == Some("true")
}

fn reveal(document: &mut HtmlDocument, item: NodeId) {
    let Some(port) = dom::scroll_port(document, item) else {
        return;
    };
    let (Some((top, height)), Some((port_top, port_height))) = (
        dom::vertical_extent(document, item),
        dom::scrollport_extent(document, port),
    ) else {
        return;
    };
    let above = top - port_top;
    let below = above + height - port_height;
    if above < 0.0 {
        document.scroll_by(port, 0.0, above, ScrollBehavior::Instant);
    } else if below > 0.0 {
        document.scroll_by(port, 0.0, below, ScrollBehavior::Instant);
    }
}
