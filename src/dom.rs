use blitz_dom::{LocalName, Namespace, NodeData, NodeId, QualName};
use blitz_html::HtmlDocument;

use crate::binding::Value;

pub(crate) fn html_name(name: &str) -> QualName {
    QualName::new(
        None,
        Namespace::from("http://www.w3.org/1999/xhtml"),
        LocalName::from(name),
    )
}

pub(crate) fn attribute_name(name: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(name))
}

pub(crate) fn attribute<'a>(
    document: &'a blitz_dom::BaseDocument,
    node: NodeId,
    name: &str,
) -> Option<&'a str> {
    document
        .get_node(node)?
        .element_data()?
        .attr(LocalName::from(name))
}

pub(crate) fn set_attribute(
    document: &mut HtmlDocument,
    node: NodeId,
    name: &str,
    value: Option<&str>,
) -> bool {
    if document.get_node(node).is_none() || attribute(document, node, name) == value {
        return false;
    }
    let mut mutator = document.mutate();
    match value {
        Some(value) => mutator.set_attribute(node, attribute_name(name), value),
        None => mutator.clear_attribute(node, attribute_name(name)),
    }
    true
}

pub(crate) fn closest_attribute<'a>(
    document: &'a HtmlDocument,
    node: NodeId,
    name: &str,
) -> Option<&'a str> {
    let name = LocalName::from(name);
    let mut current = Some(node);
    while let Some(id) = current {
        let entry = document.get_node(id)?;
        if let Some(value) = entry
            .element_data()
            .and_then(|element| element.attr(name.clone()))
        {
            return Some(value);
        }
        current = entry.parent;
    }
    None
}

pub(crate) fn vertical_extent(document: &HtmlDocument, node: NodeId) -> Option<(f64, f64)> {
    let entry = document.get_node(node)?;
    if matches!(entry.data, NodeData::Text(_) | NodeData::Comment { .. }) {
        return None;
    }
    let rect = document.get_client_bounding_rect(node)?;
    if rect.x == 0.0 && rect.y == 0.0 && rect.width == 0.0 && rect.height == 0.0 {
        return None;
    }
    let top = rect.y + document.viewport_scroll().y + entry.scroll_offset().y;
    Some((top, rect.height))
}

pub(crate) fn scrollport_extent(document: &HtmlDocument, node: NodeId) -> Option<(f64, f64)> {
    match scroller(document, Some(node)) {
        Some(id) => {
            let entry = document.get_node(id)?;
            let (top, _) = vertical_extent(document, id)?;
            Some((
                top + f64::from(entry.final_layout().border.top),
                f64::from(entry.client_height()),
            ))
        }
        None => {
            let viewport = document.viewport();
            Some((
                document.viewport_scroll().y,
                f64::from(viewport.window_size.1) / viewport.scale_f64(),
            ))
        }
    }
}

pub(crate) fn scroll_port(document: &HtmlDocument, node: NodeId) -> Option<NodeId> {
    scroller(document, document.get_node(node)?.parent)
}

fn scroller(document: &HtmlDocument, start: Option<NodeId>) -> Option<NodeId> {
    let mut current = start;
    while let Some(id) = current {
        let entry = document.get_node(id)?;
        let scrolls = entry.primary_styles().is_some_and(|styles| {
            styles.get_box().overflow_x.is_scrollable()
                || styles.get_box().overflow_y.is_scrollable()
        });
        if scrolls {
            return Some(id);
        }
        current = entry.parent;
    }
    None
}

pub(crate) fn value(document: &HtmlDocument, node: NodeId) -> Value {
    let attribute = document
        .get_node(node)
        .and_then(|entry| entry.element_data())
        .and_then(|element| element.attr(LocalName::from("value")));
    match attribute {
        Some(value) => Value::Text(value.to_owned()),
        None => Value::Text(text_content(document, node).trim().to_owned()),
    }
}

fn text_content(document: &HtmlDocument, node: NodeId) -> String {
    let mut text = String::new();
    let mut pending = vec![node];
    while let Some(id) = pending.pop() {
        let Some(entry) = document.get_node(id) else {
            continue;
        };
        if let NodeData::Text(data) = &entry.data {
            text.push_str(&data.content);
        }
        pending.extend(entry.children.iter().rev().copied());
    }
    text
}
