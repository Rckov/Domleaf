use blitz_dom::{LocalName, Namespace, NodeData, NodeId, QualName};
use blitz_html::HtmlDocument;
use style::values::computed::Overflow;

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
    let mut current = Some(node);
    while let Some(id) = current {
        let entry = document.get_node(id)?;
        let scrolls = entry.primary_styles().is_some_and(|styles| {
            is_scroll_overflow(styles.get_box().overflow_x)
                || is_scroll_overflow(styles.get_box().overflow_y)
        });
        if scrolls {
            let (top, _) = vertical_extent(document, id)?;
            return Some((
                top + f64::from(entry.final_layout().border.top),
                f64::from(entry.client_height()),
            ));
        }
        current = entry.parent;
    }
    let viewport = document.viewport();
    Some((
        document.viewport_scroll().y,
        f64::from(viewport.window_size.1) / viewport.scale_f64(),
    ))
}

fn is_scroll_overflow(overflow: Overflow) -> bool {
    matches!(
        overflow,
        Overflow::Auto | Overflow::Scroll | Overflow::Hidden
    )
}
