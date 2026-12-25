//! What came back, right below the request that asked for it.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Editor, Input};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::pill;
use crate::calendar::format_utc;
use crate::gui::answer_view::{AnswerTab, AnswerView, HistoryView};
use crate::gui::capsule::Origin;
use crate::gui::exchange::{Answer, BodyKind, Outcome, State, format_duration, format_size};
use crate::gui::notebook::{Cell, CellId};
use crate::gui::theme::{BODY, SECONDARY};
use crate::gui::workbench::Workbench;
use crate::rule::{Check, Verdict};

const TABS: [(AnswerTab, &str); 4] = [
    (AnswerTab::Tree, "Tree"),
    (AnswerTab::Text, "Text"),
    (AnswerTab::Headers, "Headers"),
    (AnswerTab::History, "History"),
];
const LINE_HEIGHT: f32 = 20.;
const MAX_TEXT_HEIGHT: f32 = 336.;
/// The width of the bar that shows where the time went.
const TIMING_WIDTH: f32 = 96.;
const MAX_SHOWN_DIFFERENCES: usize = 100;

impl Workbench {
    pub(super) fn render_answer(&self, cell: &Cell, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let line = |content: Div| {
            let line = div().px_3().py_2().flex().gap_2().items_center().text_color(theme.muted_foreground);
            line.child(content).into_any_element()
        };
        match cell.exchange.state() {
            State::Idle => None,
            State::Running(_) => {
                let spinner = Spinner::new().small().color(theme.primary);
                Some(line(div().flex().gap_2().items_center().child(spinner).child("Waiting for the server")))
            }
            State::Cancelled => Some(line(div().child("Stopped. The connection was closed."))),
            State::Failed(error) => Some(self.render_failure(cell, error, cx)),
            State::Answered(answer) => {
                let view = self.answers.get(&cell.id)?;
                Some(self.render_answered(cell, answer, view, cx))
            }
        }
    }

    fn render_failure(&self, cell: &Cell, error: &str, cx: &mut Context<Self>) -> AnyElement {
        let color = cx.theme().danger;
        let capsules = self.capsules_of(cell);
        let has = |origin| capsules.iter().any(|capsule| capsule.origin == origin);
        let hint = if has(Origin::Missing) {
            Some("Click a red variable to set its value, or switch to another environment.")
        } else if has(Origin::Awaited) {
            Some("Send the cells above first, or run the whole chapter.")
        } else {
            None
        };
        div()
            .px_3()
            .py_2()
            .flex()
            .gap_2()
            .items_start()
            .rounded(cx.theme().radius_lg)
            .bg(color.opacity(0.08))
            .child(
                div()
                    .flex_none()
                    .pt(px(2.))
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(SharedString::from(error.to_owned()))
                    .children(hint.map(|hint| div().text_color(cx.theme().muted_foreground).child(hint))),
            )
            .into_any_element()
    }

    fn render_answered(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let notes = answer.notes.iter().map(|note| {
            let text = SharedString::from(note.clone());
            div().px_3().text_size(SECONDARY).text_color(muted).child(text)
        });
        div()
            .py_2()
            .rounded(theme.radius_lg)
            .bg(theme.muted.opacity(0.5))
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_facts(cell, answer, view, cx))
            .children(notes)
            .children(self.render_checks(answer, cx))
            .child(self.render_content(cell, answer, view, cx))
            .into_any_element()
    }

    /// Status, time and size on the left, the sides of the answer on the right.
    fn render_facts(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let color = match answer.outcome {
            Outcome::Success => theme.success,
            Outcome::Redirect => theme.warning,
            Outcome::Error => theme.danger,
        };
        let id = cell.id;
        let tabs = TABS.iter().enumerate().filter(|(_, (tab, _))| match tab {
            AnswerTab::Tree => answer.document.is_some(),
            AnswerTab::History => cell.saved.is_some(),
            AnswerTab::Text | AnswerTab::Headers => true,
        });
        let tabs: Vec<_> =
            tabs.map(|(index, (tab, label))| self.render_tab(id, index, *tab, label, view, cx)).collect();
        div()
            .px_3()
            .flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_2()
            .items_center()
            .child(pill(answer.status.clone(), color).font_weight(FontWeight::SEMIBOLD))
            .child(self.render_timing(answer, cx))
            .child(
                div()
                    .text_size(SECONDARY)
                    .text_color(cx.theme().muted_foreground)
                    .child(SharedString::from(answer.size.clone())),
            )
            .child(div().flex_1())
            .child(div().flex().items_center().children(tabs).child(self.render_answer_buttons(id, view, cx)))
    }

    /// A bar whose parts are as long as the connection, the wait and the download took.
    fn render_timing(&self, answer: &Answer, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let timing = &answer.timing;
        let parts = [
            ("redirects", timing.redirects, theme.muted_foreground),
            ("connect", timing.connect, theme.warning),
            ("first byte", timing.first_byte, theme.primary),
            ("download", timing.download, theme.info),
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
            .flex()
            .gap_2()
            .items_center()
            .text_size(SECONDARY)
            .child(
                div().flex().w(px(TIMING_WIDTH)).h(px(8.)).rounded_full().overflow_hidden().children(shares),
            )
            .child(SharedString::from(answer.duration.clone()))
            .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(hint.clone()).build(window, cx))
    }

    fn render_tab(
        &self,
        id: CellId,
        index: usize,
        tab: AnswerTab,
        label: &'static str,
        view: &AnswerView,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let is_shown = view.tab == tab;
        div()
            .id(("tab", index))
            .px_2()
            .h(px(24.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .cursor_pointer()
            .text_size(SECONDARY)
            .text_color(if is_shown { theme.foreground } else { theme.muted_foreground })
            .when(is_shown, |tab| tab.bg(theme.popover).font_weight(FontWeight::SEMIBOLD))
            .hover(|tab| tab.text_color(theme.foreground))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| this.show_tab(id, tab, window, cx)))
            .into_any_element()
    }

    fn render_answer_buttons(&self, id: CellId, view: &AnswerView, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .pl_2()
            .when(view.tab == AnswerTab::Tree, |buttons| {
                buttons.child(
                    Button::new("fold")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronsDownUp)
                        .accessibility_label("Fold or open everything")
                        .tooltip("Fold or open everything")
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_all_lines(id, cx))),
                )
            })
            .child(
                Button::new("copy")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Copy)
                    .accessibility_label("Copy the answer")
                    .tooltip("Copy the answer")
                    .on_click(cx.listener(move |this, _, window, cx| this.copy_answer(id, window, cx))),
            )
    }

    fn render_checks(&self, answer: &Answer, cx: &mut Context<Self>) -> Option<AnyElement> {
        if answer.checks.is_empty() && answer.captured.is_empty() {
            return None;
        }
        let checks: Vec<_> = answer.checks.iter().map(|check| self.render_check(check, cx)).collect();
        let color = cx.theme().info;
        let captured = answer.captured.iter().map(|name| pill(name.clone(), color));
        let kept = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(Icon::new(IconName::BookmarkPlus).xsmall().text_color(color))
            .child("Kept")
            .children(captured);
        let lines = div()
            .px_3()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(SECONDARY)
            .children(checks)
            .when(!answer.captured.is_empty(), |lines| lines.child(kept));
        Some(lines.into_any_element())
    }

    fn render_check(&self, check: &Check, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (icon, color, text) = match &check.verdict {
            Verdict::Passed => (IconName::CircleCheck, theme.success, check.rule.clone()),
            Verdict::Failed(reason) => (IconName::CircleX, theme.danger, format!("{}: {reason}", check.rule)),
        };
        div()
            .flex()
            .gap_2()
            .items_start()
            .child(div().flex_none().pt(px(2.)).child(Icon::new(icon).xsmall().text_color(color)))
            .child(div().min_w_0().child(SharedString::from(text)))
    }

    fn render_content(
        &self,
        cell: &Cell,
        answer: &Answer,
        view: &AnswerView,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let muted = cx.theme().muted_foreground;
        let is_searched = !view.search.read(cx).value().is_empty();
        let remark = |text: &'static str| div().px_3().text_color(muted).child(text).into_any_element();
        match view.tab {
            AnswerTab::Tree => div()
                .px_3()
                .flex()
                .flex_col()
                .gap_2()
                .when(self.active == Some(cell.id) || is_searched, |tree| {
                    tree.child(
                        Input::new(&view.search)
                            .prefix(Icon::new(IconName::Search).xsmall().text_color(muted))
                            .cleanable(true)
                            .small()
                            .text_size(BODY)
                            .aria_label("Search the answer"),
                    )
                })
                .child(self.render_tree(cell.id, view, cx))
                .into_any_element(),
            AnswerTab::Text if answer.body_kind == BodyKind::Binary => {
                remark("This is not text. Send it from the command line to keep it in a file.")
            }
            AnswerTab::Text if answer.shown_body.is_empty() => remark("The body is empty."),
            AnswerTab::Text => self.render_answer_text(answer, view, cx),
            AnswerTab::Headers => div()
                .px_3()
                .flex()
                .flex_col()
                .gap_1()
                .font_family(mono)
                .text_size(SECONDARY)
                .children(answer.headers.lines().map(|line| div().child(SharedString::from(line.to_owned()))))
                .into_any_element(),
            AnswerTab::History => match &view.history {
                Some(history) => self.render_history(cell.id, history, cx),
                None => remark("Reading the kept answers"),
            },
        }
    }

    fn render_answer_text(&self, answer: &Answer, view: &AnswerView, cx: &mut Context<Self>) -> AnyElement {
        let Some(text) = view.text() else { return div().into_any_element() };
        let lines = answer.shown_body.lines().take(MAX_TEXT_HEIGHT as usize).count() + 1;
        let height = (lines as f32 * LINE_HEIGHT).min(MAX_TEXT_HEIGHT);
        let theme = cx.theme();
        let editor = Editor::new(text)
            .readonly(true)
            .appearance(false)
            .h(relative(1.))
            .text_size(theme.mono_font_size)
            .aria_label("Answer");
        let frame = div()
            .h(px(height))
            .occlude()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .overflow_hidden()
            .child(editor);
        div().px_3().child(frame).into_any_element()
    }

    fn render_history(&self, id: CellId, history: &HistoryView, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        if history.entries.is_empty() {
            let text = "No answers are kept. Keeping them may be switched off.";
            return div().px_3().text_color(muted).child(text).into_any_element();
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
            div()
                .id(("kept", index))
                .px_2()
                .h(px(24.))
                .flex()
                .gap_3()
                .items_center()
                .rounded(px(4.))
                .cursor_pointer()
                .when(is_compared, |row| row.bg(theme.list_active))
                .hover(|row| row.bg(theme.list_active))
                .child(div().w(px(152.)).flex_none().child(format_utc(entry.at)))
                .child(div().flex_1().min_w_0().truncate().child(entry.status.clone()))
                .child(format!("{} ms", entry.milliseconds))
                .child(div().w(px(64.)).child(format_size(entry.size)))
                .child(div().w(px(64.)).text_color(muted).child(role))
                .on_click(cx.listener(move |this, _, window, cx| this.load_history(id, index, window, cx)))
        });
        let rows: Vec<_> = rows.collect();
        div()
            .px_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(SECONDARY)
            .child(div().id("kept").max_h(px(144.)).overflow_y_scroll().children(rows))
            .child(self.render_differences(history, cx))
            .into_any_element()
    }

    fn render_differences(&self, history: &HistoryView, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let summary = match (history.compared, history.differences.len()) {
            (None, _) => "Send it again to compare two answers.".to_owned(),
            (Some(0), _) => "Choose an older answer to compare it with the newest one.".to_owned(),
            (Some(_), 0) => "Nothing changed since the compared answer.".to_owned(),
            (Some(_), 1) => "One difference since the compared answer".to_owned(),
            (Some(_), count) => format!("{count} differences since the compared answer"),
        };
        let side = |sign: &'static str, text: &Option<String>, color| {
            let text = text.as_ref().map(|text| SharedString::from(format!("{sign} {text}")));
            text.map(|text| div().px_2().bg(gpui::Hsla::opacity(&color, 0.12)).truncate().child(text))
        };
        let differences = history.differences.iter().take(MAX_SHOWN_DIFFERENCES).map(|difference| {
            div()
                .flex()
                .flex_col()
                .child(div().text_color(theme.primary).child(SharedString::from(difference.place.clone())))
                .children(side("-", &difference.before, theme.danger))
                .children(side("+", &difference.after, theme.success))
        });
        div().flex().flex_col().gap_2().child(div().font_weight(FontWeight::SEMIBOLD).child(summary)).child(
            div()
                .id("differences")
                .max_h(px(240.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .font_family(theme.mono_font_family.clone())
                .children(differences),
        )
    }
}
