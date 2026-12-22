use crate::input::keystroke_to_bytes_with_capslock;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config as AlacrittyConfig, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor, Processor, StdSyncHandler};
use gpui::{
    App, AsyncApp, Bounds, Context, Edges, ElementInputHandler, EntityInputHandler, FocusHandle,
    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Render, ScrollWheelEvent, SharedString, Styled, Task, TextRun,
    UTF16Selection, WeakEntity, Window, canvas, div, fill, point, px, rgb, size,
};
use hypershell_core::theme::{RgbColor, TerminalPalette};
use parking_lot::Mutex;
use std::io::{Read, Write};
use std::sync::Arc;
use std::thread;

#[derive(Clone, Copy)]
struct TermSize {
    cols: usize,
    rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }

    fn last_column(&self) -> Column {
        Column(self.cols.saturating_sub(1))
    }

    fn bottommost_line(&self) -> Line {
        Line(self.rows as i32 - 1)
    }

    fn topmost_line(&self) -> Line {
        Line(0)
    }
}

#[derive(Clone)]
struct TermEventProxy {
    stdin_writer: Arc<Mutex<Box<dyn Write + Send>>>,
    title_tx: flume::Sender<String>,
}

impl EventListener for TermEventProxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::PtyWrite(text) => {
                let mut writer = self.stdin_writer.lock();
                let _ = writer.write_all(text.as_bytes());
                let _ = writer.flush();
            }
            Event::Title(title) => {
                let _ = self.title_tx.send(title);
            }
            Event::ClipboardStore(_, text) => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(text);
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub struct TerminalOptions {
    pub cols: usize,
    pub rows: usize,
    pub font_family: Option<String>,
    pub font_size: f32,
    pub line_height_multiplier: f32,
    pub scrollback: usize,
    pub padding: Edges<Pixels>,
    pub palette: TerminalPalette,
}

impl TerminalOptions {
    pub fn with_palette(palette: TerminalPalette) -> Self {
        Self {
            cols: 100,
            rows: 30,
            font_family: None,
            font_size: 14.0,
            line_height_multiplier: 1.25,
            scrollback: 10_000,
            padding: Edges::all(px(10.0)),
            palette,
        }
    }
}

struct PaintGeometry {
    bounds: Bounds<Pixels>,
    cell_width: Pixels,
    cell_height: Pixels,
    resolved_font: SharedString,
}

pub struct NativeTerminalView {
    term: Arc<Mutex<Term<TermEventProxy>>>,
    _processor: Arc<Mutex<Processor<StdSyncHandler>>>,
    stdin_writer: Arc<Mutex<Box<dyn Write + Send>>>,
    focus_handle: FocusHandle,
    options: TerminalOptions,
    geometry: Arc<Mutex<PaintGeometry>>,
    selecting: bool,
    ime_marked: Option<String>,
    resize_callback: Option<Arc<dyn Fn(usize, usize) + Send + Sync>>,
    title_callback: Option<Box<dyn Fn(String, &mut Window, &mut Context<Self>)>>,
    title_rx: flume::Receiver<String>,
    transcript_file: Arc<Mutex<Option<std::fs::File>>>,
    recording_file: Arc<Mutex<Option<std::fs::File>>>,
    _reader_task: Task<()>,
}

fn rgb_to_hsla(c: RgbColor) -> Hsla {
    rgb(c.to_u32()).into()
}

fn resolve_ansi_color(color: AnsiColor, palette: &TerminalPalette) -> Hsla {
    match color {
        AnsiColor::Named(named) => match named {
            NamedColor::Black | NamedColor::DimBlack => rgb_to_hsla(palette.ansi[0]),
            NamedColor::Red | NamedColor::DimRed => rgb_to_hsla(palette.ansi[1]),
            NamedColor::Green | NamedColor::DimGreen => rgb_to_hsla(palette.ansi[2]),
            NamedColor::Yellow | NamedColor::DimYellow => rgb_to_hsla(palette.ansi[3]),
            NamedColor::Blue | NamedColor::DimBlue => rgb_to_hsla(palette.ansi[4]),
            NamedColor::Magenta | NamedColor::DimMagenta => rgb_to_hsla(palette.ansi[5]),
            NamedColor::Cyan | NamedColor::DimCyan => rgb_to_hsla(palette.ansi[6]),
            NamedColor::White | NamedColor::DimWhite => rgb_to_hsla(palette.ansi[7]),
            NamedColor::BrightBlack => rgb_to_hsla(palette.ansi[8]),
            NamedColor::BrightRed => rgb_to_hsla(palette.ansi[9]),
            NamedColor::BrightGreen => rgb_to_hsla(palette.ansi[10]),
            NamedColor::BrightYellow => rgb_to_hsla(palette.ansi[11]),
            NamedColor::BrightBlue => rgb_to_hsla(palette.ansi[12]),
            NamedColor::BrightMagenta => rgb_to_hsla(palette.ansi[13]),
            NamedColor::BrightCyan => rgb_to_hsla(palette.ansi[14]),
            NamedColor::BrightWhite => rgb_to_hsla(palette.ansi[15]),
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => {
                rgb_to_hsla(palette.foreground)
            }
            NamedColor::Background => rgb_to_hsla(palette.background),
            NamedColor::Cursor => rgb_to_hsla(palette.cursor),
        },
        AnsiColor::Spec(rgb_spec) => rgb_to_hsla(RgbColor(rgb_spec.r, rgb_spec.g, rgb_spec.b)),
        AnsiColor::Indexed(idx) => {
            if (idx as usize) < 16 {
                rgb_to_hsla(palette.ansi[idx as usize])
            } else if idx < 232 {
                let n = idx - 16;
                let r = (n / 36) % 6;
                let g = (n / 6) % 6;
                let b = n % 6;
                let to_byte = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                rgb_to_hsla(RgbColor(to_byte(r), to_byte(g), to_byte(b)))
            } else {
                let gray = 8 + (idx - 232) * 10;
                rgb_to_hsla(RgbColor(gray, gray, gray))
            }
        }
    }
}

fn detect_best_font(configured: Option<&str>, window: &Window) -> SharedString {
    if let Some(name) = configured {
        if !name.trim().is_empty() {
            return name.to_string().into();
        }
    }
    let available = window.text_system().all_font_names();
    let preferred: &[&str] = if cfg!(windows) {
        &[
            "CaskaydiaMono NFM",
            "CaskaydiaMono Nerd Font Mono",
            "CaskaydiaMono Nerd Font",
            "CaskaydiaCove NFM",
            "JetBrainsMono NFM",
            "JetBrainsMono Nerd Font Mono",
            "MesloLGS NF",
            "FiraCode Nerd Font Mono",
            "Cascadia Mono",
            "Cascadia Code",
            "Consolas",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "MesloLGS NF",
            "JetBrainsMono Nerd Font Mono",
            "JetBrains Mono",
            "SF Mono",
            "Menlo",
        ]
    } else {
        &[
            "JetBrainsMono Nerd Font Mono",
            "CaskaydiaMono Nerd Font Mono",
            "DejaVu Sans Mono",
            "monospace",
        ]
    };

    for candidate in preferred {
        if available.iter().any(|f| f.eq_ignore_ascii_case(candidate)) {
            return (*candidate).into();
        }
    }
    if cfg!(windows) {
        "Consolas".into()
    } else {
        "monospace".into()
    }
}

fn font_fallbacks() -> Option<FontFallbacks> {
    if cfg!(windows) {
        Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".to_string(),
            "Segoe UI Emoji".to_string(),
            "Cascadia Mono".to_string(),
            "Consolas".to_string(),
        ]))
    } else if cfg!(target_os = "macos") {
        Some(FontFallbacks::from_fonts(vec![
            "PingFang SC".to_string(),
            "Apple Color Emoji".to_string(),
            "Menlo".to_string(),
        ]))
    } else {
        Some(FontFallbacks::from_fonts(vec![
            "Noto Sans CJK SC".to_string(),
            "Noto Color Emoji".to_string(),
            "DejaVu Sans Mono".to_string(),
        ]))
    }
}

impl NativeTerminalView {
    pub fn new<W, R>(
        writer: W,
        mut reader: R,
        options: TerminalOptions,
        cx: &mut Context<Self>,
    ) -> Self
    where
        W: Write + Send + 'static,
        R: Read + Send + 'static,
    {
        let stdin_writer = Arc::new(Mutex::new(Box::new(writer) as Box<dyn Write + Send>));
        let (title_tx, title_rx) = flume::unbounded::<String>();
        let event_proxy = TermEventProxy {
            stdin_writer: stdin_writer.clone(),
            title_tx,
        };

        let mut alacritty_cfg = AlacrittyConfig::default();
        alacritty_cfg.scrolling_history = options.scrollback;

        let term = Arc::new(Mutex::new(Term::new(
            alacritty_cfg,
            &TermSize {
                cols: options.cols,
                rows: options.rows,
            },
            event_proxy,
        )));
        let processor = Arc::new(Mutex::new(Processor::<StdSyncHandler>::new()));
        let focus_handle = cx.focus_handle();

        let (bytes_tx, bytes_rx) = flume::unbounded::<Vec<u8>>();
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if bytes_tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                }
            }
        });

        let term_for_task = term.clone();
        let processor_for_task = processor.clone();
        let transcript_file: Arc<Mutex<Option<std::fs::File>>> = Arc::new(Mutex::new(None));
        let recording_file: Arc<Mutex<Option<std::fs::File>>> = Arc::new(Mutex::new(None));
        let transcript_for_task = transcript_file.clone();
        let recording_for_task = recording_file.clone();
        let reader_task = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Ok(first) = bytes_rx.recv_async().await {
                // Batch any immediately queued chunks to minimize lock/repaint churn on burst output.
                let mut combined = first;
                while let Ok(more) = bytes_rx.try_recv() {
                    combined.extend_from_slice(&more);
                    if combined.len() >= 64 * 1024 {
                        break;
                    }
                }
                if let Some(ref mut f) = *transcript_for_task.lock() {
                    let _ = f.write_all(&combined);
                    let _ = f.flush();
                }
                if let Some(ref mut f) = *recording_for_task.lock() {
                    let _ = f.write_all(&combined);
                    let _ = f.flush();
                }
                {
                    let mut term_guard = term_for_task.lock();
                    let mut proc_guard = processor_for_task.lock();
                    proc_guard.advance(&mut *term_guard, &combined);
                }
                if this.update(cx, |_view, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });

        let geometry = Arc::new(Mutex::new(PaintGeometry {
            bounds: Bounds::default(),
            cell_width: px(options.font_size * 0.6),
            cell_height: px(options.font_size * options.line_height_multiplier),
            resolved_font: options
                .font_family
                .clone()
                .unwrap_or_else(|| "Consolas".to_string())
                .into(),
        }));

        Self {
            term,
            _processor: processor,
            stdin_writer,
            focus_handle,
            options,
            geometry,
            selecting: false,
            ime_marked: None,
            resize_callback: None,
            title_callback: None,
            title_rx,
            transcript_file,
            recording_file,
            _reader_task: reader_task,
        }
    }

    pub fn with_resize_callback(
        mut self,
        callback: impl Fn(usize, usize) + Send + Sync + 'static,
    ) -> Self {
        self.resize_callback = Some(Arc::new(callback));
        self
    }

    pub fn with_title_callback(
        mut self,
        callback: impl Fn(String, &mut Window, &mut Context<Self>) + 'static,
    ) -> Self {
        self.title_callback = Some(Box::new(callback));
        self
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    pub fn set_palette(&mut self, palette: TerminalPalette, cx: &mut Context<Self>) {
        self.options.palette = palette;
        cx.notify();
    }

    pub fn set_font_size(&mut self, font_size: f32, cx: &mut Context<Self>) {
        self.options.font_size = font_size.clamp(10.0, 28.0);
        cx.notify();
    }

    pub fn resolved_font_name(&self) -> SharedString {
        self.geometry.lock().resolved_font.clone()
    }

    pub fn send_text(&self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    pub fn is_logging_transcript(&self) -> bool {
        self.transcript_file.lock().is_some()
    }

    pub fn set_transcript_file(&self, file: Option<std::fs::File>) {
        *self.transcript_file.lock() = file;
    }

    pub fn is_recording(&self) -> bool {
        self.recording_file.lock().is_some()
    }

    pub fn set_recording_file(&self, file: Option<std::fs::File>) {
        *self.recording_file.lock() = file;
    }

    fn write_bytes(&self, bytes: &[u8]) {
        let mut writer = self.stdin_writer.lock();
        let _ = writer.write_all(bytes);
        let _ = writer.flush();
    }

    fn copy_selection(&self) -> bool {
        let selected = {
            let term = self.term.lock();
            term.selection_to_string()
        };
        if let Some(text) = selected {
            if !text.is_empty() {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(text);
                    return true;
                }
            }
        }
        false
    }

    fn paste_clipboard(&self) {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            return;
        };
        let Ok(text) = cb.get_text() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        if bracketed {
            let mut payload = Vec::with_capacity(text.len() + 12);
            payload.extend_from_slice(b"\x1b[200~");
            payload.extend_from_slice(text.as_bytes());
            payload.extend_from_slice(b"\x1b[201~");
            self.write_bytes(&payload);
        } else {
            self.write_bytes(text.as_bytes());
        }
    }

    fn pixel_to_grid_point(&self, pos: gpui::Point<Pixels>) -> (Point, Side) {
        let geom = self.geometry.lock();
        let rel_x: f32 = (pos.x - geom.bounds.origin.x - self.options.padding.left).into();
        let rel_y: f32 = (pos.y - geom.bounds.origin.y - self.options.padding.top).into();
        let cw: f32 = geom.cell_width.into();
        let ch: f32 = geom.cell_height.into();
        let cw = cw.max(1.0);
        let ch = ch.max(1.0);

        let term = self.term.lock();
        let cols = term.columns();
        let rows = term.screen_lines();
        let display_offset = term.grid().display_offset() as i32;

        let col_f = (rel_x / cw).max(0.0);
        let col = (col_f as usize).min(cols.saturating_sub(1));
        let side = if col_f.fract() < 0.5 {
            Side::Left
        } else {
            Side::Right
        };
        let row = ((rel_y / ch).max(0.0) as usize).min(rows.saturating_sub(1));
        let line = Line(row as i32 - display_offset);
        (Point::new(line, Column(col)), side)
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mods = &event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();

        // Copy: Ctrl+Shift+C, or Ctrl+C when text is selected
        if mods.control && key.eq_ignore_ascii_case("c") {
            let has_selection = self
                .term
                .lock()
                .selection_to_string()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if mods.shift || has_selection {
                if self.copy_selection() {
                    self.term.lock().selection = None;
                    cx.notify();
                }
                return;
            }
        }

        // Paste: Ctrl+Shift+V or Ctrl+V
        if mods.control && key.eq_ignore_ascii_case("v") {
            self.paste_clipboard();
            self.term.lock().scroll_display(Scroll::Bottom);
            cx.notify();
            return;
        }

        // Font zoom: Ctrl+= / Ctrl+- / Ctrl+0
        if mods.control && !mods.alt {
            if key == "=" || key == "+" {
                self.set_font_size(self.options.font_size + 1.0, cx);
                return;
            }
            if key == "-" {
                self.set_font_size(self.options.font_size - 1.0, cx);
                return;
            }
            if key == "0" {
                self.set_font_size(14.0, cx);
                return;
            }
        }

        // PageUp / PageDown with Shift scrolls history
        if mods.shift && key == "pageup" {
            self.term.lock().scroll_display(Scroll::PageUp);
            cx.notify();
            return;
        }
        if mods.shift && key == "pagedown" {
            self.term.lock().scroll_display(Scroll::PageDown);
            cx.notify();
            return;
        }

        let is_special_or_mod = mods.control
            || mods.alt
            || mods.platform
            || matches!(
                key,
                "enter"
                    | "backspace"
                    | "tab"
                    | "escape"
                    | "up"
                    | "down"
                    | "left"
                    | "right"
                    | "home"
                    | "end"
                    | "insert"
                    | "delete"
                    | "pageup"
                    | "pagedown"
                    | "f1"
                    | "f2"
                    | "f3"
                    | "f4"
                    | "f5"
                    | "f6"
                    | "f7"
                    | "f8"
                    | "f9"
                    | "f10"
                    | "f11"
                    | "f12"
            );

        if is_special_or_mod {
            let mode = {
                let mut term = self.term.lock();
                if term.grid().display_offset() > 0 {
                    term.scroll_display(Scroll::Bottom);
                }
                term.selection = None;
                *term.mode()
            };
            let capslock_on = window.capslock().on;
            if let Some(bytes) =
                keystroke_to_bytes_with_capslock(&event.keystroke, mode, capslock_on)
            {
                self.write_bytes(&bytes);
                cx.stop_propagation();
                cx.notify();
            }
        }
        // Normal printable keys and IME input are intentionally left unhandled here so GPUI's
        // Windows WM_CHAR / WM_IME_COMPOSITION pipeline delivers them via EntityInputHandler.
    }

    fn on_left_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        let (pt, side) = self.pixel_to_grid_point(event.position);
        let sel_type = match event.click_count {
            2 => SelectionType::Semantic,
            3 => SelectionType::Lines,
            _ => SelectionType::Simple,
        };
        let mut term = self.term.lock();
        term.selection = Some(Selection::new(sel_type, pt, side));
        self.selecting = true;
        cx.notify();
    }

    fn on_right_mouse_down(
        &mut self,
        _event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        if self.copy_selection() {
            self.term.lock().selection = None;
        } else {
            self.paste_clipboard();
        }
        cx.notify();
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.selecting {
            return;
        }
        let (pt, side) = self.pixel_to_grid_point(event.position);
        let mut term = self.term.lock();
        if let Some(ref mut sel) = term.selection {
            sel.update(pt, side);
        }
        cx.notify();
    }

    fn on_left_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.selecting {
            return;
        }
        self.selecting = false;
        let mut term = self.term.lock();
        if term
            .selection_to_string()
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            term.selection = None;
        }
        cx.notify();
    }

    fn on_scroll_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cell_h = self.geometry.lock().cell_height;
        let delta_y: f32 = event.delta.pixel_delta(cell_h).y.into();
        let ch: f32 = cell_h.into();
        let lines = if delta_y.abs() < 0.01 {
            0
        } else {
            let step = (delta_y / ch.max(1.0)).round() as i32;
            if step == 0 {
                if delta_y > 0.0 { 3 } else { -3 }
            } else {
                step * 3
            }
        };
        if lines != 0 {
            self.term.lock().scroll_display(Scroll::Delta(lines));
            cx.notify();
        }
    }
}

impl EntityInputHandler for NativeTerminalView {
    fn text_for_range(
        &mut self,
        range_utf16: std::ops::Range<usize>,
        adjusted_range: &mut Option<std::ops::Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let marked = self.ime_marked.as_deref().unwrap_or("");
        let u16_len = marked.encode_utf16().count();
        let s = range_utf16.start.min(u16_len);
        let e = range_utf16.end.min(u16_len);
        adjusted_range.replace(s..e);
        Some(marked.to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let u16_len = self
            .ime_marked
            .as_deref()
            .map(|s| s.encode_utf16().count())
            .unwrap_or(0);
        Some(UTF16Selection {
            range: u16_len..u16_len,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<std::ops::Range<usize>> {
        self.ime_marked
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| 0..s.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.ime_marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<std::ops::Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ime_marked = None;
        if !text.is_empty() {
            {
                let mut term = self.term.lock();
                if term.grid().display_offset() > 0 {
                    term.scroll_display(Scroll::Bottom);
                }
                term.selection = None;
            }
            self.write_bytes(text.as_bytes());
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<std::ops::Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<std::ops::Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ime_marked = if new_text.is_empty() {
            None
        } else {
            Some(new_text.to_string())
        };
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: std::ops::Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let geom = self.geometry.lock();
        let cw: f32 = geom.cell_width.into();
        let ch: f32 = geom.cell_height.into();
        let cursor = self.term.lock().renderable_content().cursor;
        let cx_pos = element_bounds.left()
            + self.options.padding.left
            + px(cursor.point.column.0 as f32 * cw);
        let cy_pos = element_bounds.top()
            + self.options.padding.top
            + px(cursor.point.line.0.max(0) as f32 * ch);
        Some(Bounds::new(point(cx_pos, cy_pos), size(geom.cell_width, geom.cell_height)))
    }

    fn character_index_for_point(
        &mut self,
        _pt: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(0)
    }
}

impl Render for NativeTerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        while let Ok(title) = self.title_rx.try_recv() {
            if let Some(ref cb) = self.title_callback {
                cb(title, window, cx);
            }
        }

        let term_arc = self.term.clone();
        let geom_arc = self.geometry.clone();
        let resize_cb = self.resize_callback.clone();
        let options = self.options.clone();
        let bg_u32 = options.palette.background.to_u32();
        let focus_handle_ime = self.focus_handle.clone();
        let entity_ime = cx.entity().clone();
        let ime_marked_text = self.ime_marked.clone();

        div()
            .size_full()
            .bg(rgb(bg_u32))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_left_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_right_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_left_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
            .child(
                canvas(
                    move |bounds, _window, _cx| bounds,
                    move |bounds, _, window: &mut Window, cx: &mut App| {
                        window.handle_input(
                            &focus_handle_ime,
                            ElementInputHandler::new(bounds, entity_ime.clone()),
                            cx,
                        );
                        let resolved_font =
                            detect_best_font(options.font_family.as_deref(), window);
                        let fallbacks = font_fallbacks();
                        let font_size = px(options.font_size);

                        let base_font = Font {
                            family: resolved_font.clone(),
                            features: FontFeatures::default(),
                            fallbacks: fallbacks.clone(),
                            weight: FontWeight::NORMAL,
                            style: FontStyle::Normal,
                        };
                        let measure_run = TextRun {
                            len: 1,
                            font: base_font.clone(),
                            color: gpui::white(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let shaped_m = window.text_system().shape_line(
                            SharedString::from("M"),
                            font_size,
                            &[measure_run],
                            None,
                        );
                        let cell_w_f32: f32 = shaped_m.width.into();
                        let cell_w = px(cell_w_f32.max(options.font_size * 0.55));
                        let cell_h = px((options.font_size * options.line_height_multiplier).max(12.0));

                        {
                            let mut geom = geom_arc.lock();
                            geom.bounds = bounds;
                            geom.cell_width = cell_w;
                            geom.cell_height = cell_h;
                            geom.resolved_font = resolved_font.clone();
                        }

                        let avail_w: f32 = (bounds.size.width
                            - options.padding.left
                            - options.padding.right)
                            .into();
                        let avail_h: f32 = (bounds.size.height
                            - options.padding.top
                            - options.padding.bottom)
                            .into();
                        let cw_f32: f32 = cell_w.into();
                        let ch_f32: f32 = cell_h.into();
                        let cols = ((avail_w / cw_f32) as usize).max(2);
                        let rows = ((avail_h / ch_f32) as usize).max(2);

                        let mut resized = false;
                        {
                            let mut term = term_arc.lock();
                            if cols != term.columns() || rows != term.screen_lines() {
                                term.resize(TermSize { cols, rows });
                                resized = true;
                            }
                        }
                        if resized {
                            if let Some(ref cb) = resize_cb {
                                let cb_clone = cb.clone();
                                std::thread::spawn(move || cb_clone(cols, rows));
                            }
                        }
                        let term = term_arc.lock();

                        let palette = &options.palette;
                        let bg_hsla = rgb_to_hsla(palette.background);
                        let sel_hsla = rgb_to_hsla(palette.selection_bg);

                        // Paint terminal background
                        window.paint_quad(fill(bounds, bg_hsla));

                        let content = term.renderable_content();
                        let display_offset = content.display_offset as i32;
                        let selection_range = content.selection;
                        let cursor = content.cursor;
                        let origin_x = bounds.origin.x + options.padding.left;
                        let origin_y = bounds.origin.y + options.padding.top;

                        // Paint cells
                        for indexed in content.display_iter {
                            let pt = indexed.point;
                            let cell = indexed.cell;
                            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                                continue;
                            }

                            let screen_row = pt.line.0 + display_offset;
                            if screen_row < 0 || screen_row >= rows as i32 {
                                continue;
                            }

                            let col_idx = pt.column.0;
                            let cell_span = if cell.flags.contains(Flags::WIDE_CHAR) {
                                2.0
                            } else {
                                1.0
                            };
                            let x = origin_x + px(col_idx as f32 * cw_f32);
                            let y = origin_y + px(screen_row as f32 * ch_f32);
                            let cell_rect = Bounds::new(
                                point(x, y),
                                size(px(cw_f32 * cell_span), cell_h),
                            );

                            let selected = selection_range
                                .as_ref()
                                .map(|r| {
                                    let p = pt;
                                    if p.line < r.start.line || p.line > r.end.line {
                                        false
                                    } else if r.start.line == r.end.line {
                                        p.column >= r.start.column && p.column <= r.end.column
                                    } else if p.line == r.start.line {
                                        p.column >= r.start.column
                                    } else if p.line == r.end.line {
                                        p.column <= r.end.column
                                    } else {
                                        true
                                    }
                                })
                                .unwrap_or(false);

                            let mut fg = resolve_ansi_color(cell.fg, palette);
                            let mut bg = resolve_ansi_color(cell.bg, palette);
                            if cell.flags.contains(Flags::INVERSE) {
                                std::mem::swap(&mut fg, &mut bg);
                            }

                            if selected {
                                window.paint_quad(fill(cell_rect, sel_hsla));
                            } else if bg != bg_hsla {
                                window.paint_quad(fill(cell_rect, bg));
                            }

                            let ch = cell.c;
                            if ch != ' ' && ch != '\0' {
                                let mut glyph = String::with_capacity(4);
                                glyph.push(ch);
                                if let Some(zerowidth) = cell.zerowidth() {
                                    for zw in zerowidth {
                                        glyph.push(*zw);
                                    }
                                }
                                let run = TextRun {
                                    len: glyph.len(),
                                    font: Font {
                                        family: resolved_font.clone(),
                                        features: FontFeatures::default(),
                                        fallbacks: fallbacks.clone(),
                                        weight: if cell.flags.contains(Flags::BOLD) {
                                            FontWeight::BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        },
                                        style: if cell.flags.contains(Flags::ITALIC) {
                                            FontStyle::Italic
                                        } else {
                                            FontStyle::Normal
                                        },
                                    },
                                    color: fg,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                let shaped = window.text_system().shape_line(
                                    SharedString::from(glyph),
                                    font_size,
                                    &[run],
                                    None,
                                );
                                let _ = shaped.paint(point(x, y), cell_h, window, cx);
                            }
                        }

                        // Paint cursor when at bottom (not scrolled back)
                        if display_offset == 0 {
                            let cur_row = cursor.point.line.0;
                            if cur_row >= 0 && cur_row < rows as i32 {
                                let cx_pos = origin_x + px(cursor.point.column.0 as f32 * cw_f32);
                                let cy_pos = origin_y + px(cur_row as f32 * ch_f32);
                                let cursor_rect = Bounds::new(
                                    point(cx_pos, cy_pos),
                                    size(px(2.5), cell_h),
                                );
                                window.paint_quad(fill(cursor_rect, rgb_to_hsla(palette.cursor)));
                                if let Some(ref preedit) = ime_marked_text {
                                    if !preedit.is_empty() {
                                        let run = TextRun {
                                            len: preedit.len(),
                                            font: base_font.clone(),
                                            color: rgb_to_hsla(palette.foreground),
                                            background_color: Some(rgb_to_hsla(palette.selection_bg)),
                                            underline: Some(gpui::UnderlineStyle {
                                                thickness: px(1.5),
                                                color: Some(rgb_to_hsla(palette.cursor)),
                                                wavy: false,
                                            }),
                                            strikethrough: None,
                                        };
                                        let shaped_ime = window.text_system().shape_line(
                                            SharedString::from(preedit.clone()),
                                            font_size,
                                            &[run],
                                            None,
                                        );
                                        let _ = shaped_ime.paint(
                                            point(cx_pos, cy_pos),
                                            cell_h,
                                            window,
                                            cx,
                                        );
                                    }
                                }
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
}
