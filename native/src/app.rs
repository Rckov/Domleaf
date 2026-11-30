use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use anyrender_vello_hybrid::{VelloHybridRendererOptions, VelloHybridWindowRenderer};
use blitz_shell::{BlitzApplication, BlitzShellEvent, BlitzShellProxy, View, WindowConfig};
use domleaf_core::{ModelHost, Page};
use vello_gpu::{AtlasConfig, MemorySettings, RenderSettings};
use winit::application::ApplicationHandler;
use winit::cursor::{Cursor, CursorIcon};
use winit::data_transfer::{DataTransferSendBuilder, TypeHint};
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ButtonSource, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, AsyncRequestSerial};
#[cfg(not(windows))]
use winit::icon::Icon;
#[cfg(target_os = "macos")]
use winit::platform::macos::ApplicationHandlerExtMacOS;
use winit::window::{ResizeDirection, Window, WindowAttributes, WindowId};

use crate::runtime::operation::Work;
use crate::{
    CallError, DOMLEAF_CHROME_CUSTOM, DOMLEAF_CHROME_NATIVE, EngineWindowOptions,
    NativeModelHost, PendingRequests, Request, Shared, read_text,
};

const RESIZE_BORDER: f64 = 6.0;
const IMAGE_ATLAS_SIZE: u16 = 2048;
const IMAGE_ATLASES: usize = 32;

pub(crate) struct WindowOptions {
    title: String,
    size: LogicalSize<i32>,
    min_size: LogicalSize<i32>,
    custom_chrome: bool,
    resizable: bool,
    maximized: bool,
    icon_path: String,
}

impl WindowOptions {
    pub(crate) unsafe fn read(options: EngineWindowOptions) -> Result<Self, CallError> {
        if options.width <= 0 || options.height <= 0 {
            return Err(CallError::invalid(
                "window width and height must be positive",
            ));
        }
        if options.chrome != DOMLEAF_CHROME_NATIVE && options.chrome != DOMLEAF_CHROME_CUSTOM {
            return Err(CallError::invalid("unknown window chrome"));
        }
        Ok(Self {
            title: unsafe { read_text(options.title) }?,
            size: LogicalSize::new(options.width, options.height),
            min_size: LogicalSize::new(options.min_width.max(0), options.min_height.max(0)),
            custom_chrome: options.chrome == DOMLEAF_CHROME_CUSTOM,
            resizable: options.resizable != 0,
            maximized: options.maximized != 0,
            icon_path: unsafe { read_text(options.icon_path) }?,
        })
    }

    fn attributes(&self) -> Result<WindowAttributes, String> {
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
            .with_title(self.title.clone())
            .with_surface_size(self.size)
            .with_min_surface_size(self.min_size)
            .with_decorations(!self.custom_chrome)
            .with_resizable(self.resizable)
            .with_maximized(self.maximized)
            .with_window_icon(icon.clone());
        #[cfg(windows)]
        let attributes = crate::platform::windows::window_attributes(attributes, self.custom_chrome, icon);
        Ok(attributes)
    }
}

pub(crate) struct App {
    shell: BlitzApplication<VelloHybridWindowRenderer>,
    host: Rc<NativeModelHost>,
    shared: Arc<Shared>,
    windows: HashMap<WindowId, OpenWindow>,
    clipboard_reads: HashMap<AsyncRequestSerial, (u64, u64)>,
    ready: bool,
}

struct OpenWindow {
    id: u64,
    custom_resize: bool,
    edge: Option<ResizeDirection>,
}

impl App {
    pub(crate) fn new(
        host: Rc<NativeModelHost>,
        shared: Arc<Shared>,
        proxy: BlitzShellProxy,
        events: Receiver<BlitzShellEvent>,
    ) -> Self {
        Self {
            shell: BlitzApplication::new(proxy, events),
            host,
            shared,
            windows: HashMap::new(),
            clipboard_reads: HashMap::new(),
            ready: false,
        }
    }

    fn process(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.ready {
            return;
        }
        let mut changed = false;
        let host = Rc::clone(&self.host);
        let release = |root| host.release(root);
        let mut pending = PendingRequests::new(self.shared.take(), &release);
        while !self.shared.stopping() {
            let Some(request) = pending.next() else { break };
            match request {
                Request::Operation(id) => match self.shared.start_operation(id) {
                    Some(Work::Dispatch) => self.shared.finish_operation(id, Ok(std::ptr::null())),
                    Some(Work::Capabilities) => {
                        let snapshot = crate::runtime::operation::Capabilities {
                            available: u64::from(event_loop.clipboard().is_ok()) << 11,
                            can_disable_overwrite_confirmation: 0,
                        };
                        self.shared.finish_operation(id, Ok(std::ptr::from_ref(&snapshot).cast()));
                    }
                    Some(Work::Clipboard { owner, text }) => self.clipboard(event_loop, id, owner, text),
                    None => {}
                },
                Request::CancelOperation(id) => {
                    self.clipboard_reads.retain(|_, (_, operation)| *operation != id);
                    self.shared.finish_operation(id, Ok(std::ptr::null()));
                }
                Request::Open {
                    id,
                    html,
                    uri,
                    root,
                    options,
                } => self.open(event_loop, id, &html, &uri, root, &options),
                Request::Close { id } => {
                    let window = self.windows.iter().find(|(_, window)| window.id == id);
                    if let Some((&window_id, _)) = window {
                        self.close(window_id);
                    }
                }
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
                Request::UpdateDom { window, request } => {
                    let window_id = self.windows.iter().find_map(|(id, state)| (state.id == window).then_some(*id));
                    let callbacks = &self.host.callbacks;
                    if let Some(view) = window_id.and_then(|id| self.shell.windows.get_mut(&id)) {
                        view.poll();
                        view.downcast_doc_mut::<Page>().update_dom(|document| {
                            crate::dom::with_document(document, |document| unsafe {
                                (callbacks.update_dom)(callbacks.user_data, request, document);
                            });
                        });
                        view.poll();
                    } else {
                        unsafe { (callbacks.update_dom)(callbacks.user_data, request, std::ptr::null_mut()) };
                    }
                }
            }
        }
        if changed {
            for view in self.shell.windows.values_mut() {
                view.poll();
            }
        }
        if self.shared.stopping() || (self.windows.is_empty() && self.shared.stop_if_idle()) {
            event_loop.exit();
        }
    }

    fn clipboard(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: u64,
        owner: u64,
        text: Option<String>,
    ) {
        if let Some(text) = text {
            let data = DataTransferSendBuilder::new(text)
                .with_type(TypeHint::Plaintext, |text, _| Some(text.clone()))
                .build();
            self.finish_clipboard(
                id,
                event_loop
                    .set_clipboard(data)
                    .map(|()| None)
                    .map_err(|e| e.to_string()),
            );
            return;
        }
        let read = || {
            let Some(id) = event_loop.clipboard()? else {
                return Ok(None);
            };
            if !event_loop.data_transfer(id)?.has_type(&TypeHint::Plaintext) {
                return Ok(None);
            }
            event_loop
                .fetch_data_transfer(id, &TypeHint::Plaintext)
                .map(Some)
        };
        match read() {
            Ok(Some(serial)) => {
                self.clipboard_reads.insert(serial, (owner, id));
            }
            Ok(None) => self.finish_clipboard(id, Ok(None)),
            Err(error) => self.finish_clipboard(id, Err(error.to_string())),
        }
    }

    fn finish_clipboard(&self, id: u64, result: Result<Option<String>, String>) {
        match result {
            Ok(value) => {
                let text = value.as_deref().map(crate::string_view);
                let payload = text.as_ref().map_or(std::ptr::null(), |view| std::ptr::from_ref(view).cast());
                self.shared.finish_operation(id, Ok(payload));
            }
            Err(message) => self.shared.finish_operation(id, Err(&message)),
        }
    }

    fn open(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: u64,
        html: &str,
        uri: &str,
        root: u64,
        options: &WindowOptions,
    ) {
        let root = (root != 0).then(|| self.host.object(root));
        let host: Rc<dyn ModelHost> = self.host.clone();
        let attributes = match options.attributes() {
            Ok(attributes) => attributes,
            Err(problem) => {
                self.host.report(&problem);
                self.closed(id);
                return;
            }
        };
        let page = Page::new(
            html,
            uri,
            Arc::new(self.host.loader()),
            host,
            root,
        );
        let config = WindowConfig::with_attributes(Box::new(page), renderer(), attributes);
        let mut view = match View::try_init(config, event_loop, &self.shell.proxy) {
            Ok(view) => view,
            Err(error) => {
                self.host.report(&format!("the window could not be opened: {error}"));
                self.closed(id);
                return;
            }
        };
        view.resume();
        view.window.set_title(&options.title);
        let window = view.window_id();
        self.windows.insert(
            window,
            OpenWindow {
                id,
                custom_resize: options.custom_chrome && options.resizable,
                edge: None,
            },
        );
        self.shell.windows.insert(window, view);
        self.shared.opened(id);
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
                    self.host
                        .report(&format!("the window cannot be resized: {error}"));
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

    fn closed(&self, id: u64) {
        let callbacks = &self.host.callbacks;
        unsafe { (callbacks.window_closed)(callbacks.user_data, id) };
    }

    fn close(&mut self, window: WindowId) {
        drop(self.shell.windows.remove(&window));
        if let Some(window) = self.windows.remove(&window) {
            self.shared.close_owner(window.id);
            self.clipboard_reads.retain(|_, (owner, _)| *owner != window.id);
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

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window: WindowId,
        event: WindowEvent,
    ) {
        if let WindowEvent::DataTransferReceived { serial, value, .. } = &event
            && let std::collections::hash_map::Entry::Occupied(entry) =
                self.clipboard_reads.entry(*serial)
        {
            let text = value.try_as_string();
            if !text
                .as_ref()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock)
            {
                let (_, id) = entry.remove();
                self.finish_clipboard(
                    id,
                    text.map(Some).map_err(|e| e.to_string()),
                );
            }
            return;
        }
        if self.resizes(window, &event) {
            return;
        }
        if matches!(event, WindowEvent::CloseRequested) {
            self.close(window);
            self.process(event_loop);
        } else {
            self.shell.window_event(event_loop, window, event);
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        while let Ok(event) = self.shell.event_queue.try_recv() {
            if let BlitzShellEvent::CloseWindow { window_id } = event {
                self.close(window_id);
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
