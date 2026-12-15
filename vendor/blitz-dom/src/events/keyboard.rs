use crate::events::focus::generate_focus_events;
use crate::{BaseDocument, node::GeneratedTextInputEvent, util::ACTION_MOD};
use blitz_traits::node_id::NodeId;
use blitz_traits::{
    SmolStr,
    events::{BlitzInputEvent, BlitzKeyEvent, DomEvent, DomEventData},
};
use keyboard_types::{Key, Modifiers, NamedKey};
use markup5ever::local_name;

pub(super) enum KeyboardOrTextInputEvent {
    KeyPress(BlitzKeyEvent),
    AppleStandardKeyBinding(SmolStr),
}

impl KeyboardOrTextInputEvent {
    fn allowed_in_text_field(&self, readonly: bool, password: bool) -> bool {
        match self {
            Self::KeyPress(event) => match &event.key {
                Key::Character(c) if event.modifiers.contains(ACTION_MOD) => match c.as_str() {
                    "c" | "C" => !password,
                    "x" | "X" => !password && !readonly,
                    "v" | "V" => !readonly,
                    _ => true,
                },
                Key::Character(_) | Key::Named(NamedKey::Backspace | NamedKey::Delete | NamedKey::Enter) => !readonly,
                _ => true,
            },
            Self::AppleStandardKeyBinding(cmd) => {
                !(readonly && (cmd.starts_with("insert") || cmd.starts_with("delete"))
                    || (password || readonly) && cmd == "yank:")
            }
        }
    }
}

pub(crate) fn handle_key_or_input_event<F: FnMut(DomEvent)>(
    doc: &mut BaseDocument,
    target: NodeId,
    event: KeyboardOrTextInputEvent,
    mut dispatch_event: F,
) {
    doc.validate_focus();
    if let KeyboardOrTextInputEvent::KeyPress(event) = &event {
        if event.state.is_pressed()
            && !event.is_auto_repeating
            && !event.is_composing
            && (event.modifiers - (Modifiers::CAPS_LOCK | Modifiers::NUM_LOCK)).is_empty()
            && doc.focus_node_id == Some(target)
            && doc.can_receive_focus(target)
            && let Some(element) = doc.nodes[target].element_data()
            && element.attr(local_name!("disabled")).is_none()
        {
            let space = matches!(&event.key, Key::Character(key) if key.as_str() == " ");
            let button = matches!(element.name.local, local_name!("button") | local_name!("summary"))
                || (element.name.local == local_name!("input")
                    && element.attr(local_name!("type")).is_some_and(|kind| {
                        ["button", "submit", "reset"]
                            .iter()
                            .any(|name| kind.eq_ignore_ascii_case(name))
                    }));
            if (button && (space || event.key == Key::Named(NamedKey::Enter)))
                || (space && element.checkable_input_type().is_some())
            {
                dispatch_event(DomEvent::new(
                    target,
                    doc.nodes[target].synthetic_click_event(event.modifiers),
                ));
                return;
            }
        }
        if event.key == Key::Named(NamedKey::Tab) {
            let backwards = event.modifiers.contains(Modifiers::SHIFT);
            generate_focus_events(
                doc,
                &mut |doc| {
                    if backwards {
                        doc.focus_prev_node();
                    } else {
                        doc.focus_next_node();
                    }
                },
                &mut dispatch_event,
            );
            return;
        }

        // Handle copy (Ctrl+C/Cmd+C) for text selection when no text input is focused
        if event.state.is_pressed() {
            let action_mod = event.modifiers.contains(ACTION_MOD);
            if action_mod {
                if let Key::Character(c) = &event.key {
                    if c.to_lowercase() == "c" {
                        // Check if we have a text selection (and no focused text input)
                        let has_focused_text_input = doc.focus_node_id.is_some_and(|id| {
                            doc.get_node(id)
                                .and_then(|n| n.element_data())
                                .is_some_and(|e| e.text_input_data().is_some())
                        });

                        if !has_focused_text_input {
                            if let Some(text) = doc.get_selected_text() {
                                let _ = doc.shell_provider.set_clipboard_text(text);
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(node_id) = doc.focus_node_id {
        if target != node_id {
            return;
        }

        let node = &mut doc.nodes[node_id];
        let Some(element_data) = node.element_data_mut() else {
            return;
        };

        let password = element_data.is_password();
        if !event.allowed_in_text_field(element_data.has_attr(local_name!("readonly")), password) {
            return;
        }

        if let Some(input_data) = element_data.text_input_data_mut() {
            let generated_event = match event {
                KeyboardOrTextInputEvent::KeyPress(blitz_key_event) => input_data
                    .apply_keypress_event(
                        &mut doc.font_ctx.lock().unwrap(),
                        &mut doc.layout_ctx,
                        &*doc.shell_provider,
                        blitz_key_event,
                    ),
                KeyboardOrTextInputEvent::AppleStandardKeyBinding(command) => input_data
                    .apply_apple_standard_keybinding(
                        &mut doc.font_ctx.lock().unwrap(),
                        &mut doc.layout_ctx,
                        &*doc.shell_provider,
                        &command,
                    ),
            };

            if let Some(generated_event) = generated_event {
                doc.apply_generated_text_input_event(node_id, generated_event, dispatch_event);
            }
        }
    }
}

impl BaseDocument {
    pub(crate) fn apply_generated_text_input_event<F: FnMut(DomEvent)>(
        &mut self,
        node_id: NodeId,
        event: GeneratedTextInputEvent,
        mut dispatch_event: F,
    ) {
        let node = &mut self.nodes[node_id];
        let element_data = node
            .element_data_mut()
            .expect("apply_generated_text_input_event called on a node that is not an element");
        let input_data = element_data
            .text_input_data_mut()
            .expect("apply_generated_text_input_event called on a node that is not a text input");

        match event {
            GeneratedTextInputEvent::Input => {
                let value = input_data.finish_edit();
                dispatch_event(DomEvent::new(
                    node_id,
                    DomEventData::Input(BlitzInputEvent { value }),
                ));
                self.shell_provider.request_redraw();
            }
            GeneratedTextInputEvent::Select | GeneratedTextInputEvent::PreEditChange => {
                self.shell_provider.request_redraw();
            }
            GeneratedTextInputEvent::Submit => {
                // TODO: Generate submit event that can be handled by script
                implicit_form_submission(self, node_id);
            }
        }
    }
}

/// https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#field-that-blocks-implicit-submission
fn implicit_form_submission(doc: &BaseDocument, text_target: NodeId) {
    let Some(form_owner_id) = doc.form_owner(text_target) else {
        return;
    };
    if crate::traversal::TreeTraverser::new(doc)
        .filter(|&id| doc.form_owner(id) == Some(form_owner_id))
        .filter_map(|id| doc.nodes[id].element_data())
        .filter(|element_data| {
            element_data.attr(local_name!("type")).is_some_and(|t| {
                matches!(
                    t,
                    "text"
                        | "search"
                        | "email"
                        | "url"
                        | "tel"
                        | "password"
                        | "date"
                        | "month"
                        | "week"
                        | "time"
                        | "datetime-local"
                        | "number"
                )
            })
        })
        .count()
        > 1
    {
        return;
    }

    doc.submit_form(form_owner_id, form_owner_id);
}
