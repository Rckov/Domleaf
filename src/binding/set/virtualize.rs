use std::rc::Rc;

use blitz_dom::NodeId;
use blitz_html::HtmlDocument;

use super::{BindingSet, Block, BlockKind, Blueprint, EachSpec, List};
use crate::dom;

struct Spacers {
    top: NodeId,
    top_size: NodeId,
    bottom: NodeId,
    bottom_size: NodeId,
}

pub(super) struct Virtual {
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

    pub(super) fn missing(&self, document: &HtmlDocument) -> bool {
        self.spacers.as_ref().is_some_and(|spacers| {
            [spacers.top, spacers.top_size, spacers.bottom, spacers.bottom_size]
                .iter().any(|node| document.get_node(*node).is_none())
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

impl BindingSet {
    pub(crate) fn measure(&mut self, document: &HtmlDocument) -> bool {
        let mut changed = false;
        for block in self.blocks.iter_mut().flatten() {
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
        for id in 0..self.blocks.len() {
            let Some(mut block) = self.blocks[id].take() else {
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
            self.blocks[id] = Some(block);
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
        }
        while current + block.entries.len() < last {
            let item = items[current + block.entries.len() - first].clone();
            let entry = self.create_item_entry(document, spec, &block.context, item, bottom);
            block.entries.push(entry);
        }
        for (entry, item) in block.entries.iter().zip(items) {
            self.rebind(entry, item);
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
    let list_top = match (
        dom::vertical_extent(document, spacers.top_size),
        dom::vertical_extent(document, spacers.bottom_size),
    ) {
        (Some((top, _)), _) => top,
        (None, Some((bottom, height))) => bottom + height - count as f64 * item_height,
        (None, None) => return None,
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
        let last = (((offset + port_height) / item_height).ceil() as usize + 2).clamp(first, count);
        (first, last)
    })
}
