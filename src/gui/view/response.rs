//! What came back, below the request that asked for it.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::input::{Editor, Input};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::WindowWidth;
use super::parts::{bar, choice, empty_state, icon_button, row, scrolling, small, title};
use crate::calendar::format_utc;
use crate::gui::answer_view::{AnswerTab, AnswerView, HistoryView};
use crate::gui::capsule::Origin;
use crate::gui::exchange::{Answer, BodyKind, Outcome, State, failure_heading, format_duration, format_size};
use crate::gui::notebook::{Cell, CellId};
use crate::gui::theme::{BODY_SIZE, CONTROL_HEIGHT, SMALL_SIZE};
use crate::gui::workbench::Workbench;
use crate::rule::{Check, Verdict};

const TABS: [(AnswerTab, &str); 4] = [
    (AnswerTab::Tree, "Tree"),
    (AnswerTab::Text, "Text"),
    (AnswerTab::Headers, "Headers"),
    (AnswerTab::History, "History"),
];
/// The width of the bar that shows where the time went.
const TIMING_WIDTH: f32 = 96.;
const HEADER_NAME_WIDTH: gpui::Pixels = px(200.);
/// The background of what was removed and what was added.
const DIFFERENCE_TINT: f32 = 0.12;
const MAX_SHOWN_DIFFERENCES: usize = 100;

impl Workbench {
    /// Fills the rest of the window.
    pub(super) fn render_response(
        &self,
        cell: &Cell,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let border = cx.theme().border;
        let content = match cell.exchange.state() {
            State::Idle => self.render_remark(
                "Not sent yet",
                "Send the request to see its status, time, headers and body here.",
                cx,
            ),
            State::Running(_) => div()
                .size_full()
                .flex()
                .gap(px(8.))
                .items_center()
                .justify_center()
                .child(Spinner::new().small().color(cx.theme().muted_foreground))
                .child("Waiting for the server")
                .into_any_element(),
            State::Cancelled => self.render_remark(
                "Stopped",
                "The connection was closed before the response was complete.",
                cx,
            ),
            State::Failed(error) => self.render_failure(cell, error, cx),
            State::Answered(answer) => match self.answers.get(&cell.id) {
                Some(view) => self.render_answered(cell, answer, view, width, cx),
                None => div().into_any_element(),
            },
        };
        div().flex_1().min_h_0().border_t_1().border_color(border).child(content)
    }

    fn render_remark(&self, heading: &'static str, text: &'static str, cx: &Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        empty_state(IconName::Send, muted, title(heading), text, Vec::new(), cx).into_any_element()
    }

    fn render_failure(&self, cell: &Cell, error: &str, cx: &mut Context<Self>) -> AnyElement {
        let color = cx.theme().danger;
        let is_awaiting = self.capsules_of(cell).iter().any(|variable| variable.origin == Origin::Awaited);
        let hint = if self.is_missing_a_value(cell) {
            Some("Click the missing variable to set its value, or choose another environment.")
        } else if is_awaiting {
            Some("Send the requests above first, or run the whole folder.")
        } else {
            None
        };
        let heading = title(failure_heading(error)).text_color(color);
        let hint = hint.map(|hint| div().child(hint).into_any_element());
        let icon = IconName::TriangleAlert;
        empty_state(icon, color, heading, error.to_owned(), hint.into_iter().collect(), cx).into_any_element()
    }

    fn render_answered(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_facts(cell, answer, view, width, cx))
            .children(self.render_results(answer, cx))
            .child(div().flex_1().min_h_0().child(self.render_content(cell, answer, view, cx)))
            .into_any_element()
    }

    /// Status, time and size on the left, the sides of the answer on the right.
    fn render_facts(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_error = answer.outcome == Outcome::Error;
        let color = if is_error { theme.danger } else { theme.foreground };
        let id = cell.id;
        let tabs = TABS.iter().filter(|(tab, _)| match tab {
            AnswerTab::Tree => answer.document.is_some(),
            AnswerTab::History => cell.saved.is_some(),
            AnswerTab::Text | AnswerTab::Headers => true,
        });
        let tabs = tabs.map(|&(tab, label)| {
            choice(label, label, view.tab == tab, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.show_tab(id, tab, window, cx)))
        });
        let tabs: Vec<_> = tabs.collect();
        bar(cx)
            .pl(px(12.))
            .gap(px(12.))
            .when(is_error, |bar| bar.child(Icon::new(IconName::TriangleAlert).small().text_color(color)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(SharedString::from(answer.status.clone())),
            )
            .child(self.render_timing(answer, width, cx))
            .child(div().flex_none().child(SharedString::from(answer.size.clone())))
            .child(div().flex_1())
            .child(div().flex_none().flex().gap(px(4.)).items_center().children(tabs))
            .child(self.render_answer_buttons(id, view, cx))
    }

    /// The time, and a bar whose parts are as long as the connection, the wait and the download took.
    fn render_timing(
        &self,
        answer: &Answer,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let timing = &answer.timing;
        let parts = [
            ("redirects", timing.redirects, theme.border),
            ("connect", timing.connect, theme.muted_foreground),
            ("first byte", timing.first_byte, theme.primary),
            ("download", timing.download, theme.muted_foreground),
        ];
        let total = timing.total().as_secs_f32().max(f32::EPSILON);
        let shares = parts.iter().map(|(_, duration, color)| {
            div().h_full().w(px(TIMING_WIDTH * duration.as_secs_f32() / total)).bg(*color)
        });
        let shown = parts.iter().filter(|(name, duration, _)| *name != "redirects" || !duration.is_zero());
        let words: Vec<_> =
            shown.map(|(name, duration, _)| format!("{name} {}", format_duration(*duration))).collect();
        let hint = SharedString::from(words.join(", "));
        div()
            .id("timing")
            .flex_none()
            .flex()
            .gap(px(8.))
            .items_center()
            .child(SharedString::from(answer.duration.clone()))
            .when(width == WindowWidth::Wide, |timing| {
                timing.child(div().flex().w(px(TIMING_WIDTH)).h(px(4.)).children(shares))
            })
            .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(hint.clone()).build(window, cx))
    }

    fn render_answer_buttons(&self, id: CellId, view: &AnswerView, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .when(view.tab == AnswerTab::Tree, |buttons| {
                buttons.child(
                    icon_button("fold", IconName::ChevronsDownUp, "Fold or open everything")
                        .tooltip("Fold or open everything")
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_all_lines(id, cx))),
                )
            })
            .child(
                icon_button("copy", IconName::Copy, "Copy the response")
                    .tooltip("Copy the response")
                    .on_click(cx.listener(move |this, _, window, cx| this.copy_answer(id, window, cx))),
            )
    }

    /// Remarks, checked expectations and kept values, above the body.
    fn render_results(&self, answer: &Answer, cx: &mut Context<Self>) -> Option<AnyElement> {
        if answer.notes.is_empty() && answer.checks.is_empty() && answer.captured.is_empty() {
            return None;
        }
        let notes = answer.notes.iter().map(|note| small(note.clone(), cx));
        let notes: Vec<_> = notes.collect();
        let checks: Vec<_> = answer.checks.iter().map(|check| self.render_check(check, cx)).collect();
        let kept = (!answer.captured.is_empty()).then(|| {
            self.render_result(IconName::BookmarkPlus, "Kept as variable", answer.captured.join(", "), cx)
        });
        let lines = div()
            .id("results")
            .flex_none()
            .max_h(px(128.))
            .overflow_y_scroll()
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_wrap()
            .gap_x(px(24.))
            .gap_y(px(4.))
            .border_b_1()
            .border_color(cx.theme().border)
            .text_size(SMALL_SIZE)
            .children(notes)
            .children(checks)
            .children(kept);
        Some(lines.into_any_element())
    }

    fn render_result(&self, icon: IconName, word: &'static str, text: String, cx: &Context<Self>) -> Div {
        div()
            .max_w_full()
            .flex()
            .gap(px(8.))
            .items_start()
            .child(div().flex_none().pt(px(4.)).child(Icon::new(icon).xsmall()))
            .child(div().flex_none().child(word))
            .child(
                div()
                    .min_w_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(SharedString::from(text)),
            )
    }

    fn render_check(&self, check: &Check, cx: &mut Context<Self>) -> Div {
        match &check.verdict {
            Verdict::Passed => self.render_result(IconName::Check, "Passed", check.rule.clone(), cx),
            Verdict::Failed(reason) => self
                .render_result(IconName::CircleX, "Failed", format!("{}: {reason}", check.rule), cx)
                .text_color(cx.theme().danger),
        }
    }

    fn render_content(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let remark = |text: &'static str| div().p(px(12.)).text_color(muted).child(text).into_any_element();
        match view.tab {
            AnswerTab::Tree => div()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div().flex_none().px(px(12.)).py(px(8.)).child(
                        Input::new(&view.search)
                            .h(CONTROL_HEIGHT)
                            .prefix(Icon::new(IconName::Search).small().text_color(muted))
                            .cleanable(true)
                            .text_size(BODY_SIZE)
                            .aria_label("Search the response"),
                    ),
                )
                .child(div().flex_1().min_h_0().child(self.render_tree(cell.id, view, cx)))
                .into_any_element(),
            // The remark above already says why there is nothing to read.
            AnswerTab::Text if answer.body_kind == BodyKind::Binary => div().into_any_element(),
            AnswerTab::Text if answer.shown_body.is_empty() => remark("The body is empty."),
            AnswerTab::Text => self.render_answer_text(view, cx),
            AnswerTab::Headers => self.render_headers(answer, cx),
            AnswerTab::History => match &view.history {
                Some(history) => self.render_history(cell.id, history, cx),
                None => remark("Reading the kept responses"),
            },
        }
    }

    fn render_answer_text(&self, view: &AnswerView, cx: &mut Context<Self>) -> AnyElement {
        let Some(text) = view.text() else { return div().into_any_element() };
        let editor = Editor::new(text)
            .readonly(true)
            .appearance(false)
            .h(relative(1.))
            .text_size(cx.theme().mono_font_size)
            .aria_label("Response");
        div().size_full().child(editor).into_any_element()
    }

    fn render_headers(&self, answer: &Answer, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let rows = answer.headers.lines().map(|line| {
            let (name, value) = line.split_once(": ").unwrap_or((line, ""));
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .flex_none()
                        .w(HEADER_NAME_WIDTH)
                        .truncate()
                        .text_color(muted)
                        .child(SharedString::from(name.to_owned())),
                )
                .child(div().flex_1().min_w_0().child(SharedString::from(value.to_owned())))
        });
        let rows = div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(SMALL_SIZE)
            .children(rows);
        scrolling("headers", rows).into_any_element()
    }

    fn render_history(&self, id: CellId, history: &HistoryView, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        if history.entries.is_empty() {
            let text = "No responses are kept. Keeping them may be switched off.";
            return div().p(px(12.)).text_color(muted).child(text).into_any_element();
        }
        let rows = history.entries.iter().enumerate().map(|(index, entry)| {
            let is_compared = history.compared == Some(index);
            let role = if index == 0 {
                "newest"
            } else if is_compared {
                "compared"
            } else {
                ""
            };
            row(("kept", index), format_utc(entry.at), cx)
                .when(is_compared, |row| row.bg(theme.muted))
                .child(div().w(px(176.)).flex_none().whitespace_nowrap().child(format_utc(entry.at)))
                .child(div().flex_1().min_w_0().truncate().child(entry.status.clone()))
                .child(format!("{} ms", entry.milliseconds))
                .child(div().w(px(64.)).child(format_size(entry.size)))
                .child(div().w(px(64.)).text_color(muted).child(role))
                .on_click(cx.listener(move |this, _, window, cx| this.load_history(id, index, window, cx)))
        });
        let rows: Vec<_> = rows.collect();
        let content = div()
            .flex()
            .flex_col()
            .child(div().id("kept").max_h(px(168.)).overflow_y_scroll().children(rows))
            .child(self.render_differences(history, cx));
        scrolling("history", content).into_any_element()
    }

    fn render_differences(&self, history: &HistoryView, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let summary = match (history.compared, history.differences.len()) {
            (None, _) => "Send it again to compare two responses.".to_owned(),
            (Some(0), _) => "Choose an older response to compare it with the newest one.".to_owned(),
            (Some(_), 0) => "Nothing changed since the compared response.".to_owned(),
            (Some(_), 1) => "One difference since the compared response".to_owned(),
            (Some(_), count) => format!("{count} differences since the compared response"),
        };
        let side = |sign: &'static str, text: &Option<String>, color: gpui::Hsla| {
            let text = text.as_ref().map(|text| SharedString::from(format!("{sign} {text}")));
            text.map(|text| div().px(px(8.)).bg(color.opacity(DIFFERENCE_TINT)).truncate().child(text))
        };
        let differences = history.differences.iter().take(MAX_SHOWN_DIFFERENCES).map(|difference| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(SharedString::from(difference.place.clone())),
                )
                .children(side("-", &difference.before, theme.danger))
                .children(side("+", &difference.after, theme.primary))
        });
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_t_1()
            .border_color(theme.border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(summary))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(SMALL_SIZE)
                    .children(differences),
            )
    }
}
