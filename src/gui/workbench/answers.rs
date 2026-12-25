//! Looking through an answer and using its values.

use gpui::{AppContext, ClipboardItem, Context, Window};
use serde_json::Value;

use super::Workbench;
use super::notices::{report, show_done, show_error};
use crate::compare::compare;
use crate::gui::answer_view::{AnswerTab, AnswerView, HistoryView};
use crate::gui::draft::Row;
use crate::gui::editor::Section;
use crate::gui::exchange::Answer;
use crate::gui::json_tree::{expectation_for, variable_name};
use crate::gui::notebook::CellId;
use crate::json_path::JsonPath;
use crate::mask::is_sensitive;
use crate::rule::plain_text;

/// The kept response before the newest one.
const PREVIOUS: usize = 1;

impl Workbench {
    pub fn answer_of(&self, id: CellId) -> Option<(&Answer, &AnswerView)> {
        Some((self.notebook.cell(id)?.exchange.answer()?, self.answers.get(&id)?))
    }

    pub fn show_tab(&mut self, id: CellId, tab: AnswerTab, window: &mut Window, cx: &mut Context<Self>) {
        let answer = self.notebook.cell(id).and_then(|cell| cell.exchange.answer());
        if let (Some(answer), Some(view)) = (answer, self.answers.get_mut(&id)) {
            view.tab = tab;
            view.prepare_text(answer, window, cx);
        }
        if tab == AnswerTab::History {
            self.load_history(id, PREVIOUS, window, cx);
        }
        cx.notify();
    }

    pub fn refresh_lines(&mut self, id: CellId, cx: &mut Context<Self>) {
        let answer = self.notebook.cell(id).and_then(|cell| cell.exchange.answer());
        if let (Some(answer), Some(view)) = (answer, self.answers.get_mut(&id)) {
            view.lines = answer.tree.visible(&view.search.read(cx).value());
        }
        cx.notify();
    }

    pub fn toggle_line(&mut self, id: CellId, line: usize, cx: &mut Context<Self>) {
        if let Some(answer) = self.notebook.cell_mut(id).and_then(|cell| cell.exchange.answer_mut()) {
            answer.tree.toggle(line);
        }
        self.refresh_lines(id, cx);
    }

    /// Folds everything, or opens it when most of it is folded already.
    pub fn toggle_all_lines(&mut self, id: CellId, cx: &mut Context<Self>) {
        if let Some(answer) = self.notebook.cell_mut(id).and_then(|cell| cell.exchange.answer_mut()) {
            if answer.tree.has_folded() { answer.tree.unfold_all() } else { answer.tree.fold_all() }
        }
        self.refresh_lines(id, cx);
    }

    /// Finds the active answer by path or words, or opens the search of its text.
    pub fn search_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, view)) = self.active.and_then(|id| self.answer_of(id)) else { return };
        if let (AnswerTab::Text, Some(text)) = (view.tab, view.text().cloned()) {
            text.update(cx, |editor, cx| {
                editor.focus(window, cx);
                editor.open_search(false, cx);
            });
        } else {
            view.search.clone().update(cx, |input, cx| input.focus(window, cx));
        }
    }

    pub fn copy_answer(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((answer, view)) = self.answer_of(id) else { return };
        let text = match view.tab {
            AnswerTab::Headers => Some(answer.headers.clone()),
            _ => answer.full_body.clone(),
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            show_done("Copied".to_owned(), Vec::new(), window, cx);
        }
    }

    pub fn copy_path(&mut self, path: &JsonPath, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(path.to_string()));
        show_done(format!("Copied {path}"), Vec::new(), window, cx);
    }

    /// Adds a rule that keeps this value each time, and keeps the present one for the next cells.
    pub fn capture_value(
        &mut self,
        id: CellId,
        path: &JsonPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(value) = self.value_at(id, path) else { return };
        let (value, source) = (plain_text(value), format!("json {path}"));
        let Some(cell) = self.notebook.cell_mut(id) else { return };
        let mut draft = cell.draft.clone();
        draft.captures.retain(|row| !row.is_blank());
        let kept = draft.captures.iter().find(|row| row.value.trim() == source).map(|row| row.name.clone());
        let name = kept.unwrap_or_else(|| {
            let name = free_variable(&variable_name(path), &draft.captures);
            draft.captures.push(Row { name: name.clone(), value: source });
            name
        });
        cell.set_draft(draft);
        self.session.keep(&[(name.clone(), value)]);
        self.save_session(window, cx);
        self.show_rule(id, Section::Captures, window, cx);
        show_done(format!("{{{{{name}}}}} can be used in the next requests"), Vec::new(), window, cx);
    }

    pub fn expect_value(&mut self, id: CellId, path: &JsonPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(value) = self.value_at(id, path) else { return };
        let rule = expectation_for(path, value);
        if path.last_key().is_some_and(is_sensitive) {
            return show_error(
                "This looks secret and would be written into the request".to_owned(),
                window,
                cx,
            );
        }
        let Some(cell) = self.notebook.cell_mut(id) else { return };
        let mut draft = cell.draft.clone();
        draft.expectations.retain(|row| !row.is_blank());
        draft.expectations.push(Row { name: String::new(), value: rule });
        cell.set_draft(draft);
        self.show_rule(id, Section::Expectations, window, cx);
    }

    fn show_rule(&mut self, id: CellId, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(id, window, cx);
        self.editor.section = Some(section);
        self.refresh_editor(window, cx);
    }

    fn value_at(&self, id: CellId, path: &JsonPath) -> Option<&Value> {
        let document = self.notebook.cell(id)?.exchange.answer()?.document.as_ref()?;
        path.find(document)
    }

    /// Reads the kept responses and compares one of them with the newest.
    pub fn load_history(&mut self, id: CellId, compared: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self.notebook.cell(id).and_then(|cell| cell.saved.as_ref()) else { return };
        let (history, name) = (self.workspace.history(), saved.name.clone());
        let work = cx.background_spawn(async move {
            let entries: Vec<_> = history.entries(&name)?.into();
            let pair = entries.first().zip(entries.get(compared));
            let differences = pair.map(|(newest, older)| compare(older, newest));
            let compared = differences.as_ref().map(|_| compared);
            anyhow::Ok(HistoryView { entries, compared, differences: differences.unwrap_or_default() })
        });
        cx.spawn_in(window, async move |workbench, cx| {
            let loaded = work.await;
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                let loaded = report(loaded, window, cx);
                if let Some(view) = workbench.answers.get_mut(&id) {
                    view.history = loaded;
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn free_variable(wanted: &str, taken: &[Row]) -> String {
    let is_free = |name: &String| taken.iter().all(|row| row.name.trim() != name);
    let numbered = (2..).map(|number| format!("{wanted}_{number}"));
    std::iter::once(wanted.to_owned()).chain(numbered).find(is_free).unwrap_or_default()
}
