//! Small pieces that several parts of the window use.

use gpui::{
    App, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use crate::gui::theme::{SECONDARY, SECTION};
use crate::request::Method;

/// A white surface with a thin border.
pub fn card(cx: &App) -> Div {
    let theme = cx.theme();
    div().bg(theme.popover).border_1().border_color(theme.border).rounded(theme.radius_lg).overflow_hidden()
}

pub fn method_badge(method: Method, cx: &App) -> impl IntoElement + use<> {
    let color = method_color(method, cx);
    let short_name = match method {
        Method::Delete => "DEL".into(),
        Method::Options => "OPT".into(),
        _ => SharedString::from(method.to_string()),
    };
    div()
        .flex_none()
        .w(px(48.))
        .py(px(2.))
        .rounded(px(4.))
        .bg(color.opacity(0.12))
        .text_color(color)
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .flex()
        .justify_center()
        .child(short_name)
}

fn method_color(method: Method, cx: &App) -> Hsla {
    let theme = cx.theme();
    match method {
        Method::Get => theme.primary,
        Method::Post => theme.success,
        Method::Put | Method::Patch => theme.warning,
        Method::Delete => theme.danger,
        Method::Head | Method::Options => theme.muted_foreground,
    }
}

/// Fills the free space when there is nothing else to show. Goes into something that scrolls.
pub fn placeholder(
    icon: impl IntoElement,
    title: &'static str,
    text: impl Into<SharedString>,
    cx: &App,
) -> Div {
    div()
        .w_full()
        .min_h_full()
        .p_3()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(icon)
        .child(div().text_size(SECTION).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(
            div()
                .max_w(px(440.))
                .text_size(SECONDARY)
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(text.into()),
        )
}

pub fn placeholder_icon(icon: IconName, color: Hsla) -> impl IntoElement {
    div().p_2().rounded_full().bg(color.opacity(0.12)).child(Icon::new(icon).large().text_color(color))
}

pub fn scrolling(id: &'static str, content: impl IntoElement) -> Stateful<Div> {
    div().id(id).size_full().overflow_y_scroll().child(content)
}
