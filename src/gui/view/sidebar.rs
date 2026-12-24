//! The saved requests.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, transparent_black, uniform_list,
};
use gpui_component::ActiveTheme;
use gpui_component::button::Button;
use gpui_component::tooltip::Tooltip;
use gpui_kit_assets::IconName;

use super::parts::{method_badge, placeholder, placeholder_icon, scrolling};
use crate::gui::keys::LIST_CONTEXT;
use crate::gui::theme::{BODY, SECONDARY, SECTION};
use crate::gui::workbench::Workbench;

impl Workbench {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let visible = self.visible_entries(cx);
        let heading = div()
            .h(px(44.))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_size(SECTION).font_weight(FontWeight::SEMIBOLD).child("Requests"))
            .child(
                div()
                    .text_size(SECONDARY)
                    .text_color(theme.muted_foreground)
                    .child(visible.len().to_string()),
            );
        let sidebar = div()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(heading);
        if visible.is_empty() {
            return sidebar
                .child(div().flex_1().min_h_0().child(scrolling("empty-list", self.render_empty_list(cx))));
        }
        let rows = uniform_list(
            "requests",
            visible.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let indexes = visible.get(range).unwrap_or_default();
                indexes.iter().filter_map(|&index| this.render_entry(index, cx)).collect::<Vec<_>>()
            }),
        );
        sidebar.child(
            div()
                .id("request-list")
                .key_context(LIST_CONTEXT)
                .track_focus(&self.list_focus)
                .tab_index(0)
                .flex_1()
                .min_h_0()
                .mx_1()
                .mb_1()
                .rounded(theme.radius)
                .border_1()
                .border_color(transparent_black())
                .focus_visible(|style| style.border_color(cx.theme().ring))
                .child(rows.size_full()),
        )
    }

    fn render_empty_list(&self, cx: &mut Context<Self>) -> Div {
        let color = cx.theme().muted_foreground;
        if self.entries.is_empty() {
            let icon = placeholder_icon(IconName::Inbox, color);
            return placeholder(icon, "No saved requests", "Write a request and save it to see it here.", cx);
        }
        let icon = placeholder_icon(IconName::Search, color);
        placeholder(icon, "Nothing found", "No request has these words in its name or address.", cx).child(
            Button::new("clear-filter")
                .outline()
                .label("Clear search")
                .text_size(BODY)
                .on_click(cx.listener(|this, _, window, cx| this.clear_filter(window, cx))),
        )
    }

    /// The list may have become shorter since the row was asked for.
    fn render_entry(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let entry = self.entries.get(index)?;
        let is_selected = self.selected.as_ref().is_some_and(|selected| selected.name == entry.name);
        let name = entry.name.clone();
        let details = SharedString::from(format!("{}\n{}", entry.name, entry.masked_url));
        let row = div()
            .id(index)
            .w_full()
            .h(px(34.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(is_selected, |row| row.bg(theme.list_active).font_weight(FontWeight::MEDIUM))
            .when(!is_selected, |row| row.hover(|style| style.bg(theme.list_hover)))
            .child(method_badge(entry.method, cx))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(name.to_string())))
            .tooltip(move |window, cx| Tooltip::new(details.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.list_focus.focus(window, cx);
                this.select(name.clone(), window, cx);
            }));
        Some(row.into_any_element())
    }
}
