use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, SharedString, Window, div,
    prelude::*, px,
};

use crate::theme::Theme;

#[derive(Debug, Clone)]
pub enum TextInputEvent {
    Submit(String),
    #[allow(dead_code)]
    Changed(String),
}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: String,
    placeholder: SharedString,
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            placeholder: placeholder.into(),
        }
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.content = text.into();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        // 粘贴快捷键 Cmd+V / Ctrl+V
        if (mods.platform || mods.control) && key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let clean = text.replace(['\r', '\n'], " ");
                    self.content.push_str(&clean);
                    cx.emit(TextInputEvent::Changed(self.content.clone()));
                    cx.notify();
                }
            }
            return;
        }

        match key {
            "enter" => {
                cx.emit(TextInputEvent::Submit(self.content.clone()));
            }
            "backspace" => {
                self.content.pop();
                cx.emit(TextInputEvent::Changed(self.content.clone()));
                cx.notify();
            }
            "escape" => {
                if !self.content.is_empty() {
                    self.content.clear();
                    cx.emit(TextInputEvent::Changed(String::new()));
                    cx.notify();
                }
            }
            "space" => {
                self.content.push(' ');
                cx.emit(TextInputEvent::Changed(self.content.clone()));
                cx.notify();
            }
            _ => {
                if !mods.control && !mods.platform && !mods.alt {
                    if let Some(ref ch) = event.keystroke.key_char {
                        if !ch.chars().any(|c| c.is_control()) {
                            self.content.push_str(ch);
                            cx.emit(TextInputEvent::Changed(self.content.clone()));
                            cx.notify();
                        }
                    } else if key.chars().count() == 1 {
                        self.content.push_str(key);
                        cx.emit(TextInputEvent::Changed(self.content.clone()));
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let is_empty = self.content.is_empty();
        let display_text: SharedString = if is_empty {
            self.placeholder.clone()
        } else if is_focused {
            format!("{}|", self.content).into()
        } else {
            self.content.clone().into()
        };

        div()
            .id("search-text-input")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_click(cx.listener(|this, _ev, window, cx| {
                window.focus(&this.focus_handle, cx);
            }))
            .flex()
            .items_center()
            .w_full()
            .h(px(36.0))
            .px_3()
            .rounded_md()
            .bg(Theme::bg_input())
            .border_1()
            .border_color(if is_focused {
                Theme::border_focus()
            } else {
                Theme::border()
            })
            .text_sm()
            .text_color(if is_empty {
                Theme::text_muted()
            } else {
                Theme::text_primary()
            })
            .cursor_text()
            .overflow_hidden()
            .child(display_text)
    }
}
