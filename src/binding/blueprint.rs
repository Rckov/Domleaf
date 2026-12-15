use std::collections::HashMap;
use std::rc::Rc;

use blitz_dom::{NodeData, NodeId};
use blitz_html::HtmlDocument;

use super::expression::{
    Expr, Part, Placeholder, Template, parse_event_template, parse_expression, parse_placeholder,
    parse_template,
};
use crate::dom;

pub(crate) struct Problem {
    pub(crate) code: crate::DiagnosticCode,
    pub(crate) component: Option<String>,
    pub(crate) source: String,
    pub(crate) markup: String,
    pub(crate) message: String,
}

impl Problem {
    pub(crate) fn in_component(mut self, uri: Option<&str>) -> Self {
        if let Some(uri) = uri {
            self.component = Some(uri.to_owned());
        }
        self
    }
}

pub(crate) use blitz_traits::events::DomEventKind as EventKind;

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
        placeholder: Option<Rc<Placeholder>>,
        markup: Rc<str>,
    },
    Property {
        placeholder: Rc<Placeholder>,
        markup: Rc<str>,
    },
    Each(Rc<EachSpec>),
    If(Rc<IfSpec>),
    Component {
        tag: Rc<str>,
        inputs: Vec<ComponentInputSpec>,
    },
    Menu(Rc<Blueprint>),
}

pub(crate) struct ComponentInputSpec {
    pub(crate) name: Rc<str>,
    pub(crate) template: Rc<Template>,
    pub(crate) markup: Rc<str>,
}

pub(crate) struct Spec {
    pub(crate) root: usize,
    pub(crate) path: Vec<usize>,
    pub(crate) kind: SpecKind,
}

pub(crate) struct EachSpec {
    pub(crate) list_row: Option<Vec<RowPredicate>>,
    pub(crate) variable: Rc<str>,
    pub(crate) collection: Expr,
    pub(crate) markup: Rc<str>,
    pub(crate) blueprint: Blueprint,
    pub(crate) item_height: Option<f64>,
    pub(crate) children: Option<Expr>,
}

pub(crate) enum RowPredicate {
    Always,
    Disabled(Template),
    AriaDisabled(Template),
}

pub(crate) struct IfSpec {
    pub(crate) condition: Expr,
    pub(crate) markup: Rc<str>,
    pub(crate) blueprint: Blueprint,
}

pub(crate) struct Blueprint {
    pub(crate) roots: Vec<NodeId>,
    pub(crate) specs: Vec<Spec>,
}

const BOOLEAN_ATTRIBUTES: [&str; 6] = [
    "hidden", "checked", "disabled", "selected", "readonly", "multiple",
];

pub(crate) const SELECTIONS: [&str; 4] = ["list-box", "tree-view", "tab-control", "combo-box"];

pub(crate) const MENU_TARGET: &str = "target";

fn event_kind(name: &str) -> Option<EventKind> {
    if name.starts_with("on") {
        return None;
    }
    name.parse().ok()
}

fn legacy_handler(value: &str) -> Result<Option<Placeholder>, String> {
    match parse_event_template(value)? {
        Some(template) => template
            .single()
            .cloned()
            .map(Some)
            .ok_or_else(|| "an event attribute must contain exactly one placeholder".to_owned()),
        None => Ok(None),
    }
}

enum Strip {
    Attribute(NodeId, Rc<str>),
    Text(NodeId),
}

pub(crate) struct ComponentDefinition {
    pub(crate) parameters: Vec<Rc<str>>,
    pub(crate) roots: Vec<NodeId>,
}

pub(crate) struct Compiler<'a> {
    pub(crate) components: &'a HashMap<String, ComponentDefinition>,
    pub(crate) problems: &'a mut Vec<Problem>,
}

impl Compiler<'_> {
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
                    mutator.clear_attribute(node, dom::attribute_name(&name));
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
                    Ok(Some(mut template)) => {
                        self.validate_two_way(&mut template, false, "text", &text.content);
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
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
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

        if tag == "template" {
            let attribute = |wanted: &str| {
                attributes
                    .iter()
                    .find(|(name, _)| name == wanted)
                    .map(|(_, value)| value.as_str())
            };
            let kind = match (attribute("each"), attribute("if")) {
                (Some(each), None) => self
                    .each(document, node, each, &attributes, template_contents)
                    .map(|spec| SpecKind::Each(Rc::new(spec))),
                (None, Some(condition)) => self
                    .condition(document, condition, template_contents)
                    .map(|spec| SpecKind::If(Rc::new(spec))),
                (Some(each), Some(_)) => {
                    self.problems.push(Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: "attribute each".to_owned(),
                        markup: each.to_owned(),
                        message: "a template takes either each or if".to_owned(),
                    });
                    None
                }
                (None, None) => return,
            };
            if let Some(kind) = kind {
                specs.push(Spec {
                    root,
                    path: path.clone(),
                    kind,
                });
            }
            return;
        }

        let component_link = tag == "link"
            && attributes
                .iter()
                .any(|(name, value)| name == "rel" && value.eq_ignore_ascii_case("component"));
        let first_spec = specs.len();
        let mut invalid_click = None;
        for (name, value) in &attributes {
            if component_link && name == "href" {
                continue;
            }
            if let Some(suffix) = name.strip_prefix("on")
                && (suffix.starts_with(':') || value.contains('{'))
            {
                match self.event(&tag, suffix, value, &attributes) {
                    Ok(None) if !suffix.starts_with(':') => continue,
                    Ok(None) => {}
                    Ok(Some(kind)) => specs.push(Spec {
                        root,
                        path: path.clone(),
                        kind,
                    }),
                    Err(message) => {
                        self.problems.push(Problem {
                            code: crate::DiagnosticCode::InvalidMarkup,
                            component: None,
                            source: format!("{tag} attribute {name}"),
                            markup: value.clone(),
                            message,
                        });
                        if matches!(suffix, ":click" | "click") {
                            invalid_click = Some(value.as_str());
                        }
                    }
                }
                strips.push(Strip::Attribute(node, Rc::from(name.as_str())));
                continue;
            }
            let (target, result) = if let Some(target) = name.strip_prefix("bind:") {
                strips.push(Strip::Attribute(node, Rc::from(name.as_str())));
                let result = bind_template(&tag, target, value, &attributes).map(|template| {
                    let markup = format!("{{{}, mode=twoway}}", value.trim());
                    self.attribute(&tag, target, &markup, template)
                });
                (target, result)
            } else {
                let result = parse_template(value).map(|template| {
                    template.and_then(|template| self.attribute(&tag, name, value, template))
                });
                (name.as_str(), result)
            };
            match result {
                Ok(Some(kind)) => {
                    specs.push(Spec {
                        root,
                        path: path.clone(),
                        kind,
                    });
                    strips.push(Strip::Attribute(node, Rc::from(target)));
                }
                Ok(None) => {}
                Err(message) => self.problems.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: format!("attribute {name}"),
                    markup: value.clone(),
                    message,
                }),
            }
        }

        if let Some(markup) = invalid_click
            && !specs[first_spec..].iter().any(|spec| {
                matches!(
                    spec.kind,
                    SpecKind::Event {
                        kind: EventKind::Click,
                        ..
                    }
                )
            })
        {
            specs.push(Spec {
                root,
                path: path.clone(),
                kind: SpecKind::Event {
                    kind: EventKind::Click,
                    placeholder: None,
                    markup: Rc::from(markup),
                },
            });
        }

        if tag == "context-menu" {
            let menu = self.compile(document, children);
            specs.push(Spec {
                root,
                path: path.clone(),
                kind: SpecKind::Menu(Rc::new(menu)),
            });
            return;
        }
        if let Some(definition) = self.components.get(&tag) {
            let parameters = &definition.parameters;
            let mut inputs = Vec::new();
            for parameter in parameters {
                let Some((_, value)) = attributes
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(parameter))
                else {
                    continue;
                };
                let template = match parse_template(value) {
                    Ok(Some(template)) => template,
                    Ok(None) => Template {
                        parts: vec![Part::Literal(value.clone())],
                    },
                    Err(_) => continue,
                };
                if template.parts.iter().any(
                    |part| matches!(part, Part::Placeholder(placeholder) if placeholder.two_way),
                ) {
                    self.problems.push(Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: format!("component {tag} parameter {parameter}"),
                        markup: value.clone(),
                        message: "component parameters are one-way inputs".to_owned(),
                    });
                    continue;
                }
                inputs.push(ComponentInputSpec {
                    name: Rc::clone(parameter),
                    template: Rc::new(template),
                    markup: Rc::from(value.as_str()),
                });
            }
            specs.push(Spec {
                root,
                path: path.clone(),
                kind: SpecKind::Component {
                    tag: Rc::from(tag.as_str()),
                    inputs,
                },
            });
            return;
        }
        if tag == "style" || tag == "script" {
            return;
        }
        self.visit_children(document, children, root, path, specs, strips);
    }

    fn event(
        &mut self,
        tag: &str,
        suffix: &str,
        value: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<SpecKind>, String> {
        let (event, mut handler) = if let Some(event) = suffix.strip_prefix(':') {
            let expr = parse_expression(value, true)?;
            if attributes.iter().any(|(other, body)| {
                other.strip_prefix("on") == Some(event)
                    && matches!(legacy_handler(body), Ok(Some(_)))
            }) {
                return Ok(None);
            }
            (
                event,
                Placeholder {
                    expr,
                    two_way: false,
                },
            )
        } else {
            let Some(handler) = legacy_handler(value)? else {
                return Ok(None);
            };
            if attributes
                .iter()
                .any(|(other, _)| other.strip_prefix("on:") == Some(suffix))
            {
                return Err(format!(
                    "'on:{suffix}' conflicts with 'on{suffix}'; use only one handler"
                ));
            }
            (suffix, handler)
        };
        let kind = event_kind(event).ok_or_else(|| format!("unknown event '{event}'"))?;
        let mut report = |message: &str| {
            self.problems.push(Problem {
                code: crate::DiagnosticCode::InvalidMarkup,
                component: None,
                source: format!("{tag} attribute on{suffix}"),
                markup: value.to_owned(),
                message: message.to_owned(),
            });
        };
        if handler.two_way {
            report("two-way binding requires a writable property, not an event");
            handler.two_way = false;
        }
        if event == "keypress" {
            report("keypress is recognized but is not emitted; use keydown or keyup");
        }
        let placeholder = if handler.expr.can_resolve_to_action() {
            Some(Rc::new(handler))
        } else {
            report("expected an action; the expression produces a scalar value");
            None
        };
        Ok(Some(SpecKind::Event {
            kind,
            placeholder,
            markup: Rc::from(value),
        }))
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

    fn attribute(
        &mut self,
        tag: &str,
        name: &str,
        value: &str,
        mut template: Template,
    ) -> Option<SpecKind> {
        let supports_two_way = template.single().is_some() && supports_two_way(tag, name);
        self.validate_two_way(
            &mut template,
            supports_two_way,
            &format!("attribute {name}"),
            value,
        );
        let markup: Rc<str> = Rc::from(value);
        let kind = if name == "value" && SELECTIONS.contains(&tag) {
            let Some(placeholder) = template.single() else {
                self.problems.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: format!("attribute {name}"),
                    markup: value.to_owned(),
                    message: "a selection value must contain exactly one placeholder".to_owned(),
                });
                return None;
            };
            SpecKind::Property {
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
        Some(kind)
    }

    fn condition(
        &mut self,
        document: &mut HtmlDocument,
        declaration: &str,
        contents: Option<NodeId>,
    ) -> Option<IfSpec> {
        let condition = if declaration.trim_start().starts_with('{') {
            parse_template(declaration).and_then(|template| {
                let mut template = template.ok_or("expected a condition inside braces")?;
                self.validate_two_way(&mut template, false, "attribute if", declaration);
                template
                    .single()
                    .map(|placeholder| placeholder.expr.clone())
                    .ok_or_else(|| "expected one condition expression".to_owned())
            })
        } else {
            parse_expression(declaration, false)
        };
        let condition = match condition {
            Ok(expr) => expr,
            Err(message) => {
                self.problems.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: "attribute if".to_owned(),
                    markup: declaration.to_owned(),
                    message,
                });
                return None;
            }
        };
        let roots = contents
            .and_then(|contents| document.get_node(contents))
            .map(|contents| contents.children.to_vec())
            .unwrap_or_default();
        Some(IfSpec {
            condition,
            markup: Rc::from(declaration),
            blueprint: self.compile(document, roots),
        })
    }

    fn each(
        &mut self,
        document: &mut HtmlDocument,
        node: NodeId,
        declaration: &str,
        attributes: &[(String, String)],
        contents: Option<NodeId>,
    ) -> Option<EachSpec> {
        let problem = |message: String| Problem {
            code: crate::DiagnosticCode::InvalidMarkup,
            component: None,
            source: "attribute each".to_owned(),
            markup: declaration.to_owned(),
            message,
        };
        let parts =
            declaration
                .trim()
                .split_once(char::is_whitespace)
                .and_then(|(variable, rest)| {
                    let expression = rest.trim_start().strip_prefix("in")?;
                    expression
                        .starts_with(char::is_whitespace)
                        .then_some((variable, expression.trim_start()))
                });
        let Some((variable, expression)) = parts else {
            self.problems
                .push(problem("expected 'item in Collection'".to_owned()));
            return None;
        };
        if !variable.starts_with(|c: char| c.is_alphabetic() || c == '_')
            || !variable.chars().all(|c| c.is_alphanumeric() || c == '_')
            || matches!(variable, "true" | "false" | "null")
        {
            self.problems
                .push(problem(format!("'{variable}' is not a variable name")));
            return None;
        }
        let collection = match parse_placeholder(expression.trim()) {
            Ok(placeholder) if placeholder.two_way => {
                self.problems
                    .push(problem("a collection cannot be bound two-way".to_owned()));
                return None;
            }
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
        let children = match attributes.iter().find(|(name, _)| name == "children") {
            Some((_, declaration)) => match parse_placeholder(declaration.trim()) {
                Ok(placeholder) if placeholder.two_way => {
                    self.problems.push(Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: "attribute children".to_owned(),
                        markup: declaration.clone(),
                        message: "children cannot be bound two-way".to_owned(),
                    });
                    return None;
                }
                Ok(placeholder) => Some(placeholder.expr),
                Err(message) => {
                    self.problems.push(Problem {
                        code: crate::DiagnosticCode::InvalidMarkup,
                        component: None,
                        source: "attribute children".to_owned(),
                        markup: declaration.clone(),
                        message,
                    });
                    return None;
                }
            },
            None => None,
        };
        if children.is_some() && virtualized {
            self.problems.push(problem(
                "a template takes either children or virtualize".to_owned(),
            ));
            return None;
        }

        let roots = contents
            .and_then(|contents| document.get_node(contents))
            .map(|contents| contents.children.to_vec())
            .unwrap_or_default();
        let roots = if item_height.is_some() {
            let elements: Vec<NodeId> = roots
                .into_iter()
                .filter(
                    |root| match document.get_node(*root).map(|node| &node.data) {
                        Some(NodeData::Comment { .. }) => false,
                        Some(NodeData::Text(text)) => !text.content.trim().is_empty(),
                        _ => true,
                    },
                )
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
        let list_parent = document
            .get_node(node)
            .and_then(|n| n.parent)
            .and_then(|id| document.get_node(id))
            .and_then(|n| n.element_data())
            .is_some_and(|el| &*el.name.local == "list-box");
        let mut list_row = None;
        if item_height.is_some() && list_parent {
            let row = roots[0];
            if document
                .get_node(row)
                .and_then(|n| n.element_data())
                .is_none_or(|el| &*el.name.local != "list-item")
            {
                self.problems.push(problem(
                    "A virtual list-box requires one list-item per row.".into(),
                ));
                return None;
            }
            if self.contains_nested_list_item(document, row) {
                self.problems.push(problem(
                    "A virtual list-box row cannot contain another list-item.".into(),
                ));
                return None;
            }
            let mut predicates = Vec::new();
            for name in ["disabled", "aria-disabled"] {
                if let Some(value) = dom::attribute(document, row, name) {
                    match parse_template(value) {
                        Ok(Some(template)) if name == "aria-disabled" => {
                            predicates.push(RowPredicate::AriaDisabled(template))
                        }
                        Ok(Some(template)) => predicates.push(RowPredicate::Disabled(template)),
                        Ok(None) if name == "disabled" || value == "true" => {
                            predicates.push(RowPredicate::Always)
                        }
                        Ok(None) => {}
                        Err(message) => {
                            self.problems.push(problem(message));
                            return None;
                        }
                    }
                }
            }
            list_row = Some(predicates);
        }
        let blueprint = self.compile(document, roots);
        Some(EachSpec {
            list_row,
            variable: Rc::from(variable),
            collection,
            markup: Rc::from(declaration),
            blueprint,
            item_height,
            children,
        })
    }

    fn contains_nested_list_item(&self, document: &HtmlDocument, root: NodeId) -> bool {
        let mut pending = vec![root];
        let mut visited = std::collections::HashSet::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            let Some(node) = document.get_node(id) else {
                continue;
            };
            pending.extend(node.children.iter().copied());
            if let Some(element) = node.element_data() {
                let tag = &*element.name.local;
                if id != root && tag == "list-item" {
                    return true;
                }
                pending.extend(element.template_contents);
                if let Some(definition) = self.components.get(tag) {
                    pending.extend(definition.roots.iter().copied());
                }
            }
        }
        false
    }

    fn validate_two_way(
        &mut self,
        template: &mut Template,
        supported: bool,
        source: &str,
        markup: &str,
    ) {
        if supported {
            return;
        }
        let mut invalid = false;
        for part in &mut template.parts {
            if let Part::Placeholder(placeholder) = part {
                invalid |= placeholder.two_way;
                placeholder.two_way = false;
            }
        }
        if invalid {
            self.problems.push(Problem {
                code: crate::DiagnosticCode::InvalidMarkup,
                component: None,
                source: source.to_owned(),
                markup: markup.to_owned(),
                message: "two-way binding requires a single placeholder in input or textarea value, input checked, or a selection value".to_owned(),
            });
        }
    }
}

fn bind_template(
    tag: &str,
    target: &str,
    value: &str,
    attributes: &[(String, String)],
) -> Result<Template, String> {
    if attributes.iter().any(|(name, _)| name == target) {
        return Err(format!(
            "'bind:{target}' conflicts with '{target}'; use only one"
        ));
    }
    if !supports_two_way(tag, target) {
        return Err(
            "bind:value requires an input, textarea or selection; bind:checked requires an input"
                .to_owned(),
        );
    }
    let mut placeholder = parse_placeholder(value)?;
    if placeholder.two_way
        || !matches!(&placeholder.expr, Expr::Path(path)
        if path.iter().map(AsRef::as_ref).eq(value.trim().split('.')))
    {
        return Err(
            "a bind attribute requires a property path without braces or options".to_owned(),
        );
    }
    placeholder.two_way = true;
    Ok(Template {
        parts: vec![Part::Placeholder(placeholder)],
    })
}

fn supports_two_way(tag: &str, name: &str) -> bool {
    (name == "value" && (matches!(tag, "input" | "textarea") || SELECTIONS.contains(&tag)))
        || (name == "checked" && tag == "input")
}

pub(crate) fn node_at(document: &HtmlDocument, root: NodeId, path: &[usize]) -> Option<NodeId> {
    let mut node = root;
    for &index in path {
        node = *document.get_node(node)?.children.get(index)?;
    }
    Some(node)
}
