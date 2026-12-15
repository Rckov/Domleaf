use super::{
    Availability, Block, ComponentInput, EventBinding, HashMap, HashSet, NodeId, PropertyBinding,
    Rc, ScopeNode, Target, TreeEntry, ValueBinding,
};
use std::collections::BTreeMap;
use std::ops::{Index, IndexMut};

// Stable IDs outlive queue batches. Detached entries free their storage immediately and an
// old ID never resolves to a different binding.
pub(super) struct Slots<T> {
    next: usize,
    live: BTreeMap<usize, Option<T>>,
}
impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            next: 0,
            live: BTreeMap::new(),
        }
    }
}
impl<T> Slots<T> {
    pub(super) fn attach(&mut self, value: T) -> usize {
        let id = self.next;
        self.next = id.checked_add(1).expect("binding IDs exhausted");
        self.live.insert(id, Some(value));
        id
    }
    pub(super) fn detach(&mut self, id: usize) -> Option<T> {
        self.live.remove(&id).flatten()
    }
    pub(super) fn entries(&self) -> impl Iterator<Item = (usize, &T)> {
        self.live
            .iter()
            .filter_map(|(&id, slot)| Some((id, slot.as_ref()?)))
    }
    pub(super) fn ids(&self) -> Vec<usize> {
        self.live.keys().copied().collect()
    }
    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Option<T>> {
        self.live.values_mut()
    }
    pub(super) fn get_mut(&mut self, id: usize) -> Option<&mut Option<T>> {
        self.live.get_mut(&id)
    }
}
impl<T> Index<usize> for Slots<T> {
    type Output = Option<T>;
    fn index(&self, id: usize) -> &Option<T> {
        self.live.get(&id).unwrap_or(&None)
    }
}
impl<T> IndexMut<usize> for Slots<T> {
    fn index_mut(&mut self, id: usize) -> &mut Option<T> {
        self.live.get_mut(&id).expect("attached binding")
    }
}

#[derive(Default)]
pub(super) struct DirtyQueue {
    order: Vec<Target>,
    queued: HashSet<Target>,
}
impl DirtyQueue {
    pub(super) fn push(&mut self, target: Target) {
        if self.queued.insert(target) {
            self.order.push(target);
        }
    }
    pub(super) fn extend(&mut self, targets: impl Iterator<Item = Target>) {
        for target in targets {
            self.push(target);
        }
    }
    pub(super) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub(super) fn drain(&mut self) -> Vec<Target> {
        self.queued.clear();
        std::mem::take(&mut self.order)
    }
}
#[derive(Default)]
pub(super) struct BindingInstances {
    pub(super) values: Slots<ValueBinding>,
    pub(super) properties: Slots<PropertyBinding>,
    pub(super) inputs: Slots<ComponentInput>,
    pub(super) events: HashMap<NodeId, Vec<EventBinding>>,
    pub(super) availability: HashMap<NodeId, Availability>,
    pub(super) menus: HashMap<NodeId, Rc<ScopeNode>>,
}
#[derive(Default)]
pub(super) struct TemplateInstances {
    pub(super) blocks: Slots<Block>,
    next_scope: u64,
    pub(super) items: HashMap<NodeId, Rc<ScopeNode>>,
    // A conditional template inserts siblings of its anchor, outside the row's DOM subtree.
    pub(super) inherited: HashMap<NodeId, Rc<ScopeNode>>,
    pub(super) rows: HashMap<NodeId, TreeEntry>,
}
#[derive(Default)]
pub(super) struct SelectionCoordinator {
    pub(super) selections: HashMap<NodeId, usize>,
    deferred: HashMap<usize, bool>,
    conflicts: HashMap<NodeId, [bool; 2]>,
}
impl SelectionCoordinator {
    pub(super) fn attach(&mut self, document: &blitz_html::HtmlDocument, node: NodeId, id: usize) {
        self.selections.insert(node, id);
        if document
            .get_node(node)
            .and_then(|n| n.element_data())
            .is_some_and(|el| &*el.name.local == "combo-box")
        {
            self.deferred.insert(id, true);
        }
    }
    pub(super) fn detach(&mut self, node: NodeId, id: usize) {
        self.selections.remove(&node);
        self.deferred.remove(&id);
    }
    pub(super) fn owners(
        combo: NodeId,
        list: NodeId,
        outer: [bool; 2],
        inner: [bool; 2],
    ) -> [NodeId; 2] {
        std::array::from_fn(|i| if outer[i] && !inner[i] { combo } else { list })
    }
    pub(super) fn conflicts(
        &mut self,
        combo: NodeId,
        outer: [bool; 2],
        inner: [bool; 2],
    ) -> [bool; 2] {
        let current = [outer[0] && inner[0], outer[1] && inner[1]];
        let previous = if current == [false; 2] {
            self.conflicts.remove(&combo)
        } else {
            self.conflicts.insert(combo, current)
        }
        .unwrap_or_default();
        std::array::from_fn(|i| current[i] && !previous[i])
    }
    pub(super) fn conflict_nodes(&self) -> impl Iterator<Item = &NodeId> {
        self.conflicts.keys()
    }
    pub(super) fn remove_node(&mut self, node: NodeId) {
        self.conflicts.remove(&node);
    }
    pub(super) fn defer(&mut self, id: usize) -> bool {
        if let Some(pending) = self.deferred.get_mut(&id) {
            *pending = true;
            true
        } else {
            false
        }
    }
    pub(super) fn take_pending(&mut self, id: usize) -> bool {
        self.deferred.get_mut(&id).is_some_and(std::mem::take)
    }
}

impl BindingInstances {
    pub(super) fn missing_targets(&self, document: &blitz_html::HtmlDocument) -> Vec<Target> {
        let mut removed = Vec::new();
        for &node in self.availability.keys() {
            if document.get_node(node).is_none() {
                removed.push(Target::Availability(node));
            }
        }
        for (id, binding) in self.values.entries() {
            if document.get_node(binding.node).is_none() {
                removed.push(Target::Value(id));
            }
        }
        for (id, binding) in self.properties.entries() {
            if document.get_node(binding.node).is_none() {
                removed.push(Target::Property(id));
            }
        }
        for (id, binding) in self.inputs.entries() {
            if document.get_node(binding.node).is_none() {
                removed.push(Target::ComponentInput(id));
            }
        }
        removed
    }
}

impl TemplateInstances {
    pub(super) fn scope(
        &mut self,
        name: Rc<str>,
        value: super::Value,
        parent: Option<Rc<ScopeNode>>,
    ) -> Rc<ScopeNode> {
        self.next_scope += 1;
        Rc::new(ScopeNode {
            id: self.next_scope,
            revision: Default::default(),
            name,
            value: std::cell::RefCell::new(value),
            parent,
        })
    }

    pub(super) fn create_nodes(
        &mut self,
        document: &mut super::HtmlDocument,
        blueprint: &super::Blueprint,
        scope: Option<&Rc<ScopeNode>>,
        before: NodeId,
    ) -> Vec<NodeId> {
        let mut mutator = document.mutate();
        let nodes: Vec<_> = blueprint
            .roots
            .iter()
            .map(|root| mutator.deep_clone_node(*root))
            .collect();
        mutator.insert_nodes_before(before, &nodes);
        if let Some(scope) = scope {
            for &node in &nodes {
                self.items.insert(node, Rc::clone(scope));
            }
        }
        nodes
    }

    pub(super) fn remove_nodes(
        &mut self,
        document: &mut super::HtmlDocument,
        nodes: Vec<NodeId>,
    ) -> Vec<NodeId> {
        let mut dropped = Vec::new();
        let mut mutator = document.mutate();
        for node in nodes {
            if mutator.doc.get_node(node).is_some() {
                mutator.remove_and_drop_node_with(node, &mut |id| dropped.push(id));
            } else {
                dropped.push(node);
            }
        }
        dropped
    }

    pub(super) fn forget(&mut self, node: NodeId) {
        self.items.remove(&node);
        self.inherited.remove(&node);
        self.rows.remove(&node);
    }
}

impl BindingInstances {
    pub(super) fn forget(&mut self, node: NodeId) {
        self.events.remove(&node);
        self.menus.remove(&node);
    }

    pub(super) fn detach(
        &mut self,
        target: Target,
        selection: &mut SelectionCoordinator,
    ) -> Vec<super::Dependency> {
        match target {
            Target::Availability(node) => self.availability.remove(&node).map(|b| b.dependencies),
            Target::Value(id) => self.values.detach(id).map(|b| b.dependencies),
            Target::ComponentInput(id) => self.inputs.detach(id).map(|b| b.dependencies),
            Target::Property(id) => self.properties.detach(id).map(|b| {
                selection.detach(b.node, id);
                b.dependencies
            }),
            Target::Block(_) => unreachable!("template block is owned by TemplateInstances"),
        }
        .unwrap_or_default()
    }
}
