use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use anyrender_vello_hybrid::VelloHybridWindowRenderer;
use blitz_shell::{BlitzApplication, BlitzShellEvent, BlitzShellProxy, View, WindowConfig};
use engine_core::{ModelHost, Page};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::icon::Icon;
use winit::platform::windows::{WinIcon, WindowAttributesWindows};
use winit::window::{WindowAttributes, WindowId};

use crate::{
    CallError, ENGINE_CHROME_CUSTOM, ENGINE_CHROME_NATIVE, EngineWindowOptions, NativeLoader,
    NativeModelHost, Request, Shared, read_text,
};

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
        if options.chrome != ENGINE_CHROME_NATIVE && options.chrome != ENGINE_CHROME_CUSTOM {
            return Err(CallError::invalid("unknown window chrome"));
        }
        Ok(Self {
            title: unsafe { read_text(options.title) }?,
            size: LogicalSize::new(options.width, options.height),
            min_size: LogicalSize::new(options.min_width.max(0), options.min_height.max(0)),
            custom_chrome: options.chrome == ENGINE_CHROME_CUSTOM,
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
            .with_window_icon(icon)
            .with_platform_attributes(Box::new(
                WindowAttributesWindows::default().with_undecorated_shadow(self.custom_chrome),
            )))
    }
}

pub(crate) struct App {
    shell: BlitzApplication<VelloHybridWindowRenderer>,
    host: Rc<NativeModelHost>,
    shared: Arc<Shared>,
    windows: HashMap<WindowId, u64>,
    ready: bool,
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
        for request in self.shared.take() {
            match request {
                Request::Open {
                    id,
                    html,
                    uri,
                    root,
                    options,
                } => self.open(event_loop, id, &html, &uri, root, &options),
                Request::Close { id } => {
                    let window = self.windows.iter().find(|(_, open)| **open == id);
                    if let Some((&window_id, _)) = window {
                        self.shell.handle_blitz_shell_event(
                            event_loop,
                            BlitzShellEvent::CloseWindow { window_id },
                        );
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
            }
        }
        if changed {
            for view in self.shell.windows.values_mut() {
                view.poll();
            }
        }
        self.report_closed(event_loop);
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
        let config = WindowConfig::with_attributes(
            Box::new(page),
            VelloHybridWindowRenderer::new(),
            attributes,
        );
        let mut view = View::init(config, event_loop, &self.shell.proxy);
        view.resume();
        self.windows.insert(view.window_id(), id);
        self.shell.windows.insert(view.window_id(), view);
    }

    fn closed(&self, id: u64) {
        let callbacks = &self.host.callbacks;
        unsafe { (callbacks.window_closed)(callbacks.user_data, id) };
    }

    fn report_closed(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.windows.len() == self.shell.windows.len() && !self.windows.is_empty() {
            return;
        }
        let gone: Vec<WindowId> = self
            .windows
            .keys()
            .filter(|window| !self.shell.windows.contains_key(window))
            .copied()
            .collect();
        for window in gone {
            if let Some(id) = self.windows.remove(&window) {
                self.closed(id);
            }
        }
        if self.windows.is_empty() {
            event_loop.exit();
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
        self.shell.window_event(event_loop, window, event);
        self.report_closed(event_loop);
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.shell.proxy_wake_up(event_loop);
        self.process(event_loop);
    }
}
