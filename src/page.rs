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
use keyboard_types::{Key, Modifiers};

use crate::binding::{BindingSet, EventKind, ModelHost, Problem, Value};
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

struct Capture<'events> {
    events: &'events mut Vec<(NodeId, EventKind, Option<String>)>,
}

impl EventHandler for Capture<'_> {
    fn handle_event(
        &mut self,
        _chain: &[NodeId],
        event: &mut DomEvent,
        _document: &mut dyn Document,
        _state: &mut EventState,
    ) {
        let (kind, text) = match &event.data {
            DomEventData::Click(_) => (EventKind::Click, None),
            DomEventData::Input(data) => (EventKind::Input, Some(data.value.clone())),
            DomEventData::Focus(_) => (EventKind::Focus, None),
            DomEventData::Blur(_) => (EventKind::Blur, None),
            _ => return,
        };
        self.events.push((event.target, kind, text));
    }
}

/// An HTML document bound to an application model.
pub struct Page {
    html: HtmlDocument,
    resources: Arc<Resources>,
    host: Rc<dyn ModelHost>,
    bindings: Option<BindingSet>,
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
        let mut events = Vec::new();
        EventDriver::new(
            &mut self.html,
            Capture {
                events: &mut events,
            },
        )
        .handle_ui_event(event);
        for (target, kind, text) in events {
            if let Some(bindings) = self.bindings.as_mut() {
                bindings.handle_event(&self.html, target, kind, text.as_deref());
            }
            if kind == EventKind::Click {
                self.window_action(target);
            }
        }
    }

    fn poll(&mut self, _context: Option<std::task::Context<'_>>) -> bool {
        let mut changed = false;
        if let Some(bindings) = self.bindings.as_mut() {
            changed |= bindings.has_pending_changes();
            bindings.refresh(&mut self.html);
            if bindings.measure(&self.html) {
                bindings.apply_measurements(&mut self.html);
                changed = true;
            }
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
