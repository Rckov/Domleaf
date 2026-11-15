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

const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f32 = 2.0;

/// Supplies the files a page refers to; the page calls it only on its own thread.
pub trait ResourceLoader: Send + Sync + 'static {
    /// Returns the bytes of an absolute URI, or `None` when the application has no such file.
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String>;
}

struct Resources {
    loader: Arc<dyn ResourceLoader>,
    failures: Mutex<Vec<String>>,
}

impl Resources {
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

enum Captured {
    Binding(NodeId, EventKind, Option<String>),
    FocusChange(Option<NodeId>, Option<NodeId>),
    ContextMenu(NodeId, f32, f32),
    DoubleClick(NodeId),
}

struct Capture<'events> {
    events: &'events mut Vec<Captured>,
}

impl EventHandler for Capture<'_> {
    fn handle_event(
        &mut self,
        _chain: &[NodeId],
        event: &mut DomEvent,
        document: &mut dyn Document,
        state: &mut EventState,
    ) {
        let target = event.target;
        self.events.push(match &event.data {
            DomEventData::Click(_) => {
                if controls::tab_click_target(&document.inner(), target).is_some() {
                    // A tab click moves focus through the control. Blitz would clear it first.
                    state.prevent_default();
                }
                Captured::Binding(target, EventKind::Click, None)
            }
            DomEventData::Input(data) => {
                Captured::Binding(target, EventKind::Input, Some(data.value.clone()))
            }
            DomEventData::Focus(_) => Captured::Binding(target, EventKind::Focus, None),
            DomEventData::Blur(_) => Captured::Binding(target, EventKind::Blur, None),
            DomEventData::ContextMenu(pointer) => {
                Captured::ContextMenu(target, pointer.coords.client_x, pointer.coords.client_y)
            }
            DomEventData::DoubleClick(_) => Captured::DoubleClick(target),
            DomEventData::KeyDown(key) if key.key == Key::Named(NamedKey::Tab) => {
                let mut document = document.inner_mut();
                let before = document.get_focussed_node_id();
                if controls::redirect_tab_focus(
                    &mut document,
                    key.modifiers.contains(Modifiers::SHIFT),
                ) {
                    state.prevent_default();
                    let after = document.get_focussed_node_id();
                    self.events.push(Captured::FocusChange(before, after));
                }
                return;
            }
            _ => return,
        });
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
        let bindings = root.map(|root| {
            let mut components = Vec::new();
            let mut problems = Vec::new();
            for link in BindingSet::component_links(&document) {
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

    fn handle_window_drag(&mut self, event: &UiEvent) -> bool {
        let UiEvent::PointerDown(pointer) = event else {
            return false;
        };
        if pointer.button != MouseEventButton::Main {
            return false;
        }
        let (x, y) = (pointer.coords.client_x, pointer.coords.client_y);
        let Some(hit) = self.html.hit(x, y) else {
            return false;
        };
        if dom::closest_attribute(&self.html, hit.node_id, "data-window-action").is_some()
            || dom::closest_attribute(&self.html, hit.node_id, "data-window-drag").is_none()
        {
            return false;
        }
        let shell = &self.html.shell_provider;
        let repeated = self
            .drag_press
            .take()
            .is_some_and(|(time, last_x, last_y)| {
                time.elapsed() < DOUBLE_CLICK_TIME
                    && (last_x - x).abs() <= DOUBLE_CLICK_DISTANCE
                    && (last_y - y).abs() <= DOUBLE_CLICK_DISTANCE
            });
        if repeated {
            shell.set_window_maximized(!shell.is_window_maximized());
        } else {
            self.drag_press = Some((Instant::now(), x, y));
            shell.drag_window();
        }
        true
    }

    fn window_action(&self, target: NodeId) {
        let shell = &self.html.shell_provider;
        match dom::closest_attribute(&self.html, target, "data-window-action") {
            Some("minimize") => shell.set_window_minimized(true),
            Some("maximize") => shell.set_window_maximized(!shell.is_window_maximized()),
            Some("close") => shell.request_window_close(),
            _ => {}
        }
    }

    fn handle_control_event(&mut self, event: &UiEvent) -> bool {
        match event {
            UiEvent::PointerDown(pointer) => {
                let (x, y) = (pointer.coords.client_x, pointer.coords.client_y);
                self.controls.pointer_down(&mut self.html, x, y);
                false
            }
            UiEvent::PointerMove(pointer) => {
                let (x, y) = (pointer.coords.client_x, pointer.coords.client_y);
                self.controls.pointer_move(&mut self.html, x, y);
                false
            }
            UiEvent::Wheel(wheel) => {
                let (x, y) = (wheel.coords.client_x, wheel.coords.client_y);
                self.controls.wheel(&mut self.html, x, y);
                false
            }
            UiEvent::KeyDown(key) => self.controls.key(
                &mut self.html,
                self.bindings.as_mut(),
                &key.key,
                key.modifiers,
            ),
            _ => false,
        }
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
        if self.handle_window_drag(&event) {
            return;
        }
        if let UiEvent::KeyDown(key) | UiEvent::KeyUp(key) = &mut event {
            latin_shortcut(key);
        }
        if self.handle_control_event(&event) {
            return;
        }
        let mut events = Vec::new();
        EventDriver::new(
            &mut self.html,
            Capture {
                events: &mut events,
            },
        )
        .handle_ui_event(event);
        for event in events {
            match event {
                Captured::Binding(target, kind, text) => {
                    if kind == EventKind::Click && controls::blocks(&self.html, target) {
                        continue;
                    }
                    if let Some(bindings) = self.bindings.as_mut() {
                        bindings.handle_event(&self.html, target, kind, text.as_deref());
                    }
                    if kind == EventKind::Click {
                        self.controls
                            .click(&mut self.html, self.bindings.as_mut(), target);
                        self.window_action(target);
                    }
                }
                Captured::ContextMenu(target, x, y) => {
                    self.controls
                        .context_menu(&mut self.html, self.bindings.as_mut(), target, x, y);
                }
                Captured::FocusChange(before, after) => {
                    if let Some(bindings) = self.bindings.as_mut() {
                        bindings.focus_changed(&self.html, before, after);
                    }
                }
                Captured::DoubleClick(target) => {
                    if controls::blocks(&self.html, target) {
                        continue;
                    }
                    if let Some(bindings) = self.bindings.as_mut() {
                        bindings.handle_event(&self.html, target, EventKind::DoubleClick, None);
                    }
                    self.controls
                        .double_click(&self.html, self.bindings.as_mut(), target);
                }
            }
        }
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
