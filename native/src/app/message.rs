use super::*;
use domleaf_core::{Diagnostic, ObjectRef, Value};
use std::rc::Weak;
use winit::keyboard::{Key, NamedKey};

pub(crate) struct MessageOptions {
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) buttons: u32,
    pub(crate) default: u32,
}

impl MessageOptions {
    pub(crate) fn choices(&self) -> &'static [u32] {
        match self.buttons {
            1 => &[1],
            2 => &[1, 2],
            3 => &[3, 4],
            4 => &[3, 4, 2],
            _ => &[],
        }
    }
}

struct MessageModel {
    this: Weak<Self>,
    engine: Arc<Shared>,
    operation: u64,
    text: String,
}

impl ModelHost for MessageModel {
    fn get_property(&self, _: u64, name: &str) -> Result<Value, String> {
        if name == "Text" {
            return Ok(Value::Text(self.text.clone()));
        }
        let id = match name {
            "Ok" => 1,
            "Cancel" => 2,
            "Yes" => 3,
            "No" => 4,
            _ => return Err(format!("Unknown button {name}")),
        };
        Ok(Value::Object(ObjectRef::adopt(
            id,
            self.this.upgrade().unwrap(),
        )))
    }
    fn execute(&self, command: u64, _: &Value) -> Result<(), String> {
        self.engine
            .send(Request::Answer(self.operation, command as u32))
            .map_err(|e| e.message)
    }
    fn can_execute(&self, _: u64, _: &Value) -> Result<bool, String> {
        Ok(true)
    }
    fn set_property(&self, _: u64, _: &str, _: &Value) -> Result<(), String> {
        Err("Message properties are read-only.".into())
    }
    fn convert(&self, _: &str, _: &Value) -> Result<Value, String> {
        Err("Unknown message converter.".into())
    }
    fn list_length(&self, _: u64) -> Result<Option<usize>, String> {
        Ok(None)
    }
    fn list_item(&self, _: u64, _: usize) -> Result<Value, String> {
        Err("Message has no collection.".into())
    }
    fn display(&self, _: u64) -> Result<String, String> {
        Ok(String::new())
    }
    fn equals(&self, left: u64, right: u64) -> Result<bool, String> {
        Ok(left == right)
    }
    fn create_component(&self, _: &str, _: &[(String, String)]) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn retain(&self, _: u64) {}
    fn release(&self, _: u64) {}
    fn report(&self, _: &Diagnostic) {}
}

pub(super) struct ActivePicker {
    pub(super) owner: u64,
    folder: bool,
    pub(super) cancel: Box<dyn Fn()>,
}

pub(super) enum Dialog {
    Message(MessageOptions),
    #[cfg(windows)]
    Pick(crate::picker::Options),
}

pub(super) struct Message {
    #[cfg(windows)]
    _owner_input: crate::platform::windows::ModalOwner,
    owner: u64,
    operation: u64,
    default: u32,
    cancel: bool,
}

impl App {
    pub(super) fn show_dialogs(&mut self, event_loop: &dyn ActiveEventLoop) {
        let waiting = std::mem::take(&mut self.waiting_dialogs);
        for (owner, operation, dialog) in waiting {
            if !self.shared.can_deliver(operation) {
                continue;
            }
            if self.messages.values().any(|message| message.owner == owner)
                || self.pickers.values().any(|picker| picker.owner == owner)
            {
                self.waiting_dialogs.push_back((owner, operation, dialog));
                continue;
            }
            let result = match dialog {
                Dialog::Message(options) => {
                    self.show_message(event_loop, owner, operation, options)
                }
                #[cfg(windows)]
                Dialog::Pick(options) => {
                    let window = self
                        .windows
                        .iter()
                        .find_map(|(key, record)| (record.id == owner).then_some(key))
                        .and_then(|key| self.shell.windows.get(key))
                        .map(|view| view.window.clone());
                    let folder = options.kind == 2;
                    window
                        .ok_or_else(|| "The file picker owner closed.".to_owned())
                        .and_then(|window| {
                            let picker = crate::platform::windows::picker::Picker::start(
                                window,
                                operation,
                                options,
                                self.shared.clone(),
                            )?;
                            self.pickers.insert(
                                operation,
                                ActivePicker {
                                    owner,
                                    folder,
                                    cancel: Box::new(move || picker.cancel()),
                                },
                            );
                            Ok(())
                        })
                }
            };
            if let Err(error) = result {
                self.shared.finish_operation(operation, Err(&error));
            }
        }
    }

    pub(super) fn finish_pickers(&mut self) {
        for (id, result) in self.shared.picker_results() {
            let Some(picker) = self.pickers.remove(&id) else {
                continue;
            };
            if !self.shared.can_deliver(id) {
                continue;
            }
            match result.and_then(|paths| {
                paths
                    .into_iter()
                    .map(|path| crate::storage::Item::selected(&self.shared, path, picker.folder))
                    .collect::<Result<Vec<_>, _>>()
            }) {
                Ok(items) => {
                    let handles: Vec<_> = items.iter().map(Arc::as_ptr).collect();
                    let list = crate::picker::Items {
                        data: handles.as_ptr(),
                        length: handles.len(),
                    };
                    self.shared
                        .finish_operation(id, Ok(std::ptr::from_ref(&list).cast()));
                }
                Err(error) => self.shared.finish_error(id, &error),
            }
        }
    }

    fn show_message(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        owner: u64,
        operation: u64,
        options: MessageOptions,
    ) -> Result<(), String> {
        let owner_key = self
            .windows
            .iter()
            .find_map(|(key, record)| (record.id == owner).then_some(key))
            .ok_or("The dialog owner closed.")?;
        let owner_window = self
            .shell
            .windows
            .get(owner_key)
            .ok_or("The dialog owner closed.")?
            .window
            .clone();
        let mut html = String::from(
            r#"<!doctype html><html><head><style>
body { margin: 24px; font-family: sans-serif; color: #171717; background: white; }
p { white-space: pre-wrap; overflow-wrap: anywhere; }
footer { display: flex; gap: 8px; justify-content: flex-end; }
button { padding: 6px 18px; }
</style></head><body><main role="dialog"><p>{Text}</p><footer>"#,
        );
        for &choice in options.choices() {
            let name = ["", "Ok", "Cancel", "Yes", "No"][choice as usize];
            html.push_str(&format!(
                r#"<button id="button-{choice}" on:click="{name}">{name}</button>"#
            ));
        }
        html.push_str("</footer></main></body></html>");
        let cancel = options.choices().contains(&2);
        let model = Rc::new_cyclic(|this| MessageModel {
            this: this.clone(),
            engine: self.shared.clone(),
            operation,
            text: options.text,
        });
        let root = Value::Object(ObjectRef::adopt(5, model.clone()));
        let mut page = Page::new(
            owner,
            &html,
            "memory:/domleaf/message.html",
            Arc::new(self.host.loader()),
            model,
            Some(root),
        );
        page.update_dom(|document| {
            if let Ok(nodes) = document.query(0, &format!("#button-{}", options.default), true)
                && let Some(&node) = nodes.first()
            {
                let _ = document.focus(node);
            }
        });
        let attributes = WindowAttributes::default()
            .with_title(options.title.clone())
            .with_surface_size(LogicalSize::new(420.0, 200.0));
        #[cfg(windows)]
        let attributes = crate::platform::windows::window_attributes(
            attributes,
            false,
            None,
            Some(&*owner_window),
        )?;
        let config = WindowConfig::with_attributes(Box::new(page), renderer(), attributes);
        let mut view =
            View::try_init(config, event_loop, &self.shell.proxy).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        let owner_input = crate::platform::windows::ModalOwner::disable(owner_window)?;
        view.resume();
        view.window.set_title(&options.title);
        let key = view.window_id();
        self.messages.insert(
            key,
            Message {
                owner,
                operation,
                default: options.default,
                cancel,
                #[cfg(windows)]
                _owner_input: owner_input,
            },
        );
        self.shell.windows.insert(key, view);
        Ok(())
    }

    pub(super) fn message_event(&mut self, key: WindowId, event: &WindowEvent) -> bool {
        let Some(message) = self.messages.get(&key) else {
            return false;
        };
        let answer = match event {
            WindowEvent::CloseRequested => {
                if message.cancel {
                    2
                } else {
                    0
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::Enter) => message.default,
                    Key::Named(NamedKey::Escape) => {
                        if message.cancel {
                            2
                        } else {
                            0
                        }
                    }
                    _ => return false,
                }
            }
            _ => return false,
        };
        if answer != 0 {
            let _ = self.shared.send(Request::Answer(message.operation, answer));
        }
        true
    }

    pub(super) fn dismiss_message(&mut self, operation: u64) {
        self.waiting_dialogs.retain(|(_, id, _)| *id != operation);
        if let Some(picker) = self.pickers.get(&operation) {
            (picker.cancel)();
        }
        let key = self
            .messages
            .iter()
            .find_map(|(key, message)| (message.operation == operation).then_some(*key));
        if let Some(key) = key {
            drop(self.shell.windows.remove(&key));
            self.messages.remove(&key);
        }
    }

    pub(super) fn dismiss_owner_messages(&mut self, owner: u64) {
        self.waiting_dialogs.retain(|(id, _, _)| *id != owner);
        for picker in self.pickers.values().filter(|picker| picker.owner == owner) {
            (picker.cancel)();
        }
        if let Some(id) = self
            .messages
            .values()
            .find_map(|m| (m.owner == owner).then_some(m.operation))
        {
            self.dismiss_message(id);
        }
    }
}
