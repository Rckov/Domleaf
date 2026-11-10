use std::collections::HashMap;
use std::rc::Rc;

use blitz_dom::{NodeData, NodeId};
use blitz_html::HtmlDocument;

use super::expression::{Expr, Placeholder, Template, parse_placeholder, parse_template};
use crate::upstream;

/// A binding problem found while compiling or evaluating markup.
pub(crate) struct Problem {
    /// Where the problem is, for example `attribute class` or `text`.
    pub(crate) source: String,
    /// The markup text that failed.
    pub(crate) markup: String,
    pub(crate) message: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventKind {
    Click,
    Input,
    Focus,
    Blur,
}

/// What one bound node does.
pub(crate) enum SpecKind {
    Text {
        template: Rc<Template>,
        markup: Rc<str>,
    },
    Attribute {
        name: Rc<str>,
        template: Rc<Template>,
        markup: Rc<str>,
        boolean: bool,
    },
    Event {
        kind: EventKind,
        placeholder: Rc<Placeholder>,
        markup: Rc<str>,
    },
    Each(Rc<EachSpec>),
    Component(Rc<str>),
}

/// A bound node, addressed by the index of its root and the child indices below that root.
pub(crate) struct Spec {
    pub(crate) root: usize,
    pub(crate) path: Vec<usize>,
    pub(crate) kind: SpecKind,
}

/// `<template each="item in Items">`, optionally virtualized with a fixed item height.
pub(crate) struct EachSpec {
    pub(crate) variable: Rc<str>,
    pub(crate) collection: Expr,
    pub(crate) markup: Rc<str>,
    pub(crate) blueprint: Blueprint,
    pub(crate) item_height: Option<f64>,
}

/// Inert nodes that are cloned for every instance, with the bindings of the clones.
pub(crate) struct Blueprint {
    pub(crate) roots: Vec<NodeId>,
    pub(crate) specs: Vec<Spec>,
}

/// HTML attributes whose presence is their value.
const BOOLEAN_ATTRIBUTES: [&str; 6] = [
    "hidden", "checked", "disabled", "selected", "readonly", "multiple",
];

fn event_kind(attribute: &str) -> Option<EventKind> {
    match attribute {
        "onclick" => Some(EventKind::Click),
        "oninput" => Some(EventKind::Input),
        "onfocus" => Some(EventKind::Focus),
        "onblur" => Some(EventKind::Blur),
        _ => None,
    }
}

/// Edits applied to the compiled nodes so clones never carry raw placeholders.
enum Strip {
    Attribute(NodeId, Rc<str>),
    Text(NodeId),
}

pub(crate) struct Compiler<'a> {
    pub(crate) components: &'a HashMap<String, Rc<Blueprint>>,
    /// Names of components whose blueprint is still being compiled.
    pub(crate) component_names: &'a [String],
    pub(crate) problems: &'a mut Vec<Problem>,
}

impl Compiler<'_> {
    /// Compiles the bindings below `roots` and removes their placeholders from the nodes.
    pub(crate) fn compile(&mut self, document: &mut HtmlDocument, roots: Vec<NodeId>) -> Blueprint {
        let mut specs = Vec::new();
        let mut strips = Vec::new();
        for (index, root) in roots.iter().enumerate() {
            let mut path = Vec::new();
            self.visit(document, *root, index, &mut path, &mut specs, &mut strips);
        }
        let mut mutator = document.mutate();
        for strip in strips {
            match strip {
                Strip::Attribute(node, name) => {
                    mutator.clear_attribute(node, upstream::attribute_name(&name));
                }
                Strip::Text(node) => mutator.set_node_text(node, ""),
            }
        }
        drop(mutator);
        Blueprint { roots, specs }
    }

    fn visit(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        root: usize,
        path: &mut Vec<usize>,
        specs: &mut Vec<Spec>,
        strips: &mut Vec<Strip>,
    ) {
        let Some(entry) = document.get_node(node) else {
            return;
        };
        let element = match &entry.data {
            NodeData::Text(text) => {
                match parse_template(&text.content) {
                    Ok(Some(template)) => {
                        specs.push(Spec {
                            root,
                            path: path.clone(),
                            kind: SpecKind::Text {
                                template: Rc::new(template),
                                markup: Rc::from(text.content.as_str()),
                            },
                        });
                        strips.push(Strip::Text(node));
                    }
                    Ok(None) => {}
                    Err(message) => self.problems.push(Problem {
                        source: "text".to_owned(),
                        markup: text.content.clone(),
                        message,
                    }),
                }
                return;
            }
            NodeData::Element(element) => element,
            NodeData::Document(_) => {
                let children = entry.children.to_vec();
                self.visit_children(document, children, root, path, specs, strips);
                return;
            }
            _ => return,
        };

        let tag = element.name.local.to_string().to_ascii_lowercase();
        let attributes: Vec<(String, String)> = element
            .attrs
            .iter()
            .map(|attribute| {
                (
                    attribute.name.local.to_string().to_ascii_lowercase(),
                    attribute.value.clone(),
                )
            })
            .collect();
        let template_contents = element.template_contents;
        let children = entry.children.to_vec();

        if tag == "template"
            && let Some((_, each)) = attributes.iter().find(|(name, _)| name == "each")
        {
            if let Some(spec) = self.each(document, each, &attributes, template_contents) {
                specs.push(Spec {
                    root,
                    path: path.clone(),
                    kind: SpecKind::Each(Rc::new(spec)),
                });
            }
            return;
        }

        for (name, value) in &attributes {
            self.attribute(node, name, value, root, path, specs, strips);
        }

        if self.components.contains_key(&tag) || self.component_names.contains(&tag) {
            specs.push(Spec {
                root,
                path: path.clone(),
                kind: SpecKind::Component(Rc::from(tag.as_str())),
            });
            return;
        }
        // Raw text elements hold CSS or script, not templates.
        if tag == "style" || tag == "script" || tag == "template" {
            return;
        }
        self.visit_children(document, children, root, path, specs, strips);
    }

    fn visit_children(
        &mut self,
        document: &mut HtmlDocument,
        children: Vec<NodeId>,
        root: usize,
        path: &mut Vec<usize>,
        specs: &mut Vec<Spec>,
        strips: &mut Vec<Strip>,
    ) {
        for (index, child) in children.into_iter().enumerate() {
            path.push(index);
            self.visit(document, child, root, path, specs, strips);
            path.pop();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attribute(
        &mut self,
        node: NodeId,
        name: &str,
        value: &str,
        root: usize,
        path: &[usize],
        specs: &mut Vec<Spec>,
        strips: &mut Vec<Strip>,
    ) {
        let template = match parse_template(value) {
            Ok(Some(template)) => template,
            Ok(None) => return,
            Err(message) => {
                self.problems.push(Problem {
                    source: format!("attribute {name}"),
                    markup: value.to_owned(),
                    message,
                });
                return;
            }
        };
        let markup: Rc<str> = Rc::from(value);
        let kind = if let Some(kind) = event_kind(name) {
            let Some(placeholder) = template.single() else {
                self.problems.push(Problem {
                    source: format!("attribute {name}"),
                    markup: value.to_owned(),
                    message: "an event attribute must contain exactly one placeholder".to_owned(),
                });
                return;
            };
            SpecKind::Event {
                kind,
                placeholder: Rc::new(placeholder.clone()),
                markup,
            }
        } else {
            SpecKind::Attribute {
                boolean: BOOLEAN_ATTRIBUTES.contains(&name) && template.single().is_some(),
                name: Rc::from(name),
                template: Rc::new(template),
                markup,
            }
        };
        specs.push(Spec {
            root,
            path: path.to_vec(),
            kind,
        });
        strips.push(Strip::Attribute(node, Rc::from(name)));
    }

    fn each(
        &mut self,
        document: &mut HtmlDocument,
        declaration: &str,
        attributes: &[(String, String)],
        contents: Option<NodeId>,
    ) -> Option<EachSpec> {
        let problem = |message: String| Problem {
            source: "attribute each".to_owned(),
            markup: declaration.to_owned(),
            message,
        };
        let Some((variable, expression)) = declaration.split_once(" in ") else {
            self.problems
                .push(problem("expected 'item in Collection'".to_owned()));
            return None;
        };
        let variable = variable.trim();
        if variable.is_empty() || !variable.chars().all(|c| c.is_alphanumeric() || c == '_') {
            self.problems
                .push(problem(format!("'{variable}' is not a variable name")));
            return None;
        }
        let collection = match parse_placeholder(expression.trim()) {
            Ok(placeholder) => placeholder.expr,
            Err(message) => {
                self.problems.push(problem(message));
                return None;
            }
        };
        let virtualized = attributes.iter().any(|(name, _)| name == "virtualize");
        let item_height = if virtualized {
            let height = attributes
                .iter()
                .find(|(name, _)| name == "item-height")
                .and_then(|(_, value)| value.trim().parse::<f64>().ok())
                .filter(|height| height.is_finite() && *height > 0.0);
            if height.is_none() {
                self.problems.push(problem(
                    "virtualize requires a positive item-height".to_owned(),
                ));
                return None;
            }
            height
        } else {
            None
        };

        let roots = contents
            .and_then(|contents| document.get_node(contents))
            .map(|contents| contents.children.to_vec())
            .unwrap_or_default();
        let roots = if item_height.is_some() {
            let elements: Vec<NodeId> = roots
                .into_iter()
                .filter(|root| !is_whitespace_text(document, *root))
                .collect();
            let single_element = elements.len() == 1
                && document
                    .get_node(elements[0])
                    .is_some_and(|node| node.is_element());
            if !single_element {
                self.problems.push(problem(
                    "a virtualized template must contain exactly one element".to_owned(),
                ));
                return None;
            }
            elements
        } else {
            roots
        };
        let blueprint = self.compile(document, roots);
        Some(EachSpec {
            variable: Rc::from(variable),
            collection,
            markup: Rc::from(declaration),
            blueprint,
            item_height,
        })
    }
}

fn is_whitespace_text(document: &HtmlDocument, node: NodeId) -> bool {
    matches!(
        document.get_node(node).map(|node| &node.data),
        Some(NodeData::Text(text)) if text.content.trim().is_empty()
    )
}

/// Follows child indices from a root.
pub(crate) fn node_at(document: &HtmlDocument, root: NodeId, path: &[usize]) -> Option<NodeId> {
    let mut node = root;
    for &index in path {
        node = *document.get_node(node)?.children.get(index)?;
    }
    Some(node)
}
