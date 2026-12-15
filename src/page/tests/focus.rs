use super::*;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, KeyState, MouseEventButtons, PointerCoords,
};
use keyboard_types::{Code, Location};

fn page(markup: &str) -> Page {
    let mut page = Page::new(
        1,
        markup,
        "memory:/focus.html",
        Arc::new(Loader::default()),
        Rc::new(UnboundHost),
        None,
    );
    settle(&mut page);
    page
}

pub(super) fn settle(page: &mut Page) {
    for _ in 0..5 {
        page.html.resolve(0.0);
        if !page.poll(None) {
            return;
        }
    }
    panic!("page did not settle");
}

pub(super) fn press(page: &mut Page, key: NamedKey, modifiers: Modifiers) {
    press_key(page, Key::Named(key), modifiers);
}

pub(super) fn press_key(page: &mut Page, key: Key, modifiers: Modifiers) {
    let mut event = BlitzKeyEvent {
        key,
        code: Code::Unidentified,
        modifiers,
        location: Location::Standard,
        is_auto_repeating: false,
        is_composing: false,
        state: KeyState::Pressed,
        text: None,
    };
    page.handle_ui_event(UiEvent::KeyDown(event.clone()));
    event.state = KeyState::Released;
    page.handle_ui_event(UiEvent::KeyUp(event));
}

fn id(page: &Page, name: &str) -> NodeId {
    page.html.get_element_by_id(name).unwrap()
}

pub(super) fn click(page: &mut Page, name: &str) {
    let bounds = page.html.get_client_bounding_rect(id(page, name)).unwrap();
    let x = (bounds.x + bounds.width / 2.0) as f32;
    let y = (bounds.y + bounds.height / 2.0) as f32;
    let mut event = BlitzPointerEvent {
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
        buttons: MouseEventButtons::Primary,
        mods: Modifiers::empty(),
        details: Default::default(),
        element: Default::default(),
        active_pointers: Default::default(),
    };
    page.handle_ui_event(UiEvent::PointerDown(event.clone()));
    event.buttons = MouseEventButtons::None;
    page.handle_ui_event(UiEvent::PointerUp(event));
}

#[test]
fn bounds_ignore_boxless_nodes_and_removed_inline_fragments() {
    let mut page =
        page(r#"<p id="p">Text<!-- comment --><span id="a">One</span><span id="b">Two</span></p>"#);
    let p = id(&page, "p").as_u64();
    let a = id(&page, "a").as_u64();
    let b = id(&page, "b").as_u64();
    page.update_dom(|dom| {
        let width = dom.rect(b).unwrap().width;
        assert!(width > 0.0);
        dom.remove(a).unwrap();
        assert_eq!(dom.rect(b).unwrap().width, width);
        for child in dom.children(p).unwrap().into_iter().take(2) {
            let rect = dom.rect(child).unwrap();
            assert_eq!((rect.width, rect.height), (0.0, 0.0));
        }
    });
}

#[test]
fn clicking_a_label_focuses_its_control() {
    for control in [
        r#"<input id="login">"#,
        r#"<textarea id="login"></textarea>"#,
        r#"<button id="login">Go</button>"#,
    ] {
        let mut page = page(&format!(
            r#"<label id="label" for="login">Name</label>{control}"#
        ));
        click(&mut page, "label");
        focused(&page, "login");
    }
}

fn focused(page: &Page, name: &str) {
    assert_eq!(
        page.html.focused_node(),
        Some(id(page, name)),
        "expected #{name}"
    );
}

fn show(page: &mut Page, name: &str, visible: bool) {
    let node = id(page, name).as_u64();
    page.update_dom(|dom| {
        dom.set_attribute(node, "hidden", (!visible).then_some(""))
            .unwrap()
    });
    settle(page);
}

#[test]
fn tab_stays_in_an_explicit_scope_only() {
    for (attribute, expected) in [
        (r#"data-focus-scope="trap""#, "first"),
        ("role=dialog", "outside"),
    ] {
        let mut page = page(&format!(
            r#"<section {attribute}>
            <button disabled data-initial-focus></button><button id="first"></button>
            <button style="display:none"></button><button id="last" data-initial-focus></button>
            </section><button id="outside"></button>"#
        ));
        let last = id(&page, "last");
        if expected == "first" {
            focused(&page, "last");
        } else {
            page.html.set_focus_to(last);
        }
        press(&mut page, NamedKey::Tab, Modifiers::empty());
        focused(&page, expected);
        press(&mut page, NamedKey::Tab, Modifiers::SHIFT);
        focused(&page, "last");
    }
}

#[test]
fn activating_a_button_keeps_its_place_in_the_tab_order() {
    let mut page = page(
        r#"<section data-focus-scope="trap"><button id="first">First</button>
        <button id="second" type="button">Second</button><button id="third">Third</button></section>"#,
    );
    press(&mut page, NamedKey::Enter, Modifiers::empty());
    focused(&page, "first");
    press(&mut page, NamedKey::Tab, Modifiers::empty());
    press(&mut page, NamedKey::Enter, Modifiers::empty());
    press(&mut page, NamedKey::Tab, Modifiers::empty());
    focused(&page, "third");
}

#[test]
fn a_summary_toggles_with_enter_and_space() {
    let mut page =
        page(r#"<details id="more"><summary id="heading">Code</summary>Example</details>"#);
    let more = id(&page, "more");
    press(&mut page, NamedKey::Tab, Modifiers::empty());
    focused(&page, "heading");
    press(&mut page, NamedKey::Enter, Modifiers::empty());
    assert!(dom::attribute(&page.html, more, "open").is_some());
    press_key(&mut page, Key::Character(" ".into()), Modifiers::empty());
    assert!(dom::attribute(&page.html, more, "open").is_none());
    focused(&page, "heading");
}

#[test]
fn nested_scope_restores_its_parent_and_rejects_outside_focus() {
    let mut page = page(
        r#"<button id="open"></button><section id="outer" data-focus-scope="trap" hidden>
        <button id="a"></button><button id="b"></button><section id="inner" data-focus-scope="trap" hidden>
        <button id="manual" tabindex="-1" data-initial-focus></button><button id="ok"></button>
        </section></section>"#,
    );
    let open = id(&page, "open");
    let b = id(&page, "b");
    page.html.set_focus_to(open);
    show(&mut page, "outer", true);
    focused(&page, "a");
    page.html.set_focus_to(b);
    show(&mut page, "inner", true);
    focused(&page, "manual");
    page.update_dom(|dom| assert!(dom.focus(open.as_u64()).is_err()));
    assert!(!page.html.set_focus_to(b));
    press(&mut page, NamedKey::Tab, Modifiers::CONTROL);
    focused(&page, "manual");
    press(&mut page, NamedKey::Tab, Modifiers::empty());
    focused(&page, "ok");
    show(&mut page, "inner", false);
    focused(&page, "b");
    show(&mut page, "outer", false);
    focused(&page, "open");
}

#[test]
fn temporarily_disabled_opener_can_be_restored() {
    let mut page = page(
        r#"<button id="open"></button><section id="panel" data-focus-scope="trap" hidden>
        <div data-focus-scope="trap" style="visibility:hidden">
        <button id="visible" style="visibility:visible" data-initial-focus></button>
        </div><button id="next"></button></section>"#,
    );
    let open = id(&page, "open").as_u64();
    let panel = id(&page, "panel").as_u64();
    page.update_dom(|dom| dom.focus(open).unwrap());
    page.update_dom(|dom| {
        dom.set_attribute(open, "disabled", Some("")).unwrap();
        dom.set_attribute(panel, "hidden", None).unwrap();
    });
    settle(&mut page);
    focused(&page, "visible");
    press(&mut page, NamedKey::Tab, Modifiers::SHIFT);
    focused(&page, "next");
    page.update_dom(|dom| {
        dom.set_attribute(open, "disabled", None).unwrap();
        dom.set_attribute(panel, "hidden", Some("")).unwrap();
    });
    settle(&mut page);
    focused(&page, "open");
}

#[test]
fn scope_recovers_after_removal_but_respects_an_explicit_clear() {
    let mut page = page(
        r#"<section id="panel" data-focus-scope="trap">
        <list-item aria-disabled="true"><button id="disabled"></button></list-item>
        <button id="a" hidden></button><button id="b" hidden></button></section>"#,
    );
    focused(&page, "panel");
    let blocked = id(&page, "disabled");
    page.update_dom(|dom| assert!(dom.focus(blocked.as_u64()).is_err()));
    show(&mut page, "a", true);
    show(&mut page, "b", true);
    focused(&page, "a");
    page.update_dom(|dom| dom.focus(0).unwrap());
    settle(&mut page);
    assert_eq!(page.html.focused_node(), None);
    press(&mut page, NamedKey::Tab, Modifiers::SHIFT);
    focused(&page, "b");
    let b = id(&page, "b");
    page.update_dom(|dom| dom.remove(b.as_u64()).unwrap());
    settle(&mut page);
    focused(&page, "a");
}

#[test]
fn focus_dependent_visibility_cannot_cycle_between_invalid_targets() {
    let panel = page(
        r#"<style>button:focus {visibility:hidden}</style>
        <section id="panel" data-focus-scope="trap"><button>A</button><button>B</button></section>"#,
    );
    focused(&panel, "panel");
    let mut empty = page(
        r#"<style>section:focus {visibility:hidden}</style>
        <section data-focus-scope="trap"></section>"#,
    );
    settle(&mut empty);
    assert_eq!(empty.html.focused_node(), None);
}

#[test]
fn consecutive_removals_recover_to_the_next_live_button() {
    let mut page = page(
        r#"<section data-focus-scope="trap">
        <button id="a"></button><button id="b"></button><button id="c"></button></section>"#,
    );
    for name in ["a", "b"] {
        focused(&page, name);
        let current = id(&page, name);
        page.update_dom(|dom| dom.remove(current.as_u64()).unwrap());
        page.html.resolve(0.0);
        page.poll(None);
    }
    settle(&mut page);
    focused(&page, "c");
}

#[test]
fn first_focus_waits_for_control_initialization_even_before_the_first_poll() {
    let markup = r#"<section data-focus-scope="trap">
        <list-box id="first"></list-box><button id="second"></button></section>"#;
    let mut page = Page::new(
        1,
        markup,
        "memory:/focus.html",
        Arc::new(Loader::default()),
        Rc::new(UnboundHost),
        None,
    );
    page.html.resolve(0.0);
    page.update_dom(|_| {});
    settle(&mut page);
    focused(&page, "first");
}

#[test]
fn tab_closes_the_popup_before_moving_once() {
    let mut page = page(
        r#"<section data-focus-scope="trap">
        <button id="first"></button><combo-box id="combo" data-initial-focus>
        <list-box><list-item>One</list-item></list-box></combo-box>
        <button id="last"></button></section><button></button>"#,
    );
    let combo = id(&page, "combo");
    press(&mut page, NamedKey::F4, Modifiers::empty());
    assert!(dom::attribute(&page.html, combo, "open").is_some());
    press(&mut page, NamedKey::Tab, Modifiers::empty());
    assert!(dom::attribute(&page.html, combo, "open").is_none());
    focused(&page, "last");
    press(&mut page, NamedKey::Tab, Modifiers::SHIFT);
    press(&mut page, NamedKey::F4, Modifiers::empty());
    press(&mut page, NamedKey::Escape, Modifiers::empty());
    assert!(dom::attribute(&page.html, combo, "open").is_none());
    focused(&page, "combo");
}
