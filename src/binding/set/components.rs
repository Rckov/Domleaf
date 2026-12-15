use super::{Blueprint, Compiler, HashMap, HtmlDocument, Problem, Rc, component_definitions};
use crate::binding::blueprint::ComponentDefinition;
use crate::dom;
#[derive(Default)]
pub(super) struct ComponentCatalog {
    pub(super) entries: HashMap<String, (Rc<str>, Rc<Blueprint>)>,
}
impl ComponentCatalog {
    pub(super) fn load(
        &mut self,
        diagnostics: &mut Vec<Problem>,
        document: &mut HtmlDocument,
        sources: &[(String, String)],
    ) -> HashMap<String, ComponentDefinition> {
        let mut definitions = Vec::new();
        for (uri, html) in sources {
            let mut mutator = document.mutate();
            let container = mutator.create_element(dom::html_name("div"), Vec::new());
            mutator.set_inner_html(container, html);
            drop(mutator);
            let mut problems = Vec::new();
            let found = component_definitions(document, container, &mut problems);
            diagnostics.extend(problems.into_iter().map(|p| p.in_component(Some(uri))));
            if found.is_empty() {
                diagnostics.push(Problem {
                    code: crate::DiagnosticCode::InvalidMarkup,
                    component: None,
                    source: "component file".to_owned(),
                    markup: uri.clone(),
                    message: "the file defines no <component name> with a <template>".to_owned(),
                });
            }
            let uri: Rc<str> = Rc::from(uri.as_str());
            definitions.extend(
                found
                    .into_iter()
                    .map(|(name, params, roots)| (name, params, roots, uri.clone())),
            );
        }
        let parameters: HashMap<String, ComponentDefinition> = definitions
            .iter()
            .map(|(name, parameters, roots, _)| {
                (
                    name.clone(),
                    ComponentDefinition {
                        parameters: parameters.clone(),
                        roots: roots.clone(),
                    },
                )
            })
            .collect();
        for (name, _, roots, uri) in definitions {
            let mut problems = Vec::new();
            let blueprint = Compiler {
                components: &parameters,
                problems: &mut problems,
            }
            .compile(document, roots);
            diagnostics.extend(problems.into_iter().map(|p| p.in_component(Some(&uri))));
            self.entries.insert(name, (uri, Rc::new(blueprint)));
        }
        parameters
    }
}
