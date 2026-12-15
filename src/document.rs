use blitz_dom::{
    BaseDocument, DocumentMutator, LocalName, Node, NodeData, NodeId, ScrollBehavior,
    ScrollLogicalPosition,
};

use crate::dom::{attribute_name, html_name};

/// A point or scroll offset in CSS pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct DomPoint {
    /// Horizontal coordinate in CSS pixels.
    pub x: f64,

    /// Vertical coordinate in CSS pixels.
    pub y: f64,
}

/// A rectangle from the latest layout, in CSS pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct DomRect {
    /// Horizontal coordinate in CSS pixels.
    pub x: f64,

    /// Vertical coordinate in CSS pixels.
    pub y: f64,

    /// Width in CSS pixels.
    pub width: f64,

    /// Height in CSS pixels.
    pub height: f64,
}

/// Synchronous access during a page callback. Node ids belong to this document; newly
/// created nodes left detached are discarded when access ends. Mutations do not write models.
pub struct DomAccess<'a> {
    mutator: DocumentMutator<'a>,
    removed_nodes: bool,
    created: Vec<NodeId>,
}

impl<'a> DomAccess<'a> {
    /// Borrows a document for synchronous DOM access.
    pub fn new(document: &'a mut BaseDocument) -> Self {
        Self {
            mutator: document.mutate(),
            removed_nodes: false,
            created: Vec::new(),
        }
    }

    /// Returns matches under `root` in document order. Zero searches the document. Set `first_only` to stop at the first match.
    ///
    /// # Errors
    /// The selector is invalid or the root no longer exists.
    pub fn query(&self, root: u64, selector: &str, first_only: bool) -> Result<Vec<u64>, String> {
        let root = if root == 0 {
            self.mutator.doc.root_node().id
        } else {
            self.node(root)?.0
        };
        if first_only {
            self.mutator
                .doc
                .query_selector_in(root, selector)
                .map(|node| node.into_iter().map(NodeId::as_u64).collect())
                .map_err(|error| format!("invalid selector '{selector}': {error:?}"))
        } else {
            self.mutator
                .doc
                .query_selector_all_in(root, selector)
                .map(|nodes| nodes.into_iter().map(NodeId::as_u64).collect())
                .map_err(|error| format!("invalid selector '{selector}': {error:?}"))
        }
    }

    /// Returns the parent identifier, or zero for a node without a parent.
    ///
    /// # Errors
    /// The node no longer exists.
    pub fn parent(&self, node: u64) -> Result<u64, String> {
        let (_, node) = self.node(node)?;
        Ok(node.parent.map_or(0, NodeId::as_u64))
    }

    /// Returns the immediate children in document order.
    ///
    /// # Errors
    /// The node no longer exists.
    pub fn children(&self, node: u64) -> Result<Vec<u64>, String> {
        let (_, node) = self.node(node)?;
        Ok(node.children.iter().map(|id| id.as_u64()).collect())
    }

    /// Returns the tag name, or an empty string for a non-element node.
    ///
    /// # Errors
    /// The node no longer exists.
    pub fn tag(&self, node: u64) -> Result<String, String> {
        let (_, node) = self.node(node)?;
        Ok(node
            .element_data()
            .map(|element| element.name.local.to_string())
            .unwrap_or_default())
    }

    /// Returns the node's text content.
    ///
    /// # Errors
    /// The node no longer exists.
    pub fn text(&self, node: u64) -> Result<String, String> {
        let (id, node) = self.node(node)?;
        if let NodeData::Comment { contents } = &node.data {
            return Ok(contents.clone());
        }
        let mut text = String::new();
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            let entry = self.mutator.doc.get_node(id).unwrap();
            if let NodeData::Text(value) = &entry.data {
                text.push_str(&value.content);
            }
            pending.extend(entry.children.iter().rev().copied());
        }
        Ok(text)
    }

    /// Sets text content. On an element this replaces its children.
    ///
    /// # Errors
    /// The node is missing or does not support writable text.
    pub fn set_text(&mut self, node: u64, text: &str) -> Result<(), String> {
        let (node, entry) = self.node(node)?;
        match &entry.data {
            NodeData::Text(_) => self.mutator.set_node_text(node, text),
            NodeData::Comment { .. } => {
                if let NodeData::Comment { contents } =
                    &mut self.mutator.doc.get_node_mut(node).unwrap().data
                {
                    *contents = text.to_owned();
                }
            }
            NodeData::Element(_) => {
                self.removed_nodes = true;
                let mutator = &mut self.mutator;
                mutator.remove_and_drop_all_children(node);
                if !text.is_empty() {
                    let child = mutator.create_text_node(text);
                    mutator.append_children(node, &[child]);
                }
            }
            _ => return Err("this node does not have writable text content".to_owned()),
        }
        Ok(())
    }

    /// Looks up an attribute by its ASCII case-insensitive name. An absent attribute yields `None`.
    ///
    /// # Errors
    /// The node is missing or is not an element.
    pub fn attribute(&self, node: u64, name: &str) -> Result<Option<String>, String> {
        let (_, node) = self.element(node)?;
        let name = name.to_ascii_lowercase();
        Ok(node
            .element_data()
            .unwrap()
            .attr(LocalName::from(name))
            .map(str::to_owned))
    }

    /// Sets an attribute, or removes it when `value` is `None`.
    ///
    /// # Errors
    /// The name is invalid or the node is not a live element.
    pub fn set_attribute(
        &mut self,
        node: u64,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let (node, _) = self.element(node)?;
        valid_name(name)?;
        let name = attribute_name(&name.to_ascii_lowercase());
        let mutator = &mut self.mutator;
        match value {
            Some(value) => mutator.set_attribute(node, name, value),
            None => mutator.clear_attribute(node, name),
        }
        Ok(())
    }

    /// Creates a detached HTML element. Insert it before this access ends to keep it.
    ///
    /// # Errors
    /// The name is invalid or does not begin with an ASCII letter.
    pub fn create_element(&mut self, name: &str) -> Result<u64, String> {
        valid_name(name)?;
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err("an HTML tag name must start with an ASCII letter".to_owned());
        }
        let node = self
            .mutator
            .create_element(html_name(&name.to_ascii_lowercase()), Vec::new());
        self.created.push(node);
        Ok(node.as_u64())
    }

    /// Creates a detached text node. Insert it before this access ends to keep it.
    pub fn create_text(&mut self, text: &str) -> u64 {
        let node = self.mutator.create_text_node(text);
        self.created.push(node);
        node.as_u64()
    }

    /// Moves the child before the given anchor. An anchor of zero appends it.
    ///
    /// # Errors
    /// An identifier is stale, the parent is not an element, the anchor belongs elsewhere, or the move would create a cycle or move a document root.
    pub fn insert(&mut self, parent: u64, child: u64, before: u64) -> Result<(), String> {
        let (parent, _) = self.element(parent)?;
        let child = self.removable(child)?;
        let before = if before == 0 {
            None
        } else {
            let (before, anchor) = self.node(before)?;
            if anchor.parent != Some(parent) {
                return Err("the insertion anchor is not a child of the parent".to_owned());
            }
            if before == child {
                return Ok(());
            }
            Some(before)
        };
        let mut ancestor = Some(parent);
        while let Some(node) = ancestor {
            if node == child {
                return Err("a node cannot contain itself".to_owned());
            }
            ancestor = self.mutator.doc.get_node(node).unwrap().parent;
        }
        let mutator = &mut self.mutator;
        match before {
            Some(before) => mutator.insert_nodes_before(before, &[child]),
            None => mutator.append_children(parent, &[child]),
        }
        if mutator.doc.focus_boundary().is_some() {
            mutator.doc.validate_focus();
        }
        Ok(())
    }

    /// Removes a node and its subtree, invalidating their identifiers.
    ///
    /// # Errors
    /// The node is missing or is a document root.
    pub fn remove(&mut self, node: u64) -> Result<(), String> {
        let node = self.removable(node)?;
        self.removed_nodes = true;
        self.mutator.remove_and_drop_node(node);
        Ok(())
    }

    /// Requests focus for an element. Zero clears keyboard focus.
    ///
    /// # Errors
    /// The node is missing or cannot receive focus.
    pub fn focus(&mut self, node: u64) -> Result<(), String> {
        if node == 0 {
            self.mutator.doc.clear_focus();
        } else {
            let (node, _) = self.element(node)?;
            let doc = &mut self.mutator.doc;
            if !doc.can_receive_focus(node)
                || !doc.inside_focus_boundary(node)
                || doc.focus_boundary().is_some() && crate::controls::blocks(doc, node)
            {
                return Err("The element cannot receive focus.".into());
            }
            doc.set_focus_to(node);
        }
        Ok(())
    }

    /// Returns the last layout bounds in CSS pixels. A node without bounds yields a zero rectangle.
    ///
    /// # Errors
    /// The node no longer exists.
    pub fn rect(&self, node: u64) -> Result<DomRect, String> {
        let (node, _) = self.node(node)?;
        Ok(self
            .mutator
            .doc
            .get_client_bounding_rect(node)
            .map(|rect| DomRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            })
            .unwrap_or_default())
    }

    /// Reads scroll offsets in CSS pixels. Zero selects the viewport.
    ///
    /// # Errors
    /// A nonzero identifier does not name a live element.
    pub fn scroll_position(&self, node: u64) -> Result<DomPoint, String> {
        let point = if node == 0 {
            self.mutator.doc.viewport_scroll()
        } else {
            let (_, node) = self.element(node)?;
            *node.scroll_offset()
        };
        Ok(DomPoint {
            x: point.x,
            y: point.y,
        })
    }

    /// Sets scroll offsets in CSS pixels. Zero selects the viewport.
    ///
    /// # Errors
    /// A coordinate is not finite or the target element is unavailable.
    pub fn scroll_to(&mut self, node: u64, x: f64, y: f64) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("scroll coordinates must be finite".to_owned());
        }
        let node = if node == 0 {
            self.mutator
                .doc
                .try_root_element()
                .ok_or("the document has no root element")?
                .id
        } else {
            self.element(node)?.0
        };
        self.mutator
            .doc
            .scroll_to(node, x, y, ScrollBehavior::Instant);
        Ok(())
    }

    /// Scrolls the containing view to show the element.
    ///
    /// # Errors
    /// The identifier does not name a live element.
    pub fn scroll_into_view(&mut self, node: u64) -> Result<(), String> {
        let (node, _) = self.element(node)?;
        self.mutator.doc.scroll_into_view(
            node,
            ScrollBehavior::Instant,
            ScrollLogicalPosition::Nearest,
            ScrollLogicalPosition::Nearest,
        );
        Ok(())
    }

    /// Reports whether nodes were removed or newly created nodes remain detached.
    pub fn has_removed_nodes(&self) -> bool {
        self.removed_nodes
            || self.created.iter().any(|id| {
                self.mutator
                    .doc
                    .get_node(*id)
                    .is_some_and(|node| node.parent.is_none())
            })
    }

    fn node(&self, node: u64) -> Result<(NodeId, &Node), String> {
        let id = NodeId::from_u64(node);
        self.mutator
            .doc
            .get_node(id)
            .map(|node| (id, node))
            .ok_or_else(|| "the DOM node no longer exists".to_owned())
    }

    fn element(&self, node: u64) -> Result<(NodeId, &Node), String> {
        let (id, node) = self.node(node)?;
        node.element_data()
            .map(|_| (id, node))
            .ok_or_else(|| "this operation requires an element".to_owned())
    }

    fn removable(&self, node: u64) -> Result<NodeId, String> {
        let (node, _) = self.node(node)?;
        if node == self.mutator.doc.root_node().id
            || self
                .mutator
                .doc
                .try_root_element()
                .is_some_and(|root| root.id == node)
        {
            return Err("the document root cannot be removed or moved".to_owned());
        }
        Ok(node)
    }
}

impl Drop for DomAccess<'_> {
    fn drop(&mut self) {
        let mutator = &mut self.mutator;
        for node in &self.created {
            mutator.remove_node_if_unparented(*node);
        }
    }
}

fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '/' | '=' | '\'' | '"')
        })
    {
        return Err("an HTML name cannot be empty or contain whitespace, controls, quotes, '<', '>', '/' or '='".to_owned());
    }
    Ok(())
}
