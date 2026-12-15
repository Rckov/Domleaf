use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use blitz_dom::{
    DocGuard, DocGuardMut, Document, DocumentConfig, EventDriver, EventHandler, NodeId,
};
use blitz_html::{HtmlDocument, HtmlProvider};
use blitz_traits::events::{
    BlitzKeyEvent, DomEvent, DomEventData, EventState, MouseEventButton, UiEvent,
};
use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use keyboard_types::{Key, Modifiers, NamedKey};

use crate::binding::{BindingRuntime, EventKind, ModelHost, Problem, Value};
use crate::controls::{self, Controls};
use crate::dom;
use crate::{DomAccess, Event};

mod focus;

const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f32 = 2.0;

struct Dispatch<'a> {
    bindings: &'a mut Option<BindingRuntime>,
    controls: &'a mut Controls,
    focus: &'a mut focus::FocusScopes,
    drag_press: &'a mut Option<(Instant, f32, f32)>,
}

impl EventHandler for Dispatch<'_> {
    fn handle_event(
        &mut self,
        _chain: &[NodeId],
        event: &mut DomEvent,
        document: &mut dyn Document,
        state: &mut EventState,
    ) {
        let document = html_document(document);
        match &event.data {
            DomEventData::Click(_)
            | DomEventData::DoubleClick(_)
            | DomEventData::PointerDown(_)
            | DomEventData::PointerUp(_)
            | DomEventData::MouseDown(_)
            | DomEventData::MouseUp(_)
            | DomEventData::TouchStart(_)
            | DomEventData::TouchEnd(_)
                if controls::blocks(document, event.target)
                    || self.controls.stale_popup_target(document, event.target) =>
            {
                state.prevent_default();
                return;
            }
            DomEventData::KeyDown(key) | DomEventData::KeyUp(key)
                if controls::blocks(document, event.target) =>
            {
                if key.key != Key::Named(NamedKey::Tab) {
                    state.prevent_default();
                }
                return;
            }
            _ => {}
        }
        let popup_open =
            document.focus_boundary().is_some() && self.controls.popup_sources().next().is_some();
        if let Some(bindings) = self.bindings.as_mut() {
            let mut snapshot = Event::from_dom(event);
            snapshot.default_prevented = state.is_cancelled();
            let bubbles = event.bubbles && event.data.kind() != EventKind::Input;
            bindings.dispatch_event(document, event.data.kind(), &mut snapshot, bubbles);
            if snapshot.current_target != 0 {
                self.controls.invalidate();
            }
            if snapshot.cancelable && snapshot.default_prevented {
                state.prevent_default();
            }
        }
        finish_event(document, self.bindings.as_mut(), self.controls);
        if popup_open {
            // Close before a queued click, and never let the menu's activation
            // key fall through to the focused button if its source disappeared.
            let closed = self
                .focus
                .check_popup(document, self.controls, self.bindings.as_ref())
                || self.controls.popup_sources().next().is_none();
            if closed
                && matches!(&event.data, DomEventData::KeyDown(key) if key.key != Key::Named(NamedKey::Tab))
            {
                state.prevent_default();
            }
        }
    }

    fn before_default(&mut self, event: &mut DomEvent, document: &mut dyn Document) -> bool {
        let document = html_document(document);
        match &event.data {
            DomEventData::PointerDown(pointer) => {
                let (x, y) = (pointer.coords.client_x, pointer.coords.client_y);
                if pointer.button == MouseEventButton::Main
                    && dom::closest_attribute(document, event.target, "data-window-action")
                        .is_none()
                    && dom::closest_attribute(document, event.target, "data-window-drag").is_some()
                {
                    let repeated = self
                        .drag_press
                        .take()
                        .is_some_and(|(time, last_x, last_y)| {
                            time.elapsed() < DOUBLE_CLICK_TIME
                                && (last_x - x).abs() <= DOUBLE_CLICK_DISTANCE
                                && (last_y - y).abs() <= DOUBLE_CLICK_DISTANCE
                        });
                    let shell = &document.shell_provider;
                    if repeated {
                        shell.set_window_maximized(!shell.is_window_maximized());
                    } else {
                        *self.drag_press = Some((Instant::now(), x, y));
                        shell.drag_window();
                    }
                    return true;
                }
                self.controls.pointer_down(document, x, y);
            }
            DomEventData::PointerMove(pointer) => self.controls.pointer_move(
                document,
                pointer.coords.client_x,
                pointer.coords.client_y,
            ),
            DomEventData::Wheel(wheel) => {
                self.controls
                    .wheel(document, wheel.coords.client_x, wheel.coords.client_y)
            }
            DomEventData::KeyDown(key) => {
                let scoped_tab =
                    document.focus_boundary().is_some() && key.key == Key::Named(NamedKey::Tab);
                if scoped_tab
                    && (key.is_composing
                        || key
                            .modifiers
                            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META))
                {
                    return true;
                }
                let origin = scoped_tab.then(|| self.controls.tab_origin(document));
                if self
                    .controls
                    .key(document, self.bindings.as_mut(), &key.key, key.modifiers)
                {
                    return true;
                }
                if let Some(from) = origin {
                    focus::advance(document, from, key.modifiers.contains(Modifiers::SHIFT));
                    return true;
                }
            }
            DomEventData::Click(_) => {
                return controls::tab_click_target(document, event.target).is_some();
            }
            _ => {}
        }
        false
    }

    fn after_default(&mut self, event: &mut DomEvent, document: &mut dyn Document) {
        let document = html_document(document);
        match &event.data {
            DomEventData::Click(_) => {
                self.controls
                    .click(document, self.bindings.as_mut(), event.target);
                let shell = &document.shell_provider;
                match dom::closest_attribute(document, event.target, "data-window-action") {
                    Some("minimize") => shell.set_window_minimized(true),
                    Some("maximize") => shell.set_window_maximized(!shell.is_window_maximized()),
                    Some("close") => shell.request_window_close(),
                    _ => {}
                }
            }
            DomEventData::DoubleClick(_) => {
                self.controls
                    .double_click(document, self.bindings.as_mut(), event.target)
            }
            DomEventData::ContextMenu(pointer) => self.controls.context_menu(
                document,
                self.bindings.as_mut(),
                event.target,
                pointer.coords.client_x,
                pointer.coords.client_y,
            ),
            _ => {}
        }
        finish_event(document, self.bindings.as_mut(), self.controls);
    }
}

fn finish_event(
    document: &mut HtmlDocument,
    bindings: Option<&mut BindingRuntime>,
    controls: &mut Controls,
) -> bool {
    let handled = bindings.is_some_and(|bindings| bindings.flush_focus(document));
    if handled {
        controls.invalidate();
    }
    controls.prune_missing(document);
    handled
}

fn html_document(document: &mut dyn Document) -> &mut HtmlDocument {
    (document as &mut dyn std::any::Any)
        .downcast_mut::<HtmlDocument>()
        .expect("a page drives its HTML document")
}

/// Supplies the files a page refers to; the page calls it only on its own thread.
pub trait ResourceLoader: Send + Sync + 'static {
    /// Returns the bytes of an absolute URI, or `None` when the application has no such file.
    ///
    /// # Errors
    /// Return an error if reading a resource fails. An absent resource yields `Ok(None)`.
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String>;
}

type DeferredRequests = Vec<(Request, Box<dyn NetHandler>)>;

struct Resources {
    loader: Arc<dyn ResourceLoader>,
    failures: Mutex<Vec<crate::Diagnostic>>,
    deferred: Mutex<Option<DeferredRequests>>,
}

impl Resources {
    fn begin_callbacks(&self) {
        *self.deferred.lock().unwrap_or_else(PoisonError::into_inner) = Some(Vec::new());
    }

    fn finish_callbacks(&self) {
        let requests = self
            .deferred
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        for (request, handler) in requests.into_iter().flatten() {
            self.fetch(0, request, handler);
        }
    }

    fn read(&self, uri: &str) -> Result<Vec<u8>, (crate::DiagnosticCode, String)> {
        match self.loader.load(uri) {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err((
                crate::DiagnosticCode::ResourceMissing,
                format!("Resource not found: {uri}"),
            )),
            Err(reason) => Err((crate::DiagnosticCode::ResourceFailed, reason)),
        }
    }

    fn take_failures(&self) -> Vec<crate::Diagnostic> {
        std::mem::take(&mut *self.failures.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl NetProvider for Resources {
    fn fetch(&self, _document: usize, request: Request, handler: Box<dyn NetHandler>) {
        let mut deferred = self.deferred.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(requests) = deferred.as_mut() {
            requests.push((request, handler));
            return;
        }
        drop(deferred);
        let uri = request.url.to_string();
        match self.read(&uri) {
            Ok(bytes) => handler.bytes(uri, Bytes::from(bytes)),
            Err((code, message)) => {
                let mut failure = crate::Diagnostic::new(code, message);
                failure.resource = Some(uri.clone());
                self.failures
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(failure.clone());
                handler.error(uri, failure.message);
            }
        }
    }
}

/// An HTML document bound to an application model.
pub struct Page {
    window_id: u64,
    uri: String,
    html: HtmlDocument,
    resources: Arc<Resources>,
    host: Rc<dyn ModelHost>,
    bindings: Option<BindingRuntime>,
    controls: Controls,
    focus: focus::FocusScopes,
    drag_press: Option<(Instant, f32, f32)>,
}

impl Page {
    /// Parses `html` with references resolved against `uri` and binds it to `root`; without a
    /// root the page stays unbound. Problems found while binding are reported on the next poll.
    pub fn new(
        window_id: u64,
        html: &str,
        uri: &str,
        loader: Arc<dyn ResourceLoader>,
        host: Rc<dyn ModelHost>,
        root: Option<Value>,
    ) -> Self {
        let resources = Arc::new(Resources {
            loader,
            failures: Mutex::default(),
            deferred: Mutex::new(None),
        });
        let mut document = HtmlDocument::from_html(
            html,
            DocumentConfig {
                base_url: Some(uri.to_owned()),
                net_provider: Some(Arc::clone(&resources) as Arc<dyn NetProvider>),
                html_parser_provider: Some(Arc::new(HtmlProvider)),
                ..DocumentConfig::default()
            },
        );
        controls::install(&mut document);
        if root.is_none() && document.take_radio_groups_dirty() {
            document.reconcile_radio_groups(|_| None);
        }
        let bindings = root.map(|root| {
            document.defer_focus_events();
            let mut components = Vec::new();
            let mut problems = Vec::new();
            for link in BindingRuntime::component_links(&document, &mut problems) {
                let source = resources.read(&link).and_then(|bytes| {
                    String::from_utf8(bytes).map_err(|_| {
                        (
                            crate::DiagnosticCode::InvalidMarkup,
                            "The component file is not UTF-8.".to_owned(),
                        )
                    })
                });
                match source {
                    Ok(html) => components.push((link, html)),
                    Err((code, message)) => problems.push(Problem {
                        code,
                        component: None,
                        source: "component file".to_owned(),
                        markup: link,
                        message,
                    }),
                }
            }
            let mut bindings =
                BindingRuntime::bind(&mut document, Rc::clone(&host), root, &components, problems);
            bindings.refresh(&mut document);
            bindings
        });
        Self {
            window_id,
            uri: uri.to_owned(),
            html: document,
            resources,
            host,
            bindings,
            controls: Controls::new(),
            focus: focus::FocusScopes::default(),
            drag_press: None,
        }
    }

    /// Marks the bindings that read `property` of `object`, or any of its properties and items
    /// when `property` is `None`; they are evaluated again on the next poll.
    pub fn model_changed(&mut self, object: u64, property: Option<&str>) {
        if let Some(bindings) = self.bindings.as_mut() {
            bindings.invalidate(object, property);
        }
    }

    /// Runs a DOM transaction on the page's thread. Element access is valid only in the callback.
    ///
    /// # Panics
    /// A panic from the callback propagates after pending DOM changes are finalized.
    pub fn update_dom(&mut self, callback: impl FnOnce(&mut DomAccess<'_>)) {
        self.resources.begin_callbacks();
        self.sync_focus();
        let mut access = DomAccess::new(&mut self.html);
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(&mut access)));
        let removed = access.has_removed_nodes();
        drop(access);
        self.controls.invalidate();
        if removed && let Some(bindings) = self.bindings.as_mut() {
            bindings.prune_missing(&mut self.html);
        }
        self.finish_dom_update();
        self.resources.finish_callbacks();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn finish_dom_update(&mut self) -> bool {
        if let Some(bindings) = self.bindings.as_mut() {
            bindings.reconcile_radios(&mut self.html);
        } else if self.html.take_radio_groups_dirty() {
            self.html.reconcile_radio_groups(|_| None);
        }
        let changed = finish_event(&mut self.html, self.bindings.as_mut(), &mut self.controls);
        self.focus.remember(&self.html, self.bindings.as_ref());
        changed
    }

    fn sync_focus(&mut self) -> bool {
        self.focus
            .sync(&mut self.html, &mut self.controls, self.bindings.as_mut())
    }

    fn report(&mut self) {
        for mut failure in self.resources.take_failures() {
            failure.window = Some(self.window_id);
            self.host.report(&failure);
        }
        if let Some(bindings) = self.bindings.as_mut() {
            for problem in std::mem::take(&mut bindings.problems) {
                let mut diagnostic = crate::Diagnostic::new(
                    problem.code,
                    format!("{}: {}", problem.source, problem.message),
                );
                diagnostic.window = Some(self.window_id);
                diagnostic.resource = Some(self.uri.clone());
                diagnostic.component = problem.component;
                diagnostic.expression = Some(problem.markup);
                self.host.report(&diagnostic);
            }
        }
    }
}

impl Document for Page {
    fn inner(&self) -> DocGuard<'_> {
        self.html.inner()
    }

    fn inner_mut(&mut self) -> DocGuardMut<'_> {
        self.html.inner_mut()
    }

    fn handle_ui_event(&mut self, mut event: UiEvent) {
        self.resources.begin_callbacks();
        let previous_focus = self.html.focused_node();
        self.sync_focus();
        if matches!(event, UiEvent::Paste(_) | UiEvent::Ime(_))
            && self.html.focused_node() != previous_focus
        {
            self.finish_dom_update();
            self.resources.finish_callbacks();
            return;
        }
        if let UiEvent::KeyDown(key) | UiEvent::KeyUp(key) = &mut event {
            latin_shortcut(key);
        }
        EventDriver::new(
            &mut self.html,
            Dispatch {
                bindings: &mut self.bindings,
                controls: &mut self.controls,
                focus: &mut self.focus,
                drag_press: &mut self.drag_press,
            },
        )
        .handle_ui_event(event);
        self.focus
            .check_popup(&mut self.html, &mut self.controls, self.bindings.as_ref());
        self.finish_dom_update();
        self.resources.finish_callbacks();
    }
    fn poll(&mut self, _context: Option<std::task::Context<'_>>) -> bool {
        let mut changed = false;
        self.focus.remember(&self.html, self.bindings.as_ref());
        if let Some(bindings) = self.bindings.as_mut() {
            changed |= bindings.has_pending_changes();
            bindings.refresh(&mut self.html);
        }
        changed |= self.controls.sync(&mut self.html, self.bindings.as_mut());
        if let Some(bindings) = self.bindings.as_mut()
            && bindings.measure(&self.html)
        {
            bindings.apply_measurements(&mut self.html);
            changed = true;
        }
        changed |= self.controls.position(&mut self.html);
        changed |= self.sync_focus();
        if self.html.has_pending_focus_events() {
            self.resources.begin_callbacks();
            changed |= self.finish_dom_update();
            self.resources.finish_callbacks();
        }
        self.report();
        changed
    }
}

fn latin_shortcut(event: &mut BlitzKeyEvent) {
    if !event
        .modifiers
        .intersects(Modifiers::CONTROL | Modifiers::META)
    {
        return;
    }
    let Key::Character(text) = &event.key else {
        return;
    };
    if text.is_ascii() {
        return;
    }
    let code = event.code.to_string();
    if let Some(letter) = code.strip_prefix("Key") {
        event.key = Key::Character(letter.to_ascii_lowercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[derive(Default)]
    struct Loader(Mutex<Vec<String>>);

    impl ResourceLoader for Loader {
        fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
            self.0.lock().unwrap().push(uri.to_owned());
            Ok(None)
        }
    }

    struct UnboundHost;

    mod focus;
    mod links;
    mod virtual_list;

    impl ModelHost for UnboundHost {
        fn get_property(&self, _: u64, _: &str) -> Result<Value, String> {
            unreachable!()
        }
        fn set_property(&self, _: u64, _: &str, _: &Value) -> Result<(), String> {
            unreachable!()
        }
        fn can_execute(&self, _: u64, _: &Value) -> Result<bool, String> {
            unreachable!()
        }
        fn execute(&self, _: u64, _: &Value) -> Result<(), String> {
            unreachable!()
        }
        fn convert(&self, _: &str, _: &Value) -> Result<Value, String> {
            unreachable!()
        }
        fn list_length(&self, _: u64) -> Result<Option<usize>, String> {
            unreachable!()
        }
        fn list_item(&self, _: u64, _: usize) -> Result<Value, String> {
            unreachable!()
        }
        fn display(&self, _: u64) -> Result<String, String> {
            unreachable!()
        }
        fn equals(&self, _: u64, _: u64) -> Result<bool, String> {
            unreachable!()
        }
        fn create_component(
            &self,
            _: &str,
            _: &[(String, String)],
        ) -> Result<Option<Value>, String> {
            unreachable!()
        }
        fn retain(&self, _: u64) {
            unreachable!()
        }
        fn release(&self, _: u64) {
            unreachable!()
        }
        fn report(&self, _: &crate::Diagnostic) {}
    }

    #[test]
    fn focus_navigation_observes_computed_visibility_and_document_order() {
        let markup = r#"<html><head><style>.gone { display:none } .invisible { visibility:hidden }</style></head><body>
            <button id="a">A</button><section hidden><button>hidden ancestor</button></section>
            <section class="gone"><button>display</button></section><button class="invisible">visibility</button>
            <button disabled>disabled</button><input type="hidden"><div role="tabpanel" aria-hidden="true"><button>panel</button></div>
            <button id="manual" tabindex="-1">Manual</button><button id="b">B</button></body></html>"#;
        let mut page = Page::new(
            1,
            markup,
            "memory:/focus.html",
            Arc::new(Loader::default()),
            Rc::new(UnboundHost),
            None,
        );
        page.html.resolve(0.0);
        let mut ids = [0; 3];
        page.update_dom(|dom| {
            for (id, selector) in ids.iter_mut().zip(["#a", "#manual", "#b"]) {
                *id = dom.query(0, selector, true).unwrap()[0];
            }
            for sel in [
                "section[hidden] button",
                ".gone button",
                ".invisible",
                "[disabled]",
                "[type=hidden]",
                "[role=tabpanel] button",
            ] {
                let node = dom.query(0, sel, true).unwrap()[0];
                assert!(dom.focus(node).is_err(), "{sel}");
            }
        });
        let [a, manual, b] = ids.map(blitz_dom::NodeId::from_u64);
        assert_eq!(page.html.focus_next_node(), Some(a));
        assert_eq!(page.html.focus_next_node(), Some(b));
        assert_eq!(page.html.focus_prev_node(), Some(a));
        assert!(page.html.set_focus_to(manual));
        assert_eq!(page.html.focus_next_node(), Some(b));
        page.update_dom(|dom| dom.set_attribute(b.as_u64(), "hidden", Some("")).unwrap());
        page.html.resolve(0.0);
        assert_ne!(page.html.get_focussed_node_id(), Some(b));
        assert_eq!(page.html.focus_prev_node(), Some(a));
        page.update_dom(|dom| dom.remove(a.as_u64()).unwrap());
        assert_ne!(page.html.get_focussed_node_id(), Some(a));
    }

    #[test]
    fn replacing_children_preserves_focus_navigation() {
        let markup = "<button id='before'></button><div id='group'><button id='a'></button><p><button id='b'></button></p><button id='c'></button></div><button id='after'></button>";
        for target in ["#a", "#b", "#c", "#before"] {
            for replacement in ["new", ""] {
                for resume in [false, true] {
                    let mut page = Page::new(
                        1,
                        markup,
                        "memory:/focus.html",
                        Arc::new(Loader::default()),
                        Rc::new(UnboundHost),
                        None,
                    );
                    page.html.resolve(0.0);
                    let (mut before, mut after) = (0, 0);
                    page.update_dom(|dom| {
                        let focused = dom.query(0, target, true).unwrap()[0];
                        dom.focus(focused).unwrap();
                        if resume && target != "#before" {
                            dom.remove(focused).unwrap();
                        }
                        let group = dom.query(0, "#group", true).unwrap()[0];
                        dom.set_text(group, replacement).unwrap();
                        assert_eq!(dom.text(group).unwrap(), replacement);
                        assert!(dom.query(0, "#a,#b,#c", false).unwrap().is_empty());
                        before = dom.query(0, "#before", true).unwrap()[0];
                        after = dom.query(0, "#after", true).unwrap()[0];
                    });
                    for removed in ["a", "b", "c"] {
                        assert!(page.html.get_element_by_id(removed).is_none());
                    }
                    let expected = if target == "#before" {
                        blitz_dom::NodeId::from_u64(before)
                    } else {
                        page.html.try_root_element().unwrap().id
                    };
                    assert_eq!(page.html.get_focussed_node_id(), Some(expected));
                    if target != "#before" && replacement.is_empty() {
                        assert_eq!(
                            page.html.focus_prev_node(),
                            Some(blitz_dom::NodeId::from_u64(before))
                        );
                    }
                    assert_eq!(
                        page.html.focus_next_node(),
                        Some(blitz_dom::NodeId::from_u64(after))
                    );
                    assert_eq!(
                        page.html.focus_prev_node(),
                        Some(blitz_dom::NodeId::from_u64(before))
                    );
                }
            }
        }
    }

    #[test]
    fn dom_callback_panic_preserves_pending_resource_requests() {
        let loader = Arc::new(Loader::default());
        let mut page = Page::new(
            1,
            "<img>",
            "https://example.test/",
            loader.clone(),
            Rc::new(UnboundHost),
            None,
        );
        let result = catch_unwind(AssertUnwindSafe(|| {
            page.update_dom(|dom| {
                let image = dom.query(0, "img", true).unwrap()[0];
                dom.set_attribute(image, "src", Some("picture.png"))
                    .unwrap();
                panic!("application callback");
            });
        }));
        assert_eq!(
            result.unwrap_err().downcast_ref::<&str>(),
            Some(&"application callback")
        );
        page.update_dom(|dom| {
            let image = dom.query(0, "img", true).unwrap()[0];
            dom.set_attribute(image, "src", Some("next.png")).unwrap();
        });
        assert_eq!(
            *loader.0.lock().unwrap(),
            [
                "https://example.test/picture.png",
                "https://example.test/next.png",
            ]
        );
    }
}
