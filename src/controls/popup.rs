use blitz_dom::{BoundingRect, NodeId};
use blitz_html::HtmlDocument;

use crate::dom::{attribute, set_attribute};

#[derive(Clone, Copy)]
pub(super) enum Placement {
    Below { anchor: NodeId, fit: bool },
    Beside(NodeId),
    At(f64, f64),
}

pub(super) struct Popup {
    pub(super) owner: NodeId,
    pub(super) element: NodeId,
    pub(super) measure_after: Option<u64>,
    placement: Placement,
    authored_style: Option<String>,
    applied_style: Option<String>,
}

impl Popup {
    pub(super) fn new(owner: NodeId, element: NodeId, placement: Placement) -> Self {
        Self {
            owner,
            element,
            measure_after: None,
            placement,
            authored_style: None,
            applied_style: None,
        }
    }

    pub(super) fn style_changed(&self, document: &HtmlDocument) -> bool {
        attribute(document, self.element, "style") != self.applied_style.as_deref()
    }

    pub(super) fn measure(&mut self, document: &mut HtmlDocument) {
        if self.style_changed(document) {
            self.authored_style = attribute(document, self.element, "style").map(str::to_owned);
        }
        self.measure_after = Some(document.tree().geometry_generation());
        let hidden = format!("visibility:hidden;left:0px;top:0px{}", self.width(document));
        self.apply_style(document, hidden);
    }

    fn apply_style(&mut self, document: &mut HtmlDocument, position: String) {
        let style = match &self.authored_style {
            Some(authored) => format!("{authored};{position}"),
            None => position,
        };
        set_attribute(document, self.element, "style", Some(&style));
        self.applied_style = Some(style);
    }

    pub(super) fn restore_style(&self, document: &mut HtmlDocument) {
        // A binding or DOM callback can replace the style just before the popup closes.
        if !self.style_changed(document) {
            set_attribute(
                document,
                self.element,
                "style",
                self.authored_style.as_deref(),
            );
        }
    }

    pub(super) fn position(&mut self, document: &mut HtmlDocument) -> bool {
        let Some(style) = self.position_style(document) else {
            return false;
        };
        self.apply_style(document, style);
        self.measure_after = None;
        true
    }

    fn width(&self, document: &HtmlDocument) -> String {
        match self.placement {
            Placement::Below { anchor, fit: true } => rect(document, anchor)
                .map(|rect| format!(";min-width:{}px", rect.width))
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Computes the final style from the layout of the hidden popup, whose `left:0;top:0` box
    /// marks the origin of its containing block.
    fn position_style(&self, document: &HtmlDocument) -> Option<String> {
        let size = rect(document, self.element)?;
        let viewport = document.viewport();
        let scale = viewport.scale_f64();
        let width = f64::from(viewport.window_size.0) / scale;
        let height = f64::from(viewport.window_size.1) / scale;
        let (x, y, space) = match self.placement {
            Placement::Below { anchor, .. } => {
                let anchor = rect(document, anchor)?;
                let below = height - anchor.y - anchor.height;
                if size.height <= below || below >= anchor.y {
                    (anchor.x, anchor.y + anchor.height, below)
                } else {
                    (anchor.x, (anchor.y - size.height).max(0.0), anchor.y)
                }
            }
            Placement::Beside(anchor) => {
                let anchor = rect(document, anchor)?;
                let right = anchor.x + anchor.width;
                let x = if right + size.width <= width {
                    right
                } else {
                    anchor.x - size.width
                };
                (x, anchor.y.min(height - size.height), height)
            }
            Placement::At(x, y) => {
                let x = if x + size.width <= width {
                    x
                } else {
                    x - size.width
                };
                let y = if y + size.height <= height {
                    y
                } else {
                    y - size.height
                };
                (x, y, height)
            }
        };
        let x = x.min(width - size.width).max(0.0);
        let y = y.max(0.0);
        Some(format!(
            "left:{}px;top:{}px;max-height:{}px{}",
            x - size.x,
            y - size.y,
            space.min(height - y).max(0.0),
            self.width(document)
        ))
    }
}

fn rect(document: &HtmlDocument, node: NodeId) -> Option<BoundingRect> {
    let mut rect = document.get_client_bounding_rect(node)?;
    // Position the popup's border box, independently of its scrolled content.
    let scroll = document.get_node(node)?.scroll_offset();
    rect.x += scroll.x;
    rect.y += scroll.y;
    (rect.width > 0.0 || rect.height > 0.0).then_some(rect)
}
