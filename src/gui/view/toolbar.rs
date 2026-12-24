//! The bar on top: name, new requests, search, variables and theme.

use gpui::prelude::FluentBuilder;
use gpui::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::select::Select;
use gpui_component::{ActiveTheme, Icon};
use gpui_kit_assets::IconName;

use super::Layout;
use crate::gui::theme::{BODY, TITLE};
use crate::gui::workbench::Workbench;
use crate::gui::{NewRequest, keys};

impl Workbench {
    pub(super) fn render_toolbar(&self, layout: Layout, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let accent = cx.theme().primary;
        let is_wide = layout == Layout::Wide;
        div()
            .flex_none()
            .h(px(56.))
            .px_4()
            .flex()
            .gap_2()
            .items_center()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .when(!is_wide, |bar| bar.child(self.render_drawer_button(cx)))
            .when(is_wide, |bar| {
                bar.child(Icon::new(IconName::Send).text_color(accent)).child(
                    div().mr_3().text_size(TITLE).font_weight(FontWeight::SEMIBOLD).child("errand-api"),
                )
            })
            .child(
                Button::new("new")
                    .outline()
                    .icon(IconName::Plus)
                    .label("New")
                    .text_size(BODY)
                    .tooltip_with_action("New request", &NewRequest, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
            )
            .child(
                Button::new("import")
                    .outline()
                    .icon(IconName::ClipboardPaste)
                    .accessibility_label("Import curl")
                    .when(is_wide, |button| button.label("Import curl"))
                    .text_size(BODY)
                    .tooltip("Make a request from the curl command in the clipboard")
                    .on_click(cx.listener(|this, _, window, cx| this.import_from_clipboard(window, cx))),
            )
            .child(div().flex_1())
            .child(self.render_filter(cx))
            .child(self.render_variables(cx))
            .child(
                Button::new("theme")
                    .ghost()
                    .icon(if cx.theme().is_dark() { IconName::Sun } else { IconName::Moon })
                    .accessibility_label("Switch between light and dark")
                    .tooltip("Switch between light and dark")
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
    }

    fn render_drawer_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Button::new("drawer")
            .ghost()
            .icon(IconName::PanelLeft)
            .accessibility_label("Saved requests")
            .tooltip("Saved requests")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_drawer(cx)))
    }

    fn render_filter(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let icon = Icon::new(IconName::Search).text_color(cx.theme().muted_foreground);
        let input = Input::new(&self.filter).prefix(icon).cleanable(true).text_size(BODY);
        div().w(px(200.)).min_w(px(110.)).flex_shrink(1.).child(input.aria_label("Search requests"))
    }

    fn render_variables(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(150.))
                    .text_size(BODY)
                    .child(Select::new(&self.env).accessibility_label("File with the variables")),
            )
            .child(
                Button::new("choose-env")
                    .ghost()
                    .icon(IconName::FolderOpen)
                    .accessibility_label("Choose another file with variables")
                    .tooltip("Choose another file with variables")
                    .on_click(cx.listener(|this, _, window, cx| this.choose_env_file(window, cx))),
            )
    }
}
