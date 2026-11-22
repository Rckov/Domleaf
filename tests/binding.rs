use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use blitz_dom::{Document, LocalName, NodeData, NodeId, ScrollBehavior};
use blitz_traits::events::{
    BlitzKeyEvent, BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, BlitzWheelEvent, KeyState,
    MouseEventButton, MouseEventButtons, PointerCoords, PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use domleaf_core::{DomAccess, Event, ModelHost, ObjectRef, Page, ResourceLoader, Value};
use keyboard_types::{Code, Key, Location, Modifiers, NamedKey};

#[derive(Clone)]
enum Field {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Object(u64),
}

enum Object {
    Model(HashMap<String, Field>),
    List(Vec<Field>),
    Command,
}

type EventCallback = dyn FnMut(&mut Event, &mut DomAccess<'_>) -> Result<(), String>;

struct FakeHost {
    this: Weak<FakeHost>,
    objects: RefCell<HashMap<u64, Object>>,
    references: RefCell<HashMap<u64, i64>>,
    reads: Cell<usize>,
    fail_comparisons: Cell<bool>,
    executed: RefCell<Vec<(u64, String)>>,
    reported: RefCell<Vec<String>>,
    next: Cell<u64>,
    event_handler: RefCell<Option<Box<EventCallback>>>,
    event_snapshots: RefCell<Vec<Event>>,
    component_models: RefCell<Vec<u64>>,
    component_attributes: RefCell<Vec<Vec<(String, String)>>>,
    component_writes: RefCell<Vec<(u64, String)>>,
    fail_component_writes: Cell<bool>,
    shared_component: Cell<Option<u64>>,
}

impl FakeHost {
    fn new() -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            objects: RefCell::default(),
            references: RefCell::default(),
            reads: Cell::new(0),
            fail_comparisons: Cell::new(false),
            executed: RefCell::default(),
            reported: RefCell::default(),
            next: Cell::new(1),
            event_handler: RefCell::default(),
            event_snapshots: RefCell::default(),
            component_models: RefCell::default(),
            component_attributes: RefCell::default(),
            component_writes: RefCell::default(),
            fail_component_writes: Cell::new(false),
            shared_component: Cell::new(None),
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

    fn object_field(&self, object: u64, name: &str) -> Option<u64> {
        match self.objects.borrow().get(&object) {
            Some(Object::Model(fields)) => match fields.get(name) {
                Some(Field::Object(id)) => Some(*id),
                _ => None,
            },
            _ => None,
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
            Field::Float(value) => Value::Float(*value),
            Field::Text(value) => Value::Text(value.clone()),
            Field::Object(id) => self.object(*id),
        }
    }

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
        if self.component_models.borrow().contains(&object) {
            if self.fail_component_writes.get() {
                return Err("component setter rejected the value".to_owned());
            }
            self.component_writes.borrow_mut().push((object, name.to_owned()));
        }
        let field = match value {
            Value::Null => Field::Null,
            Value::Bool(value) => Field::Bool(*value),
            Value::Int(value) => Field::Int(*value),
            Value::Float(value) => Field::Float(*value),
            Value::Text(text) => Field::Text(text.clone()),
            Value::Object(item) => Field::Object(item.id()),
        };
        self.set(object, name, field);
        Ok(())
    }

    fn can_execute(&self, command: u64, _parameter: &Value) -> Result<bool, String> {
        Ok(matches!(
            self.objects.borrow().get(&command),
            Some(Object::Command)
        ))
    }

    fn execute(&self, command: u64, parameter: &Value) -> Result<(), String> {
        if self.references.borrow().get(&command).copied().unwrap_or_default() <= 0 {
            return Err(format!("command {command} is not referenced"));
        }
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
            ("identity", value) => Ok(value.clone()),
            _ => Err(format!("cannot convert with {converter}")),
        }
    }

    fn execute_event(
        &self,
        command: u64,
        parameter: &Value,
        event: &mut Event,
        document: &mut DomAccess<'_>,
    ) -> Result<(), String> {
        self.execute(command, parameter)?;
        if let Some(handler) = self.event_handler.borrow_mut().as_mut() {
            handler(event, document)?;
        }
        self.event_snapshots.borrow_mut().push(event.clone());
        Ok(())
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
        if self.fail_comparisons.get() {
            return Err("display failed".to_owned());
        }
        Ok(format!("#{object}"))
    }

    fn equals(&self, _left: u64, _right: u64) -> Result<bool, String> {
        if self.fail_comparisons.get() {
            return Err("equality failed".to_owned());
        }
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
        let model = self.shared_component.get().unwrap_or_else(||
            self.model(&[("Title", Field::Text(title)), ("Item", Field::Null), ("Enabled", Field::Bool(false))]));
        self.component_models.borrow_mut().push(model);
        self.component_attributes.borrow_mut().push(attributes.to_vec());
        Ok(Some(self.object(model)))
    }

    fn retain(&self, object: u64) {
        *self.references.borrow_mut().entry(object).or_default() += 1;
    }

    fn release(&self, object: u64) {
        *self.references.borrow_mut().entry(object).or_default() -= 1;
    }

    fn report(&self, problem: &str) {
        self.reported.borrow_mut().push(problem.to_owned());
    }
}

#[derive(Default)]
struct Files(HashMap<String, String>);

impl ResourceLoader for Files {
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(uri).map(|text| text.clone().into_bytes()))
    }
}

struct Bound {
    page: Page,
    host: Rc<FakeHost>,
}

fn bound(html: &str, host: &Rc<FakeHost>, root: u64) -> Bound {
    bound_with(html, "", host, root, Files::default())
}

fn bound_with(html: &str, css: &str, host: &Rc<FakeHost>, root: u64, files: Files) -> Bound {
    let html = format!("<style>html,body{{margin:0}}{css}</style>{html}");
    let model: Rc<dyn ModelHost> = host.clone();
    let mut page = Page::new(
        &html,
        "memory:/views/main.html",
        Arc::new(files),
        model,
        Some(host.object(root)),
    );
    page.inner_mut()
        .set_viewport(Viewport::new(400, 300, 1.0, ColorScheme::Light));
    let mut bound = Bound {
        page,
        host: host.clone(),
    };
    bound.frame();
    bound
}

impl Bound {
    fn frame(&mut self) {
        loop {
            self.page.inner_mut().resolve(0.0);
            if !self.page.poll(None) {
                break;
            }
        }
    }

    fn changed(&mut self, object: u64, property: Option<&str>) {
        self.page.model_changed(object, property);
        self.frame();
    }

    fn element(&self, id: &str) -> NodeId {
        self.page
            .inner()
            .query_selector(&format!("#{id}"))
            .unwrap()
            .unwrap()
    }

    fn text_of(&self, node: NodeId) -> String {
        let document = self.page.inner();
        let mut text = String::new();
        for child in &document.get_node(node).unwrap().children {
            if let NodeData::Text(data) = &document.get_node(*child).unwrap().data {
                text.push_str(&data.content);
            }
        }
        text
    }

    fn text(&self, id: &str) -> String {
        self.text_of(self.element(id))
    }

    fn child_texts(&self, id: &str) -> Vec<String> {
        let children = self
            .page
            .inner()
            .get_node(self.element(id))
            .unwrap()
            .children
            .clone();
        children
            .into_iter()
            .map(|child| self.text_of(child))
            .filter(|text| !text.is_empty())
            .collect()
    }

    fn attribute(&self, id: &str, name: &str) -> Option<String> {
        self.page
            .inner()
            .get_node(self.element(id))
            .unwrap()
            .element_data()
            .unwrap()
            .attr(LocalName::from(name))
            .map(str::to_owned)
    }

    fn nodes(&self, selector: &str) -> Vec<NodeId> {
        self.page
            .inner()
            .query_selector_all(selector)
            .unwrap()
            .into_vec()
    }

    fn node_attribute(&self, node: NodeId, name: &str) -> Option<String> {
        self.page
            .inner()
            .get_node(node)
            .unwrap()
            .element_data()
            .unwrap()
            .attr(LocalName::from(name))
            .map(str::to_owned)
    }

    fn checked(&self, id: &str) -> Option<bool> {
        self.page
            .inner()
            .get_node(self.element(id))
            .unwrap()
            .element_data()
            .unwrap()
            .checkbox_input_checked()
    }

    fn key(&mut self, key: Key) {
        self.page.handle_ui_event(UiEvent::KeyDown(BlitzKeyEvent {
            key,
            code: Code::Unidentified,
            modifiers: Modifiers::default(),
            location: Location::Standard,
            is_auto_repeating: false,
            is_composing: false,
            state: KeyState::Pressed,
            text: None,
        }));
        self.frame();
    }

    fn right_click(&mut self, x: f32, y: f32) {
        let mut down = self.pointer(x, y, true);
        down.button = MouseEventButton::Secondary;
        down.buttons = MouseEventButtons::Secondary;
        let mut up = self.pointer(x, y, false);
        up.button = MouseEventButton::Secondary;
        self.page.handle_ui_event(UiEvent::PointerDown(down));
        self.page.handle_ui_event(UiEvent::PointerUp(up));
        self.frame();
    }

    fn pointer(&self, x: f32, y: f32, pressed: bool) -> BlitzPointerEvent {
        BlitzPointerEvent {
            id: BlitzPointerId::Mouse,
            is_primary: true,
            coords: PointerCoords {
                page_x: x,
                page_y: y,
                screen_x: x,
                screen_y: y,
                client_x: x,
                client_y: y,
            },
            button: MouseEventButton::Main,
            buttons: if pressed {
                MouseEventButtons::Primary
            } else {
                MouseEventButtons::None
            },
            mods: Modifiers::default(),
            details: PointerDetails::default(),
            element: Default::default(),
            active_pointers: Arc::default(),
        }
    }

    fn click(&mut self, x: f32, y: f32) {
        self.page
            .handle_ui_event(UiEvent::PointerDown(self.pointer(x, y, true)));
        self.page
            .handle_ui_event(UiEvent::PointerUp(self.pointer(x, y, false)));
        self.frame();
    }

    fn problems(&self) -> Vec<String> {
        self.host.reported.borrow().clone()
    }
}

#[test]
fn placeholders_render_and_only_dependent_bindings_are_evaluated_again() {
    let host = FakeHost::new();
    let root = host.model(&[
        ("Name", Field::Text("ann".to_owned())),
        ("Kind", Field::Text("wide".to_owned())),
        ("Visible", Field::Bool(false)),
        ("Count", Field::Int(3)),
        ("Mode", Field::Text("}".to_owned())),
    ]);
    let html = "<p id='a' class='x {Kind}'>{Name | upper}!</p>\
        <span id='b' hidden='{!Visible}'>{Count} items</span>\
        <p id='quoted'>Mode: {Mode == '}' || false ? 'ready' : 'idle' | upper}, {-2.5}, {1}! {</p>";
    let mut bound = bound(html, &host, root);
    assert!(bound.problems().is_empty());
    assert_eq!(bound.text("a"), "ANN!");
    assert_eq!(bound.attribute("a", "class").as_deref(), Some("x wide"));
    assert_eq!(bound.text("b"), "3 items");
    assert_eq!(bound.attribute("b", "hidden").as_deref(), Some(""));
    assert_eq!(bound.text("quoted"), "Mode: READY, -2.5, 1! {");

    host.set(root, "Name", Field::Text("bo".to_owned()));
    host.set(root, "Visible", Field::Bool(true));
    let reads = host.reads.get();
    bound.page.model_changed(root, Some("Name"));
    bound.page.model_changed(root, Some("Visible"));
    bound.frame();
    assert_eq!(host.reads.get() - reads, 2);
    assert_eq!(bound.text("a"), "BO!");
    assert_eq!(bound.attribute("b", "hidden"), None);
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
    let bound = bound(html, &host, root);
    assert!(bound.problems().is_empty());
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
    let mut bound = bound(html, &host, root);
    assert_eq!(bound.child_texts("list"), ["one"]);

    if let Some(Object::List(fields)) = host.objects.borrow_mut().get_mut(&list) {
        fields.push(Field::Object(second));
    }
    bound.changed(list, None);
    assert_eq!(bound.child_texts("list"), ["one", "two"]);

    if let Some(Object::List(fields)) = host.objects.borrow_mut().get_mut(&list) {
        fields.remove(0);
    }
    bound.changed(list, None);
    assert_eq!(bound.child_texts("list"), ["two"]);

    drop(bound);
    assert_eq!(host.live_references(), 0);
}

#[test]
fn nested_blocks_follow_the_item_of_their_entry() {
    let host = FakeHost::new();
    let first = host.model(&[
        ("Name", Field::Text("one".to_owned())),
        ("Shown", Field::Bool(true)),
    ]);
    let second = host.model(&[
        ("Name", Field::Text("two".to_owned())),
        ("Shown", Field::Bool(true)),
    ]);
    let list = host.add(Object::List(vec![Field::Object(first)]));
    let root = host.model(&[("Items", Field::Object(list))]);
    let html = "<ul id='list'><template each='item in Items'>\
        <li><template if='{item.Shown}'>{item.Name}</template></li></template></ul>";
    let mut bound = bound(html, &host, root);
    assert_eq!(bound.child_texts("list"), ["one"]);

    if let Some(Object::List(fields)) = host.objects.borrow_mut().get_mut(&list) {
        fields[0] = Field::Object(second);
    }
    bound.changed(list, None);
    assert_eq!(bound.child_texts("list"), ["two"]);
    assert_eq!(host.references.borrow()[&first], 0);
}

#[test]
fn clicks_bubble_to_commands_and_typing_writes_back() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let item = host.model(&[]);
    let selection = host.model(&[("Item", Field::Object(item))]);
    let root = host.model(&[
        ("Select", Field::Object(command)),
        ("Selection", Field::Object(selection)),
        ("Search", Field::Text(String::new())),
    ]);
    let html = "<button id='b' onclick='{Select(Selection.Item)}'><span>go</span></button>\
        <input id='i' value='{Search, mode=TwoWay}'>";
    let css = "#b{position:absolute;left:0;top:0;width:100px;height:40px}\
        #i{position:absolute;left:0;top:60px;width:100px;height:30px}";
    let mut bound = bound_with(html, css, &host, root, Files::default());

    bound.click(20.0, 20.0);
    assert_eq!(*host.executed.borrow(), [(command, format!("#{item}"))]);

    bound.click(20.0, 70.0);
    bound.page.handle_ui_event(UiEvent::KeyDown(BlitzKeyEvent {
        key: Key::Character("z".to_owned()),
        code: Code::KeyZ,
        modifiers: Modifiers::default(),
        location: Location::Standard,
        is_auto_repeating: false,
        is_composing: false,
        state: KeyState::Pressed,
        text: None,
    }));
    assert_eq!(host.field(root, "Search").as_deref(), Some("z"));
}

#[test]
fn quoted_pipes_remain_literal_in_text_and_command_arguments() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    let mut bound = bound_with(
        "<p id='text'>{'a|b'}</p><p id='converted'>{'a|b' | upper}</p>\
         <p id='or'>{false || true}</p><button onclick=\"{Run('a|b')}\">run</button>",
        "button{position:absolute;left:0;top:0;width:100px;height:40px}",
        &host,
        root,
        Files::default(),
    );
    assert_eq!(bound.text("text"), "a|b");
    assert_eq!(bound.text("converted"), "A|B");
    assert_eq!(bound.text("or"), "true");
    bound.click(20.0, 20.0);
    assert_eq!(*host.executed.borrow(), [(command, "a|b".to_owned())]);
    assert!(bound.problems().is_empty());
}

#[test]
fn conditional_commands_keep_the_selected_argument_through_converters() {
    for attribute in [
        r#"onclick="{Ready ? Run(Argument) : Missing('unused')}""#,
        r#"onclick="{(Ready ? Run(Argument) : Missing('unused')) | identity}""#,
        r#"on:click="Ready ? Run(Argument) : Missing('unused')""#,
        r#"on:click="(Ready ? Run(Argument) : Missing('unused')) | identity""#,
    ] {
        let host = FakeHost::new();
        let command = host.add(Object::Command);
        let root = host.model(&[
            ("Run", Field::Object(command)),
            ("Ready", Field::Bool(true)),
            ("Argument", Field::Text("chosen".to_owned())),
        ]);
        let mut bound = bound_with(
            &format!("<button {attribute}>run</button>"),
            "button{width:100px;height:40px}",
            &host,
            root,
            Files::default(),
        );
        let reads = host.reads.get();
        bound.click(20.0, 20.0);
        assert_eq!(*host.executed.borrow(), [(command, "chosen".to_owned())]);
        assert_eq!(host.reads.get() - reads, 3);
        assert!(bound.problems().is_empty());
    }
}

#[test]
fn editable_rows_bind_conditions_values_and_event_arguments() {
    let host = FakeHost::new();
    let first = host.model(&[("Name", Field::Text(String::new()))]);
    let next = host.model(&[("Name", Field::Text("next".to_owned()))]);
    let list = host.add(Object::List(vec![Field::Object(first)]));
    let save = host.add(Object::Command);
    let explain = host.add(Object::Command);
    let root = host.model(&[
        ("Items", Field::Object(list)),
        ("Visible", Field::Bool(false)),
        ("Ready", Field::Bool(true)),
        ("Save", Field::Object(save)),
        ("Explain", Field::Object(explain)),
    ]);
    let mut bound = bound_with(
        r#"<main><template if="Visible"><template each="item in Items">
            <input bind:value="item.Name"><button on:click="Ready ? Save(item) : Explain('x')">{item.Name}</button>
        </template></template></main>"#,
        "input,button{position:absolute;left:0;width:100px;height:30px}input{top:0}button{top:50px}",
        &host, root, Files::default(),
    );
    assert!(bound.nodes("button").is_empty());
    host.set(root, "Visible", Field::Bool(true));
    bound.changed(root, Some("Visible"));
    assert_eq!(bound.nodes("input").len(), 1, "{:?}", bound.problems());
    bound.click(15.0, 15.0);
    bound.key(Key::Character("z".to_owned()));
    assert_eq!(host.field(first, "Name").as_deref(), Some("z"));
    bound.click(15.0, 65.0);
    if let Some(Object::List(rows)) = host.objects.borrow_mut().get_mut(&list) {
        rows[0] = Field::Object(next);
    }
    bound.changed(list, None);
    bound.click(15.0, 65.0);
    host.set(root, "Ready", Field::Bool(false));
    bound.changed(root, Some("Ready"));
    bound.click(15.0, 65.0);
    assert_eq!(*host.executed.borrow(), [(save, format!("#{first}")), (save, format!("#{next}")), (explain, "x".to_owned())]);
    assert!(bound.problems().is_empty());
}

#[test]
fn invalid_event_declarations_report_a_problem_and_never_execute() {
    for attributes in [
        "on:click='Run' onclick='{Run}'",
        "onclick='{Run}' on:click='Run'",
        "on:lick='Run'",
        "onlick='{Run(1)}'",
        "on:click='{Run}'",
        "on:click='Run(Run())'",
        "on:click='Run() ? Run : Run'",
    ] {
        let host = FakeHost::new();
        let command = host.add(Object::Command);
        let root = host.model(&[("Run", Field::Object(command))]);
        let mut bound = bound_with(
            &format!("<button {attributes}>run</button>"),
            "button{width:100px;height:40px}", &host, root, Files::default(),
        );
        assert!(!bound.problems().is_empty(), "{attributes}");
        bound.click(20.0, 20.0);
        assert!(host.executed.borrow().is_empty(), "{attributes}");
    }
}

#[test]
fn action_arguments_cannot_be_discarded_in_scalar_bindings() {
    let host = FakeHost::new();
    let root = host.model(&[("Read", Field::Text("value".to_owned()))]);
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Item'><template><i>{Item}</i></template></component>".to_owned())]));
    let bound = bound_with(
        "<link rel='component' href='card.html'><x-card item='{Read(1)}'></x-card>\
         <p>{Read(2)}</p><input value='{Read(3)}'>\
         <template if='Read(4)'><span id='invalid'>invalid</span></template>\
         <template each='item in Read(5)'><p>{item}</p></template>",
        "", &host, root, files,
    );
    let problems = bound.problems();
    for argument in 1..=5 {
        let expression = format!("Read({argument})");
        assert!(problems.iter().any(|problem| problem.contains(&expression)), "{problems:?}");
    }
    assert!(host.component_writes.borrow().is_empty());
    assert!(bound.nodes("#invalid").is_empty());
}

#[test]
fn unsupported_two_way_bindings_report_without_writing_unrelated_properties() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[
        ("Hint", Field::Text("original".to_owned())),
        ("Run", Field::Object(command)),
        ("Shown", Field::Bool(true)),
    ]);
    let mut bound = bound_with(
        "<input id='input' placeholder='{Hint, mode=twoway}' oninput='{Run, mode=twoway}'>\
         <p id='text'>{Hint, mode=twoway}</p>\
         <p id='mixed' title='prefix {Hint, mode=twoway}'></p>\
         <template if='{Shown, mode=twoway}'><span id='shown'>visible</span></template>",
        "input{position:absolute;left:0;top:0;width:100px;height:30px}",
        &host,
        root,
        Files::default(),
    );
    assert_eq!(bound.problems().len(), 5, "{:?}", bound.problems());
    assert_eq!(bound.text("text"), "original");
    assert_eq!(bound.text("shown"), "visible");
    assert_eq!(bound.attribute("mixed", "title").as_deref(), Some("prefix original"));
    bound.click(20.0, 15.0);
    bound.key(Key::Character("z".to_owned()));
    assert_eq!(host.field(root, "Hint").as_deref(), Some("original"));
    assert_eq!(*host.executed.borrow(), [(command, String::new())]);
}

#[test]
fn input_writes_before_commands_in_either_attribute_order() {
    for attributes in [
        "value='{Search, mode=twoway}' oninput='{Run(Search)}'",
        "oninput='{Run(Search)}' value='{Search, mode=twoway}'",
    ] {
        let host = FakeHost::new();
        let command = host.add(Object::Command);
        let root = host.model(&[
            ("Run", Field::Object(command)),
            ("Search", Field::Text(String::new())),
        ]);
        let mut bound = bound_with(
            &format!("<input {attributes}>"),
            "input{position:absolute;left:0;top:0;width:100px;height:30px}",
            &host,
            root,
            Files::default(),
        );
        bound.click(20.0, 15.0);
        bound.page.handle_ui_event(UiEvent::KeyDown(BlitzKeyEvent {
            key: Key::Character("z".to_owned()),
            code: Code::KeyZ,
            modifiers: Modifiers::default(),
            location: Location::Standard,
            is_auto_repeating: false,
            is_composing: false,
            state: KeyState::Pressed,
            text: None,
        }));
        assert_eq!(host.field(root, "Search").as_deref(), Some("z"));
        assert_eq!(*host.executed.borrow(), [(command, "z".to_owned())]);
    }
}

#[test]
fn writing_a_scope_variable_reports_a_problem_and_still_runs_input_action() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let list = host.add(Object::List(vec![Field::Text(String::new())]));
    let root = host.model(&[
        ("Items", Field::Object(list)),
        ("Run", Field::Object(command)),
    ]);
    let mut bound = bound_with(
        "<div><template each='item in Items'><input value='{item, mode=twoway}' oninput='{Run(item)}'></template></div>",
        "input{position:absolute;left:0;top:0;width:100px;height:30px}",
        &host,
        root,
        Files::default(),
    );
    bound.click(20.0, 15.0);
    bound.page.handle_ui_event(UiEvent::KeyDown(BlitzKeyEvent {
        key: Key::Character("z".to_owned()),
        code: Code::KeyZ,
        modifiers: Modifiers::default(),
        location: Location::Standard,
        is_auto_repeating: false,
        is_composing: false,
        state: KeyState::Pressed,
        text: None,
    }));
    bound.frame();
    assert!(
        bound
            .problems()
            .iter()
            .any(|problem| problem.contains("scope variable"))
    );
    assert_eq!(*host.executed.borrow(), [(command, String::new())]);
}

#[test]
fn selection_cannot_replace_a_scope_but_can_write_its_property() {
    for (path, rejected) in [("item", true), ("item.Current", false)] {
        let host = FakeHost::new();
        let item = host.model(&[("Current", Field::Null)]);
        let list = host.add(Object::List(vec![Field::Object(item)]));
        let root = host.model(&[("Items", Field::Object(list))]);
        let html = format!(
            "<div><template each='item in Items'><list-box value='{{{path}, mode=twoway}}'><list-item>chosen</list-item></list-box></template></div>"
        );
        let mut bound = bound_with(
            &html,
            "list-box{position:absolute;left:0;top:0;width:200px}list-item{height:20px;padding:0}",
            &host,
            root,
            Files::default(),
        );
        bound.click(10.0, 10.0);
        bound.frame();
        if rejected {
            assert!(
                bound
                    .problems()
                    .iter()
                    .any(|problem| problem.contains("scope variable"))
            );
            assert_eq!(host.field(item, "Current"), None);
        } else {
            assert!(bound.problems().is_empty());
            assert_eq!(host.object_field(item, "Current"), Some(item));
        }
    }
}

#[test]
fn invalid_markup_and_failing_converters_are_reported() {
    let host = FakeHost::new();
    let root = host.model(&[("Name", Field::Text("ann".to_owned()))]);
    let html = "<p id='a'>{Name ==}</p><p id='b'>{Name | missing}</p>\
        <style>.x{color:red}</style><template each='broken'></template>";
    let invalid = ["(a", "'open", "a b", "x, mode=oneway", "a |", "a == b == c"];
    let mut markup = html.to_owned();
    for expression in invalid {
        markup.push_str(&format!("<template each=\"item in {expression}\"></template>"));
    }
    let bound = bound(&markup, &host, root);
    let problems = bound.problems();
    assert_eq!(problems.len(), 3 + invalid.len(), "{problems:?}");
    for expression in invalid {
        let source = format!("attribute each `item in {expression}`:");
        assert!(
            problems.iter().any(|problem| problem.starts_with(&source)),
            "{source} {problems:?}"
        );
    }
    assert_eq!(bound.text("a"), "{Name ==}");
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
    let mut bound = bound(html, &host, root);
    let rows = bound.child_texts("port");
    assert_eq!(rows.first().map(String::as_str), Some("0"));
    assert_eq!(rows.len(), 12);

    bound
        .page
        .handle_ui_event(UiEvent::PointerMove(bound.pointer(10.0, 10.0, false)));
    bound.page.handle_ui_event(UiEvent::Wheel(BlitzWheelEvent {
        delta: BlitzWheelDelta::Pixels(0.0, -2000.0),
        coords: bound.pointer(10.0, 10.0, false).coords,
        buttons: MouseEventButtons::None,
        mods: Modifiers::default(),
        element: Default::default(),
    }));
    bound.frame();
    let rows = bound.child_texts("port");
    assert_eq!(rows.first().map(String::as_str), Some("98"));
    assert!(rows.len() <= 14, "{}", rows.len());
}

#[test]
fn components_come_from_linked_files() {
    let host = FakeHost::new();
    let root = host.model(&[]);
    let files = Files(HashMap::from([(
        "memory:/views/card.html".to_owned(),
        "<component name='x-card'><template><h2 id='title'>{Title}</h2></template></component>"
            .to_owned(),
    )]));
    let html = "<link rel='component' href='card.html'><x-card title='Hello'></x-card>";
    let mut bound = bound_with(html, "", &host, root, files);
    assert!(bound.problems().is_empty());
    assert_eq!(bound.text("title"), "Hello");
    bound.page.update_dom(|document| {
        let component = document.query(0, "x-card", true).unwrap()[0];
        document.remove(component).unwrap();
    });
    bound.frame();
    assert!(bound.nodes("#title").is_empty());
    drop(bound);
    assert_eq!(host.live_references(), 0);
}

#[test]
fn short_bind_attributes_write_before_commands_and_reject_conflicts() {
    for attributes in ["bind:value='Search' oninput='{Run(Search)}'", "oninput='{Run(Search)}' bind:value='Search'"] {
        let host = FakeHost::new();
        let command = host.add(Object::Command);
        let root = host.model(&[("Search", Field::Text(String::new())), ("Run", Field::Object(command))]);
        let mut bound = bound_with(&format!("<input {attributes}>"), "input{width:100px;height:40px}", &host, root, Files::default());
        bound.click(20.0, 20.0);
        bound.key(Key::Character("z".to_owned()));
        assert_eq!(host.field(root, "Search").as_deref(), Some("z"));
        assert_eq!(*host.executed.borrow(), [(command, "z".to_owned())]);
        assert!(bound.problems().is_empty());
    }
    for attributes in ["value='fixed' bind:value='Search'", "bind:value='Search' value='fixed'"] {
        let host = FakeHost::new();
        let root = host.model(&[("Search", Field::Text("original".to_owned()))]);
        let mut bound = bound_with(&format!("<input id='input' {attributes}>"), "input{width:100px;height:40px}", &host, root, Files::default());
        assert_eq!(bound.attribute("input", "value").as_deref(), Some("fixed"));
        bound.click(20.0, 20.0);
        bound.key(Key::Character("z".to_owned()));
        assert_eq!(host.field(root, "Search").as_deref(), Some("original"));
        assert_eq!(bound.problems().len(), 1);
        assert!(bound.problems()[0].contains("conflicts"));
    }
}

#[test]
fn short_bind_checked_and_selection_keep_existing_control_semantics() {
    let host = FakeHost::new();
    let root = host.model(&[("Enabled", Field::Bool(false)), ("Current", Field::Null)]);
    let mut bound = bound_with(
        "<input id='check' type='checkbox' bind:checked='Enabled'><list-box id='list' bind:value='Current'><list-item value='first'>First</list-item></list-box>",
        "input{position:absolute;left:0;top:0;width:30px;height:30px}list-box{position:absolute;left:0;top:50px;width:150px}list-item{height:30px}",
        &host, root, Files::default(),
    );
    bound.click(15.0, 15.0);
    assert_eq!(host.field(root, "Enabled").as_deref(), Some("true"));
    bound.click(20.0, 65.0);
    assert_eq!(host.field(root, "Current").as_deref(), Some("first"));
    assert!(bound.problems().is_empty());
}

#[test]
fn component_parameters_initialize_typed_values_and_update_without_model_notifications() {
    let host = FakeHost::new();
    let item = host.model(&[("Name", Field::Text("row".to_owned()))]);
    let root = host.model(&[("Heading", Field::Text("first".to_owned())), ("Current", Field::Object(item)), ("Enabled", Field::Bool(true))]);
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Title Item Enabled'><template><h2 id='title'>{Title}</h2><p id='item'>{Item.Name}</p><p id='enabled'>{Enabled ? 'yes' : 'no'}</p></template></component>".to_owned())]));
    let mut bound = bound_with(
        "<link rel='component' href='card.html'><x-card id='card' title='prefix {Heading}' item='{Current}' enabled='{Enabled}'></x-card>",
        "", &host, root, files,
    );
    let child = host.component_models.borrow()[0];
    assert_eq!(bound.text("title"), "prefix first");
    assert_eq!(bound.text("item"), "row");
    assert_eq!(bound.text("enabled"), "yes");
    assert_eq!(host.object_field(child, "Item"), Some(item));
    assert!(host.component_attributes.borrow()[0].iter().any(|(name, value)| name == "title" && value == "prefix first"));
    host.set(root, "Heading", Field::Text("second".to_owned()));
    bound.changed(root, Some("Heading"));
    assert_eq!(bound.text("title"), "prefix second");
    assert_eq!(bound.attribute("card", "title").as_deref(), Some("prefix second"));
    assert_eq!(host.component_models.borrow().len(), 1);
    let writes = host.component_writes.borrow().len();
    bound.changed(root, Some("Heading"));
    assert_eq!(host.component_writes.borrow().len(), writes);
    host.set(root, "Current", Field::Null);
    bound.changed(root, Some("Current"));
    assert_eq!(host.object_field(child, "Item"), None);
    assert_eq!(bound.text("item"), "");
    assert!(bound.problems().is_empty());
}

#[test]
fn component_parameters_follow_reused_rows_and_release_removed_dependencies() {
    let host = FakeHost::new();
    let first = host.model(&[("Name", Field::Text("first".to_owned()))]);
    let second = host.model(&[("Name", Field::Text("second".to_owned()))]);
    let list = host.add(Object::List(vec![Field::Object(first)]));
    let root = host.model(&[("Rows", Field::Object(list))]);
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Title Item'><template><h2 id='title'>{Title}</h2><p id='item'>{Item.Name}</p></template></component>".to_owned())]));
    let mut bound = bound_with(
        "<link rel='component' href='card.html'><template each='row in Rows'><x-card id='card' title='{row.Name}' item='{row}'></x-card></template>",
        "", &host, root, files,
    );
    let child = host.component_models.borrow()[0];
    host.objects.borrow_mut().insert(list, Object::List(vec![Field::Object(second)]));
    bound.changed(list, None);
    assert_eq!(host.component_models.borrow().as_slice(), [child]);
    assert_eq!(host.object_field(child, "Item"), Some(second));
    assert_eq!(bound.text("title"), "second");
    assert_eq!(bound.text("item"), "second");
    assert_eq!(host.references.borrow()[&first], 0);
    host.objects.borrow_mut().insert(list, Object::List(Vec::new()));
    bound.changed(list, None);
    assert!(bound.nodes("#card").is_empty());
    assert_eq!(host.references.borrow()[&child], 0);
    assert_eq!(host.references.borrow()[&second], 0);
    let reads = host.reads.get();
    bound.changed(second, Some("Name"));
    assert_eq!(host.reads.get(), reads);
    assert!(bound.problems().is_empty());
}

#[test]
fn component_parameters_recover_after_setter_and_expression_failures() {
    let host = FakeHost::new();
    let root = host.model(&[("Heading", Field::Text("first".to_owned()))]);
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Title Item'><template><h2 id='title'>{Title}</h2></template></component>".to_owned())]));
    let mut bound = bound_with("<link rel='component' href='card.html'><x-card title='{Heading | upper}'></x-card>", "", &host, root, files);
    let child = host.component_models.borrow()[0];
    assert_eq!(bound.text("title"), "FIRST");
    assert!(!host.component_writes.borrow().iter().any(|(_, name)| name == "Item"));
    host.fail_component_writes.set(true);
    host.set(root, "Heading", Field::Text("second".to_owned()));
    bound.changed(root, Some("Heading"));
    assert_eq!(bound.text("title"), "FIRST");
    assert_eq!(host.field(child, "Title").as_deref(), Some("FIRST"));
    host.fail_component_writes.set(false);
    bound.changed(root, Some("Heading"));
    assert_eq!(bound.text("title"), "SECOND");
    host.set(root, "Heading", Field::Bool(false));
    bound.changed(root, Some("Heading"));
    assert_eq!(bound.text("title"), "SECOND");
    host.set(root, "Heading", Field::Text("third".to_owned()));
    bound.changed(root, Some("Heading"));
    assert_eq!(bound.text("title"), "THIRD");
    assert!(bound.problems().iter().any(|problem| problem.contains("component setter rejected")));
    assert!(bound.problems().iter().any(|problem| problem.contains("cannot convert with upper")));
}

#[test]
fn component_parameters_reject_ambiguous_metadata_and_two_way_inputs() {
    for parameters in ["Title title", "Item.Name", "true", "Title {Item}", "(Title)"] {
        let host = FakeHost::new();
        let root = host.model(&[]);
        let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
            format!("<component name='x-card' parameters='{parameters}'><template><p>invalid</p></template></component>"))]));
        let bound = bound_with("<link rel='component' href='card.html'><x-card title='value'></x-card>", "", &host, root, files);
        assert!(host.component_models.borrow().is_empty());
        assert!(bound.problems().iter().any(|problem| problem.contains("unique property name")));
    }
    let host = FakeHost::new();
    let root = host.model(&[("Heading", Field::Text("first".to_owned()))]);
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Title'><template><p id='title'>{Title}</p></template></component>".to_owned())]));
    let bound = bound_with("<link rel='component' href='card.html'><x-card title='{Heading, mode=twoway}'></x-card>", "", &host, root, files);
    assert!(host.component_writes.borrow().is_empty());
    assert!(bound.problems().iter().any(|problem| problem.contains("one-way inputs")));
}

#[test]
fn component_parameters_initialize_null_and_stabilize_shared_nan_models() {
    let host = FakeHost::new();
    let root = host.model(&[("Title", Field::Float(f64::NAN)), ("Item", Field::Null)]);
    host.shared_component.set(Some(root));
    let files = Files(HashMap::from([("memory:/views/card.html".to_owned(),
        "<component name='x-card' parameters='Title Item'><template><p id='title'>{Title}</p></template></component>".to_owned())]));
    let mut bound = bound_with("<link rel='component' href='card.html'><x-card title='{Title}' item='{Item}'></x-card>", "", &host, root, files);
    assert_eq!(bound.text("title"), "NaN");
    assert_eq!(host.component_writes.borrow().len(), 2);
    bound.changed(root, None);
    assert_eq!(host.component_writes.borrow().len(), 2);
    assert!(bound.problems().is_empty());
}

#[test]
fn short_bind_rejects_unsupported_targets_and_non_paths() {
    let host = FakeHost::new();
    let root = host.model(&[("Name", Field::Text("original".to_owned()))]);
    let bound = bound("<div bind:value='Name'></div><input bind:placeholder='Name'><input bind:value='{Name}'><input bind:value='true'><input bind:value='Name, mode=twoway'><input bind:value='(Name)'>", &host, root);
    assert_eq!(bound.problems().len(), 6);
    assert_eq!(host.field(root, "Name").as_deref(), Some("original"));
}

#[test]
fn a_bound_checkbox_shows_the_model_value() {
    let host = FakeHost::new();
    let root = host.model(&[("On", Field::Bool(true))]);
    let mut bound = bound("<input id='c' type='checkbox' checked='{On}'>", &host, root);
    assert_eq!(bound.checked("c"), Some(true));

    host.set(root, "On", Field::Bool(false));
    bound.changed(root, Some("On"));
    assert_eq!(bound.checked("c"), Some(false));
}

#[test]
fn a_list_box_writes_the_chosen_item_and_shows_the_selection() {
    let host = FakeHost::new();
    let first = host.model(&[("Name", Field::Text("one".to_owned()))]);
    let second = host.model(&[("Name", Field::Text("two".to_owned()))]);
    let items = host.add(Object::List(vec![Field::Object(first), Field::Object(second)]));
    let root = host.model(&[("Items", Field::Object(items)), ("Current", Field::Null)]);
    let html = "<list-box id='l' value='{Current, mode=twoway}'>\
        <template each='item in Items'><list-item>{item.Name}</list-item></template></list-box>";
    let css = "list-box{position:absolute;left:0;top:0;width:200px}\
        list-item{height:20px;padding:0}";
    let mut bound = bound_with(html, css, &host, root, Files::default());
    let rows = bound.nodes("list-item");

    bound.click(10.0, 30.0);
    assert_eq!(host.object_field(root, "Current"), Some(second));
    bound.changed(root, Some("Current"));
    assert_eq!(bound.node_attribute(rows[1], "aria-selected").as_deref(), Some("true"));
    assert_eq!(bound.node_attribute(rows[0], "aria-selected"), None);

    bound.key(Key::Named(NamedKey::ArrowUp));
    assert_eq!(host.object_field(root, "Current"), Some(first));
}

#[test]
fn selection_input_commands_observe_the_updated_model() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command)), ("Current", Field::Null)]);
    let mut bound = bound_with(
        "<list-box value='{Current, mode=twoway}' oninput='{Run(Current)}'>\
         <list-item value='first'>first</list-item><list-item value='second'>second</list-item></list-box>",
        "list-box{width:200px}list-item{height:30px;padding:0}",
        &host,
        root,
        Files::default(),
    );
    bound.click(10.0, 10.0);
    bound.key(Key::Named(NamedKey::ArrowDown));
    assert_eq!(host.field(root, "Current").as_deref(), Some("second"));
    assert_eq!(
        *host.executed.borrow(),
        [(command, "first".to_owned()), (command, "second".to_owned())]
    );
    host.set(root, "Current", Field::Text("first".to_owned()));
    bound.changed(root, Some("Current"));
    assert_eq!(host.executed.borrow().len(), 2);
    assert!(bound.problems().is_empty());
}

#[test]
fn disabled_tree_items_and_buttons_block_nested_commands() {
    for markup in [
        "<tree-view><tree-item disabled onclick='{Run}'><span>blocked</span></tree-item></tree-view>",
        "<button disabled onclick='{Run}'><span>blocked</span></button>",
    ] {
        let host = FakeHost::new();
        let command = host.add(Object::Command);
        let root = host.model(&[("Run", Field::Object(command))]);
        let mut bound = bound_with(
            markup,
            "tree-view{width:200px}tree-item,button{width:200px;height:30px;padding:0}",
            &host,
            root,
            Files::default(),
        );
        bound.click(10.0, 10.0);
        assert!(host.executed.borrow().is_empty());
        assert!(bound.problems().is_empty());
    }
}

#[test]
fn double_click_runs_the_nearest_handler_with_its_argument() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    let mut bound = bound_with(
        "<div ondblclick=\"{Run('outer')}\"><button ondblclick=\"{Run('inner')}\"><span>run</span></button></div>",
        "button{width:100px;height:40px}",
        &host,
        root,
        Files::default(),
    );
    bound.click(20.0, 20.0);
    assert!(host.executed.borrow().is_empty());
    bound.click(20.0, 20.0);
    assert_eq!(*host.executed.borrow(), [(command, "inner".to_owned())]);
    assert!(bound.problems().is_empty());
}

#[test]
fn a_combo_box_opens_under_itself_and_closes_after_a_choice() {
    let host = FakeHost::new();
    let focused = host.add(Object::Command);
    let root = host.model(&[
        ("Size", Field::Text("small".to_owned())),
        ("Focused", Field::Object(focused)),
    ]);
    let html = "<combo-box id='c' onfocus='{Focused}'><span>{Size}</span><list-box id='l' value='{Size, mode=twoway}'>\
        <list-item>small</list-item><list-item>large</list-item></list-box></combo-box>";
    let css = "combo-box{position:absolute;left:0;top:0;width:120px;height:30px}\
        list-item{height:20px;padding:0}list-box{padding:0;border:0}";
    let mut bound = bound_with(html, css, &host, root, Files::default());

    bound.click(10.0, 10.0);
    assert!(bound.attribute("l", "open").is_some());
    assert_eq!(*host.executed.borrow(), [(focused, String::new())]);
    let style = bound.attribute("l", "style").unwrap_or_default();
    assert!(style.contains("top:30px"), "{style}");

    bound.click(10.0, 55.0);
    assert_eq!(host.field(root, "Size").as_deref(), Some("large"));
    assert_eq!(bound.attribute("l", "open"), None);
}

#[test]
fn a_context_menu_runs_its_command_for_the_clicked_row() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let first = host.model(&[]);
    let second = host.model(&[]);
    let rows = host.add(Object::List(vec![Field::Object(first), Field::Object(second)]));
    let root = host.model(&[("Rows", Field::Object(rows)), ("Remove", Field::Object(command))]);
    let html = "<div><template each='row in Rows'><div class='row' context-menu='menu'>row</div></template></div>\
        <context-menu id='menu'><menu-item onclick='{Remove(target)}'>Remove</menu-item></context-menu>";
    let css = ".row{height:20px}menu-item{height:20px;padding:0}context-menu{padding:0;border:0}";
    let mut bound = bound_with(html, css, &host, root, Files::default());

    bound.right_click(10.0, 30.0);
    assert!(bound.attribute("menu", "open").is_some());
    bound.click(20.0, 40.0);
    assert_eq!(*host.executed.borrow(), [(command, format!("#{second}"))]);
    assert_eq!(bound.attribute("menu", "open"), None);
}

#[test]
fn menu_items_with_a_command_that_cannot_run_are_disabled() {
    let host = FakeHost::new();
    let blocked = host.model(&[]);
    let root = host.model(&[("Save", Field::Object(blocked))]);
    let html = "<menu-bar><menu-item id='file'>File<menu-list>\
        <menu-item id='save' onclick='{Save}'>Save</menu-item></menu-list></menu-item></menu-bar>";
    let css = "menu-bar{position:absolute;left:0;top:0;height:20px}\
        menu-item{height:20px;padding:0}menu-list{padding:0;border:0}";
    let mut bound = bound_with(html, css, &host, root, Files::default());

    bound.click(5.0, 10.0);
    assert!(bound.attribute("file", "open").is_some());
    assert_eq!(bound.attribute("save", "aria-disabled").as_deref(), Some("true"));
    bound.click(5.0, 30.0);
    assert!(host.executed.borrow().is_empty());
}

#[test]
fn a_tree_view_shows_children_of_expanded_rows() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let leaf = host.model(&[("Name", Field::Text("leaf".to_owned()))]);
    let leaves = host.add(Object::List(vec![Field::Object(leaf)]));
    let branch = host.model(&[
        ("Name", Field::Text("branch".to_owned())),
        ("Children", Field::Object(leaves)),
    ]);
    let roots = host.add(Object::List(vec![Field::Object(branch)]));
    let root = host.model(&[("Roots", Field::Object(roots)), ("Run", Field::Object(command))]);
    let html = "<tree-view ondblclick=\"{Run('tree')}\"><template each='node in Roots' children='node.Children'>\
        <span>{node.Name}</span></template></tree-view>";
    let css = "tree-item{height:20px;padding:0}tree-toggle{width:16px}";
    let mut bound = bound_with(html, css, &host, root, Files::default());
    let rows = bound.nodes("tree-item");
    assert_eq!(rows.len(), 1);
    assert_eq!(bound.node_attribute(rows[0], "aria-expanded").as_deref(), Some("false"));

    bound.click(8.0, 10.0);
    let rows = bound.nodes("tree-item");
    assert_eq!(rows.len(), 2);
    assert_eq!(bound.node_attribute(rows[1], "aria-level").as_deref(), Some("2"));

    bound.click(40.0, 10.0);
    bound.click(40.0, 10.0);
    assert_eq!(bound.nodes("tree-item").len(), 1);
    assert_eq!(*host.executed.borrow(), [(command, "tree".to_owned())]);
}

#[test]
fn a_submenu_opens_beside_its_item_when_polled_before_layout() {
    let host = FakeHost::new();
    let open = host.add(Object::Command);
    let root = host.model(&[("Open", Field::Object(open))]);
    let html = "<menu-bar><menu-item>File<menu-list id='file'>\
        <menu-item id='recent'>Recent<menu-list id='recent-list'>\
        <menu-item onclick='{Open}'>notes.md</menu-item>\
        </menu-list></menu-item></menu-list></menu-item></menu-bar>\
        <div id='port'><div style='height:100px'></div></div>";
    let css = "menu-bar{position:absolute;left:40px;top:30px;height:20px}\
        menu-item{display:flex;height:20px;padding:0}menu-list{padding:0;border:0;min-width:100px}\
        #port{position:absolute;left:300px;width:80px;height:20px;overflow:auto}";
    let mut bound = bound_with(html, css, &host, root, Files::default());

    bound
        .page
        .handle_ui_event(UiEvent::PointerDown(bound.pointer(45.0, 40.0, true)));
    bound
        .page
        .handle_ui_event(UiEvent::PointerUp(bound.pointer(45.0, 40.0, false)));
    bound.page.poll(None);
    bound.frame();
    let file = bound.element("file");
    let rect = bound.page.inner().get_client_bounding_rect(file).unwrap();
    assert_eq!((rect.x, rect.y), (40.0, 50.0));

    bound
        .page
        .handle_ui_event(UiEvent::PointerMove(bound.pointer(50.0, 60.0, false)));
    let port = bound.element("port");
    bound
        .page
        .inner_mut()
        .scroll_by(port, 0.0, 10.0, ScrollBehavior::Instant);
    assert_eq!(bound.page.inner().get_node(port).unwrap().scroll_offset().y, 10.0);
    bound.page.poll(None);
    bound.frame();
    assert!(bound.attribute("recent", "open").is_some());
    let list = bound.element("recent-list");
    let rect = bound.page.inner().get_client_bounding_rect(list).unwrap();
    assert_eq!((rect.x, rect.y), (140.0, 50.0));

    bound.click(145.0, 60.0);
    assert_eq!(*host.executed.borrow(), [(open, String::new())]);
    assert_eq!(bound.attribute("file", "open"), None);
}

#[test]
fn selection_comparison_errors_are_reported_without_clearing_selection() {
    for compare_text in [false, true] {
        let host = FakeHost::new();
        let item = host.model(&[("Name", Field::Text("first".to_owned()))]);
        let other = host.model(&[]);
        let items = host.add(Object::List(vec![Field::Object(item)]));
        let root = host.model(&[
            ("Items", Field::Object(items)),
            ("Current", Field::Object(item)),
        ]);
        let html = "<list-box value='{Current}'><template each='item in Items'>\
            <list-item>{item.Name}</list-item></template></list-box>";
        let mut bound = bound(html, &host, root);
        let row = bound.nodes("list-item")[0];
        assert_eq!(
            bound.node_attribute(row, "aria-selected").as_deref(),
            Some("true")
        );
        assert!(bound.problems().is_empty());

        host.fail_comparisons.set(true);
        let selection = if compare_text {
            Field::Text("other".to_owned())
        } else {
            Field::Object(other)
        };
        host.set(root, "Current", selection);
        bound.changed(root, Some("Current"));
        let expected = if compare_text {
            "display failed"
        } else {
            "equality failed"
        };
        assert!(
            bound.problems().iter().any(|problem| problem.contains(expected))
        );
        assert_eq!(
            bound.node_attribute(row, "aria-selected").as_deref(),
            Some("true")
        );

        host.fail_comparisons.set(false);
        host.set(root, "Current", Field::Null);
        bound.changed(root, Some("Current"));
        assert_eq!(bound.node_attribute(row, "aria-selected"), None);
    }
}

#[test]
fn event_handlers_cancel_keyboard_and_click_defaults() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[
        ("Run", Field::Object(command)),
        ("Search", Field::Text(String::new())),
        ("Enabled", Field::Bool(false)),
    ]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, _| {
        event.prevent_default();
        Ok(())
    }));
    let mut bound = bound_with(
        "<input id='text' value='{Search, mode=twoway}' on:keydown=\"Run('key')\">\
         <input id='check' type='checkbox' checked='{Enabled, mode=twoway}' onclick=\"{Run('check')}\">",
        "#text{position:absolute;left:0;top:0;width:100px;height:30px}\
         #check{position:absolute;left:0;top:50px;width:30px;height:30px;margin:0}",
        &host, root, Files::default(),
    );
    bound.click(10.0, 10.0);
    bound.key(Key::Character("x".to_owned()));
    assert_eq!(host.field(root, "Search").as_deref(), Some(""));
    bound.click(10.0, 60.0);
    assert_eq!(bound.checked("check"), Some(false));
    assert_eq!(*host.executed.borrow(), [(command, "key".to_owned()), (command, "check".to_owned())]);
    let events = host.event_snapshots.borrow();
    assert_eq!(events[0].name, "keydown");
    assert_eq!(events[0].key, "x");
    assert!(events.iter().all(|event| event.cancelable && event.default_prevented));
    assert!(bound.problems().is_empty());
}

#[test]
fn pointer_events_keep_metadata_and_cancel_compatibility_defaults() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, _| {
        if event.name == "mouseup" {
            event.prevent_default();
        }
        Ok(())
    }));
    let mut bound = bound_with(
        "<input id='check' type='checkbox' on:pointerdown='Run' onmouseup='{Run}'>",
        "input{position:absolute;left:0;top:0;width:30px;height:30px;margin:0}",
        &host, root, Files::default(),
    );
    let mut pointer = bound.pointer(10.0, 10.0, true);
    pointer.mods = Modifiers::SHIFT | Modifiers::CONTROL;
    pointer.details.pressure = 0.75;
    pointer.details.tilt_x = 12;
    bound.page.handle_ui_event(UiEvent::PointerDown(pointer));
    bound.page.handle_ui_event(UiEvent::PointerUp(bound.pointer(10.0, 10.0, false)));
    bound.frame();
    assert_eq!(bound.checked("check"), Some(false));
    let events = host.event_snapshots.borrow();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].name, "pointerdown");
    assert_eq!(events[0].pointer_type, 1);
    assert_eq!(events[0].modifiers, 3);
    assert_eq!((events[0].client_x, events[0].client_y), (10.0, 10.0));
    assert_eq!(events[0].pressure, 0.75);
    assert_eq!(events[0].tilt_x, 12.0);
    assert_eq!(events[1].name, "mouseup");
    assert!(events[1].default_prevented);
}

#[test]
fn event_dom_mutation_can_remove_the_target_before_default() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command)), ("Label", Field::Text("remove".to_owned()))]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, document| {
        document.remove(event.target)
    }));
    let mut bound = bound_with(
        "<button onclick='{Run}'><span id='target'>{Label}</span></button>",
        "button{width:100px;height:40px}span{display:block;width:100%;height:100%}",
        &host, root, Files::default(),
    );
    bound.click(20.0, 20.0);
    assert!(bound.nodes("#target").is_empty());
    let reads = host.reads.get();
    host.set(root, "Label", Field::Text("changed".to_owned()));
    bound.changed(root, Some("Label"));
    assert_eq!(host.reads.get(), reads);
    assert!(bound.problems().is_empty());
    drop(bound);
    assert_eq!(host.live_references(), 0);
}

#[test]
fn dom_transactions_prune_removed_bindings_and_repair_virtual_spacers() {
    let host = FakeHost::new();
    let child = host.model(&[("Name", Field::Text("name".to_owned()))]);
    let list = host.add(Object::List((0..50).map(|index| Field::Int(index)).collect()));
    let root = host.model(&[("Child", Field::Object(child)), ("Items", Field::Object(list))]);
    let mut bound = bound(
        "<p id='label'>{Child.Name}</p><div id='port' style='height:100px;overflow:auto'>\
         <template id='loop' each='item in Items' virtualize item-height='20'><div style='height:20px'>{item}</div></template></div>",
        &host, root,
    );
    bound.page.update_dom(|document| {
        let label = document.query(0, "#label", true).unwrap()[0];
        let text = document.children(label).unwrap()[0];
        document.remove(text).unwrap();
        let spacer = document.query(0, "#port [aria-hidden]", true).unwrap()[0];
        document.remove(spacer).unwrap();
    });
    bound.frame();
    assert_eq!(bound.text("label"), "");
    assert_eq!(bound.child_texts("port").first().map(String::as_str), Some("0"));
    let reads = host.reads.get();
    bound.changed(child, Some("Name"));
    assert_eq!(host.reads.get(), reads);
    bound.page.update_dom(|document| {
        let anchor = document.query(0, "#loop", true).unwrap()[0];
        document.remove(anchor).unwrap();
    });
    bound.frame();
    assert!(bound.child_texts("port").is_empty());
    assert!(bound.problems().is_empty());
    drop(bound);
    assert_eq!(host.live_references(), 0);
}

#[test]
fn focus_changes_from_dom_callbacks_are_delivered_without_nested_handlers() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, document| {
        let next = match document.attribute(event.current_target, "id")?.as_deref() {
            Some("first") => Some("#second"),
            Some("second") => Some("#third"),
            _ => None,
        };
        if let Some(selector) = next {
            let target = document.query(0, selector, true)?[0];
            document.focus(target)?;
        }
        Ok(())
    }));
    let mut bound = bound(
        "<input id='first' onfocus=\"{Run('first')}\">\
         <input id='second' onfocus=\"{Run('second')}\">\
         <input id='third' onfocus=\"{Run('third')}\">",
        &host, root,
    );
    bound.page.update_dom(|document| {
        let first = document.query(0, "#first", true).unwrap()[0];
        document.focus(first).unwrap();
    });
    assert_eq!(
        *host.executed.borrow(),
        [(command, "first".to_owned()), (command, "second".to_owned()), (command, "third".to_owned())]
    );
    assert_eq!(bound.page.inner().get_focussed_node_id(), Some(bound.element("third")));
    assert!(bound.problems().is_empty());
}

#[test]
fn input_handlers_observe_written_values_and_cannot_cancel_completed_input() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command)), ("Search", Field::Text(String::new()))]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, _| {
        event.prevent_default();
        Ok(())
    }));
    let mut bound = bound_with(
        "<input value='{Search, mode=twoway}' oninput='{Run(Search)}'>",
        "input{width:100px;height:30px}", &host, root, Files::default(),
    );
    bound.click(10.0, 10.0);
    bound.key(Key::Character("x".to_owned()));
    assert_eq!(*host.executed.borrow(), [(command, "x".to_owned())]);
    assert_eq!(host.field(root, "Search").as_deref(), Some("x"));
    let events = host.event_snapshots.borrow();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].value, "x");
    assert!(!events[0].cancelable);
    assert!(!events[0].default_prevented);
}

#[test]
fn resource_callbacks_from_dom_mutation_wait_for_the_event_handler_to_return() {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Loader {
        active: Arc<AtomicBool>,
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl ResourceLoader for Loader {
        fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
            assert!(!self.active.load(Ordering::SeqCst));
            self.calls.lock().unwrap().push(uri.to_owned());
            Ok(Some(br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#.to_vec()))
        }
    }

    let active = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let loader = Loader { active: Arc::clone(&active), calls: Arc::clone(&calls) };
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    let active_callback = Arc::clone(&active);
    let calls_callback = Arc::clone(&calls);
    *host.event_handler.borrow_mut() = Some(Box::new(move |_, document| {
        active_callback.store(true, Ordering::SeqCst);
        let image = document.query(0, "#image", true)?[0];
        document.set_attribute(image, "src", Some("memory:/image.svg"))?;
        assert!(calls_callback.lock().unwrap().is_empty());
        active_callback.store(false, Ordering::SeqCst);
        Ok(())
    }));
    let mut page = Page::new(
        "<style>html,body{margin:0}button{width:100px;height:40px}</style><button onclick='{Run}'>load</button><img id='image'>",
        "memory:/main.html", Arc::new(loader), host.clone(), Some(host.object(root)),
    );
    page.inner_mut().set_viewport(Viewport::new(400, 300, 1.0, ColorScheme::Light));
    let mut bound = Bound { page, host };
    bound.frame();
    bound.click(20.0, 20.0);
    assert_eq!(*calls.lock().unwrap(), ["memory:/image.svg"]);
}

#[test]
fn canceling_pointer_up_ends_touch_panning_without_a_fling() {
    let host = FakeHost::new();
    let command = host.add(Object::Command);
    let root = host.model(&[("Run", Field::Object(command))]);
    *host.event_handler.borrow_mut() = Some(Box::new(|event, _| {
        event.prevent_default();
        Ok(())
    }));
    let mut bound = bound(
        "<div id='port' onpointerup='{Run}' style='height:100px;overflow:auto;touch-action:pan-y'><div style='height:500px'>content</div></div>",
        &host, root,
    );
    let finger = |bound: &Bound, y, pressed| {
        let mut event = bound.pointer(20.0, y, pressed);
        event.id = BlitzPointerId::Finger(7);
        event
    };
    bound.page.handle_ui_event(UiEvent::PointerDown(finger(&bound, 80.0, true)));
    bound.page.handle_ui_event(UiEvent::PointerMove(finger(&bound, 60.0, true)));
    bound.page.handle_ui_event(UiEvent::PointerMove(finger(&bound, 40.0, true)));
    let port = bound.element("port");
    let before = bound.page.inner().get_node(port).unwrap().scroll_offset().y;
    assert!(before > 0.0);
    bound.page.handle_ui_event(UiEvent::PointerUp(finger(&bound, 40.0, false)));
    bound.page.handle_ui_event(UiEvent::PointerMove(finger(&bound, 20.0, false)));
    assert_eq!(bound.page.inner().get_node(port).unwrap().scroll_offset().y, before);
    assert_eq!(host.event_snapshots.borrow()[0].pointer_id, 7);
}

#[test]
fn discarded_detached_parents_release_existing_bound_descendants() {
    let host = FakeHost::new();
    let child = host.model(&[("Name", Field::Text("bound".to_owned()))]);
    let root = host.model(&[("Child", Field::Object(child))]);
    let mut bound = bound("<section><p id='bound'>{Child.Name}</p></section>", &host, root);
    assert!(host.references.borrow()[&child] > 0);
    bound.page.update_dom(|document| {
        let existing = document.query(0, "#bound", true).unwrap()[0];
        let detached = document.create_element("div").unwrap();
        document.insert(detached, existing, 0).unwrap();
    });
    bound.frame();
    assert!(bound.nodes("#bound").is_empty());
    assert_eq!(host.references.borrow()[&child], 0);
    let reads = host.reads.get();
    bound.changed(child, Some("Name"));
    assert_eq!(host.reads.get(), reads);
    assert!(bound.problems().is_empty());
}
