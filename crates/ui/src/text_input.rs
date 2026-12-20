use gpui::{
    Animation, AnimationExt, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, SharedString,
    Styled, Window, div, px, rgb, rgba,
};
use std::time::Duration;

pub struct TextInput {
    value: String,
    placeholder: SharedString,
    password: bool,
    focus_handle: FocusHandle,
    cursor: usize,
    selection_anchor: Option<usize>,
    dragging: bool,
    select_all_on_focus: bool,
    was_focused: bool,
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            password: false,
            focus_handle: cx.focus_handle(),
            cursor: 0,
            selection_anchor: None,
            dragging: false,
            select_all_on_focus: false,
            was_focused: false,
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self.cursor = self.value.chars().count();
        self.selection_anchor = None;
        self
    }

    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    pub fn with_select_all_on_focus(mut self) -> Self {
        self.select_all_on_focus = true;
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
        self.selection_anchor = None;
        self.dragging = false;
        cx.notify();
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let len = self.char_len();
        if len > 0 {
            self.selection_anchor = Some(0);
            self.cursor = len;
        } else {
            self.selection_anchor = None;
            self.cursor = 0;
        }
        self.dragging = false;
        cx.notify();
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    fn char_to_byte(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(self.value.len())
    }

    fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.selection_anchor?;
        if anchor == self.cursor {
            None
        } else {
            Some((anchor.min(self.cursor), anchor.max(self.cursor)))
        }
    }

    fn selected_text(&self) -> Option<&str> {
        let (s, e) = self.selection_range()?;
        let sb = self.char_to_byte(s);
        let eb = self.char_to_byte(e);
        Some(&self.value[sb..eb])
    }

    fn delete_selection(&mut self) -> bool {
        let Some((s, e)) = self.selection_range() else {
            return false;
        };
        let sb = self.char_to_byte(s);
        let eb = self.char_to_byte(e);
        self.value.replace_range(sb..eb, "");
        self.cursor = s;
        self.selection_anchor = None;
        true
    }

    fn insert_text(&mut self, text: &str) {
        self.delete_selection();
        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }
        let b = self.char_to_byte(self.cursor);
        self.value.insert_str(b, text);
        self.cursor += text.chars().count();
        self.selection_anchor = None;
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        if ctrl && ks.key.eq_ignore_ascii_case("a") {
            self.select_all(cx);
            cx.stop_propagation();
            return;
        }
        if ctrl && ks.key.eq_ignore_ascii_case("c") {
            if !self.password {
                if let Some(sel) = self.selected_text() {
                    let copied = sel.to_string();
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(copied);
                    }
                }
            }
            cx.stop_propagation();
            return;
        }
        if ctrl && ks.key.eq_ignore_ascii_case("x") {
            if let Some(sel) = self.selected_text() {
                if !self.password {
                    let copied = sel.to_string();
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(copied);
                    }
                }
                self.delete_selection();
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        if ctrl && ks.key.eq_ignore_ascii_case("v") {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                if let Ok(text) = cb.get_text() {
                    let cleaned = text.replace(['\r', '\n'], "");
                    if !cleaned.is_empty() {
                        self.insert_text(&cleaned);
                        cx.notify();
                    }
                }
            }
            cx.stop_propagation();
            return;
        }
        if ctrl && ks.key.eq_ignore_ascii_case("u") {
            self.value.clear();
            self.cursor = 0;
            self.selection_anchor = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }

        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }

        match ks.key.as_str() {
            "left" => {
                if ks.modifiers.shift {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = self.cursor.saturating_sub(1);
                } else if let Some((s, _)) = self.selection_range() {
                    self.cursor = s;
                    self.selection_anchor = None;
                } else {
                    self.cursor = self.cursor.saturating_sub(1);
                    self.selection_anchor = None;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                if ks.modifiers.shift {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = (self.cursor + 1).min(len);
                } else if let Some((_, e)) = self.selection_range() {
                    self.cursor = e;
                    self.selection_anchor = None;
                } else {
                    self.cursor = (self.cursor + 1).min(len);
                    self.selection_anchor = None;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                if ks.modifiers.shift {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = 0;
                } else {
                    self.cursor = 0;
                    self.selection_anchor = None;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                if ks.modifiers.shift {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(self.cursor);
                    }
                    self.cursor = len;
                } else {
                    self.cursor = len;
                    self.selection_anchor = None;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "backspace" => {
                if !self.delete_selection() && self.cursor > 0 {
                    let sb = self.char_to_byte(self.cursor - 1);
                    let eb = self.char_to_byte(self.cursor);
                    self.value.replace_range(sb..eb, "");
                    self.cursor -= 1;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "delete" => {
                if !self.delete_selection() && self.cursor < len {
                    let sb = self.char_to_byte(self.cursor);
                    let eb = self.char_to_byte(self.cursor + 1);
                    self.value.replace_range(sb..eb, "");
                }
                cx.notify();
                cx.stop_propagation();
            }
            "escape" | "tab" | "enter" => {}
            _ => {
                if !ctrl && !ks.modifiers.alt {
                    if let Some(ref ch) = ks.key_char {
                        if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                            self.insert_text(ch);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    } else if ks.key.len() == 1 {
                        let s = ks.key.clone();
                        self.insert_text(&s);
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
        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }
        if let Some(anchor) = self.selection_anchor {
            if anchor > len {
                self.selection_anchor = Some(len);
            }
        }

        if focused && !self.was_focused {
            self.was_focused = true;
            if self.select_all_on_focus && len > 0 {
                self.selection_anchor = Some(0);
                self.cursor = len;
            }
        } else if !focused {
            self.was_focused = false;
            self.dragging = false;
        }

        let is_empty = self.value.is_empty();
        let sel = self.selection_range();
        let show_caret = focused && sel.is_none();

        let make_caret = || {
            div()
                .w(px(1.5))
                .h(px(14.0))
                .flex_shrink_0()
                .with_animation(
                    "text-input-caret-blink",
                    Animation::new(Duration::from_millis(1000)).repeat(),
                    |el, delta| {
                        el.bg(if delta < 0.5 {
                            rgba(0x0284c7ff)
                        } else {
                            rgba(0x00000000)
                        })
                    },
                )
        };

        let content = if is_empty {
            let mut row = div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap();
            if show_caret {
                row = row.child(make_caret());
            }
            row.child(
                div()
                    .text_color(rgb(0x94a3b8))
                    .whitespace_nowrap()
                    .child(self.placeholder.clone()),
            )
        } else {
            let chars: Vec<char> = if self.password {
                vec!['•'; len]
            } else {
                self.value.chars().collect()
            };
            let mut row = div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap();

            for (idx, ch) in chars.iter().enumerate() {
                if show_caret && self.cursor == idx {
                    row = row.child(make_caret());
                }
                let is_selected = sel.is_some_and(|(s, e)| idx >= s && idx < e);
                let mut span = div()
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .text_color(rgb(if is_selected { 0x1d4ed8 } else { 0x0f172a }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let was_focused = this.focus_handle.is_focused(window);
                            this.focus_handle.focus(window);
                            if ev.click_count >= 2 {
                                this.was_focused = true;
                                this.select_all(cx);
                                return;
                            }
                            if !was_focused && this.select_all_on_focus && !this.value.is_empty() {
                                this.was_focused = true;
                                this.select_all(cx);
                                return;
                            }
                            this.was_focused = true;
                            if ev.modifiers.shift {
                                if this.selection_anchor.is_none() {
                                    this.selection_anchor = Some(this.cursor);
                                }
                                this.cursor = idx;
                            } else {
                                this.cursor = idx;
                                this.selection_anchor = Some(idx);
                            }
                            this.dragging = true;
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _window, cx| {
                        if this.dragging && ev.pressed_button == Some(MouseButton::Left) {
                            let target = idx + 1;
                            if this.cursor != target {
                                this.cursor = target;
                                cx.notify();
                            }
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                            if this.dragging {
                                this.dragging = false;
                                if this.selection_anchor == Some(this.cursor) {
                                    this.selection_anchor = None;
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .child(ch.to_string());
                if is_selected {
                    span = span.bg(rgb(0xbfdbfe));
                }
                row = row.child(span);
            }

            if show_caret && self.cursor == chars.len() {
                row = row.child(make_caret());
            }

            row.child(
                div()
                    .flex_1()
                    .min_w(px(6.0))
                    .h_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let was_focused = this.focus_handle.is_focused(window);
                            this.focus_handle.focus(window);
                            if ev.click_count >= 2 {
                                this.was_focused = true;
                                this.select_all(cx);
                                return;
                            }
                            if !was_focused && this.select_all_on_focus && !this.value.is_empty() {
                                this.was_focused = true;
                                this.select_all(cx);
                                return;
                            }
                            this.was_focused = true;
                            let end = this.char_len();
                            if ev.modifiers.shift {
                                if this.selection_anchor.is_none() {
                                    this.selection_anchor = Some(this.cursor);
                                }
                                this.cursor = end;
                            } else {
                                this.cursor = end;
                                this.selection_anchor = Some(end);
                            }
                            this.dragging = true;
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                        if this.dragging && ev.pressed_button == Some(MouseButton::Left) {
                            let end = this.char_len();
                            if this.cursor != end {
                                this.cursor = end;
                                cx.notify();
                            }
                        }
                    })),
            )
        };

        div()
            .h(px(30.0))
            .w_full()
            .px(px(8.0))
            .rounded(px(5.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .cursor_text()
            .border_1()
            .border_color(if focused { rgb(0x0284c7) } else { rgb(0x94a3b8) })
            .bg(rgb(0xffffff))
            .text_xs()
            .text_color(if is_empty { rgb(0x94a3b8) } else { rgb(0x0f172a) })
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    let was_focused = this.focus_handle.is_focused(window);
                    this.focus_handle.focus(window);
                    if ev.click_count >= 2 {
                        this.was_focused = true;
                        this.select_all(cx);
                        return;
                    }
                    if !was_focused && this.select_all_on_focus && !this.value.is_empty() {
                        this.was_focused = true;
                        this.select_all(cx);
                        return;
                    }
                    this.was_focused = true;
                    this.cursor = this.char_len();
                    this.selection_anchor = None;
                    this.dragging = false;
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                    if this.dragging {
                        this.dragging = false;
                        if this.selection_anchor == Some(this.cursor) {
                            this.selection_anchor = None;
                        }
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::on_key_down))
            .child(content)
    }
}
