use crate::icons::{ICON_CLOSE, icon};
use crate::workspace::HyperShellWorkspace;
use gpui::{
    Animation, AnimationExt, Context, Div, FontWeight, InteractiveElement,
    MouseButton, ParentElement, Styled, div, ease_out_quint, px, relative, rgb,
};
use hypershell_core::AppTheme;
use std::time::Duration;

pub const TOAST_DURATION_MS: u64 = 3000;
const MAX_VISIBLE_TOASTS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub level: ToastLevel,
    pub title: String,
    pub message: String,
}

impl HyperShellWorkspace {
    pub(crate) fn push_toast(
        &mut self,
        level: ToastLevel,
        title: impl Into<String>,
        message: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toasts.push(ToastItem {
            id,
            level,
            title: title.into(),
            message: message.into(),
        });
        if self.toasts.len() > MAX_VISIBLE_TOASTS {
            let overflow = self.toasts.len() - MAX_VISIBLE_TOASTS;
            self.toasts.drain(0..overflow);
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(TOAST_DURATION_MS))
                .await;
            let _ = this.update(cx, |this, cx| {
                let before = this.toasts.len();
                this.toasts.retain(|t| t.id != id);
                if this.toasts.len() != before {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != id);
        if self.toasts.len() != before {
            cx.notify();
        }
    }

    pub(crate) fn render_toasts(&self, theme: &AppTheme, cx: &mut Context<Self>) -> Option<Div> {
        if self.toasts.is_empty() {
            return None;
        }

        let theme_copy = *theme;
        let mut stack = div()
            .absolute()
            .right(px(14.0))
            .bottom(px(34.0))
            .w(px(340.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        for toast in &self.toasts {
            let toast_id = toast.id;
            let accent_color = match toast.level {
                ToastLevel::Info => theme_copy.accent,
                ToastLevel::Success => theme_copy.success,
                ToastLevel::Warning => theme_copy.warning,
                ToastLevel::Error => theme_copy.danger,
            };
            let badge_label = match toast.level {
                ToastLevel::Info => "i",
                ToastLevel::Success => "✓",
                ToastLevel::Warning => "!",
                ToastLevel::Error => "!",
            };

            let progress_bar = div()
                .h_full()
                .bg(rgb(accent_color))
                .with_animation(
                    ("toast-countdown", toast_id),
                    Animation::new(Duration::from_millis(TOAST_DURATION_MS)),
                    |bar, delta| bar.w(relative((1.0 - delta).clamp(0.0, 1.0))),
                );

            let card = div()
                .id(("toast-card", toast_id))
                .w_full()
                .rounded(px(8.0))
                .overflow_hidden()
                .bg(rgb(theme_copy.bg_surface))
                .border_1()
                .border_color(rgb(theme_copy.border))
                .shadow_lg()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .flex()
                        .items_start()
                        .gap(px(10.0))
                        .child(
                            div()
                                .mt(px(1.0))
                                .w(px(18.0))
                                .h(px(18.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(rgb(accent_color))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(badge_label),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme_copy.text_primary))
                                        .child(toast.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgb(theme_copy.text_secondary))
                                        .child(toast.message.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id(("toast-close", toast_id))
                                .w(px(20.0))
                                .h(px(20.0))
                                .flex_shrink_0()
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(move |s| s.bg(rgb(theme_copy.bg_hover)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _ev, _w, cx| {
                                        this.dismiss_toast(toast_id, cx);
                                    }),
                                )
                                .child(icon(ICON_CLOSE, 12.0, theme_copy.text_muted)),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(3.0))
                        .bg(rgb(theme_copy.bg_hover))
                        .overflow_hidden()
                        .child(progress_bar),
                )
                .with_animation(
                    ("toast-enter", toast_id),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    |el, delta| {
                        let offset = (1.0 - delta) * 18.0;
                        el.mt(px(offset)).opacity(delta)
                    },
                );

            stack = stack.child(card);
        }

        Some(stack)
    }
}
