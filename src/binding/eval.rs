use std::cell::RefCell;
use std::rc::Rc;

use super::expression::{Expr, Literal, Part, Template};
use super::value::{ModelHost, ObjectRef, Value};

pub(crate) const ITEMS: &str = "";

pub(crate) struct ScopeNode {
    pub(crate) id: u64,
    pub(crate) revision: std::cell::Cell<u64>,
    pub(crate) name: Rc<str>,
    pub(crate) value: RefCell<Value>,
    pub(crate) parent: Option<Rc<ScopeNode>>,
}

#[derive(Clone)]
pub(crate) struct Context {
    pub(crate) component_uri: Option<Rc<str>>,
    pub(crate) component_path: Rc<[Rc<str>]>,
    pub(crate) root: Value,
    pub(crate) scope: Option<Rc<ScopeNode>>,
}

pub(crate) enum Dependency {
    Property(ObjectRef, Rc<str>),
    Scope(u64),
}

pub(crate) fn same_dependencies(left: &[Dependency], right: &[Dependency]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|pair| match pair {
            (Dependency::Property(left, a), Dependency::Property(right, b)) => {
                left.id() == right.id() && a == b
            }
            (Dependency::Scope(left), Dependency::Scope(right)) => left == right,
            _ => false,
        })
}

pub(crate) struct List {
    pub(crate) object: ObjectRef,
    pub(crate) length: usize,
}

impl List {
    pub(crate) fn item(&self, index: usize) -> Result<Value, String> {
        self.object.host().list_item(self.object.id(), index)
    }
}

pub(crate) struct Evaluator<'a> {
    pub(crate) host: &'a dyn ModelHost,
    pub(crate) dependencies: &'a mut Vec<Dependency>,
}

impl Evaluator<'_> {
    pub(crate) fn evaluate(&mut self, expr: &Expr, context: &Context) -> Result<Value, String> {
        match expr {
            Expr::Literal(literal) => Ok(match literal {
                Literal::Null => Value::Null,
                Literal::Bool(value) => Value::Bool(*value),
                Literal::Int(value) => Value::Int(*value),
                Literal::Float(value) => Value::Float(*value),
                Literal::Text(value) => Value::Text(value.clone()),
            }),
            Expr::Path(segments) => self.path(segments, segments.len(), context),
            Expr::Not(operand) => Ok(Value::Bool(!self.evaluate(operand, context)?.is_true())),
            Expr::And(left, right) => Ok(Value::Bool(
                self.evaluate(left, context)?.is_true() && self.evaluate(right, context)?.is_true(),
            )),
            Expr::Or(left, right) => Ok(Value::Bool(
                self.evaluate(left, context)?.is_true() || self.evaluate(right, context)?.is_true(),
            )),
            Expr::Equal(left, right) => {
                let left = self.evaluate(left, context)?;
                Ok(Value::Bool(left.equals(&self.evaluate(right, context)?)?))
            }
            Expr::NotEqual(left, right) => {
                let left = self.evaluate(left, context)?;
                Ok(Value::Bool(!left.equals(&self.evaluate(right, context)?)?))
            }
            Expr::Conditional(condition, when_true, when_false) => {
                if self.evaluate(condition, context)?.is_true() {
                    self.evaluate(when_true, context)
                } else {
                    self.evaluate(when_false, context)
                }
            }
            Expr::Call { .. } => Err("an action call cannot produce a binding value".to_owned()),
            Expr::Convert { value, converter } => {
                let value = self.evaluate(value, context)?;
                self.host
                    .convert(converter, &value)
                    .map_err(|reason| format!("converter '{converter}' failed: {reason}"))
            }
        }
    }

    pub(crate) fn render(
        &mut self,
        template: &Template,
        context: &Context,
    ) -> Result<String, String> {
        let mut text = String::new();
        for part in &template.parts {
            match part {
                Part::Literal(literal) => text.push_str(literal),
                Part::Placeholder(placeholder) => self
                    .evaluate(&placeholder.expr, context)?
                    .append_display(&mut text)?,
            }
        }
        Ok(text)
    }

    pub(crate) fn path(
        &mut self,
        segments: &[Rc<str>],
        length: usize,
        context: &Context,
    ) -> Result<Value, String> {
        let mut scope = context.scope.as_deref();
        while let Some(node) = scope
            && Some(&node.name) != segments.first()
        {
            scope = node.parent.as_deref();
        }
        let start = usize::from(scope.is_some());
        if length < start {
            return Err(
                "a scope variable cannot be assigned; bind one of its properties".to_owned(),
            );
        }
        let mut current = match scope {
            Some(node) => {
                self.dependencies.push(Dependency::Scope(node.id));
                node.value.borrow().clone()
            }
            None => context.root.clone(),
        };
        for segment in &segments[start..length] {
            current = self.property(&current, segment)?;
        }
        Ok(current)
    }

    fn property(&mut self, owner: &Value, name: &Rc<str>) -> Result<Value, String> {
        match owner {
            Value::Null => Ok(Value::Null),
            Value::Object(object) => {
                self.dependencies
                    .push(Dependency::Property(object.clone(), Rc::clone(name)));
                self.host
                    .get_property(object.id(), name)
                    .map_err(|reason| format!("cannot read '{name}': {reason}"))
            }
            other => Err(format!("cannot read '{name}' of {}", kind(other))),
        }
    }

    pub(crate) fn list(&mut self, collection: &Value) -> Result<Option<List>, String> {
        let object = match collection {
            Value::Null => return Ok(None),
            Value::Object(object) => object,
            other => return Err(format!("{} is not a collection", kind(other))),
        };
        self.dependencies
            .push(Dependency::Property(object.clone(), Rc::from(ITEMS)));
        let length = self
            .host
            .list_length(object.id())?
            .ok_or_else(|| "the object is not a collection".to_owned())?;
        Ok(Some(List {
            object: object.clone(),
            length,
        }))
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Int(_) | Value::Float(_) => "a number",
        Value::Text(_) => "text",
        Value::Object(_) => "an object",
    }
}
