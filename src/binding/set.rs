use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::blueprint::{
    Blueprint, Compiler, ComponentInputSpec, EachSpec, EventKind, IfSpec, MENU_TARGET, Problem,
    SpecKind, node_at,
};
use super::eval::{Context, Dependency, Evaluator, List, ScopeNode, same_dependencies};
use super::expression::{Expr, Placeholder, Template, parse_placeholder};
use super::value::{ModelHost, ObjectRef, Value};
use crate::dom;
use crate::{DomAccess, Event};

mod tree;
mod virtualize;

use tree::{Tree, TreeEntry, TreeRow};
use virtualize::Virtual;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Target {
    Availability(NodeId),
    Value(usize),
    Block(usize),
    Property(usize),
    ComponentInput(usize),
}

struct ValueBinding {
    node: NodeId,
    attribute: Option<(Rc<str>, bool)>,
    template: Rc<Template>,
    markup: Rc<str>,
    context: Context,
    dependencies: Vec<Dependency>,
    applied: Option<Option<String>>,
    row_changed: bool,
}

struct PropertyBinding {
    node: NodeId,
    placeholder: Rc<Placeholder>,
    markup: Rc<str>,
    context: Context,
    dependencies: Vec<Dependency>,
    value: Value,
}

struct ComponentInput {
    node: NodeId,
    model: ObjectRef,
    name: Rc<str>,
    template: Rc<Template>,
    markup: Rc<str>,
    context: Context,
    dependencies: Vec<Dependency>,
    applied: Option<Value>,
}

enum EventAction {
    Command(Rc<Placeholder>),
    Write(Vec<Rc<str>>, usize),
}

enum Readback {
    Model,
    EditedText { rejected: bool },
    Checked { before: bool },
}

struct EventBinding {
    kind: EventKind,
    action: EventAction,
    markup: Rc<str>,
    context: Context,
}

struct Availability {
    event_index: Option<usize>,
    authored_disabled: Option<String>,
    command_disabled: bool,
    dependencies: Vec<Dependency>,
}

impl Availability {
    fn apply(&self, document: &mut HtmlDocument, node: NodeId) {
        let disabled = self
            .authored_disabled
            .as_deref()
            .or(self.command_disabled.then_some(""));
        dom::set_attribute(document, node, "disabled", disabled);
        if document
            .get_node(node)
            .and_then(|node| node.element_data())
            .is_some_and(|element| &*element.name.local == "menu-item")
        {
            dom::set_attribute(document, node, "aria-disabled", disabled.map(|_| "true"));
        }
    }
}

struct Entry {
    scope: Option<Rc<ScopeNode>>,
    nodes: Vec<NodeId>,
    targets: Vec<Target>,
}

enum BlockKind {
    Each(Rc<EachSpec>),
    If(Rc<IfSpec>),
}

struct Block {
    anchor: NodeId,
    kind: BlockKind,
    context: Context,
    dependencies: Vec<Dependency>,
    entries: Vec<Entry>,
    virtualized: Option<Virtual>,
    tree: Option<Tree>,
}

impl Block {
    fn problem(&self, message: String) -> Problem {
        let (source, markup) = match &self.kind {
            BlockKind::Each(spec) => ("attribute each", &spec.markup),
            BlockKind::If(spec) => ("attribute if", &spec.markup),
        };
        Problem {
            code: crate::DiagnosticCode::BindingReadFailed,
            component: None,
            source: source.to_owned(),
            markup: markup.to_string(),
            message,
        }
        .in_component(self.context.component_uri.as_deref())
    }
}

enum Content {
    List(Rc<EachSpec>, Option<List>),
    Tree(Rc<EachSpec>, Vec<TreeRow>),
    Shown(bool),
}

mod components;
mod dependencies;
mod instances;
use components::ComponentCatalog;
use dependencies::DependencyIndex;
use instances::{BindingInstances, DirtyQueue, SelectionCoordinator, TemplateInstances};

pub(crate) struct BindingRuntime {
    host: Rc<dyn ModelHost>,
    instances: BindingInstances,
    templates: TemplateInstances,
    dependencies: DependencyIndex,
    dirty: DirtyQueue,
    components: ComponentCatalog,
    selection: SelectionCoordinator,
    changes: ControlChanges,
    removed_nodes: bool,
    pub(crate) problems: Vec<Problem>,
}

#[derive(Default)]
pub(crate) struct ControlChanges {
    pub(crate) all: bool,
    pub(crate) subtrees: HashSet<NodeId>,
}

impl BindingRuntime {
    pub(crate) fn bind(
        document: &mut HtmlDocument,
        host: Rc<dyn ModelHost>,
        root: Value,
        components: &[(String, String)],
        problems: Vec<Problem>,
    ) -> Self {
        let mut set = Self {
            host,
            instances: BindingInstances::default(),
            templates: TemplateInstances::default(),
            dependencies: DependencyIndex::default(),
            dirty: DirtyQueue::default(),
            components: ComponentCatalog::default(),
            selection: SelectionCoordinator::default(),
            changes: ControlChanges {
                all: true,
                subtrees: HashSet::new(),
            },
            removed_nodes: false,
            problems,
        };
        let parameters = set.components.load(&mut set.problems, document, components);
        let root_node = document.root_node().id;
        let blueprint = Compiler {
            components: &parameters,
            problems: &mut set.problems,
        }
        .compile(document, vec![root_node]);
        let context = Context {
            root,
            scope: None,
            component_uri: None,
            component_path: Rc::default(),
        };
        set.instantiate(document, &blueprint, &[root_node], &context);
        set
    }

    pub(crate) fn component_links(
        document: &HtmlDocument,
        problems: &mut Vec<Problem>,
    ) -> Vec<String> {
        let mut links = Vec::new();
        for (_, node) in document.tree().iter() {
            let Some(element) = node.element_data() else {
                continue;
            };
            if &*element.name.local != "link"
                || !element
                    .attr(blitz_dom::LocalName::from("rel"))
                    .is_some_and(|rel| rel.eq_ignore_ascii_case("component"))
            {
                continue;
            }
            if let Some(href) = element.attr(blitz_dom::LocalName::from("href")) {
                match document.url().join(href) {
                    Ok(uri) => links.push(uri.to_string()),
                    Err(error) => problems.push(Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: "component file".to_owned(),
                        markup: href.to_owned(),
                        message: error.to_string(),
                    }),
                }
            }
        }
        links
    }

    pub(crate) fn invalidate(&mut self, object: u64, property: Option<&str>) {
        self.dependencies
            .invalidate(&mut self.dirty, object, property);
    }

    pub(crate) fn has_pending_changes(&self) -> bool {
        !self.dirty.is_empty()
    }

    pub(crate) fn prune_missing(&mut self, document: &mut HtmlDocument) {
        self.removed_nodes = false;
        let mut removed = self.instances.missing_targets(document);
        for (id, block) in self.templates.blocks.entries() {
            if document.get_node(block.anchor).is_none() {
                removed.push(Target::Block(id));
            }
        }
        for target in removed {
            self.remove_target(document, target);
            self.changes.all = true;
        }
        for id in self.templates.blocks.ids() {
            let Some(mut block) = self.templates.blocks.get_mut(id).and_then(Option::take) else {
                continue;
            };
            if block
                .virtualized
                .as_ref()
                .is_some_and(|virtualized| virtualized.missing(document))
            {
                if let Some(virtualized) = block.virtualized.take() {
                    virtualized.remove(document);
                }
                for entry in std::mem::take(&mut block.entries) {
                    self.remove_entry(document, entry);
                }
                if let BlockKind::Each(spec) = &block.kind {
                    block.virtualized = spec.item_height.map(Virtual::new);
                }
                self.dirty.push(Target::Block(id));
            }
            let mut entries = Vec::with_capacity(block.entries.len());
            for entry in std::mem::take(&mut block.entries) {
                if entry
                    .nodes
                    .iter()
                    .any(|node| document.get_node(*node).is_none())
                {
                    self.remove_entry(document, entry);
                    self.dirty.push(Target::Block(id));
                } else {
                    entries.push(entry);
                }
            }
            block.entries = entries;
            self.templates.blocks[id] = Some(block);
        }
        let missing: HashSet<_> = self
            .instances
            .events
            .keys()
            .chain(self.templates.items.keys())
            .chain(self.instances.menus.keys())
            .chain(self.templates.rows.keys())
            .chain(self.selection.conflict_nodes())
            .copied()
            .filter(|&node| document.get_node(node).is_none())
            .collect();
        self.detach_nodes(missing);
    }

    pub(crate) fn prune_events(&mut self, document: &mut HtmlDocument) {
        if self.removed_nodes {
            self.prune_missing(document);
        }
    }

    pub(crate) fn flush_focus(&mut self, document: &mut HtmlDocument) -> bool {
        let mut handled = false;
        while let Some(event) = document.pop_focus_event() {
            let mut snapshot = Event::from_dom(&event);
            self.dispatch_event(document, event.data.kind(), &mut snapshot, event.bubbles);
            handled |= snapshot.current_target != 0;
        }
        self.prune_events(document);
        handled
    }

    pub(crate) fn take_changes(&mut self) -> ControlChanges {
        std::mem::take(&mut self.changes)
    }

    pub(crate) fn refresh(&mut self, document: &mut HtmlDocument) {
        while !self.dirty.is_empty() {
            let batch = self.dirty.drain();
            for target in &batch {
                if let Target::Block(id) = target {
                    self.refresh_block(document, *id);
                }
            }
            for target in &batch {
                match target {
                    Target::Availability(node) => self.refresh_availability(document, *node),
                    Target::Value(id) => self.read_value(document, *id, Readback::Model),
                    Target::Property(id) => self.invalidate_selection(*id),
                    Target::ComponentInput(id) => self.refresh_input(*id),
                    Target::Block(_) => {}
                }
            }
        }
        self.reconcile_radios(document);
    }

    pub(crate) fn handle_event(
        &mut self,
        document: &mut HtmlDocument,
        target: NodeId,
        kind: EventKind,
    ) -> bool {
        let mut event = Event::synthetic(kind, target.as_u64());
        self.dispatch_event(document, kind, &mut event, kind == EventKind::Click);
        event.default_prevented
    }

    pub(crate) fn dispatch_event(
        &mut self,
        document: &mut HtmlDocument,
        kind: EventKind,
        event: &mut Event,
        bubbles: bool,
    ) {
        let target = NodeId::from_u64(event.target);
        let radio_written = if kind == EventKind::Input
            && let Some(group) = document.take_radio_activation(target)
        {
            self.write_radio_group(document, target, &group);
            true
        } else {
            false
        };
        let mut node = Some(target);
        while let Some(id) = node {
            if document.get_node(id).is_none() {
                return;
            }
            let mut indices: Vec<usize> = self.instances
                .events
                .get(&id)
                .into_iter()
                .flat_map(|events| events.iter().enumerate())
                .filter_map(|(index, event)| {
                    let group_write = radio_written
                        && matches!(event.action, EventAction::Write(_, id) if self.is_checked_binding(id));
                    (event.kind == kind && !group_write).then_some(index)
                })
                .collect();
            if !indices.is_empty() {
                indices.sort_by_key(|index| {
                    matches!(
                        self.instances.events[&id][*index].action,
                        EventAction::Command(_)
                    )
                });
                event.current_target = id.as_u64();
                for index in indices {
                    if document.get_node(id).is_none() {
                        break;
                    }
                    if let Err(message) = self.run_event(document, id, index, event) {
                        let binding = &self.instances.events[&id][index];
                        self.problems.push(
                            Problem {
                                code: match binding.action {
                                    EventAction::Write(..) => {
                                        crate::DiagnosticCode::BindingWriteFailed
                                    }
                                    EventAction::Command(_) => crate::DiagnosticCode::CommandFailed,
                                },
                                component: None,
                                source: format!("event {kind:?}"),
                                markup: binding.markup.to_string(),
                                message,
                            }
                            .in_component(binding.context.component_uri.as_deref()),
                        );
                    }
                }
                return;
            }
            if !bubbles {
                return;
            }
            node = document.get_node(id).and_then(|node| node.parent);
        }
    }

    pub(crate) fn has_input_handler(&self, node: NodeId) -> bool {
        self.instances.events.get(&node).is_some_and(|events| {
            events
                .iter()
                .any(|e| e.kind == EventKind::Input && matches!(e.action, EventAction::Command(_)))
        })
    }

    fn is_checked_binding(&self, id: usize) -> bool {
        self.instances.values[id]
            .as_ref()
            .and_then(|value| value.attribute.as_ref())
            .is_some_and(|(name, _)| name.as_ref() == "checked")
    }

    fn checked_bindings(&self) -> HashMap<NodeId, usize> {
        self.instances
            .values
            .entries()
            .filter_map(|(id, binding)| self.is_checked_binding(id).then_some((binding.node, id)))
            .collect()
    }

    fn write_radio_group(
        &mut self,
        document: &mut HtmlDocument,
        target: NodeId,
        group: &[(NodeId, bool)],
    ) {
        let checked = self.checked_bindings();
        let peers = group
            .iter()
            .filter_map(|&(peer, was_checked)| was_checked.then_some(peer));
        for node in peers.chain(std::iter::once(target)) {
            let Some(binding) = checked
                .get(&node)
                .and_then(|&id| self.instances.values[id].as_ref())
            else {
                continue;
            };
            let Some(Placeholder {
                expr: Expr::Path(path),
                two_way: true,
            }) = binding.template.single()
            else {
                continue;
            };
            let mut deps = Vec::new();
            let mut evaluator = Evaluator {
                host: &*self.host,
                dependencies: &mut deps,
            };
            if let Err(message) = write_path(
                &mut evaluator,
                path,
                &binding.context,
                &Value::Text((node == target).to_string()),
            ) {
                self.problems.push(
                    Problem {
                        code: crate::DiagnosticCode::BindingWriteFailed,
                        component: None,
                        source: "attribute checked".into(),
                        markup: binding.markup.to_string(),
                        message,
                    }
                    .in_component(binding.context.component_uri.as_deref()),
                );
                break;
            }
        }
        for &(node, before) in group {
            let Some(&id) = checked.get(&node) else {
                continue;
            };
            let binding = self.instances.values[id].as_mut().unwrap();
            if binding.template.single().is_some_and(|p| p.two_way) {
                self.read_value(document, id, Readback::Checked { before });
            } else {
                binding.applied = Some((node == target).then(String::new));
            }
        }
        if document.take_radio_groups_dirty() {
            self.reconcile_checked(document, &checked);
        }
    }

    pub(crate) fn reconcile_radios(&mut self, document: &mut HtmlDocument) {
        if document.take_radio_groups_dirty() {
            self.reconcile_checked(document, &self.checked_bindings());
        }
    }

    fn reconcile_checked(&mut self, document: &mut HtmlDocument, checked: &HashMap<NodeId, usize>) {
        let conflicts = document.reconcile_radio_groups(|node| {
            let id = *checked.get(&node)?;
            self.instances.values[id]
                .as_ref()?
                .applied
                .as_ref()
                .map(Option::is_some)
        });
        for node in conflicts {
            let uri = checked
                .get(&node)
                .and_then(|&id| self.instances.values[id].as_ref())
                .and_then(|binding| binding.context.component_uri.as_deref());
            self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::BindingWriteFailed,
                    component: None,
                    source: "radio group".to_owned(),
                    markup: node.as_u64().to_string(),
                    message: "multiple checked values; the first radio in document order wins"
                        .to_owned(),
                }
                .in_component(uri),
            );
        }
    }

    fn run_event(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        index: usize,
        snapshot: &mut Event,
    ) -> Result<(), String> {
        let event = &self.instances.events[&node][index];
        let mut dependencies = Vec::new();
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut dependencies,
        };
        match &event.action {
            EventAction::Write(path, binding) => {
                let text = snapshot.value.as_str();
                let binding = *binding;
                let result = write_path(
                    &mut evaluator,
                    path,
                    &event.context,
                    &Value::Text(text.to_owned()),
                );
                let mode = if self.is_checked_binding(binding) {
                    Readback::Checked {
                        before: text != "true",
                    }
                } else {
                    Readback::EditedText {
                        rejected: result.is_err(),
                    }
                };
                self.read_value(document, binding, mode);
                result
            }
            EventAction::Command(placeholder) => {
                let (command, parameter) =
                    command(&mut evaluator, &placeholder.expr, &event.context)?;
                let id = command_object(&command)?.id();
                if self.host.can_execute(id, &parameter)? {
                    let mut access = DomAccess::new(document);
                    let result = self
                        .host
                        .execute_event(id, &parameter, snapshot, &mut access);
                    self.removed_nodes |= access.has_removed_nodes();
                    result?;
                }
                Ok(())
            }
        }
    }

    fn refresh_availability(&mut self, document: &mut HtmlDocument, node: NodeId) {
        self.changes.subtrees.insert(node);
        let Some(mut state) = self.instances.availability.remove(&node) else {
            return;
        };
        let mut dependencies = Vec::new();
        let applies = document
            .get_node(node)
            .and_then(|node| node.element_data())
            .is_some_and(|element| {
                &*element.name.local != "input"
                    || dom::attribute(document, node, "type").is_some_and(|kind| {
                        ["button", "submit", "reset"]
                            .iter()
                            .any(|name| kind.eq_ignore_ascii_case(name))
                    })
            });
        state.command_disabled = if let Some(index) = state.event_index.filter(|_| applies) {
            let event = &self.instances.events[&node][index];
            let EventAction::Command(placeholder) = &event.action else {
                unreachable!("availability only tracks click commands");
            };
            let mut evaluator = Evaluator {
                host: &*self.host,
                dependencies: &mut dependencies,
            };
            let result = command(&mut evaluator, &placeholder.expr, &event.context).and_then(
                |(action, payload)| {
                    let object = command_object(&action)?;
                    dependencies.push(Dependency::Property(object.clone(), Rc::from("")));
                    self.host.can_execute(object.id(), &payload)
                },
            );
            match result {
                Ok(enabled) => !enabled,
                Err(message) => {
                    self.problems.push(
                        Problem {
                            code: crate::DiagnosticCode::CommandFailed,
                            component: None,
                            source: "event Click".to_owned(),
                            markup: event.markup.to_string(),
                            message,
                        }
                        .in_component(event.context.component_uri.as_deref()),
                    );
                    true
                }
            }
        } else {
            applies
        };
        state.apply(document, node);
        self.dependencies.reindex(
            Target::Availability(node),
            &state.dependencies,
            &dependencies,
        );
        state.dependencies = dependencies;
        self.instances.availability.insert(node, state);
    }

    pub(crate) fn selection(&self, node: NodeId) -> Option<&Value> {
        let id = *self.selection.selections.get(&node)?;
        self.instances.properties[id]
            .as_ref()
            .map(|binding| &binding.value)
    }

    pub(crate) fn select(&mut self, node: NodeId, value: Value) -> bool {
        let Some(&id) = self.selection.selections.get(&node) else {
            return false;
        };
        let Some(binding) = self.instances.properties[id].as_mut() else {
            return false;
        };
        self.changes.subtrees.insert(node);
        if !binding.placeholder.two_way {
            binding.value = value;
            return true;
        }
        let Expr::Path(path) = &binding.placeholder.expr else {
            return false;
        };
        let mut dependencies = Vec::new();
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut dependencies,
        };
        let result = write_path(&mut evaluator, path, &binding.context, &value);
        let accepted = result.is_ok();
        if let Err(message) = result {
            self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::BindingWriteFailed,
                    component: None,
                    source: "attribute value".to_owned(),
                    markup: binding.markup.to_string(),
                    message,
                }
                .in_component(binding.context.component_uri.as_deref()),
            );
        }
        self.refresh_property(id) && accepted
    }

    fn row_scopes<'a>(
        &'a self,
        document: &'a blitz_dom::BaseDocument,
        node: NodeId,
    ) -> impl Iterator<Item = &'a ScopeNode> + 'a {
        std::iter::successors(Some(node), |&id| document.get_node(id)?.parent)
            .filter_map(|id| {
                self.templates
                    .items
                    .get(&id)
                    .or_else(|| self.templates.inherited.get(&id))
            })
            .map(Rc::as_ref)
    }

    pub(crate) fn item_value(&self, document: &HtmlDocument, item: NodeId, until: NodeId) -> Value {
        // A conditional item can inherit the row containing the list itself.
        if let Some(row) = self.row_scopes(document, item).next()
            && self
                .row_scopes(document, until)
                .next()
                .is_none_or(|outer| outer.id != row.id)
        {
            return row.value.borrow().clone();
        }
        dom::value(document, item)
    }

    pub(crate) fn entry_value(&self, document: &HtmlDocument, node: NodeId) -> Value {
        self.row_scopes(document, node)
            .next()
            .map_or(Value::Null, |row| row.value.borrow().clone())
    }

    pub(crate) fn set_menu_target(&mut self, menu: NodeId, target: Value) {
        let Some(scope) = self.instances.menus.get(&menu) else {
            return;
        };
        if scope.value.borrow().is_identical(&target) {
            return;
        }
        *scope.value.borrow_mut() = target;
        if let Some(targets) = self.dependencies.scopes.get(&scope.id) {
            self.dirty.extend(targets.iter().copied());
        }
    }

    fn instantiate(
        &mut self,
        document: &mut HtmlDocument,
        blueprint: &Blueprint,
        roots: &[NodeId],
        context: &Context,
    ) -> Vec<Target> {
        let mut targets = Vec::new();
        let nodes: Vec<Option<NodeId>> = blueprint
            .specs
            .iter()
            .map(|spec| {
                roots
                    .get(spec.root)
                    .and_then(|root| node_at(document, *root, &spec.path))
            })
            .collect();
        for (spec, node) in blueprint.specs.iter().zip(nodes) {
            let Some(node) = node else {
                continue;
            };
            match &spec.kind {
                SpecKind::Text { template, markup } => {
                    targets.push(self.add_value(document, node, None, template, markup, context));
                }
                SpecKind::Attribute {
                    name,
                    template,
                    markup,
                    boolean,
                } => {
                    let target = self.add_value(
                        document,
                        node,
                        Some((Rc::clone(name), *boolean)),
                        template,
                        markup,
                        context,
                    );
                    targets.push(target);
                    if let Some(Placeholder {
                        expr: Expr::Path(path),
                        two_way: true,
                    }) = template.single()
                        && let Target::Value(id) = target
                    {
                        self.instances
                            .events
                            .entry(node)
                            .or_default()
                            .push(EventBinding {
                                kind: EventKind::Input,
                                action: EventAction::Write(path.clone(), id),
                                markup: Rc::clone(markup),
                                context: context.clone(),
                            });
                    }
                }
                SpecKind::Event {
                    kind,
                    placeholder,
                    markup,
                } => {
                    let event_index = placeholder.as_ref().map(|placeholder| {
                        let events = self.instances.events.entry(node).or_default();
                        let index = events.len();
                        events.push(EventBinding {
                            kind: *kind,
                            action: EventAction::Command(Rc::clone(placeholder)),
                            markup: Rc::clone(markup),
                            context: context.clone(),
                        });
                        index
                    });
                    if *kind == EventKind::Click
                        && document
                            .get_node(node)
                            .and_then(|node| node.element_data())
                            .is_some_and(|element| {
                                matches!(&*element.name.local, "button" | "input" | "menu-item")
                            })
                    {
                        self.instances.availability.insert(
                            node,
                            Availability {
                                event_index,
                                authored_disabled: dom::attribute(document, node, "disabled")
                                    .map(str::to_owned),
                                command_disabled: false,
                                dependencies: Vec::new(),
                            },
                        );
                        targets.push(Target::Availability(node));
                        self.dirty.push(Target::Availability(node));
                    }
                }
                SpecKind::Property {
                    placeholder,
                    markup,
                } => targets.push(self.add_property(document, node, placeholder, markup, context)),
                SpecKind::Each(spec) => {
                    let kind = BlockKind::Each(Rc::clone(spec));
                    targets.push(self.add_block(document, node, kind, context));
                }
                SpecKind::If(spec) => {
                    let kind = BlockKind::If(Rc::clone(spec));
                    targets.push(self.add_block(document, node, kind, context));
                }
                SpecKind::Component { tag, inputs } => {
                    targets.extend(self.add_component(document, node, tag, inputs, context));
                }
                SpecKind::Menu(blueprint) => {
                    targets.extend(self.add_menu(document, node, blueprint, context));
                }
            }
        }
        targets
    }

    fn add_component(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        tag: &Rc<str>,
        inputs: &[ComponentInputSpec],
        parent: &Context,
    ) -> Vec<Target> {
        let Some((uri, blueprint)) = self.components.entries.get(tag.as_ref()).cloned() else {
            return Vec::new();
        };
        if let Some(start) = parent
            .component_path
            .iter()
            .position(|ancestor| ancestor == tag)
        {
            let cycle = parent.component_path[start..].join(" → ");
            self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: "component".to_owned(),
                    markup: tag.to_string(),
                    message: format!("Component cycle: {cycle} → {tag}"),
                }
                .in_component(parent.component_uri.as_deref()),
            );
            return Vec::new();
        }
        let attributes: Vec<(String, String)> = document
            .get_node(node)
            .and_then(|node| node.element_data())
            .map(|element| {
                element
                    .attrs
                    .iter()
                    .map(|attribute| (attribute.name.local.to_string(), attribute.value.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let model = match self.host.create_component(tag, &attributes) {
            Ok(Some(model)) => model,
            Ok(None) => {
                self.problems.push(
                    Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: "component".to_owned(),
                        markup: tag.to_string(),
                        message: "no component model is registered for this element".to_owned(),
                    }
                    .in_component(parent.component_uri.as_deref()),
                );
                return Vec::new();
            }
            Err(message) => {
                self.problems.push(
                    Problem {
                        code: crate::DiagnosticCode::BindingReadFailed,
                        component: None,
                        source: "component".to_owned(),
                        markup: tag.to_string(),
                        message,
                    }
                    .in_component(parent.component_uri.as_deref()),
                );
                return Vec::new();
            }
        };
        let mut targets = Vec::new();
        if let Value::Object(object) = &model {
            for input in inputs {
                targets.push(self.add_input(node, object, input, parent));
            }
        } else if !inputs.is_empty() {
            self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: "component".to_owned(),
                    markup: tag.to_string(),
                    message: "component parameters require an object model".to_owned(),
                }
                .in_component(parent.component_uri.as_deref()),
            );
        }
        let mut mutator = document.mutate();
        let clones: Vec<NodeId> = blueprint
            .roots
            .iter()
            .map(|root| mutator.deep_clone_node(*root))
            .collect();
        mutator.append_children(node, &clones);
        drop(mutator);
        let context = Context {
            component_uri: Some(uri),
            component_path: parent
                .component_path
                .iter()
                .cloned()
                .chain([Rc::clone(tag)])
                .collect(),
            root: model,
            scope: None,
        };
        targets.extend(self.instantiate(document, &blueprint, &clones, &context));
        targets
    }

    fn add_menu(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        blueprint: &Blueprint,
        context: &Context,
    ) -> Vec<Target> {
        let roots = document
            .get_node(node)
            .map(|node| node.children.to_vec())
            .unwrap_or_default();
        let scope = self
            .templates
            .scope(Rc::from(MENU_TARGET), Value::Null, context.scope.clone());
        self.instances.menus.insert(node, Rc::clone(&scope));
        let context = Context {
            scope: Some(scope),
            ..context.clone()
        };
        self.instantiate(document, blueprint, &roots, &context)
    }

    fn add_input(
        &mut self,
        node: NodeId,
        model: &ObjectRef,
        input: &ComponentInputSpec,
        context: &Context,
    ) -> Target {
        let binding = ComponentInput {
            node,
            model: model.clone(),
            name: Rc::clone(&input.name),
            template: Rc::clone(&input.template),
            markup: Rc::clone(&input.markup),
            context: context.clone(),
            dependencies: Vec::new(),
            applied: None,
        };
        let id = self.instances.inputs.attach(binding);
        self.refresh_input(id);
        Target::ComponentInput(id)
    }

    fn refresh_input(&mut self, id: usize) {
        let Some(mut binding) = self.instances.inputs.get_mut(id).and_then(Option::take) else {
            return;
        };
        let capacity = binding.dependencies.len();
        let previous = std::mem::replace(&mut binding.dependencies, Vec::with_capacity(capacity));
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut binding.dependencies,
        };
        let result = match binding.template.single() {
            Some(placeholder) => evaluator.evaluate(&placeholder.expr, &binding.context),
            None => evaluator
                .render(&binding.template, &binding.context)
                .map(Value::Text),
        };
        self.dependencies
            .reindex(Target::ComponentInput(id), &previous, &binding.dependencies);
        drop(previous);
        let result = result.and_then(|value| {
            if !binding
                .applied
                .as_ref()
                .is_some_and(|applied| applied.is_identical(&value))
            {
                self.host
                    .set_property(binding.model.id(), &binding.name, &value)?;
                self.invalidate(binding.model.id(), Some(&binding.name));
                binding.applied = Some(value);
                self.changes.subtrees.insert(binding.node);
            }
            Ok(())
        });
        if let Err(message) = result {
            self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::BindingWriteFailed,
                    component: None,
                    source: format!("component parameter {}", binding.name),
                    markup: binding.markup.to_string(),
                    message,
                }
                .in_component(binding.context.component_uri.as_deref()),
            );
        }
        self.instances.inputs[id] = Some(binding);
    }

    fn add_value(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        attribute: Option<(Rc<str>, bool)>,
        template: &Rc<Template>,
        markup: &Rc<str>,
        context: &Context,
    ) -> Target {
        let binding = ValueBinding {
            node,
            attribute,
            template: Rc::clone(template),
            markup: Rc::clone(markup),
            context: context.clone(),
            dependencies: Vec::new(),
            applied: None,
            row_changed: false,
        };
        let id = self.instances.values.attach(binding);
        self.read_value(document, id, Readback::Model);
        Target::Value(id)
    }

    fn add_property(
        &mut self,
        document: &HtmlDocument,
        node: NodeId,
        placeholder: &Rc<Placeholder>,
        markup: &Rc<str>,
        context: &Context,
    ) -> Target {
        let binding = PropertyBinding {
            node,
            placeholder: Rc::clone(placeholder),
            markup: Rc::clone(markup),
            context: context.clone(),
            dependencies: Vec::new(),
            value: Value::Null,
        };
        let id = self.instances.properties.attach(binding);
        self.selection.attach(document, node, id);
        self.invalidate_selection(id);
        Target::Property(id)
    }

    fn add_block(
        &mut self,
        document: &mut HtmlDocument,
        anchor: NodeId,
        kind: BlockKind,
        context: &Context,
    ) -> Target {
        let (virtualized, tree) = match &kind {
            BlockKind::Each(spec) => (
                spec.item_height.map(Virtual::new),
                spec.children.is_some().then(Tree::default),
            ),
            BlockKind::If(_) => (None, None),
        };
        let block = Block {
            anchor,
            kind,
            context: context.clone(),
            dependencies: Vec::new(),
            entries: Vec::new(),
            virtualized,
            tree,
        };
        let id = self.templates.blocks.attach(block);
        self.refresh_block(document, id);
        Target::Block(id)
    }

    fn read_value(&mut self, document: &mut HtmlDocument, id: usize, mode: Readback) {
        let Some(mut binding) = self.instances.values.get_mut(id).and_then(Option::take) else {
            return;
        };
        let capacity = binding.dependencies.len();
        let previous = std::mem::replace(&mut binding.dependencies, Vec::with_capacity(capacity));
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut binding.dependencies,
        };
        let result = match (&binding.attribute, binding.template.single()) {
            (Some((_, true)), Some(placeholder)) => evaluator
                .evaluate(&placeholder.expr, &binding.context)
                .map(|value| value.is_true().then(String::new)),
            _ => evaluator
                .render(&binding.template, &binding.context)
                .map(Some),
        };
        self.dependencies
            .reindex(Target::Value(id), &previous, &binding.dependencies);
        drop(previous);
        let name = binding.attribute.as_ref().map(|(name, _)| name.as_ref());
        let native_input = matches!(name, Some("value" | "checked"))
            && document
                .get_node(binding.node)
                .and_then(|node| node.element_data())
                .is_some_and(|el| matches!(&*el.name.local, "input" | "textarea"));
        match result {
            Ok(_) if matches!(mode, Readback::EditedText { rejected: true }) => {
                binding.applied = None;
            }
            Ok(value) if native_input || binding.applied.as_ref() != Some(&value) => {
                if name == Some("disabled")
                    && let Some(state) = self.instances.availability.get_mut(&binding.node)
                {
                    state.authored_disabled.clone_from(&value);
                    state.apply(document, binding.node);
                } else {
                    apply(document, &binding, value.as_deref());
                    self.changes.subtrees.insert(binding.node);
                    if name == Some("type")
                        && self.instances.availability.contains_key(&binding.node)
                    {
                        self.dirty.push(Target::Availability(binding.node));
                    }
                }
                binding.applied = Some(value);
            }
            Ok(_) => {}
            Err(message) => {
                match mode {
                    Readback::Checked { before } => {
                        let checked = binding.applied.as_ref().map_or(before, Option::is_some);
                        apply(document, &binding, checked.then_some(""));
                    }
                    Readback::EditedText { .. } => binding.applied = None,
                    Readback::Model
                        if binding.row_changed
                            && (name.is_none()
                                || name == Some("value")
                                    && document
                                        .get_node(binding.node)
                                        .and_then(|node| node.element_data())
                                        .is_some_and(|element| element.is_text_input())) =>
                    {
                        apply(document, &binding, Some(""));
                        binding.applied = None;
                    }
                    Readback::Model => {}
                }
                self.problems.push(
                    Problem {
                        code: crate::DiagnosticCode::BindingReadFailed,
                        component: None,
                        source: match &binding.attribute {
                            Some((name, _)) => format!("attribute {name}"),
                            None => "text".to_owned(),
                        },
                        markup: binding.markup.to_string(),
                        message,
                    }
                    .in_component(binding.context.component_uri.as_deref()),
                );
            }
        }
        binding.row_changed = false;
        self.instances.values[id] = Some(binding);
    }

    fn invalidate_selection(&mut self, id: usize) {
        if self.selection.defer(id) {
            if let Some(binding) = &self.instances.properties[id] {
                self.changes.subtrees.insert(binding.node);
            }
        } else {
            self.refresh_property(id);
        }
    }

    pub(crate) fn selection_owners(
        combo: NodeId,
        list: NodeId,
        outer: [bool; 2],
        inner: [bool; 2],
    ) -> [NodeId; 2] {
        SelectionCoordinator::owners(combo, list, outer, inner)
    }

    pub(crate) fn sync_combo(
        &mut self,
        combo: NodeId,
        markup: &str,
        outer: [bool; 2],
        inner: [bool; 2],
    ) {
        let conflicts = self.selection.conflicts(combo, outer, inner);
        for (name, report) in ["value", "input"].into_iter().zip(conflicts) {
            if report {
                self.problems.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: format!("combo-box {name}"),
                    markup: markup.to_owned(),
                    message: format!(
                        "the inner list-box also declares {name}; its declaration takes precedence"
                    ),
                });
            }
        }
        let shadowed = inner[0];
        let Some(&id) = self.selection.selections.get(&combo) else {
            return;
        };
        let Some(binding) = self.instances.properties[id].as_mut() else {
            return;
        };
        if shadowed {
            binding.value = Value::Null;
            self.selection.defer(id);
            let previous = std::mem::take(&mut binding.dependencies);
            self.dependencies.unindex(Target::Property(id), &previous);
        } else if self.selection.take_pending(id) {
            self.refresh_property(id);
        }
    }

    fn refresh_property(&mut self, id: usize) -> bool {
        let Some(mut binding) = self.instances.properties.get_mut(id).and_then(Option::take) else {
            return false;
        };
        let capacity = binding.dependencies.len();
        let previous = std::mem::replace(&mut binding.dependencies, Vec::with_capacity(capacity));
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut binding.dependencies,
        };
        let result = evaluator.evaluate(&binding.placeholder.expr, &binding.context);
        self.dependencies
            .reindex(Target::Property(id), &previous, &binding.dependencies);
        drop(previous);
        let read = result.is_ok();
        match result {
            Ok(value) => {
                if !value.is_identical(&binding.value) {
                    binding.value = value;
                    self.changes.subtrees.insert(binding.node);
                }
            }
            Err(message) => self.problems.push(
                Problem {
                    code: crate::DiagnosticCode::BindingReadFailed,
                    component: None,
                    source: "attribute value".to_owned(),
                    markup: binding.markup.to_string(),
                    message,
                }
                .in_component(binding.context.component_uri.as_deref()),
            ),
        }
        self.instances.properties[id] = Some(binding);
        read
    }

    fn refresh_block(&mut self, document: &mut HtmlDocument, id: usize) {
        let Some(mut block) = self.templates.blocks.get_mut(id).and_then(Option::take) else {
            return;
        };
        let capacity = block.dependencies.len();
        let previous = std::mem::replace(&mut block.dependencies, Vec::with_capacity(capacity));
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut block.dependencies,
        };
        let content = match &block.kind {
            BlockKind::Each(spec) => evaluator
                .evaluate(&spec.collection, &block.context)
                .and_then(|collection| evaluator.list(&collection))
                .and_then(|list| match (&spec.children, &block.tree) {
                    (Some(children), Some(tree)) => tree
                        .rows(&mut evaluator, spec, children, &block.context, list)
                        .map(|rows| Content::Tree(Rc::clone(spec), rows)),
                    _ => Ok(Content::List(Rc::clone(spec), list)),
                }),
            BlockKind::If(spec) => evaluator
                .evaluate(&spec.condition, &block.context)
                .map(|condition| Content::Shown(condition.is_true())),
        };
        self.dependencies
            .reindex(Target::Block(id), &previous, &block.dependencies);
        drop(previous);
        let result = match content {
            Ok(Content::Shown(shown)) => {
                self.refresh_condition(document, &mut block, shown);
                Ok(())
            }
            Ok(Content::Tree(spec, rows)) => {
                self.refresh_tree(document, &mut block, id, &spec, rows);
                Ok(())
            }
            Ok(Content::List(spec, list)) if block.virtualized.is_some() => {
                self.refresh_virtual(document, &mut block, &spec, list)
            }
            Ok(Content::List(spec, list)) => {
                self.refresh_entries(document, &mut block, &spec, list.as_ref())
            }
            Err(message) => Err(message),
        };
        if let Err(message) = result {
            self.problems.push(block.problem(message));
        }
        self.templates.blocks[id] = Some(block);
    }

    fn refresh_condition(&mut self, document: &mut HtmlDocument, block: &mut Block, shown: bool) {
        if !shown {
            while let Some(entry) = block.entries.pop() {
                self.remove_entry(document, entry);
            }
        } else if block.entries.is_empty()
            && let BlockKind::If(spec) = &block.kind
        {
            let spec = Rc::clone(spec);
            let context = block.context.clone();
            let entry = self.create_entry(document, &spec.blueprint, context, None, block.anchor);
            block.entries.push(entry);
        }
    }

    fn refresh_entries(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        spec: &EachSpec,
        list: Option<&List>,
    ) -> Result<(), String> {
        let items = match list {
            Some(list) => (0..list.length)
                .map(|index| list.item(index))
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        let kept = items.len().min(block.entries.len());
        for entry in block.entries.split_off(kept) {
            self.remove_entry(document, entry);
        }
        let mut items = items.into_iter();
        for (entry, item) in block.entries.iter().zip(items.by_ref()) {
            self.rebind(document, entry, item);
        }
        for item in items {
            let entry = self.create_item_entry(document, spec, &block.context, item, block.anchor);
            block.entries.push(entry);
        }
        Ok(())
    }

    // Both chains matter: components start a fresh lexical scope and nested
    // templates can put a row's children next to its anchor instead of under it.
    pub(crate) fn focus_context<'a>(
        &'a self,
        document: &'a blitz_dom::BaseDocument,
        node: NodeId,
    ) -> impl Iterator<Item = (u64, u64)> + 'a {
        self.row_scopes(document, node)
            .flat_map(|scope| std::iter::successors(Some(scope), |s| s.parent.as_deref()))
            .map(|scope| (scope.id, scope.revision.get()))
    }

    fn rebind(&mut self, document: &mut HtmlDocument, entry: &Entry, item: Value) {
        let Some(scope) = &entry.scope else {
            return;
        };
        if scope.value.borrow().is_identical(&item) {
            return;
        }
        let belongs = |doc: &blitz_dom::BaseDocument, node| {
            self.focus_context(doc, node).any(|(id, _)| id == scope.id)
        };
        if document
            .focused_node()
            .is_some_and(|node| belongs(document, node))
        {
            document.clear_focus();
            if let Some(root) = document.focus_boundary()
                && !belongs(document, root)
            {
                document.set_focus_to(root);
            }
        }
        if document.has_pending_focus_events() {
            document.discard_focus_events(belongs);
        }
        scope.revision.set(scope.revision.get() + 1);
        *scope.value.borrow_mut() = item;
        self.changes.subtrees.extend(entry.nodes.iter().copied());
        if let Some(targets) = self.dependencies.scopes.get(&scope.id) {
            for &target in targets {
                if let Target::Value(id) = target
                    && let Some(binding) = &mut self.instances.values[id]
                {
                    binding.row_changed = true;
                }
                self.dirty.push(target);
            }
        }
    }

    fn item_scope(&mut self, spec: &EachSpec, parent: &Context, item: Value) -> Context {
        Context {
            scope: Some(self.templates.scope(
                Rc::clone(&spec.variable),
                item,
                parent.scope.clone(),
            )),
            ..parent.clone()
        }
    }

    fn create_item_entry(
        &mut self,
        document: &mut HtmlDocument,
        spec: &EachSpec,
        parent: &Context,
        item: Value,
        before: NodeId,
    ) -> Entry {
        let context = self.item_scope(spec, parent, item);
        let scope = context.scope.clone();
        self.create_entry(document, &spec.blueprint, context, scope, before)
    }

    fn create_entry(
        &mut self,
        document: &mut HtmlDocument,
        blueprint: &Blueprint,
        context: Context,
        scope: Option<Rc<ScopeNode>>,
        before: NodeId,
    ) -> Entry {
        let nodes = self
            .templates
            .create_nodes(document, blueprint, scope.as_ref(), before);
        if scope.is_none()
            && let Some(parent) = &context.scope
        {
            for &node in &nodes {
                self.templates.inherited.insert(node, Rc::clone(parent));
            }
        }
        let targets = self.instantiate(document, blueprint, &nodes, &context);
        self.changes.subtrees.extend(nodes.iter().copied());
        Entry {
            scope,
            nodes,
            targets,
        }
    }

    fn remove_entry(&mut self, document: &mut HtmlDocument, entry: Entry) {
        self.changes.subtrees.extend(
            entry
                .nodes
                .iter()
                .filter_map(|&node| document.get_node(node)?.parent),
        );
        for target in entry.targets {
            self.remove_target(document, target);
        }
        let dropped = self.templates.remove_nodes(document, entry.nodes);
        self.detach_nodes(dropped);
    }

    fn detach_nodes(&mut self, nodes: impl IntoIterator<Item = NodeId>) {
        for node in nodes {
            self.selection.remove_node(node);
            self.instances.forget(node);
            self.templates.forget(node);
        }
    }

    fn remove_target(&mut self, document: &mut HtmlDocument, target: Target) {
        if let Target::Block(id) = target {
            if let Some(block) = self.templates.blocks.detach(id) {
                self.dependencies.unindex(target, &block.dependencies);
                for entry in block.entries {
                    self.remove_entry(document, entry);
                }
                if let Some(virtualized) = block.virtualized {
                    virtualized.remove(document);
                }
            }
        } else {
            let dependencies = self.instances.detach(target, &mut self.selection);
            self.dependencies.unindex(target, &dependencies);
        }
    }
}

fn write_path(
    evaluator: &mut Evaluator<'_>,
    path: &[Rc<str>],
    context: &Context,
    value: &Value,
) -> Result<(), String> {
    let owner = evaluator.path(path, path.len() - 1, context)?;
    let object = owner
        .object_id()
        .ok_or("the property owner is not an object")?;
    evaluator
        .host
        .set_property(object, &path[path.len() - 1], value)
}

fn command(
    evaluator: &mut Evaluator<'_>,
    expr: &Expr,
    context: &Context,
) -> Result<(Value, Value), String> {
    Ok(match expr {
        Expr::Call { command, argument } => {
            let parameter = match argument {
                Some(argument) => evaluator.evaluate(argument, context)?,
                None => Value::Null,
            };
            (evaluator.path(command, command.len(), context)?, parameter)
        }
        Expr::Conditional(condition, when_true, when_false) => {
            let branch = if evaluator.evaluate(condition, context)?.is_true() {
                when_true
            } else {
                when_false
            };
            command(evaluator, branch, context)?
        }
        Expr::Convert { value, converter } => {
            let (value, parameter) = command(evaluator, value, context)?;
            let converted = evaluator
                .host
                .convert(converter, &value)
                .map_err(|reason| format!("converter '{converter}' failed: {reason}"))?;
            (converted, parameter)
        }
        expr => (evaluator.evaluate(expr, context)?, Value::Null),
    })
}

fn command_object(command: &Value) -> Result<&ObjectRef, String> {
    match command {
        Value::Object(object) => Ok(object),
        _ => Err("the expression does not evaluate to a command".to_owned()),
    }
}

fn apply(document: &mut HtmlDocument, binding: &ValueBinding, value: Option<&str>) {
    let mut mutator = document.mutate();
    match (&binding.attribute, value) {
        (None, value) => mutator.set_node_text(binding.node, value.unwrap_or_default()),
        (Some((name, _)), Some(value)) => {
            mutator.set_attribute(binding.node, dom::attribute_name(name), value);
        }
        (Some((name, _)), None) => {
            mutator.clear_attribute(binding.node, dom::attribute_name(name));
        }
    }
    drop(mutator);
    if let Some((name, true)) = &binding.attribute
        && &**name == "checked"
        && let Some(element) = document
            .get_node_mut(binding.node)
            .and_then(|node| node.element_data_mut())
    {
        element.set_checkbox_input_checked(value.is_some());
    }
}

fn component_definitions(
    document: &HtmlDocument,
    container: NodeId,
    problems: &mut Vec<Problem>,
) -> Vec<(String, Vec<Rc<str>>, Vec<NodeId>)> {
    let mut definitions = Vec::new();
    let mut pending = vec![container];
    while let Some(node) = pending.pop() {
        let Some(entry) = document.get_node(node) else {
            continue;
        };
        if let Some(element) = entry.element_data()
            && &*element.name.local == "component"
            && let Some(name) = element.attr(blitz_dom::LocalName::from("name"))
        {
            let contents = entry.children.iter().find_map(|child| {
                let element = document.get_node(*child)?.element_data()?;
                (&*element.name.local == "template")
                    .then_some(element.template_contents)
                    .flatten()
            });
            if let Some(contents) = contents.and_then(|contents| document.get_node(contents)) {
                let declaration = element
                    .attr(blitz_dom::LocalName::from("parameters"))
                    .unwrap_or_default();
                let mut parameters = Vec::new();
                let mut names = HashSet::new();
                let mut valid = true;
                for parameter in declaration.split_whitespace() {
                    let identifier = matches!(parse_placeholder(parameter),
                        Ok(Placeholder { expr: Expr::Path(path), two_way: false })
                            if matches!(path.as_slice(), [segment] if &**segment == parameter));
                    if !identifier || !names.insert(parameter.to_ascii_lowercase()) {
                        problems.push(Problem {
                            code: crate::DiagnosticCode::InvalidMarkup,
                            component: None,
                            source: format!("component {name} parameters"),
                            markup: declaration.to_owned(),
                            message: format!(
                                "'{parameter}' must be a unique property name (ignoring case)"
                            ),
                        });
                        valid = false;
                        break;
                    }
                    parameters.push(Rc::from(parameter));
                }
                if valid {
                    definitions.push((
                        name.to_ascii_lowercase(),
                        parameters,
                        contents.children.to_vec(),
                    ));
                }
            }
            continue;
        }
        pending.extend(entry.children.iter().copied());
    }
    definitions
}
