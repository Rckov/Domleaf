use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::{BindingRuntime, Block, BlockKind, Blueprint, EachSpec, Entry, List};
use crate::controls::{Command, ListCursor};
use crate::dom;

struct Spacers {
    top: NodeId,
    top_size: NodeId,
    bottom: NodeId,
    bottom_size: NodeId,
}

pub(super) struct Virtual {
    #[cfg(test)]
    created: usize,
    #[cfg(test)]
    peak: usize,
    item_height: f64,
    list: Option<List>,
    first: usize,
    spacers: Option<Spacers>,
    heights: (f64, f64),
    measured: Option<(usize, usize)>,
}

impl Virtual {
    pub(super) fn new(item_height: f64) -> Self {
        Self {
            #[cfg(test)]
            created: 0,
            #[cfg(test)]
            peak: 0,
            item_height,
            list: None,
            first: 0,
            spacers: None,
            heights: (-1.0, -1.0),
            measured: None,
        }
    }

    fn length(&self) -> usize {
        self.list.as_ref().map_or(0, |list| list.length)
    }

    fn cursor_index(
        &self,
        entries: &[Entry],
        cursor: ListCursor<'_>,
    ) -> Result<Option<usize>, String> {
        let value = match cursor {
            ListCursor::Active(Some(node)) => {
                let position = entries
                    .iter()
                    .position(|row| row.nodes.first() == Some(&node));
                return Ok(position.map(|index| self.first + index));
            }
            ListCursor::Selection(Some(value)) => value,
            _ => return Ok(None),
        };
        for (index, row) in entries.iter().enumerate() {
            if let Some(scope) = &row.scope
                && scope.value.borrow().equals(value)?
            {
                return Ok(Some(self.first + index));
            }
        }
        if let Some(list) = &self.list {
            for index in 0..list.length {
                if list.item(index)?.equals(value)? {
                    return Ok(Some(index));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn missing(&self, document: &HtmlDocument) -> bool {
        self.spacers.as_ref().is_some_and(|spacers| {
            [
                spacers.top,
                spacers.top_size,
                spacers.bottom,
                spacers.bottom_size,
            ]
            .iter()
            .any(|node| document.get_node(*node).is_none())
        })
    }

    pub(super) fn remove(self, document: &mut HtmlDocument) {
        if let Some(spacers) = self.spacers {
            let mut mutator = document.mutate();
            for node in [spacers.top, spacers.bottom] {
                if mutator.doc.get_node(node).is_some() {
                    mutator.remove_and_drop_node(node);
                }
            }
        }
    }
}

impl BindingRuntime {
    #[cfg(test)]
    pub(crate) fn virtual_row_counts(&self) -> (usize, usize) {
        self.templates
            .blocks
            .entries()
            .filter_map(|(_, block)| block.virtualized.as_ref())
            .fold((0, 0), |(created, peak), v| {
                (created + v.created, peak.max(v.peak))
            })
    }
    pub(crate) fn virtual_navigation(
        &mut self,
        document: &mut HtmlDocument,
        owner: NodeId,
        cursor: ListCursor<'_>,
        command: Command,
    ) -> Option<Option<NodeId>> {
        let id = self.templates.blocks.entries().find_map(|(id, block)| {
            (block.virtualized.is_some()
                && document.get_node(block.anchor)?.parent == Some(owner)
                && matches!(&block.kind, BlockKind::Each(spec) if spec.list_row.is_some()))
            .then_some(id)
        })?;
        let mut block = self.templates.blocks.get_mut(id)?.take()?;
        let mut result = self.navigate_block(document, owner, &mut block, cursor, command);
        // Popup arrows wrap at the ends. An unavailable selection opens at the first enabled row.
        let wrap = matches!(cursor, ListCursor::Active(Some(_)))
            && matches!(command, Command::Up | Command::Down);
        if matches!(result, Ok(None)) && (command == Command::Toggle || wrap) {
            let edge = if command == Command::Up {
                Command::End
            } else {
                Command::Home
            };
            result = self.navigate_block(document, owner, &mut block, cursor, edge);
        }
        let row = match result {
            Ok(row) => row,
            Err(message) => {
                self.problems.push(block.problem(message));
                None
            }
        };
        self.templates.blocks[id] = Some(block);
        Some(row)
    }

    fn navigate_block(
        &mut self,
        document: &mut HtmlDocument,
        owner: NodeId,
        block: &mut Block,
        cursor: ListCursor<'_>,
        command: Command,
    ) -> Result<Option<NodeId>, String> {
        use crate::binding::blueprint::RowPredicate;
        let BlockKind::Each(spec) = &block.kind else {
            return Ok(None);
        };
        let spec = Rc::clone(spec);
        let virtualized = block.virtualized.as_ref().unwrap();
        let Some(list) = &virtualized.list else {
            return Ok(None);
        };
        if list.length == 0 {
            return Ok(None);
        }
        let forward = matches!(command, Command::Home | Command::Down | Command::Toggle);
        let mut index = if forward { 0 } else { list.length - 1 };
        if matches!(command, Command::Up | Command::Down | Command::Toggle)
            && let Some(i) = virtualized.cursor_index(&block.entries, cursor)?
        {
            index = match command {
                Command::Toggle => i,
                Command::Down if i + 1 < list.length => i + 1,
                Command::Up if i > 0 => i - 1,
                _ => return Ok(None),
            };
        }
        loop {
            let realized = index
                .checked_sub(virtualized.first)
                .and_then(|i| block.entries.get(i))
                .and_then(|entry| entry.nodes.first())
                .copied();
            if let Some(row) = realized {
                if dom::attribute(document, row, "disabled").is_none()
                    && dom::attribute(document, row, "aria-disabled") != Some("true")
                {
                    document.scroll_into_view(
                        row,
                        blitz_dom::ScrollBehavior::Instant,
                        blitz_dom::ScrollLogicalPosition::Nearest,
                        blitz_dom::ScrollLogicalPosition::Nearest,
                    );
                    return Ok(Some(row));
                }
            } else {
                let context = self.item_scope(&spec, &block.context, list.item(index)?);
                let mut dependencies = Vec::new();
                let mut evaluator = super::Evaluator {
                    host: &*self.host,
                    dependencies: &mut dependencies,
                };
                let mut disabled = false;
                for predicate in spec.list_row.iter().flatten() {
                    disabled = match predicate {
                        RowPredicate::Always => true,
                        RowPredicate::AriaDisabled(template) => {
                            evaluator.render(template, &context)? == "true"
                        }
                        RowPredicate::Disabled(template) => match template.single() {
                            Some(binding) => evaluator.evaluate(&binding.expr, &context)?.is_true(),
                            None => true,
                        },
                    };
                    if disabled {
                        break;
                    }
                }
                if !disabled {
                    break;
                }
            }
            if command == Command::Toggle
                || forward && index + 1 == list.length
                || !forward && index == 0
            {
                return Ok(None);
            }
            index = if forward { index + 1 } else { index - 1 };
        }
        let height = virtualized.item_height;
        let (port, viewport) = dom::scrollport_extent(document, owner).unwrap_or((0.0, height));
        let visible = ((viewport / height).ceil() as usize).max(1);
        let start = if forward {
            index
        } else {
            index.saturating_sub(visible - 1)
        };
        let first = start.saturating_sub(2);
        let last = start
            .saturating_add(visible)
            .saturating_add(2)
            .min(list.length);
        if let Some(top) = virtualized
            .spacers
            .as_ref()
            .and_then(|s| dom::vertical_extent(document, s.top_size))
            && let Some(scroller) = dom::scroll_port(document, block.anchor)
                .or_else(|| document.try_root_element().map(|node| node.id))
        {
            document.scroll_by(
                scroller,
                0.0,
                top.0 + start as f64 * height - port,
                blitz_dom::ScrollBehavior::Instant,
            );
        }
        self.reconcile(document, block, &spec, first, last)?;
        Ok(block
            .entries
            .get(index - first)
            .and_then(|entry| entry.nodes.first())
            .copied())
    }

    pub(crate) fn measure(&mut self, document: &HtmlDocument) -> bool {
        let mut changed = false;
        for block in self.templates.blocks.iter_mut().flatten() {
            let Some(virtualized) = block.virtualized.as_mut() else {
                continue;
            };
            virtualized.measured = measure_window(document, block.anchor, virtualized);
            if let Some((first, last)) = virtualized.measured {
                changed |=
                    first != virtualized.first || last != virtualized.first + block.entries.len();
            }
        }
        changed
    }

    pub(crate) fn apply_measurements(&mut self, document: &mut HtmlDocument) {
        for id in self.templates.blocks.ids() {
            let Some(mut block) = self.templates.blocks.get_mut(id).and_then(Option::take) else {
                continue;
            };
            if let BlockKind::Each(spec) = &block.kind
                && let Some((first, last)) = block
                    .virtualized
                    .as_mut()
                    .and_then(|virtualized| virtualized.measured.take())
            {
                let spec = Rc::clone(spec);
                if let Err(message) = self.reconcile(document, &mut block, &spec, first, last) {
                    self.problems.push(block.problem(message));
                }
            }
            self.templates.blocks[id] = Some(block);
        }
        self.refresh(document);
    }

    pub(super) fn refresh_virtual(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        spec: &EachSpec,
        list: Option<List>,
    ) -> Result<(), String> {
        let count = block.entries.len();
        let Some(virtualized) = block.virtualized.as_mut() else {
            return Ok(());
        };
        virtualized.list = list;
        if virtualized.spacers.is_none() {
            virtualized.spacers = Some(create_spacers(document, block.anchor, &spec.blueprint));
        }
        let length = virtualized.length();
        let first = virtualized.first.min(length);
        let last = (first + count).min(length);
        self.reconcile(document, block, spec, first, last)
    }

    fn reconcile(
        &mut self,
        document: &mut HtmlDocument,
        block: &mut Block,
        spec: &EachSpec,
        first: usize,
        last: usize,
    ) -> Result<(), String> {
        let Some(virtualized) = block.virtualized.as_mut() else {
            return Ok(());
        };
        let Some(spacers) = &virtualized.spacers else {
            return Ok(());
        };
        let bottom = spacers.bottom;
        let items = match &virtualized.list {
            Some(list) => (first..last)
                .map(|index| list.item(index))
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        let length = virtualized.length();
        let mut current = virtualized.first;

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
            let item = items[current - first].clone();
            let entry = self.create_item_entry(document, spec, &block.context, item, before);
            block.entries.insert(0, entry);
            #[cfg(test)]
            {
                virtualized.created += 1;
            }
        }
        while current + block.entries.len() < last {
            let item = items[current + block.entries.len() - first].clone();
            let entry = self.create_item_entry(document, spec, &block.context, item, bottom);
            block.entries.push(entry);
            #[cfg(test)]
            {
                virtualized.created += 1;
            }
        }
        for (entry, item) in block.entries.iter().zip(items) {
            self.rebind(document, entry, item);
        }

        let item_height = virtualized.item_height;
        let heights = (
            first as f64 * item_height,
            (length - last) as f64 * item_height,
        );
        if heights != virtualized.heights {
            set_spacer_height(document, spacers.top, spacers.top_size, heights.0);
            set_spacer_height(document, spacers.bottom, spacers.bottom_size, heights.1);
        }
        virtualized.heights = heights;
        virtualized.first = first;
        #[cfg(test)]
        {
            virtualized.peak = virtualized.peak.max(block.entries.len());
        }
        Ok(())
    }
}

fn create_spacers(document: &mut HtmlDocument, anchor: NodeId, blueprint: &Blueprint) -> Spacers {
    let row = blueprint.roots.first().and_then(|root| {
        let node = document.get_node(*root)?;
        let element = node.element_data()?;
        (&*element.name.local == "tr").then(|| {
            node.children
                .iter()
                .filter(|child| {
                    document
                        .get_node(**child)
                        .and_then(|child| child.element_data())
                        .is_some_and(|cell| matches!(&*cell.name.local, "td" | "th"))
                })
                .count()
                .max(1)
        })
    });
    let mut mutator = document.mutate();
    let spacer = |mutator: &mut blitz_dom::DocumentMutator<'_>| {
        let tag = if row.is_some() { "tr" } else { "div" };
        let node = mutator.create_element(dom::html_name(tag), Vec::new());
        mutator.set_attribute(node, dom::attribute_name("aria-hidden"), "true");
        let size = match row {
            Some(columns) => {
                let cell = mutator.create_element(dom::html_name("td"), Vec::new());
                mutator.set_attribute(cell, dom::attribute_name("colspan"), &columns.to_string());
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
            dom::attribute_name("style"),
            &format!(
                "display:block;box-sizing:border-box;height:{height}px;min-height:{height}px;max-height:{height}px;overflow:hidden"
            ),
        );
    } else {
        mutator.set_attribute(
            node,
            dom::attribute_name("style"),
            &format!("height:{height}px"),
        );
        mutator.set_attribute(
            size,
            dom::attribute_name("style"),
            &format!("height:{height}px;padding:0;border:0"),
        );
    }
}

fn measure_window(
    document: &HtmlDocument,
    anchor: NodeId,
    virtualized: &Virtual,
) -> Option<(usize, usize)> {
    let count = virtualized.length();
    if count == 0 {
        return Some((0, 0));
    }
    let spacers = virtualized.spacers.as_ref()?;
    let item_height = virtualized.item_height;
    let list_top = if let Some((top, _)) = dom::vertical_extent(document, spacers.top_size) {
        top
    } else {
        let (bottom, height) = dom::vertical_extent(document, spacers.bottom_size)?;
        bottom + height - count as f64 * item_height
    };
    let parent = document.get_node(anchor)?.parent?;
    let (port_top, port_height) = dom::scrollport_extent(document, parent)?;
    let list_bottom = list_top + count as f64 * item_height;
    Some(if list_top >= port_top + port_height {
        (0, 0)
    } else if list_bottom <= port_top {
        (count, count)
    } else {
        let offset = (port_top - list_top).max(0.0);
        let first = ((offset / item_height).floor() as usize)
            .saturating_sub(2)
            .min(count);
        let last = (((offset + port_height) / item_height).ceil() as usize)
            .saturating_add(2)
            .clamp(first, count);
        (first, last)
    })
}
