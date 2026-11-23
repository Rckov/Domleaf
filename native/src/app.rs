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
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ButtonSource, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::icon::Icon;
use winit::platform::windows::{WinIcon, WindowAttributesWindows};
use winit::window::{ResizeDirection, Window, WindowAttributes, WindowId};

use crate::{
    CallError, DOMLEAF_CHROME_CUSTOM, DOMLEAF_CHROME_NATIVE, EngineWindowOptions, NativeLoader,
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
            let icon = WinIcon::from_path(&self.icon_path, None)
                .map_err(|error| format!("icon '{}' failed to load: {error}", self.icon_path))?;
            Some(Icon::from(icon))
        };
        Ok(WindowAttributes::default()
            .with_title(self.title.clone())
            .with_surface_size(self.size)
            .with_min_surface_size(self.min_size)
            .with_decorations(!self.custom_chrome)
            .with_resizable(self.resizable)
            .with_maximized(self.maximized)
            .with_window_icon(icon.clone())
            .with_platform_attributes(Box::new(
                WindowAttributesWindows::default()
                    .with_undecorated_shadow(self.custom_chrome)
                    .with_taskbar_icon(icon),
            )))
    }
}

pub(crate) struct App {
    shell: BlitzApplication<VelloHybridWindowRenderer>,
    host: Rc<NativeModelHost>,
    shared: Arc<Shared>,
    windows: HashMap<WindowId, OpenWindow>,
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
        for request in PendingRequests::new(self.shared.take(), &release) {
            match request {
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
                Request::Quit => event_loop.exit(),
            }
        }
        if changed {
            for view in self.shell.windows.values_mut() {
                view.poll();
            }
        }
        if self.windows.is_empty() && !self.shared.has_pending() {
            event_loop.exit();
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
            Arc::new(NativeLoader(self.host.callbacks)),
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
            self.closed(window.id);
        }
    }
}

impl ApplicationHandler for App {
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
