use gpui::{AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px, rgb};

pub struct SimpleTooltip {
    text: SharedString,
    bg: u32,
    border: u32,
    fg: u32,
}

impl Render for SimpleTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(5.0))
            .bg(rgb(self.bg))
            .border_1()
            .border_color(rgb(self.border))
            .shadow_md()
            .text_xs()
            .text_color(rgb(self.fg))
            .child(self.text.clone())
    }
}

/// Build a GPUI tooltip closure styled for the current theme.
pub fn text_tooltip(
    label: impl Into<SharedString>,
    bg: u32,
    border: u32,
    fg: u32,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = label.into();
    move |_window: &mut Window, cx: &mut App| {
        let t = text.clone();
        cx.new(|_| SimpleTooltip {
            text: t,
            bg,
            border,
            fg,
        })
        .into()
    }
}
