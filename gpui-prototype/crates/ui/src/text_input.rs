use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, SharedString, Styled, Window, div, px, rgb,
};

pub struct TextInput {
    value: String,
    placeholder: SharedString,
    password: bool,
    focus_handle: FocusHandle,
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            password: false,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if ks.modifiers.control && ks.key.eq_ignore_ascii_case("v") {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                if let Ok(text) = cb.get_text() {
                    self.value.push_str(text.trim_end_matches(['\r', '\n']));
                    cx.notify();
                }
            }
            cx.stop_propagation();
            return;
        }
        if ks.modifiers.control && ks.key.eq_ignore_ascii_case("u") {
            self.value.clear();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        match ks.key.as_str() {
            "backspace" => {
                self.value.pop();
                cx.notify();
                cx.stop_propagation();
            }
            "escape" | "tab" | "enter" => {}
            _ => {
                if !ks.modifiers.control && !ks.modifiers.alt {
                    if let Some(ref ch) = ks.key_char {
                        if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                            self.value.push_str(ch);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    } else if ks.key.len() == 1 {
                        self.value.push_str(&ks.key);
                        cx.notify();
                        cx.stop_propagation();
                    }
                }
            }
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let display: SharedString = if self.value.is_empty() {
            self.placeholder.clone()
        } else if self.password {
            "•".repeat(self.value.chars().count()).into()
        } else {
            self.value.clone().into()
        };
        let is_empty = self.value.is_empty();

        div()
            .h(px(30.0))
            .w_full()
            .px(px(8.0))
            .rounded(px(5.0))
            .flex()
            .items_center()
            .border_1()
            .border_color(if focused { rgb(0x0284c7) } else { rgb(0x94a3b8) })
            .bg(rgb(0xffffff))
            .text_xs()
            .text_color(if is_empty { rgb(0x94a3b8) } else { rgb(0x0f172a) })
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_handle.focus(window);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(Self::on_key_down))
            .child(if focused && !is_empty {
                format!("{display}|")
            } else if focused {
                "|".to_string()
            } else {
                display.to_string()
            })
    }
}
