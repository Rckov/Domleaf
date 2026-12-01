use super::*;
use crate::ObjectRef;
use std::cell::{Cell, RefCell};
use std::rc::Weak;

#[derive(Clone, Copy, Default)]
enum WriteMode { #[default] Accept, Reject, RejectAfterWrite, Normalize(u64) }

struct Rows {
    writes: Cell<WriteMode>,
    inputs: RefCell<Vec<u64>>,
    diagnostics: RefCell<Vec<crate::Diagnostic>>,
    this: Weak<Self>,
    selected: Cell<u64>,
    threshold: Cell<u64>,
    caption: Cell<i64>,
    leases: Cell<isize>,
    problems: RefCell<Vec<String>>,
}
impl Rows {
    fn object(&self, id: u64) -> Value {
        self.retain(id);
        Value::Object(ObjectRef::adopt(id, self.this.upgrade().unwrap()))
    }
}
impl ModelHost for Rows {
    fn get_property(&self, id: u64, name: &str) -> Result<Value, String> {
        match (id, name) {
            (1, "Changed") => Ok(self.object(4)),
            (1, "Rows") => Ok(self.object(2)),
            (1, "Small") => Ok(self.object(3)),
            (1, "Shown") => Ok(Value::Bool(self.caption.get() != 0)),
            (1, "Chosen") => Ok(if self.selected.get() == 0 { Value::Null } else { self.object(self.selected.get()) }),
            (1, "Caption") => Ok(Value::Int(self.caption.get())),
            (_, "Disabled") => Ok(Value::Bool(id > 10 && id < self.threshold.get())),
            (_, "Aria") => Ok(Value::Text(if id == self.threshold.get() { "true" } else { "false" }.into())),
            (_, "Label") => Ok(Value::Int(id as i64)),
            _ => Err(format!("Unknown property {id}.{name}")),
        }
    }
    fn set_property(&self, id: u64, name: &str, value: &Value) -> Result<(), String> {
        assert_eq!((id, name), (1, "Chosen"));
        let target = value.object_id().unwrap_or(0);
        match self.writes.get() {
            WriteMode::Reject => Err("Rejected".into()),
            WriteMode::RejectAfterWrite => { self.selected.set(target); Err("Rejected after mutation".into()) }
            WriteMode::Normalize(id) => { self.selected.set(id); Ok(()) }
            WriteMode::Accept => { self.selected.set(target); Ok(()) }
        }
    }
    fn can_execute(&self, id: u64, _: &Value) -> Result<bool, String> { Ok(id == 4) }
    fn execute(&self, id: u64, _: &Value) -> Result<(), String> {
        assert_eq!(id, 4);
        self.inputs.borrow_mut().push(self.selected.get());
        Ok(())
    }
    fn convert(&self, _: &str, _: &Value) -> Result<Value, String> { unreachable!() }
    fn list_length(&self, id: u64) -> Result<Option<usize>, String> { Ok(Some(match id { 2 => 100_000, 3 => 3, _ => unreachable!() })) }
    fn list_item(&self, id: u64, i: usize) -> Result<Value, String> { assert!(id == 2 || id == 3); Ok(self.object(10 + i as u64)) }
    fn display(&self, id: u64) -> Result<String, String> { Ok(id.to_string()) }
    fn equals(&self, a: u64, b: u64) -> Result<bool, String> { Ok(a == b || matches!((a, b), (10, 100_010) | (100_010, 10))) }
    fn create_component(&self, tag: &str, _: &[(String, String)]) -> Result<Option<Value>, String> {
        Ok((tag == "fixture-row").then(|| self.object(41)))
    }
    fn retain(&self, _: u64) { self.leases.set(self.leases.get() + 1); }
    fn release(&self, _: u64) { self.leases.set(self.leases.get() - 1); }
    fn report(&self, diagnostic: &crate::Diagnostic) { self.problems.borrow_mut().push(diagnostic.message.clone()); self.diagnostics.borrow_mut().push(diagnostic.clone()); }
}

#[test]
fn dynamic_selection_conflict_and_detach() {
    let host = Rc::new_cyclic(|this| Rows { writes: Cell::default(), inputs: RefCell::default(), diagnostics: RefCell::default(), this: this.clone(), selected: Cell::new(0), threshold: Cell::new(0),
        caption: Cell::new(1), leases: Cell::new(0), problems: RefCell::default() });
    struct Component;
    impl ResourceLoader for Component {
        fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(uri.ends_with("fixture.html").then(|| br#"<component name="fixture-row"><template><em>{Label}</em></template></component>"#.to_vec()))
        }
    }
    let markup = r#"<html><head><link rel="component" href="fixture.html"></head><body><combo-box id="combo" bind:value="Chosen"><template if="Shown">
        <list-box bind:value="Chosen"><template each="row in Small"><list-item>{row.Label}<fixture-row></fixture-row></list-item></template></list-box>
        </template></combo-box></body></html>"#;
    let mut page = Page::new(1, markup, "memory:/dynamic.html", Arc::new(Component), host.clone(), Some(host.object(1)));
    page.poll(None);
    let conflicts = || host.problems.borrow().iter().filter(|p| p.contains("takes precedence")).count();
    assert_eq!(conflicts(), 1);
    page.update_dom(|dom| assert_eq!(dom.query(0, "em", false).unwrap().len(), 3));
    page.model_changed(1, Some("Chosen"));
    page.poll(None);
    assert_eq!(conflicts(), 1);
    for visible in [false, true] {
        host.caption.set(i64::from(visible));
        page.model_changed(1, Some("Shown"));
        page.poll(None);
        page.update_dom(|dom| assert_eq!(dom.query(0, "list-item", false).unwrap().len(), if visible { 3 } else { 0 }));
    }
    assert_eq!(conflicts(), 2);
    let bound_leases = host.leases.get();
    page.update_dom(|dom| {
        let id = dom.query(0, "#combo", true).unwrap()[0];
        let row = dom.query(0, "list-item", true).unwrap()[0];
        dom.set_attribute(row, "tabindex", Some("0")).unwrap();
        dom.focus(row).unwrap();
        dom.set_text(id, "replacement").unwrap();
        assert!(dom.query(id, "fixture-row", false).unwrap().is_empty());
    });
    assert!(host.leases.get() < bound_leases);
    page.update_dom(|dom| { let id = dom.query(0, "#combo", true).unwrap()[0]; dom.remove(id).unwrap(); });
    page.model_changed(1, None);
    page.poll(None);
    drop(page);
    assert_eq!(host.leases.get(), 0);
}

#[test]
fn invalid_virtual_list_row_is_diagnosed() {
    let host = Rc::new_cyclic(|this| Rows { writes: Cell::default(), inputs: RefCell::default(), diagnostics: RefCell::default(), this: this.clone(), selected: Cell::new(0), threshold: Cell::new(0),
        caption: Cell::new(0), leases: Cell::new(0), problems: RefCell::default() });
    struct Components;
    impl ResourceLoader for Components {
        fn load(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(Some(br#"<component name="fixture-row"><template><em>valid</em></template></component>
                <component name="bad-row"><template><loop-row></loop-row><list-item></list-item></template></component>
                <component name="loop-row"><template><bad-row></bad-row></template></component>"#.to_vec()))
        }
    }
    for (parent, row, invalid) in [
        ("list-box", "<div></div>", true),
        ("list-box", "<list-item></list-item><list-item></list-item>", true),
        ("list-box", "<list-item><list-item></list-item></list-item>", true),
        ("list-box", "<list-item><div><list-item></list-item></div></list-item>", true),
        ("list-box", "<list-item><template if='Shown'><list-item></list-item></template></list-item>", true),
        ("list-box", "<list-item><template each='v in Small'><list-item></list-item></template></list-item>", true),
        ("list-box", "<list-item><loop-row></loop-row></list-item>", true),
        ("list-box", "<list-item><fixture-row></fixture-row></list-item>", false),
        ("div", "<section><list-item></list-item></section>", false),
    ] {
        host.diagnostics.borrow_mut().clear();
        let markup = format!("<link rel='component' href='components.html'><{parent}><template each='row in Small' virtualize item-height='20'>{row}</template></{parent}>");
        let mut page = Page::new(1, &markup, "memory:/invalid.html", Arc::new(Components), host.clone(), Some(host.object(1)));
        page.poll(None);
        assert_eq!(host.diagnostics.borrow().iter().any(|d| d.code == crate::DiagnosticCode::InvalidMarkup
            && d.expression.as_deref() == Some("row in Small")), invalid, "{row}");
        if invalid { page.update_dom(|dom| assert!(dom.query(0, "list-item", false).unwrap().is_empty())); }
    }
}

#[test]
fn viewport_bounded_home_end_and_disabled_run() {
    let host = Rc::new_cyclic(|this| Rows { writes: Cell::default(), inputs: RefCell::default(), diagnostics: RefCell::default(), this: this.clone(), selected: Cell::new(0), threshold: Cell::new(50_010),
        caption: Cell::new(0), leases: Cell::new(0), problems: RefCell::default() });
    let markup = r#"<html><head><style>list-box{display:block;height:120px;overflow:auto}list-item{display:block;box-sizing:border-box;height:20px}</style></head>
        <body><p>{Caption}</p><list-box id="list" bind:value="Chosen" on:input="Changed"><template each="row in Rows" virtualize item-height="20">
        <list-item disabled="{row.Disabled}" aria-disabled="{row.Aria}">{row.Label}</list-item></template></list-box></body></html>"#;
    let mut page = Page::new(1, markup, "memory:/list.html", Arc::new(Loader::default()), host.clone(), Some(host.object(1)));
    page.html.set_viewport(blitz_traits::shell::Viewport { window_size: (800, 600), ..Default::default() });
    for _ in 0..3 { page.html.resolve(0.0); page.poll(None); }
    page.update_dom(|dom| { let id = dom.query(0, "#list", true).unwrap()[0]; dom.focus(id).unwrap(); });
    page.poll(None);
    let syncs = page.controls.list_syncs;
    host.caption.set(1);
    page.model_changed(1, Some("Caption"));
    page.poll(None);
    assert_eq!(page.controls.list_syncs, syncs, "unrelated text synchronized a list");
    let list = page.html.get_element_by_id("list").unwrap();
    let mut navigate = |key, expected| {
        let repeat = matches!(host.writes.get(), WriteMode::Accept) && host.selected.get() == expected
            && matches!(key, NamedKey::Home | NamedKey::End);
        if repeat {
            let offset = if key == NamedKey::Home { 1_000.0 } else { 0.0 };
            page.update_dom(|dom| dom.scroll_to(list.as_u64(), 0.0, offset).unwrap());
            for _ in 0..3 { page.html.resolve(0.0); page.poll(None); }
        }
        let before = page.bindings.as_ref().unwrap().virtual_row_counts().0;
        assert!(page.controls.key(&mut page.html, page.bindings.as_mut(), &Key::Named(key), Modifiers::empty()));
        for _ in 0..3 { page.html.resolve(0.0); page.poll(None); }
        assert_eq!(host.selected.get(), expected);
        if repeat {
            assert_eq!(page.html.get_focussed_node_id(), Some(list));
            page.update_dom(|dom| {
                let y = dom.scroll_position(list.as_u64()).unwrap().y;
                let selected = dom.query(list.as_u64(), "[aria-selected=true]", false).unwrap();
                assert_eq!(selected.len(), 1, "{key:?} at {y}: selected row is not realized");
                let row = dom.rect(selected[0]).unwrap();
                let port = dom.rect(list.as_u64()).unwrap();
                let top = port.y + y;
                assert!(row.y >= top - 1.0 && row.y + row.height <= top + port.height + 1.0,
                    "{key:?} at {y}: row {}..{} outside {}..{}", row.y, row.y + row.height, top, top + port.height);
            });
        }
        let (created, peak) = page.bindings.as_ref().unwrap().virtual_row_counts();
        assert!(peak <= 22 && created - before <= 22, "created {} peak {peak}", created - before);
    };
    navigate(NamedKey::End, 100_009);
    navigate(NamedKey::End, 100_009);
    navigate(NamedKey::Home, 10);
    navigate(NamedKey::ArrowDown, 50_011);
    navigate(NamedKey::ArrowUp, 10);
    host.threshold.set(30_010);
    navigate(NamedKey::Home, 10);
    navigate(NamedKey::ArrowDown, 30_011);
    navigate(NamedKey::ArrowUp, 10);
    assert_eq!(&*host.inputs.borrow(), &[100_009, 10, 50_011, 10, 30_011, 10]);
    navigate(NamedKey::Home, 10);
    host.writes.set(WriteMode::Reject);
    navigate(NamedKey::End, 10);
    host.writes.set(WriteMode::Normalize(10));
    navigate(NamedKey::End, 10);
    host.writes.set(WriteMode::Normalize(100_010));
    navigate(NamedKey::End, 100_010);
    host.writes.set(WriteMode::Normalize(30_011));
    navigate(NamedKey::End, 30_011);
    host.writes.set(WriteMode::RejectAfterWrite);
    navigate(NamedKey::End, 100_009);
    host.selected.set(10);
    page.model_changed(1, Some("Chosen"));
    page.poll(None);
    assert_eq!(&*host.inputs.borrow(), &[100_009, 10, 50_011, 10, 30_011, 10, 30_011]);
    assert_eq!(host.diagnostics.borrow().iter().filter(|d| d.code == crate::DiagnosticCode::BindingWriteFailed).count(), 2);
    host.problems.borrow_mut().retain(|p| !p.contains("Rejected"));
    assert!(host.problems.borrow().is_empty(), "{:?}", host.problems.borrow());
    drop(page);
    assert_eq!(host.leases.get(), 0);
}
