use crate::icons::{ICON_REFRESH, icon};
use gpui::{
    Animation, AnimationExt, Div, ElementId, FontWeight, ParentElement, ScrollHandle, Styled,
    Transformation, div, percentage, px, rgb, rgba,
};
use hypershell_core::AppTheme;
use std::time::Duration;

/// Renders a sleek thin vertical overlay scrollbar bound to a GPUI `ScrollHandle`.
/// Returns `None` when the content fits inside the viewport without scrolling.
pub fn render_v_scrollbar(handle: &ScrollHandle, theme: &AppTheme) -> Option<Div> {
    let max_y: f32 = handle.max_offset().height.into();
    if max_y <= 1.0 {
        return None;
    }
    let viewport_h: f32 = handle.bounds().size.height.into();
    if viewport_h <= 10.0 {
        return None;
    }
    let cur_y: f32 = (-f32::from(handle.offset().y)).clamp(0.0, max_y);
    let track_h = (viewport_h - 6.0).max(20.0);
    let thumb_h = ((viewport_h / (viewport_h + max_y)) * track_h).clamp(24.0, track_h);
    let max_travel = (track_h - thumb_h).max(0.0);
    let thumb_top = 3.0 + (cur_y / max_y) * max_travel;

    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(1.0))
            .w(px(8.0))
            .child(
                div()
                    .absolute()
                    .top(px(thumb_top))
                    .right(px(1.0))
                    .w(px(5.0))
                    .h(px(thumb_h))
                    .rounded_full()
                    .bg(rgb(theme.text_muted)),
            ),
    )
}

/// Renders a centered GPU-animated rotating loading overlay inside any `relative()` container.
pub fn render_loading_overlay(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    theme: &AppTheme,
) -> Div {
    let spinner = icon(ICON_REFRESH, 18.0, theme.accent).with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        |svg_el, delta| svg_el.with_transformation(Transformation::rotate(percentage(delta))),
    );

    div()
        .absolute()
        .inset_0()
        .bg(rgba(
            if matches!(theme.variant, hypershell_core::ThemeVariant::Dark) {
                0x0b102099
            } else {
                0xf8fafcbb
            },
        ))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .px(px(16.0))
                .py(px(10.0))
                .rounded(px(8.0))
                .bg(rgb(theme.bg_surface))
                .border_1()
                .border_color(rgb(theme.border))
                .shadow_md()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(spinner)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme.text_primary))
                        .child(label.into()),
                ),
        )
}
