//! The answer of the server, or why there is none.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Editor;
use gpui_component::spinner::Spinner;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::{card, placeholder, placeholder_icon, scrolling};
use crate::gui::exchange::{Answer, BodyKind, Outcome, State};
use crate::gui::theme::{BODY, SECONDARY};
use crate::gui::workbench::{ResponseTab, Workbench};
use crate::gui::{SearchResponse, keys};

const TABS: [(ResponseTab, &str); 2] = [(ResponseTab::Body, "Body"), (ResponseTab::Headers, "Headers")];

impl Workbench {
    pub(super) fn render_response_card(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let content = match self.exchange.state() {
            State::Answered(answer) => self.render_answer(answer, cx),
            State::Idle => {
                let icon = placeholder_icon(IconName::Globe, muted);
                placeholder(icon, "No response yet", "Send the request to see the answer here.", cx)
                    .into_any_element()
            }
            State::Running(_) => {
                let spinner = Spinner::new().large().color(cx.theme().primary);
                placeholder(spinner, "Waiting for the server", "Cancel closes the connection.", cx)
                    .into_any_element()
            }
            State::Cancelled => {
                let icon = placeholder_icon(IconName::Ban, muted);
                placeholder(icon, "Cancelled", "The connection was closed.", cx)
                    .child(self.render_retry("Send again", cx))
                    .into_any_element()
            }
            State::Failed(error) => {
                let icon = placeholder_icon(IconName::TriangleAlert, cx.theme().danger);
                placeholder(icon, "The request failed", error.clone(), cx)
                    .child(self.render_retry("Try again", cx))
                    .into_any_element()
            }
        };
        card(cx).size_full().child(scrolling("response", content))
    }

    fn render_retry(&self, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Button::new("retry")
            .outline()
            .icon(IconName::RefreshCw)
            .label(label)
            .text_size(BODY)
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
    }

    fn render_answer(&self, answer: &Answer, cx: &mut Context<Self>) -> AnyElement {
        let note_color = cx.theme().muted_foreground;
        let notes = answer.notes.iter().map(move |note| {
            div()
                .px_4()
                .py_1()
                .flex()
                .gap_2()
                .items_center()
                .text_size(SECONDARY)
                .text_color(note_color)
                .child(Icon::new(IconName::Info).xsmall())
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(note.clone())))
        });
        let content = if self.response.tab == ResponseTab::Body && answer.body_kind == BodyKind::Binary {
            let icon = placeholder_icon(IconName::File, cx.theme().muted_foreground);
            placeholder(icon, "Not text", "Send it from the command line to keep it in a file.", cx)
                .into_any_element()
        } else if self.response.tab == ResponseTab::Body && answer.shown_body.is_empty() {
            let icon = placeholder_icon(IconName::Inbox, cx.theme().muted_foreground);
            placeholder(icon, "Empty body", "The server sent only the headers.", cx).into_any_element()
        } else {
            Editor::new(self.response.visible())
                .readonly(true)
                .appearance(false)
                .h(relative(1.))
                .text_size(cx.theme().mono_font_size)
                .aria_label("Response")
                .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_answer_line(answer, cx))
            .children(notes)
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }

    fn render_answer_line(&self, answer: &Answer, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = TABS.iter().position(|(tab, _)| *tab == self.response.tab).unwrap_or(0);
        let tabs = TabBar::new("response-tabs")
            .underline()
            .border_0()
            .selected_index(selected)
            .children(TABS.map(|(_, label)| Tab::new().label(label).text_size(BODY)))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.response.tab = TABS[*index].0;
                cx.notify();
            }));
        let muted = cx.theme().muted_foreground;
        let measure = |icon, text: &str| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .text_size(SECONDARY)
                .text_color(muted)
                .child(Icon::new(icon).xsmall())
                .child(SharedString::from(text.to_owned()))
        };
        let facts = div()
            .h_full()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .gap_3()
            .items_center()
            .justify_end()
            .child(self.render_status_badge(answer, cx))
            .child(measure(IconName::Clock, &answer.duration))
            .child(measure(IconName::HardDrive, &answer.size));
        div()
            .flex_none()
            .h(px(40.))
            .pl_4()
            .pr_2()
            .flex()
            .gap_2()
            .items_end()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_none().child(tabs))
            .child(facts)
            .child(self.render_answer_buttons(cx))
    }

    fn render_status_badge(&self, answer: &Answer, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (color, icon) = match answer.outcome {
            Outcome::Success => (theme.success, IconName::CircleCheck),
            Outcome::Redirect => (theme.warning, IconName::ArrowRight),
            Outcome::Error => (theme.danger, IconName::CircleX),
        };
        let status = SharedString::from(answer.status.clone());
        div()
            .id("status")
            .min_w_0()
            .px_2()
            .py(px(3.))
            .flex()
            .gap_1()
            .items_center()
            .rounded_full()
            .bg(color.opacity(0.12))
            .text_color(color)
            .text_size(SECONDARY)
            .font_weight(FontWeight::SEMIBOLD)
            .child(Icon::new(icon).xsmall())
            .child(div().min_w_0().truncate().child(status.clone()))
            .tooltip(move |window, cx| Tooltip::new(status.clone()).build(window, cx))
    }

    fn render_answer_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .child(
                Button::new("search")
                    .ghost()
                    .icon(IconName::Search)
                    .accessibility_label("Search the response")
                    .tooltip_with_action("Search the response", &SearchResponse, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.search_response(window, cx))),
            )
            .child(
                Button::new("copy")
                    .ghost()
                    .icon(IconName::Copy)
                    .accessibility_label("Copy the response")
                    .tooltip("Copy everything on this tab")
                    .on_click(cx.listener(|this, _, window, cx| this.copy_response(window, cx))),
            )
    }
}
