use std::cell::RefCell;
use std::rc::Rc;

use super::expression::{Expr, Literal, Part, Template};
use super::value::{ModelHost, ObjectRef, Value};

/// The property name recorded when a binding reads the items of a collection.
pub(crate) const ITEMS: &str = "";

/// One loop variable, shared by every binding of one `each` entry.
pub(crate) struct ScopeNode {
    pub(crate) name: Rc<str>,
    pub(crate) value: RefCell<Value>,
    pub(crate) parent: Option<Rc<ScopeNode>>,
}

/// What an expression resolves names against: loop variables first, then the root model.
#[derive(Clone)]
pub(crate) struct Context {
    pub(crate) root: Value,
    pub(crate) scope: Option<Rc<ScopeNode>>,
}

/// A model read that makes a binding depend on an object property. The reference keeps the
/// object alive in the host, which reports changes only for objects the core holds.
pub(crate) type Dependency = (ObjectRef, Rc<str>);

/// Evaluates expressions and records the properties they read.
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
            Expr::Call { command, .. } => self.path(command, command.len(), context),
            Expr::Convert { value, converter } => {
                let value = self.evaluate(value, context)?;
                self.host
                    .convert(converter, &value)
                    .map_err(|reason| format!("converter '{converter}' failed: {reason}"))
            }
        }
    }

    /// Appends the display text of a template.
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

    /// Reads the first `length` segments of a path.
    ///
    /// The first segment names a loop variable when one with that name is in scope; otherwise
    /// it is a property of the root model. A null object yields null for the rest of the path.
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
        let mut current = match scope {
            Some(node) => node.value.borrow().clone(),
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
                self.dependencies.push((object.clone(), Rc::clone(name)));
                self.host
                    .get_property(object.id(), name)
                    .map_err(|reason| format!("cannot read '{name}': {reason}"))
            }
            other => Err(format!("cannot read '{name}' of {}", kind(other))),
        }
    }

    /// Reads every item of a collection; null is an empty collection.
    pub(crate) fn items(&mut self, collection: &Value) -> Result<Vec<Value>, String> {
        let object = match collection {
            Value::Null => return Ok(Vec::new()),
            Value::Object(object) => object,
            other => return Err(format!("{} is not a collection", kind(other))),
        };
        self.dependencies.push((object.clone(), Rc::from(ITEMS)));
        let length = self
            .host
            .list_length(object.id())?
            .ok_or_else(|| "the object is not a collection".to_owned())?;
        (0..length)
            .map(|index| self.host.list_item(object.id(), index))
            .collect()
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
