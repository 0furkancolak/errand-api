//! The request: its name, address and parts.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Editor, Input};
use gpui_component::select::Select;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{ActiveTheme, Disableable};
use gpui_kit_assets::IconName;

use super::Layout;
use super::parts::{card, scrolling};
use crate::gui::draft::{Draft, Row};
use crate::gui::theme::{BODY, SECONDARY, TITLE};
use crate::gui::workbench::{EditorTab, Workbench};
use crate::gui::{CancelSending, Save, Send, keys, query};

const TABS: [EditorTab; 4] = [EditorTab::Parameters, EditorTab::Headers, EditorTab::Body, EditorTab::Form];

impl EditorTab {
    fn label(self) -> &'static str {
        match self {
            Self::Parameters => "Params",
            Self::Headers => "Headers",
            Self::Body => "Body",
            Self::Form => "Form",
        }
    }

    /// The label tells what is filled in, so that it can be seen from the other tabs.
    fn label_for(self, draft: &Draft) -> SharedString {
        let used = |rows: &[Row]| rows.iter().filter(|row| !row.is_blank()).count();
        let count = match self {
            Self::Parameters => used(&query::parameters(&draft.url)),
            Self::Headers => used(&draft.headers),
            Self::Body if draft.body.is_empty() => 0,
            Self::Body => return "Body •".into(),
            Self::Form => used(&draft.form),
        };
        if count == 0 { self.label().into() } else { format!("{} {count}", self.label()).into() }
    }
}

impl Workbench {
    pub(super) fn render_title_line(
        &self,
        layout: Layout,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_changes = self.has_changes(cx);
        let theme = cx.theme();
        let name = Input::new(&self.editor.name)
            .appearance(false)
            .px_0()
            .h(px(36.))
            .line_height(px(30.))
            .text_size(TITLE)
            .font_weight(FontWeight::SEMIBOLD)
            .aria_label("Name");
        let unsaved = div()
            .flex_none()
            .px_2()
            .py(px(2.))
            .rounded_full()
            .bg(theme.warning.opacity(0.12))
            .text_color(theme.warning)
            .text_size(SECONDARY)
            .child("Unsaved");
        div()
            .flex_none()
            .flex()
            .gap_2()
            .items_center()
            .child(div().flex_1().min_w_0().child(name))
            .when(has_changes, |line| line.child(unsaved))
            .child(
                Button::new("save")
                    .outline()
                    .icon(IconName::Save)
                    .label("Save")
                    .text_size(BODY)
                    .tooltip_with_action("Save this request", &Save, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
            .child(
                Button::new("copy-curl")
                    .outline()
                    .icon(IconName::SquareTerminal)
                    .accessibility_label("Copy as curl")
                    .when(layout == Layout::Wide, |button| button.label("Copy as curl"))
                    .text_size(BODY)
                    .tooltip("Copy this request as a curl command, without its secrets")
                    .on_click(cx.listener(|this, _, window, cx| this.copy_as_curl(window, cx))),
            )
            .child(
                Button::new("delete")
                    .danger()
                    .outline()
                    .icon(IconName::Trash)
                    .accessibility_label("Delete")
                    .tooltip("Delete this request")
                    .disabled(self.selected.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
            )
    }

    pub(super) fn render_address_line(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let send = if self.exchange.is_running() {
            Button::new("cancel")
                .danger()
                .icon(IconName::Close)
                .label("Cancel")
                .tooltip_with_action("Stop waiting", &CancelSending, Some(keys::CONTEXT))
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            Button::new("send")
                .primary()
                .icon(IconName::Send)
                .label("Send")
                .tooltip_with_action("Send this request", &Send, Some(keys::CONTEXT))
                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
        };
        let method = Select::new(&self.editor.method).accessibility_label("Method");
        let address = Input::new(&self.editor.url)
            .aria_label("Address")
            .text_size(BODY)
            .font_family(cx.theme().mono_font_family.clone());
        div()
            .flex_none()
            .flex()
            .gap_2()
            .items_center()
            .child(div().flex_none().w(px(112.)).font_weight(FontWeight::SEMIBOLD).child(method))
            .child(div().flex_1().min_w(px(100.)).child(address))
            .child(send.w(px(96.)).text_size(BODY))
    }

    pub(super) fn render_request_card(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let draft = self.editor.draft(cx);
        let selected = TABS.iter().position(|tab| *tab == self.editor.tab).unwrap_or(0);
        let tabs = TabBar::new("editor-tabs")
            .underline()
            .border_0()
            .selected_index(selected)
            .children(TABS.map(|tab| Tab::new().label(tab.label_for(&draft)).text_size(BODY)))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.editor.tab = TABS[*index];
                cx.notify();
            }));
        let follow = Checkbox::new("follow")
            .label("Follow redirects")
            .text_size(BODY)
            .checked(self.options.follow)
            .on_change(cx.listener(|this, checked, _, cx| {
                this.options.follow = *checked;
                cx.notify();
            }));
        card(cx)
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(40.))
                    .px_4()
                    .flex()
                    .gap_2()
                    .items_end()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().flex_1().min_w_0().child(tabs))
                    .child(div().flex_none().h_full().flex().items_center().child(follow)),
            )
            .child(div().flex_1().min_h_0().child(self.render_editor_content(cx)))
    }

    fn render_editor_content(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.editor.tab {
            EditorTab::Parameters => {
                scrolling("parameters", self.editor.parameters.clone()).p_4().into_any_element()
            }
            EditorTab::Headers => scrolling("headers", self.editor.headers.clone()).p_4().into_any_element(),
            EditorTab::Form => scrolling("form", self.editor.form.clone()).p_4().into_any_element(),
            EditorTab::Body => Editor::new(&self.editor.body)
                .appearance(false)
                .h(relative(1.))
                .text_size(cx.theme().mono_font_size)
                .aria_label("Request body")
                .into_any_element(),
        }
    }
}
