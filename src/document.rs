use blitz_dom::{
    BaseDocument, DocumentMutator, LocalName, NodeData, NodeId, ScrollBehavior,
    ScrollLogicalPosition,
};

use crate::dom::{attribute_name, html_name};

#[derive(Clone, Copy, Debug, Default)]
pub struct DomPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DomRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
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
    pub fn new(document: &'a mut BaseDocument) -> Self {
        Self {
            mutator: document.mutate(),
            removed_nodes: false,
            created: Vec::new(),
        }
    }

    pub fn query(&self, root: u64, selector: &str, first_only: bool) -> Result<Vec<u64>, String> {
        let root = if root == 0 {
            self.mutator.doc.root_node().id
        } else {
            self.node(root)?
        };
        if first_only {
            self.mutator.doc.query_selector_in(root, selector)
                .map(|node| node.into_iter().map(NodeId::as_u64).collect())
                .map_err(|error| format!("invalid selector '{selector}': {error:?}"))
        } else {
            self.mutator.doc.query_selector_all_in(root, selector)
                .map(|nodes| nodes.into_iter().map(NodeId::as_u64).collect())
                .map_err(|error| format!("invalid selector '{selector}': {error:?}"))
        }
    }

    pub fn parent(&self, node: u64) -> Result<u64, String> {
        let node = self.node(node)?;
        Ok(self.mutator.doc.get_node(node).unwrap().parent.map_or(0, NodeId::as_u64))
    }

    pub fn children(&self, node: u64) -> Result<Vec<u64>, String> {
        let node = self.node(node)?;
        Ok(self.mutator.doc.get_node(node).unwrap().children.iter()
            .map(|id| id.as_u64()).collect())
    }

    pub fn tag(&self, node: u64) -> Result<String, String> {
        let node = self.node(node)?;
        Ok(self.mutator.doc.get_node(node).unwrap().element_data()
            .map(|element| element.name.local.to_string()).unwrap_or_default())
    }

    pub fn text(&self, node: u64) -> Result<String, String> {
        let node = self.node(node)?;
        if let NodeData::Comment { contents } = &self.mutator.doc.get_node(node).unwrap().data {
            return Ok(contents.clone());
        }
        let mut text = String::new();
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            let entry = self.mutator.doc.get_node(node).unwrap();
            if let NodeData::Text(value) = &entry.data {
                text.push_str(&value.content);
            }
            pending.extend(entry.children.iter().rev().copied());
        }
        Ok(text)
    }

    pub fn set_text(&mut self, node: u64, text: &str) -> Result<(), String> {
        let node = self.node(node)?;
        match &self.mutator.doc.get_node(node).unwrap().data {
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

    pub fn attribute(&self, node: u64, name: &str) -> Result<Option<String>, String> {
        let node = self.element(node)?;
        let name = name.to_ascii_lowercase();
        Ok(self.mutator.doc.get_node(node).unwrap().element_data().unwrap()
            .attr(LocalName::from(name)).map(str::to_owned))
    }

    pub fn set_attribute(&mut self, node: u64, name: &str, value: Option<&str>) -> Result<(), String> {
        let node = self.element(node)?;
        valid_name(name)?;
        let name = attribute_name(&name.to_ascii_lowercase());
        let mutator = &mut self.mutator;
        match value {
            Some(value) => mutator.set_attribute(node, name, value),
            None => mutator.clear_attribute(node, name),
        }
        Ok(())
    }

    pub fn create_element(&mut self, name: &str) -> Result<u64, String> {
        valid_name(name)?;
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err("an HTML tag name must start with an ASCII letter".to_owned());
        }
        let node = self.mutator
            .create_element(html_name(&name.to_ascii_lowercase()), Vec::new());
        self.created.push(node);
        Ok(node.as_u64())
    }

    pub fn create_text(&mut self, text: &str) -> u64 {
        let node = self.mutator.create_text_node(text);
        self.created.push(node);
        node.as_u64()
    }

    pub fn insert(&mut self, parent: u64, child: u64, before: u64) -> Result<(), String> {
        let parent = self.element(parent)?;
        let child = self.removable(child)?;
        let before = if before == 0 {
            None
        } else {
            Some(self.node(before)?)
        };
        if let Some(before) = before {
            if self.mutator.doc.get_node(before).unwrap().parent != Some(parent) {
                return Err("the insertion anchor is not a child of the parent".to_owned());
            }
            if before == child {
                return Ok(());
            }
        }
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
        Ok(())
    }

    pub fn remove(&mut self, node: u64) -> Result<(), String> {
        let node = self.removable(node)?;
        self.removed_nodes = true;
        self.mutator.remove_and_drop_node(node);
        Ok(())
    }

    pub fn focus(&mut self, node: u64) -> Result<(), String> {
        if node == 0 {
            self.mutator.doc.clear_focus();
        } else {
            let node = self.element(node)?;
            self.mutator.doc.set_focus_to(node);
        }
        Ok(())
    }

    pub fn rect(&self, node: u64) -> Result<DomRect, String> {
        let node = self.node(node)?;
        Ok(self.mutator.doc.get_client_bounding_rect(node)
            .map(|rect| DomRect { x: rect.x, y: rect.y, width: rect.width, height: rect.height })
            .unwrap_or_default())
    }

    pub fn scroll_position(&self, node: u64) -> Result<DomPoint, String> {
        let point = if node == 0 {
            self.mutator.doc.viewport_scroll()
        } else {
            let node = self.element(node)?;
            *self.mutator.doc.get_node(node).unwrap().scroll_offset()
        };
        Ok(DomPoint { x: point.x, y: point.y })
    }

    pub fn scroll_to(&mut self, node: u64, x: f64, y: f64) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("scroll coordinates must be finite".to_owned());
        }
        let node = if node == 0 {
            self.mutator.doc.try_root_element().ok_or("the document has no root element")?.id
        } else {
            self.element(node)?
        };
        self.mutator.doc.scroll_to(node, x, y, ScrollBehavior::Instant);
        Ok(())
    }

    pub fn scroll_into_view(&mut self, node: u64) -> Result<(), String> {
        let node = self.element(node)?;
        self.mutator.doc.scroll_into_view(
            node,
            ScrollBehavior::Instant,
            ScrollLogicalPosition::Nearest,
            ScrollLogicalPosition::Nearest,
        );
        Ok(())
    }

    pub fn has_removed_nodes(&self) -> bool {
        self.removed_nodes || self.created.iter().any(|id| {
            self.mutator.doc.get_node(*id).is_some_and(|node| node.parent.is_none())
        })
    }

    fn node(&self, node: u64) -> Result<NodeId, String> {
        let id = NodeId::from_u64(node);
        self.mutator.doc.get_node(id).map(|_| id)
            .ok_or_else(|| "the DOM node no longer exists".to_owned())
    }

    fn element(&self, node: u64) -> Result<NodeId, String> {
        let node = self.node(node)?;
        self.mutator.doc.get_node(node).unwrap().element_data()
            .map(|_| node).ok_or_else(|| "this operation requires an element".to_owned())
    }

    fn removable(&self, node: u64) -> Result<NodeId, String> {
        let node = self.node(node)?;
        if node == self.mutator.doc.root_node().id
            || self.mutator.doc.try_root_element().is_some_and(|root| root.id == node)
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
    if name.is_empty() || name.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '/' | '=' | '\'' | '"')
    }) {
        return Err("an HTML name cannot be empty or contain whitespace, controls, quotes, '<', '>', '/' or '='".to_owned());
    }
    Ok(())
}
