//! How the answer of one cell is looked at: which side of it, what is searched and folded.

use gpui::{AppContext, Context, Entity, Subscription, UniformListScrollHandle, Window};
use gpui_component::input::{EditorState, InputEvent, InputState};

use super::editor::{JSON, PLAIN, new_editor, new_input};
use super::exchange::{Answer, BodyKind};
use super::notebook::CellId;
use super::workbench::Workbench;
use crate::compare::Difference;
use crate::history::Entry;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnswerTab {
    Tree,
    Text,
    Headers,
    History,
}

pub struct AnswerView {
    pub tab: AnswerTab,
    pub search: Entity<InputState>,
    /// The lines of the tree that are not folded and match the search.
    pub lines: Vec<usize>,
    pub scroll: UniformListScrollHandle,
    pub history: Option<HistoryView>,
    text: Option<Entity<EditorState>>,
    _search_changes: Subscription,
}

/// The kept responses of a request, and what changed since one of them.
pub struct HistoryView {
    /// Newest first.
    pub entries: Vec<Entry>,
    pub compared: Option<usize>,
    pub differences: Vec<Difference>,
}

impl AnswerView {
    pub fn new(id: CellId, window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        let search = new_input("Search, or a path like $.items[0]", window, cx);
        let changes = cx.subscribe(&search, move |workbench, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                workbench.refresh_lines(id, cx);
            }
        });
        Self {
            tab: AnswerTab::Tree,
            search,
            lines: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            history: None,
            text: None,
            _search_changes: changes,
        }
    }

    pub fn show(&mut self, answer: &Answer, window: &mut Window, cx: &mut Context<Workbench>) {
        self.text = None;
        self.history = None;
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        self.lines = answer.tree.visible("");
        self.tab = if answer.document.is_some() { AnswerTab::Tree } else { AnswerTab::Text };
        self.prepare_text(answer, window, cx);
    }

    /// The editor is made when it is first needed, because it reads the whole text.
    pub fn prepare_text(&mut self, answer: &Answer, window: &mut Window, cx: &mut Context<Workbench>) {
        if self.tab == AnswerTab::Text && self.text.is_none() {
            let language = if answer.body_kind == BodyKind::Json { JSON } else { PLAIN };
            let body = answer.shown_body.clone();
            self.text = Some(cx.new(|cx| new_editor(language, window, cx).default_value(body)));
        }
    }

    pub fn text(&self) -> Option<&Entity<EditorState>> {
        self.text.as_ref()
    }
}
