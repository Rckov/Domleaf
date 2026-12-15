use super::*;
use crate::ObjectRef;
use std::cell::{Cell, RefCell};
use std::rc::Weak;

#[derive(Clone, Copy, Default)]
enum WriteMode {
    #[default]
    Accept,
    Reject,
    RejectAfterWrite,
    Normalize(u64),
}

#[derive(Default)]
struct Rows {
    writes: Cell<WriteMode>,
    inputs: RefCell<Vec<u64>>,
    input_text: RefCell<String>,
    diagnostics: RefCell<Vec<crate::Diagnostic>>,
    this: Weak<Self>,
    selected: Cell<u64>,
    threshold: Cell<u64>,
    offset: Cell<u64>,
    caption: Cell<i64>,
    reads: Cell<usize>,
    factories: Cell<usize>,
    leases: Cell<isize>,
    problems: RefCell<Vec<String>>,
}
impl Rows {
    fn new() -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            ..Self::default()
        })
    }

    fn object(&self, id: u64) -> Value {
        self.retain(id);
        Value::Object(ObjectRef::adopt(id, self.this.upgrade().unwrap()))
    }

    fn focused_list(self: &Rc<Self>, markup: &str) -> Page {
        let mut page = Page::new(
            1,
            markup,
            "memory:/list.html",
            Arc::new(Loader::default()),
            self.clone(),
            Some(self.object(1)),
        );
        page.html.set_viewport(blitz_traits::shell::Viewport {
            window_size: (800, 600),
            ..Default::default()
        });
        for _ in 0..3 {
            page.html.resolve(0.0);
            page.poll(None);
        }
        let list = page.html.get_element_by_id("list").unwrap();
        page.update_dom(|dom| dom.focus(list.as_u64()).unwrap());
        page.poll(None);
        page
    }
}
impl ModelHost for Rows {
    fn get_property(&self, id: u64, name: &str) -> Result<Value, String> {
        match (id, name) {
            (1, "Changed") => Ok(self.object(4)),
            (1, "CancelTab") => Ok(self.object(5)),
            (1, "LoseSource") => Ok(self.object(6)),
            (1, "Open") => Ok(self.object(7)),
            (1, "Rows") => Ok(self.object(2)),
            (1, "Small") => Ok(self.object(3)),
            (1, "Shown") => Ok(Value::Bool(self.caption.get() != 0)),
            (1, "Chosen") => Ok(if self.selected.get() == 0 {
                Value::Null
            } else {
                self.object(self.selected.get())
            }),
            (1, "Caption") => Ok(Value::Int(self.caption.get())),
            (_, "Disabled") => Ok(Value::Bool(id > 10 && id < self.threshold.get())),
            (_, "Aria") => Ok(Value::Text(
                if id == self.threshold.get() {
                    "true"
                } else {
                    "false"
                }
                .into(),
            )),
            (_, "Label") => Ok(Value::Int(id as i64)),
            (_, "Children") => Ok(Value::Null),
            _ => Err(format!("Unknown property {id}.{name}")),
        }
    }
    fn set_property(&self, id: u64, name: &str, value: &Value) -> Result<(), String> {
        assert_eq!((id, name), (1, "Chosen"));
        let target = value.object_id().unwrap_or(0);
        match self.writes.get() {
            WriteMode::Reject => Err("Rejected".into()),
            WriteMode::RejectAfterWrite => {
                self.selected.set(target);
                Err("Rejected after mutation".into())
            }
            WriteMode::Normalize(id) => {
                self.selected.set(id);
                Ok(())
            }
            WriteMode::Accept => {
                self.selected.set(target);
                Ok(())
            }
        }
    }
    fn can_execute(&self, id: u64, _: &Value) -> Result<bool, String> {
        Ok(matches!(id, 4..=7))
    }
    fn execute_event(
        &self,
        id: u64,
        parameter: &Value,
        event: &mut Event,
        dom: &mut DomAccess<'_>,
    ) -> Result<(), String> {
        if id == 7 {
            event.prevent_default();
            dom.focus(event.current_target)?;
            let panel = dom.query(0, "#panel", true)?[0];
            return dom.set_attribute(panel, "hidden", None);
        }
        if id == 6 {
            if event.key == "Enter" || event.name == "pointerup" {
                let source = dom.query(0, "#source", true)?[0];
                if self.caption.get() == 0 {
                    dom.remove(source)?;
                } else {
                    dom.set_attribute(source, "hidden", Some(""))?;
                }
            }
            return Ok(());
        }
        if id == 5 {
            if event.key == "Tab" {
                event.prevent_default();
            }
            return Ok(());
        }
        if event.name == "input" {
            self.input_text.replace(event.value.clone());
        }
        self.execute(id, parameter)
    }
    fn execute(&self, id: u64, _: &Value) -> Result<(), String> {
        assert_eq!(id, 4);
        self.inputs.borrow_mut().push(self.selected.get());
        Ok(())
    }
    fn convert(&self, _: &str, _: &Value) -> Result<Value, String> {
        unreachable!()
    }
    fn list_length(&self, id: u64) -> Result<Option<usize>, String> {
        Ok(Some(match id {
            2 => 100_000,
            3 => 3,
            _ => unreachable!(),
        }))
    }
    fn list_item(&self, id: u64, i: usize) -> Result<Value, String> {
        assert!(id == 2 || id == 3);
        self.reads.set(self.reads.get() + 1);
        Ok(self.object(10 + i as u64 + self.offset.get()))
    }
    fn display(&self, id: u64) -> Result<String, String> {
        Ok(id.to_string())
    }
    fn equals(&self, a: u64, b: u64) -> Result<bool, String> {
        Ok(a == b || matches!((a, b), (10, 100_010) | (100_010, 10)))
    }
    fn create_component(&self, tag: &str, _: &[(String, String)]) -> Result<Option<Value>, String> {
        if tag == "recursive-row" {
            self.factories.set(self.factories.get() + 1);
            // Stop a regression before it can overflow the test thread's stack.
            if self.factories.get() > 3 {
                return Err("Unexpected recursive factory call".into());
            }
            return Ok(Some(self.object(1)));
        }
        Ok((tag == "fixture-row").then(|| self.object(41)))
    }
    fn retain(&self, _: u64) {
        self.leases.set(self.leases.get() + 1);
    }
    fn release(&self, _: u64) {
        self.leases.set(self.leases.get() - 1);
    }
    fn report(&self, diagnostic: &crate::Diagnostic) {
        self.problems.borrow_mut().push(diagnostic.message.clone());
        self.diagnostics.borrow_mut().push(diagnostic.clone());
    }
}

#[test]
fn returning_focus_requires_the_same_row_even_if_the_host_considers_it_equal() {
    for (offset, cycle, disable) in [
        (0, false, false),
        (100_000, false, false),
        (100_000, true, false),
        (100_000, false, true),
    ] {
        let host = Rows::new();
        let markup = r#"<body><template each="row in Small"><template if="row.Label">
            <button on:blur="Changed">{row.Label}</button>
            </template></template><template if="Shown">
            <section data-focus-scope="trap"><button id="dialog"></button></section>
            </template>"#;
        let mut page = Page::new(
            1,
            markup,
            "memory:/focus.html",
            Arc::new(Loader::default()),
            host.clone(),
            Some(host.object(1)),
        );
        focus::settle(&mut page);
        let button = page.html.query_selector("button").unwrap().unwrap();
        page.update_dom(|dom| dom.focus(button.as_u64()).unwrap());
        if disable {
            page.update_dom(|dom| {
                dom.set_attribute(button.as_u64(), "disabled", Some(""))
                    .unwrap()
            });
        }
        host.caption.set(1);
        host.offset.set(offset);
        page.model_changed(1, None);
        focus::settle(&mut page);
        assert_eq!(
            page.html.focused_node(),
            page.html.get_element_by_id("dialog")
        );
        assert_eq!(host.inputs.borrow().len(), usize::from(offset == 0));
        if cycle {
            host.offset.set(0);
            page.model_changed(3, None);
            focus::settle(&mut page);
        }
        host.caption.set(0);
        page.model_changed(1, Some("Shown"));
        focus::settle(&mut page);
        assert_eq!(page.html.query_selector("button").unwrap(), Some(button));
        assert_eq!(page.html.focused_node(), (offset == 0).then_some(button));
        assert!(
            host.problems.borrow().is_empty(),
            "{:?}",
            host.problems.borrow()
        );
        drop(page);
        assert_eq!(host.leases.get(), 0);
    }
}

#[test]
fn a_rebound_panel_does_not_restore_focus_into_another_record() {
    let host = Rows::new();
    let markup = r#"<body><template each="row in Small">
        <section data-focus-scope="trap"><button>{row.Label}</button></section>
        </template><template if="Shown"><section data-focus-scope="trap"><input></section></template>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/focus.html",
        Arc::new(Loader::default()),
        host.clone(),
        Some(host.object(1)),
    );
    focus::settle(&mut page);
    let old = page.html.focused_node().unwrap();
    host.caption.set(1);
    page.model_changed(1, Some("Shown"));
    focus::settle(&mut page);
    assert_ne!(page.html.focused_node(), Some(old));
    host.offset.set(100_000);
    page.model_changed(3, None);
    focus::settle(&mut page);
    host.caption.set(0);
    page.model_changed(1, Some("Shown"));
    focus::settle(&mut page);
    assert_eq!(page.html.focused_node(), None);
    focus::press(&mut page, NamedKey::Tab, Modifiers::empty());
    assert_eq!(page.html.focused_node(), Some(old));
    host.offset.set(0);
    page.model_changed(3, None);
    page.poll(None);
    assert_eq!(page.html.focused_node(), None);
    page.update_dom(|dom| dom.focus(old.as_u64()).unwrap());
    focus::settle(&mut page);
    assert_eq!(page.html.focused_node(), Some(old));
}

#[test]
fn a_component_in_a_rebound_tree_row_loses_focus_even_with_the_same_component_model() {
    struct Component;
    impl ResourceLoader for Component {
        fn load(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(Some(
                br#"<component name="fixture-row"><template>
                <button>{Label}</button></template></component>"#
                    .to_vec(),
            ))
        }
    }
    let host = Rows::new();
    let markup = r#"<link rel="component" href="fixture.html">
        <section id="panel" data-focus-scope="trap"><tree-view>
        <template each="row in Small" children="row.Children">
            <fixture-row></fixture-row>
        </template></tree-view></section>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/tree.html",
        Arc::new(Component),
        host.clone(),
        Some(host.object(1)),
    );
    focus::settle(&mut page);
    let button = page.html.query_selector("button").unwrap().unwrap();
    page.update_dom(|dom| dom.focus(button.as_u64()).unwrap());
    host.offset.set(100_000);
    page.model_changed(3, None);
    focus::settle(&mut page);
    assert_eq!(page.html.query_selector("button").unwrap(), Some(button));
    assert_eq!(
        page.html.focused_node(),
        page.html.get_element_by_id("panel")
    );
    assert!(
        host.problems.borrow().is_empty(),
        "{:?}",
        host.problems.borrow()
    );
    drop(page);
    assert_eq!(host.leases.get(), 0);
}

#[test]
fn a_recycled_virtual_row_cannot_keep_focus_or_receive_the_old_blur() {
    let host = Rows::new();
    let mut page = host.focused_list(
        r#"<style>list-box {display:block;height:80px;overflow:auto}</style>
        <section id="panel" data-focus-scope="trap"><list-box id="list">
        <template each="row in Rows" virtualize item-height="20">
        <list-item><button on:blur="Changed">{row.Label}</button></list-item>
        </template></list-box></section>"#,
    );
    let first = page.html.query_selector("button").unwrap().unwrap();
    page.update_dom(|dom| dom.focus(first.as_u64()).unwrap());
    host.offset.set(100_000);
    page.model_changed(2, None);
    focus::settle(&mut page);
    assert_eq!(page.html.query_selector("button").unwrap(), Some(first));
    assert_eq!(
        page.html.focused_node(),
        page.html.get_element_by_id("panel")
    );
    assert!(host.inputs.borrow().is_empty());
    let reads = host.reads.get();
    focus::press(&mut page, NamedKey::Tab, Modifiers::SHIFT);
    assert_eq!(host.reads.get(), reads);
    assert!(
        host.problems.borrow().is_empty(),
        "{:?}",
        host.problems.borrow()
    );
}

#[test]
fn replacing_a_record_without_a_trap_only_clears_focus_in_that_record() {
    let host = Rows::new();
    let mut page = host.focused_list(
        r#"<button id="list">Other</button>
        <template each="row in Small">
            <button class="row" on:click="Changed" on:blur="Changed">{row.Label}</button>
        </template>"#,
    );
    let button = page.html.query_selector(".row").unwrap().unwrap();
    page.update_dom(|dom| dom.focus(button.as_u64()).unwrap());
    page.model_changed(3, None);
    focus::settle(&mut page);
    assert_eq!(page.html.focused_node(), Some(button));

    host.offset.set(100_000);
    page.model_changed(3, None);
    focus::settle(&mut page);
    assert_eq!(page.html.query_selector(".row").unwrap(), Some(button));
    focus::press(&mut page, NamedKey::Enter, Modifiers::empty());
    assert!(host.inputs.borrow().is_empty());
    assert_eq!(page.html.focused_node(), None);

    let other = page.html.get_element_by_id("list").unwrap();
    page.update_dom(|dom| dom.focus(other.as_u64()).unwrap());
    host.offset.set(0);
    page.model_changed(3, None);
    focus::settle(&mut page);
    assert_eq!(page.html.focused_node(), Some(other));
    assert!(host.problems.borrow().is_empty());
}

#[test]
fn a_label_activates_its_nested_button_once() {
    let host = Rows::new();
    let mut page = host.focused_list(
        r#"<button id="list">Start</button>
        <label><span id="caption" style="display:block;width:60px;height:24px">Run</span>
        <input id="go" type="button" value="Go" on:click="Changed"></label>"#,
    );
    focus::click(&mut page, "caption");
    assert_eq!(host.inputs.borrow().len(), 1);
    assert_eq!(page.html.focused_node(), page.html.get_element_by_id("go"));
}

#[derive(Default)]
struct Clipboard(Mutex<Vec<String>>);

impl blitz_traits::shell::ShellProvider for Clipboard {
    fn set_clipboard_text(&self, text: String) -> Result<(), blitz_traits::shell::ClipboardError> {
        self.0.lock().unwrap().push(text);
        Ok(())
    }
}

const SHORTCUT: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::META
} else {
    Modifiers::CONTROL
};

#[test]
fn copying_text_does_not_fire_an_input_event() {
    let host = Rows::new();
    let mut page = host.focused_list(r#"<input id="list" on:input="Changed" value="example">"#);
    let clipboard = Arc::new(Clipboard::default());
    page.html.set_shell_provider(clipboard.clone());
    focus::press_key(&mut page, Key::Character("a".into()), SHORTCUT);
    focus::press_key(&mut page, Key::Character("c".into()), SHORTCUT);
    assert_eq!(&*clipboard.0.lock().unwrap(), &["example"]);
    assert!(host.inputs.borrow().is_empty());
}

#[test]
fn password_edits_keep_plaintext_out_of_the_painted_editor() {
    use blitz_traits::events::BlitzImeEvent;
    let host = Rows::new();
    let mut page =
        host.focused_list(r#"<input id="list" type="password" value="å初" on:input="Changed">"#);
    let id = page.html.focused_node().unwrap();
    let displayed = |page: &Page| {
        page.html
            .get_node(id)
            .unwrap()
            .element_data()
            .unwrap()
            .text_input_data()
            .unwrap()
            .editor
            .raw_text()
            .to_owned()
    };
    assert_eq!(displayed(&page), "••");
    focus::press(&mut page, NamedKey::End, Modifiers::empty());
    focus::press_key(&mut page, Key::Character("🚀".into()), Modifiers::empty());
    assert_eq!(&*host.input_text.borrow(), "å初🚀");
    focus::press(&mut page, NamedKey::ArrowLeft, Modifiers::empty());
    focus::press(&mut page, NamedKey::ArrowLeft, Modifiers::empty());
    focus::press(&mut page, NamedKey::Delete, Modifiers::empty());
    assert_eq!(&*host.input_text.borrow(), "å🚀");
    page.handle_ui_event(UiEvent::Paste("xy".into()));
    assert_eq!(&*host.input_text.borrow(), "åxy🚀");
    assert_eq!(displayed(&page), "••••");
    let clipboard = Arc::new(Clipboard::default());
    page.html.set_shell_provider(clipboard.clone());
    for key in ["a", "c", "x"] {
        focus::press_key(&mut page, Key::Character(key.into()), SHORTCUT);
    }
    assert!(clipboard.0.lock().unwrap().is_empty());
    assert_eq!(displayed(&page), "••••");
    page.handle_ui_event(UiEvent::Ime(BlitzImeEvent::Preedit(
        "仮".into(),
        Some((3, 3)),
    )));
    assert_eq!(displayed(&page), "•");
    page.handle_ui_event(UiEvent::Ime(BlitzImeEvent::Preedit("".into(), None)));
    page.handle_ui_event(UiEvent::Ime(BlitzImeEvent::Commit("完成".into())));
    assert_eq!(&*host.input_text.borrow(), "完成");
    assert_eq!(displayed(&page), "••");
    page.update_dom(|dom| {
        dom.set_attribute(id.as_u64(), "type", Some("text"))
            .unwrap()
    });
    assert_eq!(displayed(&page), "完成");
    page.update_dom(|dom| {
        dom.set_attribute(id.as_u64(), "type", Some("password"))
            .unwrap();
        dom.set_attribute(id.as_u64(), "value", Some("reset"))
            .unwrap();
    });
    assert_eq!(displayed(&page), "•••••");
    page.update_dom(|dom| dom.set_attribute(id.as_u64(), "type", None).unwrap());
    focus::press(&mut page, NamedKey::End, Modifiers::empty());
    page.update_dom(|dom| {
        dom.set_attribute(id.as_u64(), "type", Some("password"))
            .unwrap()
    });
    focus::press_key(&mut page, Key::Character("!".into()), Modifiers::empty());
    assert_eq!(&*host.input_text.borrow(), "reset!");
    page.handle_ui_event(UiEvent::Ime(BlitzImeEvent::Preedit("仮".into(), None)));
    page.update_dom(|dom| {
        dom.focus(0).unwrap();
        dom.focus(id.as_u64()).unwrap();
    });
    focus::press_key(&mut page, Key::Character("?".into()), Modifiers::empty());
    assert_eq!(&*host.input_text.borrow(), "reset!?");
    page.update_dom(|dom| {
        dom.set_attribute(id.as_u64(), "type", Some("button"))
            .unwrap()
    });
    assert!(
        page.html
            .get_node(id)
            .unwrap()
            .element_data()
            .unwrap()
            .text_input_data()
            .is_none()
    );
}

#[test]
fn readonly_text_can_be_selected_but_not_edited() {
    use blitz_traits::events::BlitzImeEvent;
    for markup in [
        r#"<input id="list" readonly on:input="Changed" value="example">"#,
        r#"<textarea id="list" readonly on:input="Changed">example</textarea>"#,
    ] {
        let host = Rows::new();
        let mut page = host.focused_list(markup);
        let id = page.html.focused_node().unwrap();
        focus::press_key(&mut page, Key::Character("a".into()), SHORTCUT);
        let input = page
            .html
            .get_node(id)
            .unwrap()
            .element_data()
            .unwrap()
            .text_input_data()
            .unwrap();
        assert_eq!(input.editor.selected_text(), Some("example"));
        focus::press(&mut page, NamedKey::Delete, Modifiers::empty());
        focus::press_key(&mut page, Key::Character("x".into()), Modifiers::empty());
        page.handle_ui_event(UiEvent::Paste("paste".into()));
        page.handle_ui_event(UiEvent::Ime(BlitzImeEvent::Commit("完成".into())));
        let input = page
            .html
            .get_node(id)
            .unwrap()
            .element_data()
            .unwrap()
            .text_input_data()
            .unwrap();
        assert_eq!(input.editor.raw_text(), "example");
        assert!(host.inputs.borrow().is_empty());
        page.update_dom(|dom| dom.set_attribute(id.as_u64(), "readonly", None).unwrap());
        page.handle_ui_event(UiEvent::Paste("now writable".into()));
        assert_eq!(host.inputs.borrow().len(), 1);
    }
}

#[test]
fn clicking_a_child_restores_the_trigger_and_background_input_never_gets_focus() {
    let host = Rows::new();
    let markup = r#"<button id="open" on:click="Open"><span id="icon" style="display:block;width:40px;height:30px">+</span></button>
        <input id="outside" on:focusin="Changed">
        <section id="panel" data-focus-scope="trap" hidden><button id="ok">OK</button></section>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/focus.html",
        Arc::new(Loader::default()),
        host.clone(),
        Some(host.object(1)),
    );
    page.html.set_viewport(blitz_traits::shell::Viewport {
        window_size: (800, 600),
        ..Default::default()
    });
    focus::settle(&mut page);
    focus::click(&mut page, "icon");
    focus::settle(&mut page);
    let ok = page.html.get_element_by_id("ok").unwrap();
    assert_eq!(page.html.focused_node(), Some(ok));
    focus::click(&mut page, "outside");
    assert_eq!(page.html.focused_node(), Some(ok));
    assert!(host.inputs.borrow().is_empty());
    let panel = page.html.get_element_by_id("panel").unwrap();
    page.update_dom(|dom| {
        dom.set_attribute(panel.as_u64(), "hidden", Some(""))
            .unwrap()
    });
    focus::settle(&mut page);
    assert_eq!(
        page.html.focused_node(),
        page.html.get_element_by_id("open")
    );
    assert!(
        host.problems.borrow().is_empty(),
        "{:?}",
        host.problems.borrow()
    );
}

#[test]
fn losing_the_context_source_executes_neither_menu_nor_button() {
    for (hide, click) in [(false, false), (true, false), (false, true)] {
        let host = Rows::new();
        host.caption.set(i64::from(hide));
        let mut page = host.focused_list(r#"<section data-focus-scope="trap" on:keydown="LoseSource">
            <button id="list" on:click="Changed">OK</button><span id="source" context-menu="menu">Source</span>
            </section><context-menu id="menu"><menu-item id="go" on:pointerup="LoseSource" on:click="Changed">Go</menu-item></context-menu>"#);
        let source = page.html.get_element_by_id("source").unwrap();
        let menu = page.html.get_element_by_id("menu").unwrap();
        page.controls
            .context_menu(&mut page.html, page.bindings.as_mut(), source, 10.0, 10.0);
        focus::press(&mut page, NamedKey::ArrowDown, Modifiers::empty());
        assert!(dom::attribute(&page.html, menu, "open").is_some());
        if click {
            focus::settle(&mut page);
            focus::click(&mut page, "go");
            assert!(page.html.get_element_by_id("source").is_none());
        } else {
            focus::press(&mut page, NamedKey::Enter, Modifiers::empty());
        }
        assert!(dom::attribute(&page.html, menu, "open").is_none());
        assert!(host.inputs.borrow().is_empty());
        assert!(
            host.problems.borrow().is_empty(),
            "{:?}",
            host.problems.borrow()
        );
    }
}

#[test]
fn canceled_tab_leaves_the_combo_open() {
    let host = Rows::new();
    let markup = r#"<section data-focus-scope="trap" on:keydown="CancelTab">
        <combo-box id="list"><list-box><list-item>One</list-item></list-box></combo-box>
        <button>Next</button></section>"#;
    let mut page = host.focused_list(markup);
    let combo = page.html.get_element_by_id("list").unwrap();
    focus::press(&mut page, NamedKey::F4, Modifiers::empty());
    focus::press(&mut page, NamedKey::Tab, Modifiers::empty());
    assert_eq!(page.html.focused_node(), Some(combo));
    assert!(dom::attribute(&page.html, combo, "open").is_some());
}

#[test]
fn component_cycles_are_rejected_when_repeated_rows_expand() {
    struct Component;
    impl ResourceLoader for Component {
        fn load(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(Some(
                br#"<component name="recursive-row"><template>
                <template if="Shown"><recursive-row></recursive-row></template>
            </template></component>"#
                    .to_vec(),
            ))
        }
    }
    let host = Rows::new();
    let markup = r#"<link rel="component" href="row.html">
        <template each="row in Small"><recursive-row></recursive-row></template>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/rows.html",
        Arc::new(Component),
        host.clone(),
        Some(host.object(1)),
    );
    page.poll(None);
    assert!(host.diagnostics.borrow().is_empty());
    assert_eq!(host.factories.get(), 3);

    host.caption.set(1);
    page.model_changed(1, Some("Shown"));
    page.poll(None);
    assert_eq!(host.factories.get(), 3);
    let diagnostics = host.diagnostics.borrow();
    assert_eq!(diagnostics.len(), 3);
    assert!(
        diagnostics
            .iter()
            .all(|d| d.code == crate::DiagnosticCode::InvalidMarkup
                && d.expression.as_deref() == Some("recursive-row"))
    );
}

#[test]
fn selection_in_a_repeated_list_uses_the_inner_item() {
    let host = Rows::new();
    let markup = r#"<template each="row in Small"><list-box>
        <list-item value="a">A</list-item><template if="row.Label"><list-item value="b">B</list-item></template>
    </list-box></template>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/lists.html",
        Arc::new(Loader::default()),
        host.clone(),
        Some(host.object(1)),
    );
    page.poll(None);
    let mut item = 0;
    page.update_dom(|dom| item = dom.query(0, "list-item[value=b]", true).unwrap()[0]);
    page.controls.click(
        &mut page.html,
        page.bindings.as_mut(),
        NodeId::from_u64(item),
    );
    page.poll(None);
    page.update_dom(|dom| {
        assert_eq!(
            dom.query(0, "list-item[aria-selected=true]", false)
                .unwrap(),
            [item]
        );
    });
}

#[test]
fn conditional_items_keep_the_row_for_selection_and_context_menus() {
    let host = Rows::new();
    let mut page = host.focused_list(
        r#"<list-box id="list" bind:value="Chosen">
        <template each="row in Small"><template if="row.Label">
            <list-item context-menu="menu">Row {row.Label}</list-item>
        </template></template></list-box>
        <context-menu id="menu"><menu-item>{target.Label}</menu-item></context-menu>"#,
    );
    let item = page.html.query_selector("list-item").unwrap().unwrap();
    page.controls
        .context_menu(&mut page.html, page.bindings.as_mut(), item, 10.0, 10.0);
    focus::settle(&mut page);
    page.update_dom(|dom| {
        let menu = dom.query(0, "menu-item", true).unwrap()[0];
        assert_eq!(dom.text(menu).unwrap(), "10");
    });
    focus::press(&mut page, NamedKey::Escape, Modifiers::empty());
    focus::press(&mut page, NamedKey::ArrowDown, Modifiers::empty());
    assert_eq!(host.selected.get(), 10);
    assert!(host.problems.borrow().is_empty());
}

#[test]
fn open_combo_navigates_the_whole_virtual_list_before_committing() {
    let host = Rows::new();
    host.selected.set(10);
    let mut page = host.focused_list(
        r#"<style>list-box{height:100px}list-item{box-sizing:border-box;height:20px}</style>
        <combo-box id="list" bind:value="Chosen" on:input="Changed">Choose
        <list-box><template each="row in Rows" virtualize item-height="20">
            <list-item>{row.Label}</list-item>
        </template></list-box></combo-box>"#,
    );
    let mut press = |key| {
        focus::press(&mut page, key, Modifiers::empty());
        focus::settle(&mut page);
        if let Some(item) = page.html.query_selector("list-item[active]").unwrap() {
            let rect = page.html.get_client_bounding_rect(item).unwrap();
            assert!(
                rect.y >= 0.0 && rect.y + rect.height <= 600.0,
                "{key:?} at {rect:?}"
            );
            return page.html.get_node(item).unwrap().text_content();
        }
        String::new()
    };
    assert_eq!(press(NamedKey::F4), "10");
    assert_eq!(press(NamedKey::End), "100009");
    press(NamedKey::Escape);
    assert_eq!(host.selected.get(), 10);
    assert!(host.inputs.borrow().is_empty());

    assert_eq!(press(NamedKey::F4), "10");
    assert_eq!(press(NamedKey::ArrowUp), "100009");
    assert_eq!(press(NamedKey::ArrowDown), "10");
    press(NamedKey::End);
    assert_eq!(host.selected.get(), 10);
    press(NamedKey::Enter);
    assert_eq!(host.selected.get(), 100_009);
    assert_eq!(&*host.inputs.borrow(), &[100_009]);
    assert_eq!(press(NamedKey::F4), "100009");
    for expected in (99_990..100_009).rev() {
        assert_eq!(press(NamedKey::ArrowUp), expected.to_string());
    }
    press(NamedKey::Escape);
    assert_eq!(&*host.inputs.borrow(), &[100_009]);
    assert!(host.problems.borrow().is_empty());
}

#[test]
fn keyboard_navigation_respects_initial_selection_without_scanning_the_list() {
    for (selection, expected) in [("bind:value='Chosen'", "10"), ("value='11'", "12")] {
        let host = Rows::new();
        let markup = format!(
            r#"<style>list-box{{height:120px}}list-item{{height:20px}}</style>
            <list-box id="list" {selection}><template each="row in Rows" virtualize item-height="20">
                <list-item>{{row.Label}}</list-item>
            </template></list-box>"#
        );
        let mut page = host.focused_list(&markup);
        let (_, peak_rows) = page.bindings.as_ref().unwrap().virtual_row_counts();
        host.reads.set(0);
        assert!(page.controls.key(
            &mut page.html,
            page.bindings.as_mut(),
            &Key::Named(NamedKey::ArrowDown),
            Modifiers::empty()
        ));
        assert!(
            host.reads.get() <= peak_rows,
            "{} item reads",
            host.reads.get()
        );
        page.update_dom(|dom| {
            let selected = dom
                .query(0, "list-item[aria-selected=true]", false)
                .unwrap();
            assert_eq!(selected.len(), 1);
            assert_eq!(dom.text(selected[0]).unwrap(), expected, "{selection}");
        });
    }
}

#[test]
fn dynamic_selection_conflict_and_detach() {
    let host = Rows::new();
    host.caption.set(1);
    struct Component;
    impl ResourceLoader for Component {
        fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(uri.ends_with("fixture.html").then(|| br#"<component name="fixture-row"><template><em>{Label}</em></template></component>"#.to_vec()))
        }
    }
    let markup = r#"<html><head><link rel="component" href="fixture.html"></head><body><combo-box id="combo" bind:value="Chosen"><template if="Shown">
        <list-box bind:value="Chosen"><template each="row in Small"><list-item>{row.Label}<fixture-row></fixture-row></list-item></template></list-box>
        </template></combo-box></body></html>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/dynamic.html",
        Arc::new(Component),
        host.clone(),
        Some(host.object(1)),
    );
    page.poll(None);
    let conflicts = || {
        host.problems
            .borrow()
            .iter()
            .filter(|p| p.contains("takes precedence"))
            .count()
    };
    assert_eq!(conflicts(), 1);
    page.update_dom(|dom| assert_eq!(dom.query(0, "em", false).unwrap().len(), 3));
    page.model_changed(1, Some("Chosen"));
    page.poll(None);
    assert_eq!(conflicts(), 1);
    for visible in [false, true] {
        host.caption.set(i64::from(visible));
        page.model_changed(1, Some("Shown"));
        page.poll(None);
        page.update_dom(|dom| {
            assert_eq!(
                dom.query(0, "list-item", false).unwrap().len(),
                if visible { 3 } else { 0 }
            )
        });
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
    page.update_dom(|dom| {
        let id = dom.query(0, "#combo", true).unwrap()[0];
        dom.remove(id).unwrap();
    });
    page.model_changed(1, None);
    page.poll(None);
    drop(page);
    assert_eq!(host.leases.get(), 0);
}

#[test]
fn invalid_virtual_list_row_is_diagnosed() {
    let host = Rows::new();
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
        (
            "list-box",
            "<list-item></list-item><list-item></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><list-item></list-item></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><div><list-item></list-item></div></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><template if='Shown'><list-item></list-item></template></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><template each='v in Small'><list-item></list-item></template></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><loop-row></loop-row></list-item>",
            true,
        ),
        (
            "list-box",
            "<list-item><fixture-row></fixture-row></list-item>",
            false,
        ),
        ("div", "<section><list-item></list-item></section>", false),
    ] {
        host.diagnostics.borrow_mut().clear();
        let markup = format!(
            "<link rel='component' href='components.html'><{parent}><template each='row in Small' virtualize item-height='20'>{row}</template></{parent}>"
        );
        let mut page = Page::new(
            1,
            &markup,
            "memory:/invalid.html",
            Arc::new(Components),
            host.clone(),
            Some(host.object(1)),
        );
        page.poll(None);
        assert_eq!(
            host.diagnostics
                .borrow()
                .iter()
                .any(|d| d.code == crate::DiagnosticCode::InvalidMarkup
                    && d.expression.as_deref() == Some("row in Small")),
            invalid,
            "{row}"
        );
        if invalid {
            page.update_dom(|dom| assert!(dom.query(0, "list-item", false).unwrap().is_empty()));
        }
    }
}

#[test]
fn viewport_bounded_home_end_and_disabled_run() {
    let host = Rows::new();
    host.threshold.set(50_010);
    let markup = r#"<html><head><style>list-box{display:block;height:120px;overflow:auto}list-item{display:block;box-sizing:border-box;height:20px}</style></head>
        <body><p>{Caption}</p><list-box id="list" bind:value="Chosen" on:input="Changed"><template each="row in Rows" virtualize item-height="20">
        <list-item disabled="{row.Disabled}" aria-disabled="{row.Aria}">{row.Label}</list-item></template></list-box></body></html>"#;
    let mut page = host.focused_list(markup);
    let syncs = page.controls.list_syncs;
    host.caption.set(1);
    page.model_changed(1, Some("Caption"));
    page.poll(None);
    assert_eq!(
        page.controls.list_syncs, syncs,
        "unrelated text synchronized a list"
    );
    let list = page.html.get_element_by_id("list").unwrap();
    let mut navigate = |key, expected| {
        let repeat = matches!(host.writes.get(), WriteMode::Accept)
            && host.selected.get() == expected
            && matches!(key, NamedKey::Home | NamedKey::End);
        if repeat {
            let offset = if key == NamedKey::Home { 1_000.0 } else { 0.0 };
            page.update_dom(|dom| dom.scroll_to(list.as_u64(), 0.0, offset).unwrap());
            for _ in 0..3 {
                page.html.resolve(0.0);
                page.poll(None);
            }
        }
        let before = page.bindings.as_ref().unwrap().virtual_row_counts().0;
        assert!(page.controls.key(
            &mut page.html,
            page.bindings.as_mut(),
            &Key::Named(key),
            Modifiers::empty()
        ));
        for _ in 0..3 {
            page.html.resolve(0.0);
            page.poll(None);
        }
        assert_eq!(host.selected.get(), expected);
        if repeat {
            assert_eq!(page.html.get_focussed_node_id(), Some(list));
            page.update_dom(|dom| {
                let y = dom.scroll_position(list.as_u64()).unwrap().y;
                let selected = dom
                    .query(list.as_u64(), "[aria-selected=true]", false)
                    .unwrap();
                assert_eq!(
                    selected.len(),
                    1,
                    "{key:?} at {y}: selected row is not realized"
                );
                let row = dom.rect(selected[0]).unwrap();
                let port = dom.rect(list.as_u64()).unwrap();
                let top = port.y + y;
                assert!(
                    row.y >= top - 1.0 && row.y + row.height <= top + port.height + 1.0,
                    "{key:?} at {y}: row {}..{} outside {}..{}",
                    row.y,
                    row.y + row.height,
                    top,
                    top + port.height
                );
            });
        }
        let (created, peak) = page.bindings.as_ref().unwrap().virtual_row_counts();
        assert!(
            peak <= 22 && created - before <= 22,
            "created {} peak {peak}",
            created - before
        );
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
    assert_eq!(
        &*host.inputs.borrow(),
        &[100_009, 10, 50_011, 10, 30_011, 10]
    );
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
    assert_eq!(
        &*host.inputs.borrow(),
        &[100_009, 10, 50_011, 10, 30_011, 10, 30_011]
    );
    assert_eq!(
        host.diagnostics
            .borrow()
            .iter()
            .filter(|d| d.code == crate::DiagnosticCode::BindingWriteFailed)
            .count(),
        2
    );
    host.problems
        .borrow_mut()
        .retain(|p| !p.contains("Rejected"));
    assert!(
        host.problems.borrow().is_empty(),
        "{:?}",
        host.problems.borrow()
    );
    drop(page);
    assert_eq!(host.leases.get(), 0);
}
