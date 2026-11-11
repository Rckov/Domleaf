use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::blueprint::{Blueprint, Compiler, EachSpec, EventKind, Problem, SpecKind, node_at};
use super::eval::{Context, Dependency, Evaluator, ScopeNode};
use super::expression::{Expr, Placeholder, Template};
use super::value::{ModelHost, Value};
use crate::{Viewport, upstream};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Target {
    Value(usize),
    Block(usize),
}

struct ValueBinding {
    node: NodeId,
    /// `None` binds the text of a text node.
    attribute: Option<(Rc<str>, bool)>,
    template: Rc<Template>,
    markup: Rc<str>,
    context: Context,
    dependencies: Vec<Dependency>,
    /// The value last written to the page; `None` for a removed boolean attribute.
    applied: Option<Option<String>>,
}

enum EventAction {
    Command(Rc<Placeholder>),
    /// Writes the input text to the property at the end of the path.
    Write(Vec<Rc<str>>),
}

struct EventBinding {
    kind: EventKind,
    action: EventAction,
    markup: Rc<str>,
    context: Context,
}

struct Entry {
    scope: Rc<ScopeNode>,
    nodes: Vec<NodeId>,
    targets: Vec<Target>,
}

struct Spacers {
    top: NodeId,
    top_size: NodeId,
    bottom: NodeId,
    bottom_size: NodeId,
}

struct Virtual {
    item_height: f64,
    items: Vec<Value>,
    first: usize,
    spacers: Option<Spacers>,
    heights: (f64, f64),
    measured: Option<(usize, usize)>,
}

struct Block {
    anchor: NodeId,
    spec: Rc<EachSpec>,
    context: Context,
    dependencies: Vec<Dependency>,
    entries: Vec<Entry>,
    virtualized: Option<Virtual>,
}

/// The bindings of one document.
pub(crate) struct BindingSet {
    host: Rc<dyn ModelHost>,
    values: Vec<Option<ValueBinding>>,
    free_values: Vec<usize>,
    blocks: Vec<Option<Block>>,
    free_blocks: Vec<usize>,
    /// Targets that read a property, by object and property name.
    index: HashMap<u64, HashMap<Rc<str>, HashSet<Target>>>,
    dirty: Vec<Target>,
    events: HashMap<NodeId, Vec<EventBinding>>,
    components: HashMap<String, Rc<Blueprint>>,
    /// Targets created for the document itself; they live as long as the set.
    _root_targets: Vec<Target>,
    pub(crate) problems: Vec<Problem>,
    /// Nodes removed by the bindings, so the core can invalidate their handles.
    pub(crate) dropped: Vec<NodeId>,
}

impl BindingSet {
    /// Binds a document to a root model. `components` holds the HTML of every component file.
    pub(crate) fn bind(
        document: &mut HtmlDocument,
        host: Rc<dyn ModelHost>,
        root: Value,
        components: &[(String, String)],
    ) -> Self {
        let mut set = Self {
            host,
            values: Vec::new(),
            free_values: Vec::new(),
            blocks: Vec::new(),
            free_blocks: Vec::new(),
            index: HashMap::new(),
            dirty: Vec::new(),
            events: HashMap::new(),
            components: HashMap::new(),
            _root_targets: Vec::new(),
            problems: Vec::new(),
            dropped: Vec::new(),
        };
        set.load_components(document, components);
        let root_node = document.root_node().id;
        let mut problems = Vec::new();
        let blueprint = Compiler {
            components: &set.components,
            component_names: &[],
            problems: &mut problems,
        }
        .compile(document, vec![root_node]);
        set.problems.append(&mut problems);
        let context = Context { root, scope: None };
        set._root_targets = set.instantiate(document, &blueprint, &[root_node], &context);
        set
    }

    /// Returns the component files a document links with `<link rel="component" href>`, as URIs
    /// resolved against the document URL.
    pub(crate) fn component_links(document: &HtmlDocument) -> Vec<String> {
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
            if let Some(href) = element.attr(blitz_dom::LocalName::from("href"))
                && let Ok(uri) = document.url().join(href)
            {
                links.push(uri.to_string());
            }
        }
        links
    }

    fn load_components(&mut self, document: &mut HtmlDocument, sources: &[(String, String)]) {
        let mut definitions = Vec::new();
        for (uri, html) in sources {
            // The component file is parsed into a detached element of this document; its
            // nodes stay inert and serve only as blueprints.
            let mut mutator = document.mutate();
            let container = mutator.create_element(upstream::html_name("div"), Vec::new());
            mutator.set_inner_html(container, html);
            drop(mutator);
            let found = component_definitions(document, container);
            if found.is_empty() {
                self.problems.push(Problem {
                    source: "component file".to_owned(),
                    markup: uri.clone(),
                    message: "the file defines no <component name> with a <template>".to_owned(),
                });
            }
            definitions.extend(found);
        }
        let names: Vec<String> = definitions.iter().map(|(name, _)| name.clone()).collect();
        for (name, roots) in definitions {
            let mut problems = Vec::new();
            let blueprint = Compiler {
                components: &self.components,
                component_names: &names,
                problems: &mut problems,
            }
            .compile(document, roots);
            self.problems.append(&mut problems);
            self.components.insert(name, Rc::new(blueprint));
        }
    }

    /// Marks the bindings that read a property, or every property when `property` is `None`.
    /// Returns whether any binding depends on it.
    pub(crate) fn invalidate(&mut self, object: u64, property: Option<&str>) -> bool {
        let Some(properties) = self.index.get(&object) else {
            return false;
        };
        let before = self.dirty.len();
        match property {
            Some(property) => {
                if let Some(targets) = properties.get(property) {
                    self.dirty.extend(targets.iter().copied());
                }
            }
            None => {
                for targets in properties.values() {
                    self.dirty.extend(targets.iter().copied());
                }
            }
        }
        self.dirty.len() > before
    }

    pub(crate) fn has_pending_changes(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Re-evaluates the marked bindings and applies changed values to the page.
    pub(crate) fn refresh(&mut self, document: &mut HtmlDocument) {
        while !self.dirty.is_empty() {
            let mut seen = HashSet::new();
            let batch: Vec<Target> = std::mem::take(&mut self.dirty)
                .into_iter()
                .filter(|target| seen.insert(*target))
                .collect();
            // Blocks first, so values of removed entries are not evaluated.
            for target in &batch {
                if let Target::Block(id) = target {
                    self.refresh_block(document, *id);
                }
            }
            for target in &batch {
                if let Target::Value(id) = target {
                    self.refresh_value(document, *id);
                }
            }
        }
    }

    /// Runs the event bindings of a node; clicks bubble to the nearest ancestor with a handler.
    pub(crate) fn handle_event(
        &mut self,
        document: &HtmlDocument,
        target: NodeId,
        kind: EventKind,
        text: Option<&str>,
    ) {
        let mut node = Some(target);
        while let Some(id) = node {
            if let Some(index) = self
                .events
                .get(&id)
                .and_then(|events| events.iter().position(|event| event.kind == kind))
            {
                if let Err(message) = self.run_event(id, index, text) {
                    let markup = self.events[&id][index].markup.to_string();
                    self.problems.push(Problem {
                        source: format!("event {kind:?}"),
                        markup,
                        message,
                    });
                }
                return;
            }
            if kind != EventKind::Click {
                return;
            }
            node = document.get_node(id).and_then(|node| node.parent);
        }
    }

    fn run_event(&mut self, node: NodeId, index: usize, text: Option<&str>) -> Result<(), String> {
        let event = &self.events[&node][index];
        let mut dependencies = Vec::new();
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut dependencies,
        };
        match &event.action {
            EventAction::Write(path) => {
                let owner = evaluator.path(path, path.len() - 1, &event.context)?;
                let Some(object) = owner.object_id() else {
                    return Err("the property owner is not an object".to_owned());
                };
                let value = Value::Text(text.unwrap_or_default().to_owned());
                self.host
                    .set_property(object, &path[path.len() - 1], &value)
            }
            EventAction::Command(placeholder) => {
                let (command, parameter) = match &placeholder.expr {
                    Expr::Call { command, argument } => {
                        let parameter = match argument {
                            Some(argument) => evaluator.evaluate(argument, &event.context)?,
                            None => Value::Null,
                        };
                        (
                            evaluator.path(command, command.len(), &event.context)?,
                            parameter,
                        )
                    }
                    expr => (evaluator.evaluate(expr, &event.context)?, Value::Null),
                };
                let Some(command) = command.object_id() else {
                    return Err("the expression does not evaluate to a command".to_owned());
                };
                if self.host.can_execute(command, &parameter)? {
                    self.host.execute(command, &parameter)?;
                }
                Ok(())
            }
        }
    }

    /// Measures virtualized lists after layout. Returns whether a list needs other items.
    pub(crate) fn measure(&mut self, document: &HtmlDocument, viewport: Viewport) -> bool {
        let mut changed = false;
        for block in self.blocks.iter_mut().flatten() {
            let Some(virtualized) = block.virtualized.as_mut() else {
                continue;
            };
            virtualized.measured = measure_window(document, block.anchor, virtualized, viewport);
            if let Some((first, last)) = virtualized.measured {
                changed |=
                    first != virtualized.first || last != virtualized.first + block.entries.len();
            }
        }
        changed
    }

    /// Applies the item windows found by [`Self::measure`].
    pub(crate) fn apply_measurements(&mut self, document: &mut HtmlDocument) {
        for id in 0..self.blocks.len() {
            let Some(mut block) = self.blocks[id].take() else {
                continue;
            };
            if let Some((first, last)) = block
                .virtualized
                .as_mut()
                .and_then(|virtualized| virtualized.measured.take())
            {
                self.reconcile(document, &mut block, first, last);
            }
            self.blocks[id] = Some(block);
        }
        self.refresh(document);
    }

    fn instantiate(
        &mut self,
        document: &mut HtmlDocument,
        blueprint: &Blueprint,
        roots: &[NodeId],
        context: &Context,
    ) -> Vec<Target> {
        let mut targets = Vec::new();
        for spec in &blueprint.specs {
            let Some(node) = roots
                .get(spec.root)
                .and_then(|root| node_at(document, *root, &spec.path))
            else {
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
                    targets.push(self.add_value(
                        document,
                        node,
                        Some((Rc::clone(name), *boolean)),
                        template,
                        markup,
                        context,
                    ));
                    if let Some(Placeholder {
                        expr: Expr::Path(path),
                        two_way: true,
                    }) = template.single()
                    {
                        self.events.entry(node).or_default().push(EventBinding {
                            kind: EventKind::Input,
                            action: EventAction::Write(path.clone()),
                            markup: Rc::clone(markup),
                            context: context.clone(),
                        });
                    }
                }
                SpecKind::Event {
                    kind,
                    placeholder,
                    markup,
                } => self.events.entry(node).or_default().push(EventBinding {
                    kind: *kind,
                    action: EventAction::Command(Rc::clone(placeholder)),
                    markup: Rc::clone(markup),
                    context: context.clone(),
                }),
                SpecKind::Each(spec) => {
                    targets.push(self.add_block(document, node, spec, context));
                }
                SpecKind::Component(tag) => {
                    targets.extend(self.add_component(document, node, tag));
                }
            }
        }
        targets
    }

    fn add_component(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        tag: &str,
    ) -> Vec<Target> {
        let Some(blueprint) = self.components.get(tag).cloned() else {
            return Vec::new();
        };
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
                self.problems.push(Problem {
                    source: "component".to_owned(),
                    markup: tag.to_owned(),
                    message: "no component model is registered for this element".to_owned(),
                });
                return Vec::new();
            }
            Err(message) => {
                self.problems.push(Problem {
                    source: "component".to_owned(),
                    markup: tag.to_owned(),
                    message,
                });
                return Vec::new();
            }
        };
        let mut mutator = document.mutate();
        let clones: Vec<NodeId> = blueprint
            .roots
            .iter()
            .map(|root| mutator.deep_clone_node(*root))
            .collect();
        mutator.append_children(node, &clones);
        drop(mutator);
        let context = Context {
            root: model,
            scope: None,
        };
        self.instantiate(document, &blueprint, &clones, &context)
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
        };
        let id = match self.free_values.pop() {
            Some(id) => {
                self.values[id] = Some(binding);
                id
            }
            None => {
                self.values.push(Some(binding));
                self.values.len() - 1
            }
        };
        self.refresh_value(document, id);
        Target::Value(id)
    }

    fn add_block(
        &mut self,
        document: &mut HtmlDocument,
        anchor: NodeId,
        spec: &Rc<EachSpec>,
        context: &Context,
    ) -> Target {
        let block = Block {
            anchor,
            spec: Rc::clone(spec),
            context: context.clone(),
            dependencies: Vec::new(),
            entries: Vec::new(),
            virtualized: spec.item_height.map(|item_height| Virtual {
                item_height,
                items: Vec::new(),
                first: 0,
                spacers: None,
                heights: (-1.0, -1.0),
                measured: None,
            }),
        };
        let id = match self.free_blocks.pop() {
            Some(id) => {
                self.blocks[id] = Some(block);
                id
            }
            None => {
                self.blocks.push(Some(block));
                self.blocks.len() - 1
            }
        };
        self.refresh_block(document, id);
        Target::Block(id)
    }

    fn refresh_value(&mut self, document: &mut HtmlDocument, id: usize) {
        let Some(mut binding) = self.values.get_mut(id).and_then(Option::take) else {
            return;
        };
        // The previous references are dropped after the new ones are taken, so an object read
        // again is not released in between.
        let previous = std::mem::take(&mut binding.dependencies);
        self.unindex(Target::Value(id), &previous);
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
        self.index(Target::Value(id), &binding.dependencies);
        drop(previous);
        match result {
            Ok(value) if binding.applied.as_ref() != Some(&value) => {
                apply(document, &binding, value.as_deref());
                binding.applied = Some(value);
            }
            Ok(_) => {}
            Err(message) => self.problems.push(Problem {
                source: match &binding.attribute {
                    Some((name, _)) => format!("attribute {name}"),
                    None => "text".to_owned(),
                },
                markup: binding.markup.to_string(),
                message,
            }),
        }
        self.values[id] = Some(binding);
    }

    fn refresh_block(&mut self, document: &mut HtmlDocument, id: usize) {
        let Some(mut block) = self.blocks.get_mut(id).and_then(Option::take) else {
            return;
        };
        let previous = std::mem::take(&mut block.dependencies);
        self.unindex(Target::Block(id), &previous);
        let mut evaluator = Evaluator {
            host: &*self.host,
            dependencies: &mut block.dependencies,
        };
        let items = evaluator
            .evaluate(&block.spec.collection, &block.context)
            .and_then(|collection| evaluator.items(&collection));
        self.index(Target::Block(id), &block.dependencies);
        drop(previous);
        match items {
            Ok(items) => {
                if block.virtualized.is_some() {
                    self.refresh_virtual(document, &mut block, items);
                } else {
                    self.refresh_entries(document, &mut block, items);
                }
            }
            Err(message) => self.problems.push(Problem {
                source: "attribute each".to_owned(),
                markup: block.spec.markup.to_string(),
                message,
            }),
        }
        self.blocks[id] = Some(block);
    }

    /// Keeps one entry per item, reusing entries by position.
    fn refresh_entries(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        items: Vec<Value>,
    ) {
        let shared = items.len().min(block.entries.len());
        let mut items = items.into_iter();
        for entry in &block.entries[..shared] {
            let item = items.next().unwrap_or_default();
            self.rebind(entry, item);
        }
        while block.entries.len() > shared {
            if let Some(entry) = block.entries.pop() {
                self.remove_entry(document, entry);
            }
        }
        for item in items {
            let entry = self.create_entry(document, block, item, block.anchor);
            block.entries.push(entry);
        }
    }

    fn refresh_virtual(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        items: Vec<Value>,
    ) {
        let count = block.entries.len();
        let Some(virtualized) = block.virtualized.as_mut() else {
            return;
        };
        virtualized.items = items;
        if virtualized.spacers.is_none() {
            virtualized.spacers = Some(create_spacers(
                document,
                block.anchor,
                &block.spec.blueprint,
            ));
        }
        let first = virtualized.first.min(virtualized.items.len());
        let last = (first + count).min(virtualized.items.len());
        self.reconcile(document, block, first, last);
    }

    /// Shows items `first..last` of a virtualized list and sizes the spacers around them.
    fn reconcile(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        first: usize,
        last: usize,
    ) {
        let Some(virtualized) = block.virtualized.as_mut() else {
            return;
        };
        let items = std::mem::take(&mut virtualized.items);
        let mut current = virtualized.first;
        let Some(bottom) = virtualized.spacers.as_ref().map(|spacers| spacers.bottom) else {
            return;
        };

        if block.entries.is_empty() || first >= current + block.entries.len() || last <= current {
            while let Some(entry) = block.entries.pop() {
                self.remove_entry(document, entry);
            }
            current = first;
        }
        while current < first && !block.entries.is_empty() {
            let entry = block.entries.remove(0);
            self.remove_entry(document, entry);
            current += 1;
        }
        while current + block.entries.len() > last {
            if let Some(entry) = block.entries.pop() {
                self.remove_entry(document, entry);
            }
        }
        while current > first {
            current -= 1;
            let before = block.entries.first().map_or(bottom, |entry| entry.nodes[0]);
            let entry = self.create_entry(document, block, items[current].clone(), before);
            block.entries.insert(0, entry);
        }
        while current + block.entries.len() < last {
            let item = items[current + block.entries.len()].clone();
            let entry = self.create_entry(document, block, item, bottom);
            block.entries.push(entry);
        }
        for (offset, entry) in block.entries.iter().enumerate() {
            self.rebind(entry, items[current + offset].clone());
        }

        let Some(virtualized) = block.virtualized.as_mut() else {
            return;
        };
        let item_height = virtualized.item_height;
        let heights = (
            current as f64 * item_height,
            (items.len() - current - block.entries.len()) as f64 * item_height,
        );
        if let Some(spacers) = &virtualized.spacers
            && heights != virtualized.heights
        {
            set_spacer_height(document, spacers.top, spacers.top_size, heights.0);
            set_spacer_height(document, spacers.bottom, spacers.bottom_size, heights.1);
        }
        virtualized.heights = heights;
        virtualized.first = current;
        virtualized.items = items;
    }

    /// Points an entry at another item and marks its bindings when the item changed.
    fn rebind(&mut self, entry: &Entry, item: Value) {
        let same = match (&*entry.scope.value.borrow(), &item) {
            (Value::Object(left), Value::Object(right)) => left.id() == right.id(),
            (left, right) => left.equals(right).unwrap_or(false),
        };
        if same {
            return;
        }
        *entry.scope.value.borrow_mut() = item;
        self.dirty.extend(entry.targets.iter().copied());
    }

    fn create_entry(
        &mut self,
        document: &mut HtmlDocument,
        block: &Block,
        item: Value,
        before: NodeId,
    ) -> Entry {
        let scope = Rc::new(ScopeNode {
            name: Rc::clone(&block.spec.variable),
            value: RefCell::new(item),
            parent: block.context.scope.clone(),
        });
        let context = Context {
            root: block.context.root.clone(),
            scope: Some(Rc::clone(&scope)),
        };
        let blueprint = &block.spec.blueprint;
        let mut mutator = document.mutate();
        let nodes: Vec<NodeId> = blueprint
            .roots
            .iter()
            .map(|root| mutator.deep_clone_node(*root))
            .collect();
        mutator.insert_nodes_before(before, &nodes);
        drop(mutator);
        let targets = self.instantiate(document, blueprint, &nodes, &context);
        Entry {
            scope,
            nodes,
            targets,
        }
    }

    fn remove_entry(&mut self, document: &mut HtmlDocument, entry: Entry) {
        for target in entry.targets {
            self.remove_target(document, target);
        }
        let mut dropped = Vec::new();
        let mut mutator = document.mutate();
        for node in entry.nodes {
            mutator.remove_and_drop_node_with(node, &mut |id| dropped.push(id));
        }
        drop(mutator);
        for node in &dropped {
            self.events.remove(node);
        }
        self.dropped.append(&mut dropped);
    }

    fn remove_target(&mut self, document: &mut HtmlDocument, target: Target) {
        match target {
            Target::Value(id) => {
                if let Some(binding) = self.values.get_mut(id).and_then(Option::take) {
                    self.unindex(target, &binding.dependencies);
                    self.free_values.push(id);
                }
            }
            Target::Block(id) => {
                if let Some(mut block) = self.blocks.get_mut(id).and_then(Option::take) {
                    self.unindex(target, &block.dependencies);
                    for entry in std::mem::take(&mut block.entries) {
                        self.remove_entry(document, entry);
                    }
                    if let Some(spacers) = block
                        .virtualized
                        .and_then(|virtualized| virtualized.spacers)
                    {
                        let mut mutator = document.mutate();
                        for node in [spacers.top, spacers.bottom] {
                            mutator
                                .remove_and_drop_node_with(node, &mut |id| self.dropped.push(id));
                        }
                    }
                    self.free_blocks.push(id);
                }
            }
        }
    }

    fn index(&mut self, target: Target, dependencies: &[Dependency]) {
        for (object, property) in dependencies {
            self.index
                .entry(object.id())
                .or_default()
                .entry(Rc::clone(property))
                .or_default()
                .insert(target);
        }
    }

    fn unindex(&mut self, target: Target, dependencies: &[Dependency]) {
        for (object, property) in dependencies {
            let Some(properties) = self.index.get_mut(&object.id()) else {
                continue;
            };
            if let Some(targets) = properties.get_mut(property) {
                targets.remove(&target);
                if targets.is_empty() {
                    properties.remove(property);
                }
            }
            if properties.is_empty() {
                self.index.remove(&object.id());
            }
        }
    }
}

fn apply(document: &mut HtmlDocument, binding: &ValueBinding, value: Option<&str>) {
    let mut mutator = document.mutate();
    match (&binding.attribute, value) {
        (None, value) => mutator.set_node_text(binding.node, value.unwrap_or_default()),
        (Some((name, _)), Some(value)) => {
            mutator.set_attribute(binding.node, upstream::attribute_name(name), value);
        }
        (Some((name, _)), None) => {
            mutator.clear_attribute(binding.node, upstream::attribute_name(name));
        }
    }
}

fn component_definitions(document: &HtmlDocument, container: NodeId) -> Vec<(String, Vec<NodeId>)> {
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
                definitions.push((name.to_ascii_lowercase(), contents.children.to_vec()));
            }
            continue;
        }
        pending.extend(entry.children.iter().copied());
    }
    definitions
}

/// Creates the spacers that stand in for the items outside the window, before the anchor.
fn create_spacers(document: &mut HtmlDocument, anchor: NodeId, blueprint: &Blueprint) -> Spacers {
    let row = blueprint.roots.first().and_then(|root| {
        let element = document.get_node(*root)?.element_data()?;
        (&*element.name.local == "tr").then(|| {
            document
                .get_node(*root)
                .map(|node| {
                    node.children
                        .iter()
                        .filter(|child| {
                            document
                                .get_node(**child)
                                .and_then(|child| child.element_data())
                                .is_some_and(|cell| matches!(&*cell.name.local, "td" | "th"))
                        })
                        .count()
                })
                .unwrap_or(0)
                .max(1)
        })
    });
    let mut mutator = document.mutate();
    let spacer = |mutator: &mut blitz_dom::DocumentMutator<'_>| {
        let tag = if row.is_some() { "tr" } else { "div" };
        let node = mutator.create_element(upstream::html_name(tag), Vec::new());
        mutator.set_attribute(node, upstream::attribute_name("aria-hidden"), "true");
        let size = match row {
            Some(columns) => {
                let cell = mutator.create_element(upstream::html_name("td"), Vec::new());
                mutator.set_attribute(
                    cell,
                    upstream::attribute_name("colspan"),
                    &columns.to_string(),
                );
                mutator.append_children(node, &[cell]);
                cell
            }
            None => node,
        };
        mutator.insert_nodes_before(anchor, &[node]);
        (node, size)
    };
    let (top, top_size) = spacer(&mut mutator);
    let (bottom, bottom_size) = spacer(&mut mutator);
    Spacers {
        top,
        top_size,
        bottom,
        bottom_size,
    }
}

fn set_spacer_height(document: &mut HtmlDocument, node: NodeId, size: NodeId, height: f64) {
    let mut mutator = document.mutate();
    if node == size {
        mutator.set_attribute(
            node,
            upstream::attribute_name("style"),
            &format!(
                "display:block;box-sizing:border-box;height:{height}px;min-height:{height}px;max-height:{height}px;overflow:hidden"
            ),
        );
    } else {
        mutator.set_attribute(
            node,
            upstream::attribute_name("style"),
            &format!("height:{height}px"),
        );
        mutator.set_attribute(
            size,
            upstream::attribute_name("style"),
            &format!("height:{height}px;padding:0;border:0"),
        );
    }
}

/// Finds the items whose rows intersect the scrollport, with two rows of margin on each side.
fn measure_window(
    document: &HtmlDocument,
    anchor: NodeId,
    virtualized: &Virtual,
    viewport: Viewport,
) -> Option<(usize, usize)> {
    let count = virtualized.items.len();
    if count == 0 {
        return Some((0, 0));
    }
    let spacers = virtualized.spacers.as_ref()?;
    let rect = |node: NodeId| {
        upstream::border_box(document, node)
            .filter(|rect| {
                rect.origin.x != 0.0
                    || rect.origin.y != 0.0
                    || rect.size.width > 0.0
                    || rect.size.height > 0.0
            })
            .map(|rect| (rect.origin.y, rect.size.height))
    };
    let item_height = virtualized.item_height;
    // Table rows have no box of their own, so the cells are measured.
    let list_top = match (rect(spacers.top_size), rect(spacers.bottom_size)) {
        (Some((top, _)), _) => top,
        (None, Some((bottom, height))) => bottom + height - count as f64 * item_height,
        (None, None) => return None,
    };
    let parent = document.get_node(anchor)?.parent?;
    let port = upstream::scrollport(document, parent, viewport).ok()?;
    let list_bottom = list_top + count as f64 * item_height;
    let port_bottom = port.origin.y + port.size.height;
    Some(if list_top >= port_bottom {
        (0, 0)
    } else if list_bottom <= port.origin.y {
        (count, count)
    } else {
        let offset = (port.origin.y - list_top).max(0.0);
        let first = ((offset / item_height).floor() as usize)
            .saturating_sub(2)
            .min(count);
        let last =
            (((offset + port.size.height) / item_height).ceil() as usize + 2).clamp(first, count);
        (first, last)
    })
}
