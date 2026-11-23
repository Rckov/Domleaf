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

use crate::binding::{BindingSet, EventKind, ModelHost, Problem, Value};
use crate::controls::{self, Controls};
use crate::dom;
use crate::{DomAccess, Event};

const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f32 = 2.0;

struct Dispatch<'a> {
    bindings: &'a mut Option<BindingSet>,
    controls: &'a mut Controls,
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
            DomEventData::Click(_) | DomEventData::DoubleClick(_)
            | DomEventData::PointerDown(_) | DomEventData::PointerUp(_)
            | DomEventData::MouseDown(_) | DomEventData::MouseUp(_)
            | DomEventData::TouchStart(_) | DomEventData::TouchEnd(_)
                if controls::blocks(document, event.target) =>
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
    }

    fn before_default(&mut self, event: &mut DomEvent, document: &mut dyn Document) -> bool {
        let document = html_document(document);
        match &event.data {
            DomEventData::PointerDown(pointer) => {
                let (x, y) = (pointer.coords.client_x, pointer.coords.client_y);
                if pointer.button == MouseEventButton::Main
                    && dom::closest_attribute(document, event.target, "data-window-action").is_none()
                    && dom::closest_attribute(document, event.target, "data-window-drag").is_some()
                {
                    let repeated = self.drag_press.take().is_some_and(|(time, last_x, last_y)| {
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
                document, pointer.coords.client_x, pointer.coords.client_y,
            ),
            DomEventData::Wheel(wheel) => self.controls.wheel(
                document, wheel.coords.client_x, wheel.coords.client_y,
            ),
            DomEventData::KeyDown(key) => {
                if self.controls.key(document, self.bindings.as_mut(), &key.key, key.modifiers) {
                    return true;
                }
                if key.key == Key::Named(NamedKey::Tab)
                    && controls::redirect_tab_focus(document, key.modifiers.contains(Modifiers::SHIFT))
                {
                    return true;
                }
            }
            DomEventData::Click(_) => return controls::tab_click_target(document, event.target).is_some(),
            _ => {}
        }
        false
    }

    fn after_default(&mut self, event: &mut DomEvent, document: &mut dyn Document) {
        let document = html_document(document);
        match &event.data {
            DomEventData::Click(_) => {
                self.controls.click(document, self.bindings.as_mut(), event.target);
                let shell = &document.shell_provider;
                match dom::closest_attribute(document, event.target, "data-window-action") {
                    Some("minimize") => shell.set_window_minimized(true),
                    Some("maximize") => shell.set_window_maximized(!shell.is_window_maximized()),
                    Some("close") => shell.request_window_close(),
                    _ => {}
                }
            }
            DomEventData::DoubleClick(_) => self.controls.double_click(document, self.bindings.as_mut(), event.target),
            DomEventData::ContextMenu(pointer) => self.controls.context_menu(
                document, self.bindings.as_mut(), event.target,
                pointer.coords.client_x, pointer.coords.client_y,
            ),
            _ => {}
        }
        finish_event(document, self.bindings.as_mut(), self.controls);
    }
}

fn finish_event(
    document: &mut HtmlDocument,
    bindings: Option<&mut BindingSet>,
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
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String>;
}

struct Resources {
    loader: Arc<dyn ResourceLoader>,
    failures: Mutex<Vec<String>>,
    deferred: Mutex<Option<Vec<(Request, Box<dyn NetHandler>)>>>,
}

impl Resources {
    fn begin_callbacks(&self) {
        *self.deferred.lock().unwrap_or_else(PoisonError::into_inner) = Some(Vec::new());
    }

    fn finish_callbacks(&self) {
        let requests = self.deferred.lock().unwrap_or_else(PoisonError::into_inner).take();
        for (request, handler) in requests.into_iter().flatten() {
            self.fetch(0, request, handler);
        }
    }

    fn read(&self, uri: &str) -> Result<Vec<u8>, String> {
        match self.loader.load(uri) {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err(format!("resource '{uri}' was not found")),
            Err(reason) => Err(format!("resource '{uri}' failed to load: {reason}")),
        }
    }

    fn take_failures(&self) -> Vec<String> {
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
            Err(failure) => {
                self.failures
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(failure.clone());
                handler.error(uri, failure);
            }
        }
    }
}

/// An HTML document bound to an application model.
pub struct Page {
    html: HtmlDocument,
    resources: Arc<Resources>,
    host: Rc<dyn ModelHost>,
    bindings: Option<BindingSet>,
    controls: Controls,
    drag_press: Option<(Instant, f32, f32)>,
}

impl Page {
    /// Parses `html` with references resolved against `uri` and binds it to `root`; without a
    /// root the page stays unbound. Problems found while binding are reported on the next poll.
    pub fn new(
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
            for link in BindingSet::component_links(&document, &mut problems) {
                let source = resources.read(&link).and_then(|bytes| {
                    String::from_utf8(bytes).map_err(|_| "the component file is not UTF-8".into())
                });
                match source {
                    Ok(html) => components.push((link, html)),
                    Err(message) => problems.push(Problem {
                        source: "component file".to_owned(),
                        markup: link,
                        message,
                    }),
                }
            }
            let mut bindings = BindingSet::bind(&mut document, Rc::clone(&host), root, &components);
            bindings.problems.splice(0..0, problems);
            bindings.refresh(&mut document);
            bindings
        });
        Self {
            html: document,
            resources,
            host,
            bindings,
            controls: Controls::new(),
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
    /// If the callback panics, changes already made are finalized before unwinding continues.
    pub fn update_dom(&mut self, callback: impl FnOnce(&mut DomAccess<'_>)) {
        self.resources.begin_callbacks();
        let mut access = DomAccess::new(&mut self.html);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(&mut access)));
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
        finish_event(&mut self.html, self.bindings.as_mut(), &mut self.controls)
    }

    fn report(&mut self) {
        for failure in self.resources.take_failures() {
            self.host.report(&failure);
        }
        if let Some(bindings) = self.bindings.as_mut() {
            for problem in std::mem::take(&mut bindings.problems) {
                self.host.report(&format!(
                    "{} `{}`: {}",
                    problem.source, problem.markup, problem.message
                ));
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
        if let UiEvent::KeyDown(key) | UiEvent::KeyUp(key) = &mut event {
            latin_shortcut(key);
        }
        EventDriver::new(
            &mut self.html,
            Dispatch {
                bindings: &mut self.bindings,
                controls: &mut self.controls,
                drag_press: &mut self.drag_press,
            },
        ).handle_ui_event(event);
        self.finish_dom_update();
        self.resources.finish_callbacks();
    }
    fn poll(&mut self, _context: Option<std::task::Context<'_>>) -> bool {
        let mut changed = false;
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

    impl ModelHost for UnboundHost {
        fn get_property(&self, _: u64, _: &str) -> Result<Value, String> { unreachable!() }
        fn set_property(&self, _: u64, _: &str, _: &Value) -> Result<(), String> { unreachable!() }
        fn can_execute(&self, _: u64, _: &Value) -> Result<bool, String> { unreachable!() }
        fn execute(&self, _: u64, _: &Value) -> Result<(), String> { unreachable!() }
        fn convert(&self, _: &str, _: &Value) -> Result<Value, String> { unreachable!() }
        fn list_length(&self, _: u64) -> Result<Option<usize>, String> { unreachable!() }
        fn list_item(&self, _: u64, _: usize) -> Result<Value, String> { unreachable!() }
        fn display(&self, _: u64) -> Result<String, String> { unreachable!() }
        fn equals(&self, _: u64, _: u64) -> Result<bool, String> { unreachable!() }
        fn create_component(&self, _: &str, _: &[(String, String)]) -> Result<Option<Value>, String> { unreachable!() }
        fn retain(&self, _: u64) { unreachable!() }
        fn release(&self, _: u64) { unreachable!() }
        fn report(&self, _: &str) {}
    }

    #[test]
    fn dom_callback_panic_preserves_pending_resource_requests() {
        let loader = Arc::new(Loader::default());
        let mut page = Page::new(
            "<img>", "https://example.test/", loader.clone(), Rc::new(UnboundHost), None,
        );
        let result = catch_unwind(AssertUnwindSafe(|| {
            page.update_dom(|dom| {
                let image = dom.query(0, "img", true).unwrap()[0];
                dom.set_attribute(image, "src", Some("picture.png")).unwrap();
                panic!("application callback");
            });
        }));
        assert_eq!(result.unwrap_err().downcast_ref::<&str>(), Some(&"application callback"));
        page.update_dom(|dom| {
            let image = dom.query(0, "img", true).unwrap()[0];
            dom.set_attribute(image, "src", Some("next.png")).unwrap();
        });
        assert_eq!(*loader.0.lock().unwrap(), [
            "https://example.test/picture.png",
            "https://example.test/next.png",
        ]);
    }
}
