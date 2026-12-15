use std::collections::{HashMap, VecDeque};
mod closing;
pub(crate) mod message;
use closing::Attempt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use anyrender_vello_hybrid::{VelloHybridRendererOptions, VelloHybridWindowRenderer};
use blitz_shell::{BlitzApplication, BlitzShellEvent, BlitzShellProxy, View, WindowConfig};
use domleaf_core::{ModelHost, Page, ResourceLoader};
use vello_gpu::{AtlasConfig, MemorySettings, RenderSettings};
use winit::application::ApplicationHandler;
use winit::cursor::{Cursor, CursorIcon};

use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ButtonSource, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
#[cfg(not(windows))]
use winit::icon::Icon;
#[cfg(target_os = "macos")]
use winit::platform::macos::ApplicationHandlerExtMacOS;
use winit::window::{ResizeDirection, Window, WindowAttributes, WindowId};

use crate::runtime::operation::{CancellationReason, Work};
use crate::{
    CallError, DOMLEAF_CHROME_CUSTOM, DOMLEAF_CHROME_NATIVE, EngineWindowOptions, NativeModelHost,
    PendingRequests, Request, Shared, read_text,
};

const RESIZE_BORDER: f64 = 6.0;
const IMAGE_ATLAS_SIZE: u16 = 2048;
const IMAGE_ATLASES: usize = 32;

#[derive(Clone)]
pub(crate) struct WindowOptions {
    title: String,
    size: LogicalSize<f64>,
    min_size: LogicalSize<f64>,
    custom_chrome: bool,
    resizable: bool,
    initial_state: u8,
    pub(crate) owner: u64,
    icon_path: String,
}

pub(crate) enum WindowChange {
    Title(String),
    Size(LogicalSize<f64>),
    State(u8),
}

fn client_size(requested: LogicalSize<f64>, minimum: LogicalSize<f64>) -> LogicalSize<f64> {
    LogicalSize::new(
        requested.width.max(minimum.width),
        requested.height.max(minimum.height),
    )
}

fn presentation(window: &dyn Window) -> u32 {
    if window.is_minimized() == Some(true) {
        1
    } else if window.is_maximized() {
        2
    } else {
        0
    }
}

impl WindowOptions {
    pub(crate) fn update(&mut self, change: WindowChange) {
        match change {
            WindowChange::Title(title) => self.title = title,
            WindowChange::Size(size) => self.size = client_size(size, self.min_size),
            WindowChange::State(state) => self.initial_state = state,
        }
    }

    pub(crate) unsafe fn read(options: EngineWindowOptions) -> Result<Self, CallError> {
        if ![
            options.width,
            options.height,
            options.min_width,
            options.min_height,
        ]
        .into_iter()
        .all(f64::is_finite)
            || options.width <= 0.0
            || options.height <= 0.0
            || options.min_width < 0.0
            || options.min_height < 0.0
            || options.min_width > options.width
            || options.min_height > options.height
        {
            return Err(CallError::invalid("Invalid client or minimum client size"));
        }
        if options.chrome != DOMLEAF_CHROME_NATIVE && options.chrome != DOMLEAF_CHROME_CUSTOM {
            return Err(CallError::invalid("unknown window chrome"));
        }
        if options.initial_state > 2 {
            return Err(CallError::invalid("Invalid initial state"));
        }
        Ok(Self {
            title: unsafe { read_text(options.title) }?,
            size: LogicalSize::new(options.width, options.height),
            min_size: LogicalSize::new(options.min_width, options.min_height),
            custom_chrome: options.chrome == DOMLEAF_CHROME_CUSTOM,
            resizable: options.resizable != 0,
            initial_state: options.initial_state,
            owner: options.owner,
            icon_path: unsafe { read_text(options.icon_path) }?,
        })
    }

    fn attributes(&self, owner: Option<&dyn Window>) -> Result<WindowAttributes, String> {
        let icon = if self.icon_path.is_empty() {
            None
        } else {
            #[cfg(windows)]
            let icon = crate::platform::windows::load_icon(&self.icon_path)?;
            #[cfg(not(windows))]
            let icon = {
                let image = image::open(&self.icon_path)
                    .map_err(|error| format!("icon '{}' failed to load: {error}", self.icon_path))?
                    .into_rgba8();
                let (width, height) = image.dimensions();
                Icon::from_rgba(image.into_raw(), width, height)
                    .map_err(|error| error.to_string())?
            };
            Some(icon)
        };
        let attributes = WindowAttributes::default()
            .with_min_surface_size(self.min_size)
            .with_decorations(!self.custom_chrome)
            .with_resizable(self.resizable)
            .with_window_icon(icon.clone());
        #[cfg(windows)]
        let attributes = crate::platform::windows::window_attributes(
            attributes,
            self.custom_chrome,
            icon,
            owner,
        )?;
        Ok(attributes)
    }
}

pub(crate) struct App {
    #[cfg(windows)]
    preferences: Rc<crate::preferences::Preferences>,
    shell: BlitzApplication<VelloHybridWindowRenderer>,
    host: Rc<NativeModelHost>,
    shared: Arc<Shared>,
    windows: HashMap<WindowId, OpenWindow>,
    messages: HashMap<WindowId, message::Message>,
    waiting_dialogs: VecDeque<(u64, u64, message::Dialog)>,
    pickers: HashMap<u64, message::ActivePicker>,
    commit_after_picker: Option<Attempt>,
    ready: bool,
    attempt: Option<Attempt>,
    waiting_close: VecDeque<(u64, Option<u64>)>,
    exit_waiters: Vec<u64>,
    ticket: u64,
}

struct OpenWindow {
    id: u64,
    owner: u64,
    min_size: LogicalSize<f64>,
    restore_size: Option<LogicalSize<f64>>,
    last_state: u32,
    custom_resize: bool,
    edge: Option<ResizeDirection>,
}

impl App {
    pub(crate) fn new(
        #[cfg(windows)] preferences: Rc<crate::preferences::Preferences>,
        host: Rc<NativeModelHost>,
        shared: Arc<Shared>,
        proxy: BlitzShellProxy,
        events: Receiver<BlitzShellEvent>,
    ) -> Self {
        Self {
            #[cfg(windows)]
            preferences,
            shell: BlitzApplication::new(proxy, events),
            host,
            shared,
            windows: HashMap::new(),
            messages: HashMap::new(),
            waiting_dialogs: VecDeque::new(),
            pickers: HashMap::new(),
            commit_after_picker: None,
            ready: false,
            attempt: None,
            waiting_close: VecDeque::new(),
            exit_waiters: Vec::new(),
            ticket: 0,
        }
    }

    fn process(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.ready {
            return;
        }
        self.shared.finish_stream_opens();
        #[cfg(windows)]
        if !self.shared.stopping() {
            self.preferences.deliver();
        }
        #[cfg(windows)]
        self.shared.finish_desktop();
        self.finish_pickers();
        self.resume_commit();
        let mut changed = false;
        let host = Rc::clone(&self.host);
        let release = |root| host.release(root);
        let mut pending = PendingRequests::new(self.shared.take(), &release);
        while !self.shared.stopping() {
            let Some(request) = pending.next() else { break };
            match request {
                Request::Operation(id) => match self.shared.start_operation(id) {
                    Some(Work::WaitOpen(owner)) => self.shared.wait_open(owner, id),
                    #[cfg(windows)]
                    Some(Work::Desktop { kind, target }) => {
                        self.shared.start_desktop(id, kind, target)
                    }
                    Some(Work::OpenStorage { grant, mode }) => {
                        crate::storage::open(&self.shared, id, grant, mode)
                    }
                    Some(Work::Message { owner, options }) => self.waiting_dialogs.push_back((
                        owner,
                        id,
                        message::Dialog::Message(options),
                    )),
                    #[cfg(windows)]
                    Some(Work::Pick { owner, options }) => {
                        self.waiting_dialogs
                            .push_back((owner, id, message::Dialog::Pick(options)))
                    }
                    Some(Work::Close(owner)) => self.begin_close(owner, Some(id)),
                    Some(Work::Exit) => {
                        self.exit_waiters.push(id);
                        self.next_close();
                    }
                    Some(Work::Dispatch) => self.shared.finish_operation(id, Ok(std::ptr::null())),
                    Some(Work::Capabilities) => {
                        let snapshot = crate::runtime::operation::Capabilities {
                            available: {
                                let mut bits = 0xff;
                                #[cfg(windows)]
                                {
                                    let prefs = crate::platform::windows::preferences::current();
                                    bits |= 0x700
                                        | (u64::from(
                                            crate::platform::windows::clipboard::available(),
                                        ) << 11)
                                        | (u64::from(prefs.theme != 0) << 12)
                                        | (u64::from(prefs.motion != 0) << 13);
                                }
                                bits
                            },
                            can_disable_overwrite_confirmation: 1,
                        };
                        self.shared
                            .finish_operation(id, Ok(std::ptr::from_ref(&snapshot).cast()));
                    }
                    Some(Work::Dom { owner }) => self.update_document(owner, id),
                    Some(Work::Clipboard { owner, text }) => self.clipboard(id, owner, text),
                    None => {}
                },
                Request::Answer(id, answer) => {
                    self.dismiss_message(id);
                    self.shared
                        .finish_operation(id, Ok(std::ptr::from_ref(&answer).cast()));
                }
                Request::CancelOperation(id) => {
                    self.dismiss_message(id);
                    self.shared.finish_operation(id, Ok(std::ptr::null()));
                }
                Request::Open { id, uri, root } => self.open(event_loop, id, &uri, root),
                Request::Configure(id, change) => {
                    if let Some((key, record)) =
                        self.windows.iter_mut().find(|(_, record)| record.id == id)
                        && let Some(view) = self.shell.windows.get(key)
                    {
                        match change {
                            WindowChange::Title(title) => view.window.set_title(&title),
                            WindowChange::Size(size) => {
                                let size = client_size(size, record.min_size);
                                if view.window.is_minimized() == Some(true) {
                                    record.restore_size = Some(size);
                                } else {
                                    record.restore_size = None;
                                    let _ = view.window.request_surface_size(size.into());
                                }
                            }
                            WindowChange::State(state) => {
                                view.window.set_minimized(state == 1);
                                if state != 1 {
                                    view.window.set_maximized(state == 2);
                                }
                            }
                        }
                    }
                }
                Request::Vote {
                    window,
                    ticket,
                    allow,
                } => self.vote(window, ticket, allow),
                Request::Changed { object, property } => {
                    for view in self.shell.windows.values_mut() {
                        view.downcast_doc_mut::<Page>()
                            .model_changed(object, property.as_deref());
                    }
                    changed = true;
                }
                Request::Posted => {
                    let callbacks = &self.host.callbacks;
                    unsafe { (callbacks.dispatch_posted)(callbacks.user_data) };
                }
            }
        }
        if !self.shared.stopping() {
            self.show_dialogs(event_loop);
        }
        if changed {
            for view in self.shell.windows.values_mut() {
                view.poll();
            }
        }
        if self.shared.stopping() && !self.pickers.is_empty() {
            self.shared.cancel_pending();
            for picker in self.pickers.values() {
                (picker.cancel)();
            }
            return;
        }
        if self.shared.stopping() || (self.windows.is_empty() && self.shared.stop_if_idle()) {
            event_loop.exit();
        }
    }

    fn clipboard(&self, id: u64, owner: u64, text: Option<String>) {
        let window = self
            .windows
            .iter()
            .find_map(|(key, state)| (state.id == owner).then_some(key))
            .and_then(|key| self.shell.windows.get(key));
        let Some(view) = window else {
            self.shared.close_owner(owner);
            return;
        };
        let result = crate::platform::windows::clipboard::transfer(&*view.window, text.as_deref());
        match result {
            Ok(value) => {
                let text = value.as_deref().map(crate::string_view);
                let payload = text
                    .as_ref()
                    .map_or(std::ptr::null(), |view| std::ptr::from_ref(view).cast());
                self.shared.finish_operation(id, Ok(payload));
            }
            Err(error) => self.shared.finish_error(id, &error),
        }
    }

    fn update_document(&mut self, owner: u64, id: u64) {
        let shared = &self.shared;
        let window = self
            .windows
            .iter()
            .find_map(|(window, state)| (state.id == owner).then_some(*window));
        if let Some(view) = window.and_then(|window| self.shell.windows.get_mut(&window)) {
            view.poll();
            view.downcast_doc_mut::<Page>().update_dom(|document| {
                crate::dom::with_document(document, |document| {
                    shared.finish_operation(id, Ok(document.cast()))
                });
            });
            view.poll();
        } else {
            shared.close_owner(owner);
        }
    }

    fn open(&mut self, event_loop: &dyn ActiveEventLoop, id: u64, uri: &str, root: u64) {
        if self.shared.defer_open(id, uri, root) {
            return;
        }
        let root = (root != 0).then(|| self.host.object(root));
        let host: Rc<dyn ModelHost> = self.host.clone();
        if !self.shared.is_opening(id) {
            if !self.shared.opening_was_notified(id) {
                self.closed(id);
            }
            return;
        }
        let loader = Arc::new(self.host.loader());
        let resource = loader.load(uri);
        if self.shared.stopping() {
            return;
        }
        let Some(options) = self.shared.opening_options(id) else {
            self.closed(id);
            return;
        };
        let bytes = match resource {
            Ok(Some(bytes)) => bytes,
            result => {
                let code = if result.is_err() {
                    domleaf_core::DiagnosticCode::ResourceFailed
                } else {
                    domleaf_core::DiagnosticCode::ResourceMissing
                };
                let message = result
                    .err()
                    .unwrap_or_else(|| format!("Page not found: {uri}"));
                self.failed(id, uri, code, &message);
                return;
            }
        };
        let owner = self
            .windows
            .iter()
            .find_map(|(key, state)| (state.id == options.owner).then_some(key))
            .and_then(|key| self.shell.windows.get(key))
            .map(|view| &*view.window);
        if options.owner != 0 && owner.is_none() {
            self.failed(
                id,
                uri,
                domleaf_core::DiagnosticCode::InvalidOperation,
                "The owner closed before window creation.",
            );
            return;
        }
        let attributes = match options.attributes(owner) {
            Ok(attributes) => attributes,
            Err(problem) => {
                self.failed(
                    id,
                    uri,
                    domleaf_core::DiagnosticCode::PlatformFailed,
                    &problem,
                );
                return;
            }
        };
        let html =
            String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes));
        // Binding getters and component factories may configure or close the pending window.
        let page = Page::new(id, &html, uri, loader, host, root);
        if self.shared.stopping() {
            return;
        }
        let Some(options) = self.shared.opening_options(id) else {
            self.closed(id);
            return;
        };
        let attributes = attributes
            .with_title(options.title.clone())
            .with_surface_size(options.size)
            .with_maximized(options.initial_state == 2);
        let config = WindowConfig::with_attributes(Box::new(page), renderer(), attributes);
        let mut view = match View::try_init(config, event_loop, &self.shell.proxy) {
            Ok(view) => view,
            Err(error) => {
                self.failed(
                    id,
                    uri,
                    domleaf_core::DiagnosticCode::PlatformFailed,
                    &format!("The window could not be opened: {error}"),
                );
                return;
            }
        };
        view.resume();
        if self.shared.stopping() {
            return;
        }
        let Some((current, waiting)) = self.shared.opened(id) else {
            self.closed(id);
            return;
        };
        if current.size != options.size || current.initial_state != options.initial_state {
            if options.initial_state == 2 {
                view.window.set_maximized(false);
            }
            if current.size != options.size {
                let _ = view.window.request_surface_size(current.size.into());
            }
            if current.initial_state == 2 {
                view.window.set_maximized(true);
            }
        }
        if current.initial_state == 1 {
            view.window.set_minimized(true);
        }
        view.window.set_title(&current.title);
        let window = view.window_id();
        self.windows.insert(
            window,
            OpenWindow {
                id,
                owner: options.owner,
                min_size: options.min_size,
                restore_size: None,
                last_state: 0,
                custom_resize: options.custom_chrome && options.resizable,
                edge: None,
            },
        );
        self.shell.windows.insert(window, view);
        self.window_event_notification(id, 1, "");
        self.shared
            .opening_result(id, crate::runtime::OpeningResult::Open);
        for operation in waiting {
            if matches!(
                self.shared.start_operation(operation),
                Some(Work::Dom { .. })
            ) {
                self.update_document(id, operation);
            }
        }
    }

    fn resizes(&mut self, window: WindowId, event: &WindowEvent) -> bool {
        let Some(state) = self.windows.get_mut(&window) else {
            return false;
        };
        if !state.custom_resize {
            return false;
        }
        let Some(view) = self.shell.windows.get(&window) else {
            return false;
        };
        match event {
            WindowEvent::PointerMoved { position, .. } => {
                let edge = edge(&*view.window, *position);
                if edge != state.edge {
                    state.edge = edge;
                    let icon = edge.map_or(CursorIcon::Default, CursorIcon::from);
                    view.window.set_cursor(Cursor::Icon(icon));
                }
                edge.is_some()
            }
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: ButtonSource::Mouse(MouseButton::Left),
                ..
            } => {
                let Some(edge) = state.edge else {
                    return false;
                };
                if let Err(error) = view.window.drag_resize_window(edge) {
                    self.host.report(&domleaf_core::Diagnostic::new(
                        domleaf_core::DiagnosticCode::PlatformFailed,
                        format!("The window cannot be resized: {error}"),
                    ));
                }
                true
            }
            WindowEvent::PointerLeft { .. } => {
                state.edge = None;
                false
            }
            _ => false,
        }
    }

    fn window_event_notification(&mut self, id: u64, kind: u32, detail: &str) {
        let callbacks = &self.host.callbacks;
        let (width, height, state) = self
            .windows
            .iter_mut()
            .find(|(_, record)| record.id == id)
            .and_then(|(key, record)| self.shell.windows.get(key).map(|view| (record, view)))
            .map(|(record, view)| {
                let window = &*view.window;
                let size = window
                    .surface_size()
                    .to_logical::<f64>(window.scale_factor());
                let state = presentation(window);
                if matches!(kind, 1 | 4) {
                    record.last_state = state;
                }
                (size.width, size.height, state)
            })
            .unwrap_or_default();
        unsafe {
            (callbacks.window_event)(
                callbacks.user_data,
                id,
                kind,
                crate::string_view(detail),
                width,
                height,
                state,
                self.ticket,
            )
        };
    }

    fn failed(&mut self, id: u64, uri: &str, code: domleaf_core::DiagnosticCode, detail: &str) {
        let mut diagnostic = domleaf_core::Diagnostic::new(code, detail);
        diagnostic.window = Some(id);
        diagnostic.resource = Some(uri.to_owned());
        self.host.report(&diagnostic);
        if self.shared.stopping() {
            return;
        }
        if !self.shared.is_opening(id) {
            self.closed(id);
            return;
        }
        self.shared.close_owner(id);
        self.window_event_notification(id, 3, detail);
        self.shared
            .opening_result(id, crate::runtime::OpeningResult::Failed(detail.to_owned()));
    }

    fn closed(&mut self, id: u64) {
        self.shared.close_owner(id);
        self.window_event_notification(id, 2, "");
        self.shared.opening_result(
            id,
            crate::runtime::OpeningResult::Canceled(CancellationReason::OwnerClosed),
        );
    }

    fn close(&mut self, window: WindowId) {
        if let Some(record) = self.windows.get(&window) {
            self.dismiss_owner_messages(record.id);
        }
        drop(self.shell.windows.remove(&window));
        if let Some(window) = self.windows.remove(&window) {
            self.closed(window.id);
        }
    }
}

impl ApplicationHandler for App {
    #[cfg(target_os = "macos")]
    fn macos_handler(&mut self) -> Option<&mut dyn ApplicationHandlerExtMacOS> {
        self.shell.macos_handler()
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.shell.can_create_surfaces(event_loop);
        self.ready = true;
        self.process(event_loop);
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.shell.destroy_surfaces(event_loop);
    }

    fn about_to_wait(&mut self, _event_loop: &dyn ActiveEventLoop) {
        // Win32 winit skips WM_SIZE for a minimized or unchanged surface.
        // Check the actual state once per event batch, including OS-initiated transitions.
        if self.shared.stopping() {
            return;
        }
        let changed: Vec<_> = self
            .windows
            .iter_mut()
            .filter_map(|(key, record)| {
                let view = self.shell.windows.get(key)?;
                let state = presentation(&*view.window);
                if state == 0
                    && let Some(size) = record.restore_size.take()
                {
                    let _ = view.window.request_surface_size(size.into());
                }
                (state != record.last_state).then_some(record.id)
            })
            .collect();
        for id in changed {
            self.window_event_notification(id, 4, "");
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window: WindowId,
        event: WindowEvent,
    ) {
        if self.message_event(window, &event) {
            return;
        }
        if matches!(
            event,
            WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. }
        ) && let Some(record) = self.windows.get(&window)
        {
            self.window_event_notification(record.id, 4, "");
        }
        if self.resizes(window, &event) {
            return;
        }
        if matches!(event, WindowEvent::CloseRequested) {
            if let Some(record) = self.windows.get(&window) {
                self.begin_close(record.id, None);
            }
            self.process(event_loop);
        } else {
            self.shell.window_event(event_loop, window, event);
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        while let Ok(event) = self.shell.event_queue.try_recv() {
            if let BlitzShellEvent::CloseWindow { window_id } = event {
                if let Some(record) = self.windows.get(&window_id) {
                    self.begin_close(record.id, None);
                }
            } else {
                self.shell.handle_blitz_shell_event(event_loop, event);
            }
        }
        self.process(event_loop);
    }
}

fn renderer() -> VelloHybridWindowRenderer {
    let render_settings = RenderSettings {
        memory_settings: MemorySettings {
            image_atlas_config: AtlasConfig {
                atlas_size: (IMAGE_ATLAS_SIZE, IMAGE_ATLAS_SIZE),
                max_atlases: IMAGE_ATLASES,
                ..AtlasConfig::default()
            },
            ..MemorySettings::default()
        },
        ..RenderSettings::default()
    };
    VelloHybridWindowRenderer::with_options(
        VelloHybridRendererOptions::new().render_settings(render_settings),
    )
}

fn edge(window: &dyn Window, position: PhysicalPosition<f64>) -> Option<ResizeDirection> {
    if window.is_maximized() {
        return None;
    }
    let size = window.surface_size();
    let border = RESIZE_BORDER * window.scale_factor();
    let west = position.x < border;
    let east = position.x >= f64::from(size.width) - border;
    let north = position.y < border;
    let south = position.y >= f64::from(size.height) - border;
    Some(match (north, south, west, east) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (true, _, _, true) => ResizeDirection::NorthEast,
        (_, true, true, _) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::North,
        (_, true, ..) => ResizeDirection::South,
        (_, _, true, _) => ResizeDirection::West,
        (_, _, _, true) => ResizeDirection::East,
        _ => return None,
    })
}
