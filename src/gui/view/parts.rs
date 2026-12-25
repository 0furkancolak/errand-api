//! Small pieces that several parts of the window use.

use gpui::{
    App, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::menu::PopupMenuItem;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use crate::gui::capsule::{Capsule, Origin, Piece};
use crate::gui::theme::{SECONDARY, SECTION};
use crate::gui::workbench::Workbench;
use crate::request::Method;

/// The background behind a colored text.
const TINT: f32 = 0.12;

pub fn method_name(method: Method, cx: &App) -> Div {
    div()
        .flex_none()
        .text_color(method_color(method, cx))
        .font_weight(FontWeight::BOLD)
        .child(method.to_string())
}

fn method_color(method: Method, cx: &App) -> Hsla {
    let theme = cx.theme();
    match method {
        Method::Get => theme.success,
        Method::Post => theme.primary,
        Method::Put | Method::Patch => theme.warning,
        Method::Delete => theme.danger,
        Method::Head | Method::Options => theme.muted_foreground,
    }
}

/// A short word on a tinted background.
pub fn pill(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .px_2()
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(color.opacity(TINT))
        .text_color(color)
        .text_size(SECONDARY)
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

pub fn origin_color(origin: Origin, cx: &App) -> Hsla {
    match origin {
        Origin::Environment => cx.theme().primary,
        Origin::Captured | Origin::Awaited => cx.theme().info,
        Origin::Missing => cx.theme().danger,
    }
}

fn explain(capsule: &Capsule) -> SharedString {
    let value = &capsule.shown_value;
    match capsule.origin {
        Origin::Environment => format!("{} = {value}", capsule.name),
        Origin::Captured => format!("{} = {value} (from an answer)", capsule.name),
        Origin::Awaited => format!("{} will come from a cell above", capsule.name),
        Origin::Missing => format!("{} has no value; click to set one", capsule.name),
    }
    .into()
}

/// A variable with its value as a hint. A click opens the field that sets it.
pub fn capsule(id: ElementId, capsule: &Capsule, cx: &mut Context<Workbench>) -> impl IntoElement + use<> {
    let color = origin_color(capsule.origin, cx);
    let (hint, name) = (explain(capsule), capsule.name.clone());
    div()
        .id(id)
        .flex_none()
        .px_2()
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(color.opacity(TINT))
        .border_1()
        .border_color(color.opacity(0.4))
        .text_color(color)
        .cursor_pointer()
        .hover(|capsule| capsule.border_color(color))
        .child(capsule.name.clone())
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.start_assignment(name.clone(), window, cx);
        }))
}

/// A text with its variables as capsules, on one line.
pub fn template_line(pieces: &[Piece], cx: &mut Context<Workbench>) -> Div {
    let mut line = div().min_w_0().flex().items_center().overflow_hidden().whitespace_nowrap();
    for (index, piece) in pieces.iter().enumerate() {
        line = match piece {
            Piece::Text(text) => line.child(div().flex_none().child(SharedString::from(text.clone()))),
            Piece::Capsule(variable) => line.child(capsule(("variable", index).into(), variable, cx)),
        };
    }
    line
}

pub fn menu_item(
    label: impl Into<SharedString>,
    icon: IconName,
    cx: &Context<Workbench>,
    on_click: impl Fn(&mut Workbench, &mut gpui::Window, &mut Context<Workbench>) + 'static,
) -> PopupMenuItem {
    let workbench = cx.weak_entity();
    PopupMenuItem::new(label).icon(icon).on_click(move |_, window, cx| {
        // The menu may outlive the window for a moment.
        let _ = workbench.update(cx, |workbench, cx| on_click(workbench, window, cx));
    })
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
        .p_4()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(icon)
        .child(div().text_size(SECTION).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().max_w(px(440.)).text_center().text_color(cx.theme().muted_foreground).child(text.into()))
}

pub fn placeholder_icon(icon: IconName, color: Hsla) -> impl IntoElement {
    div().p_2().rounded_full().bg(color.opacity(TINT)).child(Icon::new(icon).large().text_color(color))
}

pub fn scrolling(id: &'static str, content: impl IntoElement) -> Stateful<Div> {
    div().id(id).size_full().overflow_y_scroll().child(content)
}
