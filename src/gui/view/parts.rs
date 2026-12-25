//! Buttons, texts and other pieces that look the same everywhere in the window.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, Selectable, Sizable};
use gpui_kit_assets::IconName;

use crate::gui::capsule::{Capsule, Origin, Piece};
use crate::gui::keys::MenuEntry;
use crate::gui::theme::{BAR_HEIGHT, CONTROL_HEIGHT, SMALL_SIZE, TITLE_SIZE};
use crate::gui::workbench::Workbench;

/// A quiet button with an icon only. The name is for screen readers.
pub fn icon_button(id: impl Into<ElementId>, icon: IconName, name: &'static str) -> Button {
    Button::new(id).icon(Icon::new(icon)).ghost().size(CONTROL_HEIGHT).accessibility_label(name)
}

/// The same for places with less room, such as rows.
pub fn small_icon_button(id: impl Into<ElementId>, icon: IconName, name: &'static str) -> Button {
    icon_button(id, icon, name).small().size(px(20.)).tooltip(name)
}

pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).label(label).ghost().h(CONTROL_HEIGHT).px(px(8.))
}

/// One of several views beside each other.
pub fn choice(id: &'static str, label: impl Into<SharedString>, is_chosen: bool, cx: &App) -> Button {
    let theme = cx.theme();
    let label = label.into();
    let text = div()
        .text_color(if is_chosen { theme.foreground } else { theme.muted_foreground })
        .when(is_chosen, |text| text.font_weight(FontWeight::SEMIBOLD))
        .child(label.clone());
    Button::new(id)
        .child(text)
        .ghost()
        .h(px(24.))
        .px(px(8.))
        .accessibility_label(label)
        .selected(is_chosen)
        .aria_selected(is_chosen)
        .when(is_chosen, |button| button.bg(theme.muted))
}

/// A bar with buttons, above the content it belongs to.
pub fn bar(cx: &App) -> Div {
    div()
        .flex_none()
        .h(BAR_HEIGHT)
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(4.))
        .bg(cx.theme().title_bar)
        .border_b_1()
        .border_color(cx.theme().border)
}

/// Free space that moves the window, as a title bar does.
pub fn window_handle() -> Div {
    div().h_full().flex_1().min_w(px(8.)).when(cfg!(target_os = "macos"), |handle| {
        handle.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count > 1 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
    })
}

/// A line of a list that does something when it is clicked.
pub fn row(id: impl Into<ElementId>, name: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let (hover, focus) = (cx.theme().muted, cx.theme().ring);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .tab_index(0)
        .flex_none()
        .w_full()
        .h(CONTROL_HEIGHT)
        .px(px(11.))
        .border_1()
        .border_color(gpui::transparent_black())
        .flex()
        .gap(px(8.))
        .items_center()
        .cursor_pointer()
        .hover(move |row| row.bg(hover))
        .focus_visible(move |row| row.border_color(focus))
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_size(TITLE_SIZE).font_weight(FontWeight::SEMIBOLD).truncate().child(text.into())
}

pub fn small(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(SMALL_SIZE).text_color(cx.theme().muted_foreground).child(text.into())
}

pub fn add_entry(menu: PopupMenu, MenuEntry { label, action }: MenuEntry) -> PopupMenu {
    menu.menu(label, action)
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

/// Only a missing value is a problem, so only that has the color of one.
pub fn origin_color(origin: Origin, cx: &App) -> Hsla {
    match origin {
        Origin::Environment | Origin::Captured => cx.theme().foreground,
        Origin::Awaited => cx.theme().muted_foreground,
        Origin::Missing => cx.theme().danger,
    }
}

/// What to show where a value belongs.
pub fn value_text(variable: &Capsule) -> SharedString {
    match variable.origin {
        Origin::Missing => "missing".into(),
        Origin::Awaited => "from a request above".into(),
        Origin::Environment | Origin::Captured if variable.shown_value.is_empty() => "(empty)".into(),
        Origin::Environment | Origin::Captured => variable.shown_value.clone().into(),
    }
}

pub fn explain(variable: &Capsule) -> SharedString {
    let Capsule { name, origin, shown_value } = variable;
    match origin {
        Origin::Environment => format!("{name} = {shown_value}, from the environment file"),
        Origin::Captured => format!("{name} = {shown_value}, from a response or set by hand"),
        Origin::Awaited => format!("{name} will come from a request above"),
        Origin::Missing => format!("{name} has no value. Click to set one."),
    }
    .into()
}

/// A text with its variables marked, on one line.
pub fn template_line(pieces: &[Piece], cx: &App) -> Div {
    let mut line = div().min_w_0().flex().items_center().overflow_hidden().whitespace_nowrap();
    for (index, piece) in pieces.iter().enumerate() {
        line = match piece {
            Piece::Text(text) => line.child(div().flex_none().child(SharedString::from(text.clone()))),
            Piece::Capsule(variable) => {
                let hint = explain(variable);
                let color =
                    if variable.origin == Origin::Missing { cx.theme().danger } else { cx.theme().primary };
                line.child(
                    div()
                        .id(("variable", index))
                        .flex_none()
                        .text_color(color)
                        .child(SharedString::from(format!("{{{{{}}}}}", variable.name)))
                        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx)),
                )
            }
        };
    }
    line
}

/// Fills an area that has nothing else to show: what happened, why, and what can be done.
pub fn empty_state(
    icon: IconName,
    color: Hsla,
    heading: Div,
    text: impl Into<SharedString>,
    actions: Vec<AnyElement>,
    cx: &App,
) -> Stateful<Div> {
    let content = div()
        .w_full()
        .min_h_full()
        .p(px(16.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(Icon::new(icon).size(px(24.)).text_color(color))
        .child(heading)
        .child(div().max_w(px(480.)).text_center().text_color(cx.theme().muted_foreground).child(text.into()))
        .children(actions);
    scrolling("empty", content)
}

pub fn scrolling(id: &'static str, content: impl IntoElement) -> Stateful<Div> {
    div().id(id).size_full().overflow_y_scroll().child(content)
}
