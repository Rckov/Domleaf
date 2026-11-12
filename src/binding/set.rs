use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::blueprint::{
    Blueprint, Compiler, EachSpec, EventKind, IfSpec, Problem, SpecKind, node_at,
};
use super::eval::{Context, Dependency, Evaluator, List, ScopeNode, same_dependencies};
use super::expression::{Expr, Placeholder, Template};
use super::value::{ModelHost, Value};
use crate::dom;

mod virtualize;

use virtualize::Virtual;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Target {
    Value(usize),
    Block(usize),
}

struct ValueBinding {
    node: NodeId,
    attribute: Option<(Rc<str>, bool)>,
    template: Rc<Template>,
    markup: Rc<str>,
    context: Context,
    dependencies: Vec<Dependency>,
    applied: Option<Option<String>>,
}

enum EventAction {
    Command(Rc<Placeholder>),
    Write(Vec<Rc<str>>),
}

struct EventBinding {
    kind: EventKind,
    action: EventAction,
    markup: Rc<str>,
    context: Context,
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
}

impl Block {
    fn problem(&self, message: String) -> Problem {
        let (source, markup) = match &self.kind {
            BlockKind::Each(spec) => ("attribute each", &spec.markup),
            BlockKind::If(spec) => ("attribute if", &spec.markup),
        };
        Problem {
            source: source.to_owned(),
            markup: markup.to_string(),
            message,
        }
    }
}

enum Content {
    List(Rc<EachSpec>, Option<List>),
    Shown(bool),
}

pub(crate) struct BindingSet {
    host: Rc<dyn ModelHost>,
    values: Vec<Option<ValueBinding>>,
    free_values: Vec<usize>,
    blocks: Vec<Option<Block>>,
    free_blocks: Vec<usize>,
    index: HashMap<u64, HashMap<Rc<str>, HashSet<Target>>>,
    scopes: HashMap<u64, HashSet<Target>>,
    next_scope: u64,
    dirty: Vec<Target>,
    events: HashMap<NodeId, Vec<EventBinding>>,
    components: HashMap<String, Rc<Blueprint>>,
    pub(crate) problems: Vec<Problem>,
}

impl BindingSet {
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
            scopes: HashMap::new(),
            next_scope: 0,
            dirty: Vec::new(),
            events: HashMap::new(),
            components: HashMap::new(),
            problems: Vec::new(),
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
        set.instantiate(document, &blueprint, &[root_node], &context);
        set
    }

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
            let mut mutator = document.mutate();
            let container = mutator.create_element(dom::html_name("div"), Vec::new());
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

    pub(crate) fn invalidate(&mut self, object: u64, property: Option<&str>) {
        let Some(properties) = self.index.get(&object) else {
            return;
        };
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
    }

    pub(crate) fn has_pending_changes(&self) -> bool {
        !self.dirty.is_empty()
    }

    pub(crate) fn refresh(&mut self, document: &mut HtmlDocument) {
        while !self.dirty.is_empty() {
            let mut seen = HashSet::new();
            let batch: Vec<Target> = std::mem::take(&mut self.dirty)
                .into_iter()
                .filter(|target| seen.insert(*target))
                .collect();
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
                    let kind = BlockKind::Each(Rc::clone(spec));
                    targets.push(self.add_block(document, node, kind, context));
                }
                SpecKind::If(spec) => {
                    let kind = BlockKind::If(Rc::clone(spec));
                    targets.push(self.add_block(document, node, kind, context));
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
        kind: BlockKind,
        context: &Context,
    ) -> Target {
        let virtualized = match &kind {
            BlockKind::Each(spec) => spec.item_height.map(Virtual::new),
            BlockKind::If(_) => None,
        };
        let block = Block {
            anchor,
            kind,
            context: context.clone(),
            dependencies: Vec::new(),
            entries: Vec::new(),
            virtualized,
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
        self.reindex(Target::Value(id), &previous, &binding.dependencies);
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
                .map(|list| Content::List(Rc::clone(spec), list)),
            BlockKind::If(spec) => evaluator
                .evaluate(&spec.condition, &block.context)
                .map(|condition| Content::Shown(condition.is_true())),
        };
        self.reindex(Target::Block(id), &previous, &block.dependencies);
        drop(previous);
        let result = match content {
            Ok(Content::Shown(shown)) => {
                self.refresh_condition(document, &mut block, shown);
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
        self.blocks[id] = Some(block);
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
            self.rebind(entry, item);
        }
        for item in items {
            let entry = self.create_item_entry(document, spec, &block.context, item, block.anchor);
            block.entries.push(entry);
        }
        Ok(())
    }

    fn rebind(&mut self, entry: &Entry, item: Value) {
        let Some(scope) = &entry.scope else {
            return;
        };
        if scope.value.borrow().is_identical(&item) {
            return;
        }
        *scope.value.borrow_mut() = item;
        if let Some(targets) = self.scopes.get(&scope.id) {
            self.dirty.extend(targets.iter().copied());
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
        self.next_scope += 1;
        let scope = Rc::new(ScopeNode {
            id: self.next_scope,
            name: Rc::clone(&spec.variable),
            value: RefCell::new(item),
            parent: parent.scope.clone(),
        });
        let context = Context {
            root: parent.root.clone(),
            scope: Some(Rc::clone(&scope)),
        };
        self.create_entry(document, &spec.blueprint, context, Some(scope), before)
    }

    fn create_entry(
        &mut self,
        document: &mut HtmlDocument,
        blueprint: &Blueprint,
        context: Context,
        scope: Option<Rc<ScopeNode>>,
        before: NodeId,
    ) -> Entry {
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
                    if let Some(virtualized) = block.virtualized {
                        virtualized.remove(document);
                    }
                    self.free_blocks.push(id);
                }
            }
        }
    }

    fn reindex(&mut self, target: Target, previous: &[Dependency], current: &[Dependency]) {
        if !same_dependencies(previous, current) {
            self.unindex(target, previous);
            self.index(target, current);
        }
    }

    fn index(&mut self, target: Target, dependencies: &[Dependency]) {
        for dependency in dependencies {
            match dependency {
                Dependency::Property(object, property) => {
                    self.index
                        .entry(object.id())
                        .or_default()
                        .entry(Rc::clone(property))
                        .or_default()
                        .insert(target);
                }
                Dependency::Scope(scope) => {
                    self.scopes.entry(*scope).or_default().insert(target);
                }
            }
        }
    }

    fn unindex(&mut self, target: Target, dependencies: &[Dependency]) {
        for dependency in dependencies {
            match dependency {
                Dependency::Property(object, property) => {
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
                Dependency::Scope(scope) => {
                    if let Some(targets) = self.scopes.get_mut(scope) {
                        targets.remove(&target);
                        if targets.is_empty() {
                            self.scopes.remove(scope);
                        }
                    }
                }
            }
        }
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
