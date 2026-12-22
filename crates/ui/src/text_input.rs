use gpui::{
    Animation, AnimationExt, App, Bounds, Context, DispatchPhase, ElementInputHandler,
    EntityInputHandler, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, ShapedLine, SharedString, Styled, TextRun, UTF16Selection, Window, canvas, div, fill,
    point, px, rgb, rgba, size,
};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

fn rgb_hsla(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub struct TextInput {
    value: String,
    placeholder: SharedString,
    password: bool,
    focus_handle: FocusHandle,
    cursor: usize,
    selection_anchor: Option<usize>,
    marked_range: Option<Range<usize>>,
    dragging: bool,
    select_all_on_focus: bool,
    compact_height: Option<f32>,
    was_focused: bool,
    scroll_x: f32,
    last_shaped: Option<ShapedLine>,
    last_display: String,
    text_bounds: Rc<RefCell<Bounds<Pixels>>>,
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
            marked_range: None,
            dragging: false,
            select_all_on_focus: false,
            compact_height: None,
            was_focused: false,
            scroll_x: 0.0,
            last_shaped: None,
            last_display: String::new(),
            text_bounds: Rc::new(RefCell::new(Bounds::default())),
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

    pub fn with_compact_height(mut self, height: f32) -> Self {
        self.compact_height = Some(height);
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
        self.selection_anchor = None;
        self.marked_range = None;
        self.dragging = false;
        self.scroll_x = 0.0;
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

    fn char_to_byte(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(text.len())
    }

    fn byte_to_char(text: &str, byte_idx: usize) -> usize {
        let clamped = byte_idx.min(text.len());
        let mut safe = clamped;
        while safe > 0 && !text.is_char_boundary(safe) {
            safe -= 1;
        }
        text[..safe].chars().count()
    }

    fn char_to_utf16(&self, char_idx: usize) -> usize {
        self.value
            .chars()
            .take(char_idx)
            .map(|c| c.len_utf16())
            .sum()
    }

    fn utf16_to_char(&self, utf16_offset: usize) -> usize {
        let mut u16_acc = 0usize;
        let mut char_idx = 0usize;
        for c in self.value.chars() {
            if u16_acc >= utf16_offset {
                break;
            }
            u16_acc += c.len_utf16();
            char_idx += 1;
        }
        char_idx
    }

    fn index_for_mouse_x(&self, mouse_x: Pixels) -> usize {
        let len = self.char_len();
        if len == 0 {
            return 0;
        }
        let bounds = *self.text_bounds.borrow();
        let rel_x_f32: f32 = (mouse_x - bounds.left()).into();
        let content_x = rel_x_f32 + self.scroll_x;
        if content_x <= 0.0 {
            return 0;
        }
        if let Some(ref shaped) = self.last_shaped {
            let total_w: f32 = shaped.width.into();
            if content_x >= total_w {
                return len;
            }
            let byte_idx = shaped.closest_index_for_x(px(content_x));
            Self::byte_to_char(&self.last_display, byte_idx).min(len)
        } else {
            len
        }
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
        let sb = Self::char_to_byte(&self.value, s);
        let eb = Self::char_to_byte(&self.value, e);
        Some(&self.value[sb..eb])
    }

    fn delete_selection(&mut self) -> bool {
        let Some((s, e)) = self.selection_range() else {
            return false;
        };
        let sb = Self::char_to_byte(&self.value, s);
        let eb = Self::char_to_byte(&self.value, e);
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
        let b = Self::char_to_byte(&self.value, self.cursor);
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
            self.scroll_x = 0.0;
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
                    let sb = Self::char_to_byte(&self.value, self.cursor - 1);
                    let eb = Self::char_to_byte(&self.value, self.cursor);
                    self.value.replace_range(sb..eb, "");
                    self.cursor -= 1;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "delete" => {
                if !self.delete_selection() && self.cursor < len {
                    let sb = Self::char_to_byte(&self.value, self.cursor);
                    let eb = Self::char_to_byte(&self.value, self.cursor + 1);
                    self.value.replace_range(sb..eb, "");
                }
                cx.notify();
                cx.stop_propagation();
            }
            "escape" | "tab" | "enter" => {}
            _ => {
                // Printable characters and IME composition flow through EntityInputHandler
                // via GPUI's native WM_CHAR / WM_IME_COMPOSITION pipeline.
            }
        }
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.utf16_to_char(range_utf16.start);
        let end = self.utf16_to_char(range_utf16.end);
        let sb = Self::char_to_byte(&self.value, start);
        let eb = Self::char_to_byte(&self.value, end);
        adjusted_range.replace(self.char_to_utf16(start)..self.char_to_utf16(end));
        Some(self.value[sb..eb].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (start, end, reversed) = if let Some((s, e)) = self.selection_range() {
            (s, e, self.selection_anchor.is_some_and(|a| a > self.cursor))
        } else {
            (self.cursor, self.cursor, false)
        };
        Some(UTF16Selection {
            range: self.char_to_utf16(start)..self.char_to_utf16(end),
            reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|r| self.char_to_utf16(r.start)..self.char_to_utf16(r.end))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cleaned = text.replace(['\r', '\n'], "");
        let target_range = if let Some(r) = range_utf16 {
            Some(self.utf16_to_char(r.start)..self.utf16_to_char(r.end))
        } else if let Some(mr) = self.marked_range.take() {
            Some(mr)
        } else {
            self.selection_range().map(|(s, e)| s..e)
        };
        self.marked_range = None;

        let insert_at = if let Some(r) = target_range {
            let s = r.start.min(self.char_len());
            let e = r.end.min(self.char_len());
            let sb = Self::char_to_byte(&self.value, s);
            let eb = Self::char_to_byte(&self.value, e);
            self.value.replace_range(sb..eb, &cleaned);
            s
        } else {
            let s = self.cursor.min(self.char_len());
            let b = Self::char_to_byte(&self.value, s);
            self.value.insert_str(b, &cleaned);
            s
        };
        self.cursor = insert_at + cleaned.chars().count();
        self.selection_anchor = None;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target_range = if let Some(r) = range_utf16 {
            Some(self.utf16_to_char(r.start)..self.utf16_to_char(r.end))
        } else if let Some(mr) = self.marked_range.clone() {
            Some(mr)
        } else {
            self.selection_range().map(|(s, e)| s..e)
        };

        let insert_at = if let Some(r) = target_range {
            let s = r.start.min(self.char_len());
            let e = r.end.min(self.char_len());
            let sb = Self::char_to_byte(&self.value, s);
            let eb = Self::char_to_byte(&self.value, e);
            self.value.replace_range(sb..eb, new_text);
            s
        } else {
            let s = self.cursor.min(self.char_len());
            let b = Self::char_to_byte(&self.value, s);
            self.value.insert_str(b, new_text);
            s
        };

        let new_chars = new_text.chars().count();
        if new_chars > 0 {
            self.marked_range = Some(insert_at..insert_at + new_chars);
        } else {
            self.marked_range = None;
        }
        if let Some(sel_u16) = new_selected_range_utf16 {
            let rel_u16_end = sel_u16.end;
            let mut u16_acc = 0usize;
            let mut rel_chars = 0usize;
            for c in new_text.chars() {
                if u16_acc >= rel_u16_end {
                    break;
                }
                u16_acc += c.len_utf16();
                rel_chars += 1;
            }
            self.cursor = insert_at + rel_chars;
        } else {
            self.cursor = insert_at + new_chars;
        }
        self.selection_anchor = None;
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let start_char = self.utf16_to_char(range_utf16.start);
        let x_f32: f32 = if let Some(ref sh) = self.last_shaped {
            let sb = Self::char_to_byte(&self.last_display, start_char);
            sh.x_for_index(sb).into()
        } else {
            0.0
        };
        let left = (x_f32 - self.scroll_x).max(0.0);
        Some(Bounds::new(
            point(element_bounds.left() + px(left), element_bounds.top()),
            size(px(2.0), element_bounds.size.height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        pt: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let ch_idx = self.index_for_mouse_x(pt.x);
        Some(self.char_to_utf16(ch_idx))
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

        let display_text: String = if is_empty {
            self.placeholder.to_string()
        } else if self.password {
            "•".repeat(len)
        } else {
            self.value.clone()
        };

        // Shape the entire line once using GPUI's native text system
        let font = window.text_style().font();
        let font_size = px(12.0);
        let line_height = px(18.0);
        let normal_color = if is_empty {
            rgb_hsla(0x94a3b8)
        } else {
            rgb_hsla(0x0f172a)
        };
        let selected_color = rgb_hsla(0x1d4ed8);

        let mut runs: Vec<TextRun> = Vec::new();
        if !display_text.is_empty() {
            if !is_empty {
                if let Some((s, e)) = sel {
                    let sb = Self::char_to_byte(&display_text, s);
                    let eb = Self::char_to_byte(&display_text, e);
                    if sb > 0 {
                        runs.push(TextRun {
                            len: sb,
                            font: font.clone(),
                            color: normal_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        });
                    }
                    if eb > sb {
                        runs.push(TextRun {
                            len: eb - sb,
                            font: font.clone(),
                            color: selected_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        });
                    }
                    if eb < display_text.len() {
                        runs.push(TextRun {
                            len: display_text.len() - eb,
                            font: font.clone(),
                            color: normal_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        });
                    }
                } else {
                    runs.push(TextRun {
                        len: display_text.len(),
                        font: font.clone(),
                        color: normal_color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
            } else {
                runs.push(TextRun {
                    len: display_text.len(),
                    font: font.clone(),
                    color: normal_color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                });
            }
        }

        let shaped: Option<ShapedLine> = if display_text.is_empty() {
            None
        } else {
            Some(window.text_system().shape_line(
                SharedString::from(display_text.clone()),
                font_size,
                &runs,
                None,
            ))
        };

        let cursor_x_f32: f32 = if is_empty {
            0.0
        } else if let Some(ref sh) = shaped {
            let cb = Self::char_to_byte(&display_text, self.cursor);
            sh.x_for_index(cb).into()
        } else {
            0.0
        };

        // Keep caret inside the visible viewport horizontally
        let viewport_w: f32 = (*self.text_bounds.borrow()).size.width.into();
        if viewport_w > 4.0 {
            let total_w: f32 = shaped
                .as_ref()
                .map(|sh| -> f32 { sh.width.into() })
                .unwrap_or(0.0);
            if total_w <= viewport_w {
                self.scroll_x = 0.0;
            } else {
                if cursor_x_f32 < self.scroll_x {
                    self.scroll_x = cursor_x_f32;
                } else if cursor_x_f32 > self.scroll_x + viewport_w - 2.0 {
                    self.scroll_x = cursor_x_f32 - viewport_w + 2.0;
                }
                let max_scroll = (total_w - viewport_w + 4.0).max(0.0);
                self.scroll_x = self.scroll_x.clamp(0.0, max_scroll);
            }
        }

        let sel_rect_x: Option<(f32, f32)> = if !is_empty {
            if let (Some((s, e)), Some(sh)) = (sel, &shaped) {
                let sb = Self::char_to_byte(&display_text, s);
                let eb = Self::char_to_byte(&display_text, e);
                let x0: f32 = sh.x_for_index(sb).into();
                let x1: f32 = sh.x_for_index(eb).into();
                Some((x0, x1))
            } else {
                None
            }
        } else {
            None
        };

        self.last_shaped = shaped.clone();
        self.last_display = if is_empty {
            String::new()
        } else {
            display_text
        };

        let scroll_x = self.scroll_x;
        let bounds_cell = self.text_bounds.clone();
        let is_dragging = self.dragging;
        let entity = cx.entity().clone();
        let focus_handle_for_ime = self.focus_handle.clone();
        let caret_left = (cursor_x_f32 - scroll_x).max(0.0);

        let text_canvas = canvas(
            move |bounds, _window, _cx| {
                *bounds_cell.borrow_mut() = bounds;
                bounds
            },
            move |bounds, _, window: &mut Window, cx: &mut App| {
                window.handle_input(
                    &focus_handle_for_ime,
                    ElementInputHandler::new(bounds, entity.clone()),
                    cx,
                );
                let y_offset = ((bounds.size.height - line_height) * 0.5).max(px(0.0));
                let text_top = bounds.top() + y_offset;

                // Selection highlight background
                if let Some((x0, x1)) = sel_rect_x {
                    let left = (x0 - scroll_x).max(0.0);
                    let right = (x1 - scroll_x).min(bounds.size.width.into());
                    if right > left {
                        let sel_bounds = Bounds::new(
                            point(bounds.left() + px(left), text_top),
                            size(px(right - left), line_height),
                        );
                        window.paint_quad(fill(sel_bounds, rgb_hsla(0xbfdbfe)));
                    }
                }

                // Paint the entire shaped line in one pass
                if let Some(ref sh) = shaped {
                    let _ = sh.paint(
                        point(bounds.left() - px(scroll_x), text_top),
                        line_height,
                        window,
                        cx,
                    );
                }

                // Register window-wide drag listeners while dragging so moving outside
                // the left/right edges smoothly selects to index 0 or len and mouse-up always ends drag
                if is_dragging {
                    let entity_move = entity.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _window, cx| {
                        if phase == DispatchPhase::Bubble {
                            entity_move.update(cx, |this, cx| {
                                if this.dragging {
                                    if ev.pressed_button == Some(MouseButton::Left) {
                                        let idx = this.index_for_mouse_x(ev.position.x);
                                        if this.cursor != idx {
                                            this.cursor = idx;
                                            cx.notify();
                                        }
                                    } else {
                                        this.dragging = false;
                                        if this.selection_anchor == Some(this.cursor) {
                                            this.selection_anchor = None;
                                        }
                                        cx.notify();
                                    }
                                }
                            });
                        }
                    });
                    let entity_up = entity.clone();
                    window.on_mouse_event(move |ev: &MouseUpEvent, phase, _window, cx| {
                        if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left {
                            entity_up.update(cx, |this, cx| {
                                if this.dragging {
                                    this.dragging = false;
                                    if this.selection_anchor == Some(this.cursor) {
                                        this.selection_anchor = None;
                                    }
                                    cx.notify();
                                }
                            });
                        }
                    });
                }
            },
        )
        .size_full();

        let mut inner = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(text_canvas);

        let box_h = self.compact_height.unwrap_or(30.0);
        let box_px = if self.compact_height.is_some() { 4.0 } else { 8.0 };
        let caret_top = ((box_h - 14.0) * 0.5).max(1.0);

        if show_caret {
            inner = inner.child(
                div()
                    .absolute()
                    .left(px(caret_left))
                    .top(px(caret_top))
                    .w(px(1.5))
                    .h(px(14.0))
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
                    ),
            );
        }

        div()
            .h(px(box_h))
            .w_full()
            .px(px(box_px))
            .rounded(px(if self.compact_height.is_some() { 4.0 } else { 5.0 }))
            .flex()
            .items_center()
            .overflow_hidden()
            .cursor_text()
            .border_1()
            .border_color(if focused { rgb(0x0284c7) } else { rgb(0x94a3b8) })
            .bg(rgb(0xffffff))
            .text_xs()
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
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
                    let idx = this.index_for_mouse_x(ev.position.x);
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
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                if this.dragging {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let idx = this.index_for_mouse_x(ev.position.x);
                        if this.cursor != idx {
                            this.cursor = idx;
                            cx.notify();
                        }
                    } else {
                        this.dragging = false;
                        if this.selection_anchor == Some(this.cursor) {
                            this.selection_anchor = None;
                        }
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
            .on_key_down(cx.listener(Self::on_key_down))
            .child(inner)
    }
}
