use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use engine_core::{
    Core, CoreOptions, DiagnosticCode, DocumentHandle, DocumentSource, InputEvent, ModelHost,
    Modifiers, NodeKind, ObjectRef, Point, PointerButton, PointerButtons, PointerId, PointerKind,
    ResourceKind, ResourceSource, Value, Viewport,
};

#[derive(Clone)]
enum Field {
    Null,
    Bool(bool),
    Int(i64),
    Text(String),
    Object(u64),
}

enum Object {
    Model(HashMap<String, Field>),
    List(Vec<Field>),
    Command,
}

/// An in-memory model that counts reads and references.
struct FakeHost {
    this: Weak<FakeHost>,
    objects: RefCell<HashMap<u64, Object>>,
    references: RefCell<HashMap<u64, i64>>,
    reads: Cell<usize>,
    executed: RefCell<Vec<(u64, String)>>,
    next: Cell<u64>,
}

impl FakeHost {
    fn new() -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            objects: RefCell::default(),
            references: RefCell::default(),
            reads: Cell::new(0),
            executed: RefCell::default(),
            next: Cell::new(1),
        })
    }

    fn add(&self, object: Object) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        self.objects.borrow_mut().insert(id, object);
        id
    }

    fn model(&self, fields: &[(&str, Field)]) -> u64 {
        self.add(Object::Model(
            fields
                .iter()
                .map(|(name, field)| ((*name).to_owned(), field.clone()))
                .collect(),
        ))
    }

    fn set(&self, object: u64, name: &str, field: Field) {
        if let Some(Object::Model(fields)) = self.objects.borrow_mut().get_mut(&object) {
            fields.insert(name.to_owned(), field);
        }
    }

    fn field(&self, object: u64, name: &str) -> Option<String> {
        match self.objects.borrow().get(&object) {
            Some(Object::Model(fields)) => match fields.get(name) {
                Some(Field::Text(text)) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn value(&self, field: &Field) -> Value {
        match field {
            Field::Null => Value::Null,
            Field::Bool(value) => Value::Bool(*value),
            Field::Int(value) => Value::Int(*value),
            Field::Text(value) => Value::Text(value.clone()),
            Field::Object(id) => self.object(*id),
        }
    }

    /// Hands out one counted reference, as a real host does.
    fn object(&self, id: u64) -> Value {
        *self.references.borrow_mut().entry(id).or_default() += 1;
        let host: Rc<dyn ModelHost> = self.this.upgrade().unwrap();
        Value::Object(ObjectRef::adopt(id, host))
    }

    fn live_references(&self) -> i64 {
        self.references.borrow().values().sum()
    }
}

impl ModelHost for FakeHost {
    fn get_property(&self, object: u64, name: &str) -> Result<Value, String> {
        self.reads.set(self.reads.get() + 1);
        let field = match self.objects.borrow().get(&object) {
            Some(Object::Model(fields)) => fields.get(name).cloned().unwrap_or(Field::Null),
            Some(Object::List(items)) if name == "Count" => Field::Int(items.len() as i64),
            _ => return Err(format!("no property {name}")),
        };
        Ok(self.value(&field))
    }

    fn set_property(&self, object: u64, name: &str, value: &Value) -> Result<(), String> {
        let Value::Text(text) = value else {
            return Err("expected text".to_owned());
        };
        self.set(object, name, Field::Text(text.clone()));
        Ok(())
    }

    fn can_execute(&self, command: u64, _parameter: &Value) -> Result<bool, String> {
        Ok(matches!(
            self.objects.borrow().get(&command),
            Some(Object::Command)
        ))
    }

    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String> {
        let parameter = match parameter {
            Value::Object(object) => format!("#{}", object.id()),
            Value::Text(text) => text.clone(),
            _ => String::new(),
        };
        self.executed.borrow_mut().push((command, parameter));
        Ok(())
    }

    fn convert(&self, converter: &str, value: &Value) -> Result<Value, String> {
        match (converter, value) {
            ("upper", Value::Text(text)) => Ok(Value::Text(text.to_uppercase())),
            _ => Err(format!("cannot convert with {converter}")),
        }
    }

    fn list_length(&self, object: u64) -> Result<Option<usize>, String> {
        Ok(match self.objects.borrow().get(&object) {
            Some(Object::List(items)) => Some(items.len()),
            _ => None,
        })
    }

    fn list_item(&self, object: u64, index: usize) -> Result<Value, String> {
        let field = match self.objects.borrow().get(&object) {
            Some(Object::List(items)) => items[index].clone(),
            _ => return Err("not a list".to_owned()),
        };
        Ok(self.value(&field))
    }

    fn display(&self, object: u64) -> Result<String, String> {
        Ok(format!("#{object}"))
    }

    fn equals(&self, _left: u64, _right: u64) -> Result<bool, String> {
        Ok(false)
    }

    fn create_component(
        &self,
        tag: &str,
        attributes: &[(String, String)],
    ) -> Result<Option<Value>, String> {
        if tag != "x-card" {
            return Ok(None);
        }
        let title = attributes
            .iter()
            .find(|(name, _)| name == "title")
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        let model = self.model(&[("Title", Field::Text(title))]);
        Ok(Some(self.object(model)))
    }

    fn retain(&self, object: u64) {
        *self.references.borrow_mut().entry(object).or_default() += 1;
    }

    fn release(&self, object: u64) {
        *self.references.borrow_mut().entry(object).or_default() -= 1;
    }
}

fn bound(html: &str, host: &Rc<FakeHost>, root: u64) -> (Core, DocumentHandle) {
    let mut core = Core::new(CoreOptions::default()).unwrap();
    core.set_model_host(host.clone()).unwrap();
    let mut source = DocumentSource::new(html);
    source.author_css.push("html,body{margin:0}".to_owned());
    let document = core
        .create_document(source, Viewport::new(400.0, 300.0, 1.0))
        .unwrap();
    core.bind_document(document, host.object(root)).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    (core, document)
}

/// The text content of an element, from its child text nodes.
fn text(core: &mut Core, document: DocumentHandle, id: &str) -> String {
    let element = core.find_element_by_id(document, id).unwrap().unwrap();
    let children = core.snapshot_node(document, element).unwrap().children;
    let mut text = String::new();
    for child in children {
        let snapshot = core.snapshot_node(document, child).unwrap();
        if snapshot.kind == NodeKind::Text {
            text.push_str(&snapshot.text);
        }
    }
    text
}

fn attribute(core: &mut Core, document: DocumentHandle, id: &str, name: &str) -> Option<String> {
    let element = core.find_element_by_id(document, id).unwrap().unwrap();
    core.snapshot_node(document, element)
        .unwrap()
        .attributes
        .into_iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| attribute.value)
}

fn binding_errors(core: &mut Core) -> Vec<String> {
    core.drain_diagnostics()
        .unwrap()
        .into_iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::BindingError)
        .map(|diagnostic| diagnostic.message)
        .collect()
}

fn click(core: &mut Core, document: DocumentHandle, position: Point) {
    let pointer = |button_down: bool| {
        let buttons = PointerButtons {
            primary: button_down,
            ..PointerButtons::default()
        };
        if button_down {
            InputEvent::PointerDown {
                id: PointerId(1),
                kind: PointerKind::Mouse,
                is_primary: true,
                position,
                button: PointerButton::Primary,
                buttons,
                modifiers: Modifiers::default(),
            }
        } else {
            InputEvent::PointerUp {
                id: PointerId(1),
                kind: PointerKind::Mouse,
                is_primary: true,
                position,
                button: PointerButton::Primary,
                buttons,
                modifiers: Modifiers::default(),
            }
        }
    };
    core.dispatch_input(document, pointer(true)).unwrap();
    core.dispatch_input(document, pointer(false)).unwrap();
}

#[test]
fn placeholders_render_and_only_dependent_bindings_are_evaluated_again() {
    let host = FakeHost::new();
    let root = host.model(&[
        ("Name", Field::Text("ann".to_owned())),
        ("Kind", Field::Text("wide".to_owned())),
        ("Visible", Field::Bool(false)),
        ("Count", Field::Int(3)),
    ]);
    let html = "<p id='a' class='x {Kind}'>{Name | upper}!</p><span id='b' hidden='{!Visible}'>{Count} items</span>";
    let (mut core, document) = bound(html, &host, root);
    assert!(binding_errors(&mut core).is_empty());
    assert_eq!(text(&mut core, document, "a"), "ANN!");
    assert_eq!(
        attribute(&mut core, document, "a", "class").as_deref(),
        Some("x wide")
    );
    assert_eq!(text(&mut core, document, "b"), "3 items");
    assert_eq!(
        attribute(&mut core, document, "b", "hidden").as_deref(),
        Some("")
    );

    host.set(root, "Name", Field::Text("bo".to_owned()));
    host.set(root, "Visible", Field::Bool(true));
    let reads = host.reads.get();
    core.model_changed(root, Some("Name")).unwrap();
    core.model_changed(root, Some("Visible")).unwrap();
    assert!(core.needs_resolve(document).unwrap());
    core.resolve(document, Duration::ZERO).unwrap();
    // One read per changed property: the class and count bindings stay untouched.
    assert_eq!(host.reads.get() - reads, 2);
    assert_eq!(text(&mut core, document, "a"), "BO!");
    assert_eq!(attribute(&mut core, document, "b", "hidden"), None);
}

#[test]
fn objects_a_binding_reads_stay_referenced() {
    let host = FakeHost::new();
    let child = host.model(&[("Name", Field::Text("ann".to_owned()))]);
    let list = host.add(Object::List(vec![Field::Text("one".to_owned())]));
    let root = host.model(&[
        ("Child", Field::Object(child)),
        ("Items", Field::Object(list)),
    ]);
    let html = "<p>{Child.Name}</p><template each='item in Items'><i>{item}</i></template>";
    let (mut core, _document) = bound(html, &host, root);
    assert!(binding_errors(&mut core).is_empty());
    // A host reports changes only for referenced objects.
    let references = host.references.borrow();
    assert!(references[&child] > 0);
    assert!(references[&list] > 0);
}

#[test]
fn loops_follow_collection_changes_and_release_their_items() {
    let host = FakeHost::new();
    let first = host.model(&[("Name", Field::Text("one".to_owned()))]);
    let second = host.model(&[("Name", Field::Text("two".to_owned()))]);
    let list = host.add(Object::List(vec![Field::Object(first)]));
    let root = host.model(&[("Items", Field::Object(list))]);
    let html = "<ul id='list'><template each='item in Items'><li>{item.Name}</li></template></ul>";
    let (mut core, document) = bound(html, &host, root);
    let items = |core: &mut Core| {
        let list = core.find_element_by_id(document, "list").unwrap().unwrap();
        let children = core.snapshot_node(document, list).unwrap().children;
        let mut names = Vec::new();
        for child in children {
            let snapshot = core.snapshot_node(document, child).unwrap();
            if snapshot.name == "li" {
                let text = core
                    .snapshot_node(document, snapshot.children[0])
                    .unwrap()
                    .text;
                names.push(text);
            }
        }
        names
    };
    assert_eq!(items(&mut core), ["one"]);

    if let Some(Object::List(fields)) = host.objects.borrow_mut().get_mut(&list) {
        fields.push(Field::Object(second));
    }
    core.model_changed(list, None).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    assert_eq!(items(&mut core), ["one", "two"]);

    if let Some(Object::List(fields)) = host.objects.borrow_mut().get_mut(&list) {
        fields.remove(0);
    }
    core.model_changed(list, None).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    assert_eq!(items(&mut core), ["two"]);

    core.destroy_document(document).unwrap();
    assert_eq!(host.live_references(), 0);
}

#[test]
fn clicks_bubble_to_commands_and_input_writes_back() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let item = host.model(&[]);
    let root = host.model(&[
        ("Select", Field::Object(command)),
        ("Item", Field::Object(item)),
        ("Search", Field::Text(String::new())),
    ]);
    let html = "<button id='b' onclick='{Select(Item)}'><span>go</span></button>\
        <input id='i' value='{Search, mode=twoway}'>";
    let mut core = Core::new(CoreOptions::default()).unwrap();
    core.set_model_host(host.clone()).unwrap();
    let mut source = DocumentSource::new(html);
    source.author_css.push(
        "html,body{margin:0}#b{position:absolute;left:0;top:0;width:100px;height:40px}\
         #i{position:absolute;left:0;top:60px;width:100px;height:30px}"
            .to_owned(),
    );
    let document = core
        .create_document(source, Viewport::new(400.0, 300.0, 1.0))
        .unwrap();
    core.bind_document(document, host.object(root)).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();

    click(&mut core, document, Point::new(20.0, 20.0));
    assert_eq!(*host.executed.borrow(), [(command, format!("#{item}"))]);

    core.resolve(document, Duration::ZERO).unwrap();
    click(&mut core, document, Point::new(20.0, 70.0));
    core.dispatch_input(
        document,
        InputEvent::TextInput {
            text: "z".to_owned(),
        },
    )
    .unwrap();
    assert_eq!(host.field(root, "Search").as_deref(), Some("z"));
}

#[test]
fn invalid_markup_and_failing_converters_are_reported() {
    let host = FakeHost::new();
    let root = host.model(&[("Name", Field::Text("ann".to_owned()))]);
    let html = "<p id='a'>{Name ==}</p><p id='b'>{Name | missing}</p>\
        <style>.x{color:red}</style><template each='broken'></template>";
    let (mut core, document) = bound(html, &host, root);
    let errors = binding_errors(&mut core);
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert_eq!(text(&mut core, document, "a"), "{Name ==}");
}

#[test]
fn virtualized_lists_create_rows_for_the_visible_window() {
    let host = FakeHost::new();
    let rows: Vec<Field> = (0..1000)
        .map(|index| Field::Object(host.model(&[("Id", Field::Int(index))])))
        .collect();
    let list = host.add(Object::List(rows));
    let root = host.model(&[("Rows", Field::Object(list))]);
    let html = "<div id='port' style='height:200px;overflow:auto'>\
        <template each='row in Rows' virtualize item-height='20'>\
        <div style='height:20px'>{row.Id}</div></template></div>";
    let (mut core, document) = bound(html, &host, root);
    let rendered = |core: &mut Core| {
        let port = core.find_element_by_id(document, "port").unwrap().unwrap();
        let children = core.snapshot_node(document, port).unwrap().children;
        let mut texts = Vec::new();
        for child in children {
            let snapshot = core.snapshot_node(document, child).unwrap();
            if let Some(text) = snapshot.children.first() {
                texts.push(core.snapshot_node(document, *text).unwrap().text);
            }
        }
        texts.retain(|text| !text.is_empty());
        texts
    };
    // 200px / 20px = 10 visible rows plus two rows of margin below.
    let rows = rendered(&mut core);
    assert_eq!(rows.first().map(String::as_str), Some("0"));
    assert_eq!(rows.len(), 12);
    let port = core.find_element_by_id(document, "port").unwrap().unwrap();
    assert_eq!(core.border_box(document, port).unwrap().size.height, 200.0);

    // Blitz scrolls the element under the pointer.
    core.dispatch_input(
        document,
        InputEvent::PointerMove {
            id: PointerId(1),
            kind: PointerKind::Mouse,
            is_primary: true,
            position: Point::new(10.0, 10.0),
            buttons: PointerButtons::default(),
            modifiers: Modifiers::default(),
        },
    )
    .unwrap();
    core.dispatch_input(
        document,
        InputEvent::Wheel {
            position: Point::new(10.0, 10.0),
            delta_x: 0.0,
            delta_y: -2000.0,
            modifiers: Modifiers::default(),
        },
    )
    .unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    // Scrolling moves the content, not the scroll container itself.
    assert_eq!(core.border_box(document, port).unwrap().origin.y, 0.0);
    let rows = rendered(&mut core);
    // 2000px / 20px = row 100 at the top, minus the two rows of margin above.
    assert_eq!(rows.first().map(String::as_str), Some("98"));
    assert!(rows.len() <= 14, "{}", rows.len());
}

#[test]
fn components_come_from_linked_files() {
    let host = FakeHost::new();
    let root = host.model(&[]);
    let mut core = Core::new(CoreOptions::default()).unwrap();
    core.set_model_host(host.clone()).unwrap();
    core.register_resource(ResourceSource::new(
        "memory:/views/card.html",
        ResourceKind::AuthorStylesheet,
        "<component name='x-card'><template><h2 id='title'>{Title}</h2></template></component>",
    ))
    .unwrap();
    let mut source = DocumentSource::new(
        "<link rel='component' href='card.html'><x-card title='Hello'></x-card>",
    );
    source.base_resource_uri = Some("memory:/views/main.html".to_owned());
    let document = core
        .create_document(source, Viewport::new(400.0, 300.0, 1.0))
        .unwrap();
    core.bind_document(document, host.object(root)).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    assert!(binding_errors(&mut core).is_empty());
    assert_eq!(text(&mut core, document, "title"), "Hello");
}
