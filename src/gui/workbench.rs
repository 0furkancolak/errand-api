//! The state behind the window and what its buttons and keys do. `view` draws it.

use std::path::PathBuf;

use anyhow::Result;
use gpui::{AppContext, ClipboardItem, Context, Entity, FocusHandle, SharedString, Subscription, Window};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{EditorState, InputEvent, InputState};
use gpui_component::notification::Notification;
use gpui_component::select::SelectState;
use gpui_component::{IndexPath, Theme, ThemeMode, WindowExt};

use super::draft::Draft;
use super::exchange::{Answer, BodyKind, Exchange, State, perform};
use super::file_dialog::choose_file;
use super::query;
use super::request_list::{Entry, matching};
use super::rows::{RowKind, RowList, RowsEdited};
use crate::cli::SendOptions;
use crate::curl::{self, Noted};
use crate::request::{Method, SavedRequest};
use crate::store::{IfExists, RequestName};
use crate::transport::Client;
use crate::workspace::Workspace;

pub const METHODS: [Method; 7] =
    [Method::Get, Method::Post, Method::Put, Method::Patch, Method::Delete, Method::Head, Method::Options];

const JSON: &str = "json";
const PLAIN: &str = "text";

pub type Choices = SelectState<Vec<SharedString>>;

pub struct Workbench {
    pub(super) options: SendOptions,
    pub(super) entries: Vec<Entry>,
    pub(super) selected: Option<Selected>,
    pub(super) editor: RequestEditor,
    pub(super) env_files: Vec<PathBuf>,
    pub(super) env: Entity<Choices>,
    pub(super) exchange: Exchange,
    pub(super) response: ResponseView,
    pub(super) filter: Entity<InputState>,
    pub(super) drawer: Drawer,
    pub(super) focus: FocusHandle,
    pub(super) list_focus: FocusHandle,
    workspace: Workspace,
    _subscriptions: Vec<Subscription>,
}

pub struct Selected {
    pub name: RequestName,
    pub request: SavedRequest,
}

pub struct RequestEditor {
    pub name: Entity<InputState>,
    pub method: Entity<Choices>,
    pub url: Entity<InputState>,
    pub parameters: Entity<RowList>,
    pub headers: Entity<RowList>,
    pub body: Entity<EditorState>,
    pub form: Entity<RowList>,
    pub tab: EditorTab,
}

pub struct ResponseView {
    pub body: Entity<EditorState>,
    pub headers: Entity<EditorState>,
    pub tab: ResponseTab,
}

#[derive(Clone, Copy, PartialEq)]
pub enum EditorTab {
    Parameters,
    Headers,
    Body,
    Form,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ResponseTab {
    Body,
    Headers,
}

/// Whether the request list lies over the content in a narrow window.
#[derive(Clone, Copy, PartialEq)]
pub enum Drawer {
    Closed,
    Open,
}

#[derive(Clone, Copy)]
pub enum Direction {
    Previous,
    Next,
}

/// Something that replaces what is in the editor.
#[derive(Clone)]
enum Step {
    Open(RequestName),
    StartNew,
    ShowImported(Noted<SavedRequest>),
    Delete(RequestName),
    Close,
}

impl RequestEditor {
    fn new(window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        let methods: Vec<SharedString> = METHODS.iter().map(|method| method.to_string().into()).collect();
        Self {
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Untitled request")),
            method: cx.new(|cx| SelectState::new(methods, Some(IndexPath::new(0)), window, cx)),
            url: cx.new(|cx| InputState::new(window, cx).placeholder("https://… or {{base_url}}/…")),
            parameters: cx.new(|cx| RowList::new(RowKind::Parameter, window, cx)),
            headers: cx.new(|cx| RowList::new(RowKind::Header, window, cx)),
            body: cx.new(|cx| new_editor(JSON, window, cx).placeholder("Request body")),
            form: cx.new(|cx| RowList::new(RowKind::FormField, window, cx)),
            tab: EditorTab::Parameters,
        }
    }

    pub fn draft(&self, cx: &gpui::App) -> Draft {
        let row = self.method.read(cx).selected_index(cx).map_or(0, |index| index.row);
        Draft {
            method: METHODS.get(row).copied().unwrap_or(Method::Get),
            url: self.url.read(cx).value().to_string(),
            headers: self.headers.read(cx).rows(cx),
            body: self.body.read(cx).value().to_string(),
            form: self.form.read(cx).rows(cx),
        }
    }

    fn show(&mut self, name: &str, draft: &Draft, window: &mut Window, cx: &mut Context<Workbench>) {
        let row = METHODS.iter().position(|method| *method == draft.method);
        self.name.update(cx, |input, cx| input.set_value(name.to_owned(), window, cx));
        self.method.update(cx, |select, cx| select.set_selected_index(row.map(IndexPath::new), window, cx));
        self.url.update(cx, |input, cx| input.set_value(draft.url.clone(), window, cx));
        self.parameters.update(cx, |list, cx| list.set(&query::parameters(&draft.url), window, cx));
        self.headers.update(cx, |list, cx| list.set(&draft.headers, window, cx));
        self.body.update(cx, |input, cx| input.set_value(draft.body.clone(), window, cx));
        self.form.update(cx, |list, cx| list.set(&draft.form, window, cx));
        self.tab = if !draft.form.is_empty() {
            EditorTab::Form
        } else if !draft.body.is_empty() {
            EditorTab::Body
        } else if !draft.headers.is_empty() {
            EditorTab::Headers
        } else {
            EditorTab::Parameters
        };
    }

    /// The address and the parameters show the same thing, so each follows the other.
    fn read_parameters(&self, window: &mut Window, cx: &mut Context<Workbench>) {
        let rows = query::parameters(&self.url.read(cx).value());
        self.parameters.update(cx, |list, cx| list.set(&rows, window, cx));
    }

    fn write_parameters(&self, window: &mut Window, cx: &mut Context<Workbench>) {
        let rows = self.parameters.read(cx).rows(cx);
        let url = query::with_parameters(&self.url.read(cx).value(), &rows);
        self.url.update(cx, |input, cx| input.set_value(url, window, cx));
    }
}

impl ResponseView {
    fn new(window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        Self {
            body: cx.new(|cx| new_editor(PLAIN, window, cx)),
            headers: cx.new(|cx| new_editor(PLAIN, window, cx)),
            tab: ResponseTab::Body,
        }
    }

    pub fn visible(&self) -> &Entity<EditorState> {
        match self.tab {
            ResponseTab::Body => &self.body,
            ResponseTab::Headers => &self.headers,
        }
    }

    fn clear(&mut self) {
        // The old text stays in memory only until the next answer is shown.
        self.tab = ResponseTab::Body;
    }

    /// The language of an editor is fixed, so the body gets a new one.
    fn show(&mut self, answer: &Answer, window: &mut Window, cx: &mut Context<Workbench>) {
        let language = if answer.body_kind == BodyKind::Json { JSON } else { PLAIN };
        let body = answer.shown_body.clone();
        self.body = cx.new(|cx| new_editor(language, window, cx).default_value(body));
        self.headers.update(cx, |editor, cx| editor.set_value(answer.headers.clone(), window, cx));
    }
}

fn new_editor(language: &'static str, window: &mut Window, cx: &mut Context<EditorState>) -> EditorState {
    EditorState::new(window, cx).language(language).folding(false)
}

impl Workbench {
    pub fn new(
        workspace: Workspace,
        options: SendOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = RequestEditor::new(window, cx);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search requests"));
        let env = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let subscriptions = vec![
            // Without a focused element the window would no longer react to shortcuts.
            cx.on_focus_lost(window, |workbench, window, cx| workbench.focus.focus(window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx)
            }),
            cx.subscribe_in(&editor.url, window, |workbench, _, event, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => workbench.send(window, cx),
                    InputEvent::Change => workbench.editor.read_parameters(window, cx),
                    _ => {}
                }
                cx.notify();
            }),
            cx.subscribe_in(&editor.parameters, window, |workbench, _, _: &RowsEdited, window, cx| {
                workbench.editor.write_parameters(window, cx);
                cx.notify();
            }),
            cx.observe(&editor.name, |_, _, cx| cx.notify()),
            cx.subscribe(&filter, |workbench, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    // In a narrow window the matches would be hidden otherwise.
                    workbench.drawer = Drawer::Open;
                    cx.notify();
                }
            }),
            cx.observe(&editor.headers, |_, _, cx| cx.notify()),
            cx.observe(&editor.form, |_, _, cx| cx.notify()),
            cx.observe(&editor.body, |_, _, cx| cx.notify()),
        ];
        let mut workbench = Self {
            env_files: options.env.iter().cloned().collect(),
            options,
            entries: Vec::new(),
            selected: None,
            editor,
            env,
            exchange: Exchange::default(),
            response: ResponseView::new(window, cx),
            filter,
            drawer: Drawer::Closed,
            focus: cx.focus_handle(),
            list_focus: cx.focus_handle(),
            workspace,
            _subscriptions: subscriptions,
        };
        workbench.reload(window, cx);
        workbench.refresh_env_files(window, cx);
        if let Some(first) = workbench.entries.first() {
            workbench.open(first.name.clone(), window, cx);
        }
        workbench.editor.url.update(cx, |input, cx| input.focus(window, cx));
        workbench
    }

    pub fn has_changes(&self, cx: &gpui::App) -> bool {
        let saved = self.selected.as_ref();
        let name = saved.map_or("", |selected| selected.name.as_str());
        self.editor.name.read(cx).value() != name
            || self.editor.draft(cx).differs_from(saved.map(|selected| &selected.request))
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.workspace.store();
        let names = report(store.names(), window, cx).unwrap_or_default();
        self.entries.clear();
        for name in names {
            if let Some(request) = report(store.load(&name), window, cx) {
                self.entries.push(Entry::new(name, &request));
            }
        }
        cx.notify();
    }

    /// Takes the step at once, or after the user agreed to lose the changes.
    fn leave_draft(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_changes(cx) {
            confirm("Discard the changes to this request?", "Discard", step, window, cx);
        } else {
            self.take(step, window, cx);
        }
    }

    fn take(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            Step::Open(name) => self.open(name, window, cx),
            Step::StartNew => self.show_new(&Draft::default(), window, cx),
            Step::ShowImported(imported) => {
                self.show_new(&Draft::from(&imported.value), window, cx);
                show_done("Imported; give it a name to save it".to_owned(), imported.notes, window, cx);
            }
            Step::Delete(name) => self.delete_now(&name, window, cx),
            Step::Close => window.remove_window(),
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_draft(Step::Close, window, cx);
    }

    pub fn visible_entries(&self, cx: &gpui::App) -> Vec<usize> {
        matching(&self.entries, &self.filter.read(cx).value())
    }

    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn toggle_drawer(&mut self, cx: &mut Context<Self>) {
        self.drawer = if self.drawer == Drawer::Open { Drawer::Closed } else { Drawer::Open };
        cx.notify();
    }

    pub fn select(&mut self, name: RequestName, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_ref().is_some_and(|selected| selected.name == name) {
            return;
        }
        self.leave_draft(Step::Open(name), window, cx);
    }

    pub fn select_neighbour(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.visible_entries(cx);
        let is_selected = |&index: &usize| {
            self.selected.as_ref().is_some_and(|selected| selected.name == self.entries[index].name)
        };
        let next = match (visible.iter().position(is_selected), direction) {
            (None, _) => 0,
            (Some(position), Direction::Previous) => position.saturating_sub(1),
            (Some(position), Direction::Next) => position + 1,
        };
        if let Some(&index) = visible.get(next) {
            let entry = &self.entries[index];
            self.select(entry.name.clone(), window, cx);
        }
    }

    fn open(&mut self, name: RequestName, window: &mut Window, cx: &mut Context<Self>) {
        let loaded = self.workspace.store().load(&name);
        if let Some(request) = report(loaded, window, cx) {
            self.drawer = Drawer::Closed;
            self.editor.show(name.as_str(), &Draft::from(&request), window, cx);
            self.selected = Some(Selected { name, request });
            self.clear_response(cx);
        }
    }

    fn clear_response(&mut self, cx: &mut Context<Self>) {
        self.exchange.clear();
        self.response.clear();
        cx.notify();
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_draft(Step::StartNew, window, cx);
    }

    fn show_new(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer = Drawer::Closed;
        self.selected = None;
        self.editor.show("", draft, window, cx);
        self.clear_response(cx);
        self.editor.name.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.try_save(cx);
        if let Some(selected) = report(saved, window, cx) {
            show_done(format!("Saved {}", selected.name), Vec::new(), window, cx);
            self.selected = Some(selected);
            self.show_what_was_saved(window, cx);
            self.reload(window, cx);
        }
    }

    /// Saving can tidy the text, for example a relative file path becomes absolute.
    fn show_what_was_saved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_changes(cx)
            && let Some(selected) = &self.selected
        {
            self.editor.show(selected.name.as_str(), &Draft::from(&selected.request), window, cx);
        }
    }

    /// A changed name renames the request, as `edit --rename` does.
    fn try_save(&self, cx: &gpui::App) -> Result<Selected> {
        let name = RequestName::parse(self.editor.name.read(cx).value().trim())?;
        let request = self.editor.draft(cx).to_request()?;
        let store = self.workspace.store();
        match &self.selected {
            Some(selected) if selected.name == name => store.save(&name, &request, IfExists::Replace)?,
            Some(selected) => store.rename(&selected.name, &name, &request)?,
            None => store.save(&name, &request, IfExists::Fail)?,
        };
        Ok(Selected { name, request })
    }

    pub fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(selected) = &self.selected {
            let question = format!("Delete {}?", selected.name);
            confirm(&question, "Delete", Step::Delete(selected.name.clone()), window, cx);
        }
    }

    fn delete_now(&mut self, name: &RequestName, window: &mut Window, cx: &mut Context<Self>) {
        let deleted = self.workspace.store().delete(name);
        if report(deleted, window, cx).is_some() {
            self.show_new(&Draft::default(), window, cx);
            show_done(format!("Deleted {name}"), Vec::new(), window, cx);
            self.reload(window, cx);
        }
    }

    pub fn import_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
        if command.trim().is_empty() {
            return show_error("Copy a curl command first".to_owned(), window, cx);
        }
        let imported = curl::import(&command);
        if let Some(imported) = report(imported, window, cx) {
            self.leave_draft(Step::ShowImported(imported), window, cx);
        }
    }

    pub fn copy_as_curl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = self.editor.draft(cx).to_request();
        if let Some(request) = report(request, window, cx) {
            let exported = curl::export(&request);
            cx.write_to_clipboard(ClipboardItem::new_string(exported.value));
            show_done("Copied as curl".to_owned(), exported.notes, window, cx);
        }
    }

    /// Sends what is in the editor, saved or not.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = self.editor.draft(cx).to_request();
        let Some(request) = report(request, window, cx) else { return };
        let env = self.chosen_env_file(cx);
        let client = Client::new(self.options.limits(), self.options.redirects());
        self.clear_response(cx);
        let ticket = self.exchange.start(client.clone());

        let workspace = self.workspace.clone();
        let work = cx.background_spawn(async move { perform(&client, &workspace, env, &request) });
        cx.spawn_in(window, async move |workbench, cx| {
            let result = work.await;
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                if workbench.exchange.finish(ticket, result) {
                    workbench.show_answer(window, cx);
                }
            });
        })
        .detach();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.exchange.cancel();
        cx.notify();
    }

    fn show_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let State::Answered(answer) = self.exchange.state() {
            self.response.show(answer, window, cx);
        }
        cx.notify();
    }

    pub fn copy_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(answer) = self.exchange.answer() else { return };
        let text = match self.response.tab {
            ResponseTab::Body => answer.full_body.clone(),
            ResponseTab::Headers => Some(answer.headers.clone()),
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            show_done("Copied".to_owned(), Vec::new(), window, cx);
        }
    }

    pub fn search_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.response.visible().update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.open_search(false, cx);
        });
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if Theme::global(cx).is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
        Theme::change(mode, Some(window), cx);
    }

    /// The first choice stands for `default.env`, the others are `env_files` in order.
    fn chosen_env_file(&self, cx: &gpui::App) -> Option<PathBuf> {
        let row = self.env.read(cx).selected_index(cx)?.row;
        self.env_files.get(row.checked_sub(1)?).cloned()
    }

    fn refresh_env_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.options.env.clone();
        for file in self.workspace.env_files() {
            if !self.env_files.contains(&file) {
                self.env_files.push(file);
            }
        }
        self.show_env_files(chosen, window, cx);
    }

    fn show_env_files(&mut self, chosen: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let names = self.env_files.iter().map(|file| {
            let name = file.file_name().unwrap_or(file.as_os_str());
            SharedString::from(name.to_string_lossy().into_owned())
        });
        let choices: Vec<_> = std::iter::once("default.env".into()).chain(names).collect();
        let position = chosen.and_then(|chosen| self.env_files.iter().position(|file| *file == chosen));
        let row = position.map_or(0, |position| position + 1);
        self.env.update(cx, |select, cx| {
            select.set_items(choices, window, cx);
            select.set_selected_index(Some(IndexPath::new(row)), window, cx);
        });
    }

    pub fn choose_env_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |workbench, cx| {
            let Some(path) = choose_file(cx).await else { return };
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                if !workbench.env_files.contains(&path) {
                    workbench.env_files.push(path.clone());
                }
                workbench.show_env_files(Some(path), window, cx);
            });
        })
        .detach();
    }
}

/// Asks first, then takes the step. An open question is not replaced by another one.
fn confirm(question: &str, yes: &'static str, step: Step, window: &mut Window, cx: &mut Context<Workbench>) {
    if window.has_active_dialog(cx) {
        return;
    }
    let question = SharedString::from(question.to_owned());
    let workbench = cx.weak_entity();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (workbench, step) = (workbench.clone(), step.clone());
        dialog.title(question.clone()).ok_text(yes).ok_variant(ButtonVariant::Danger).show_cancel(true).on_ok(
            move |_, window, cx| {
                // The window may have been closed in the meantime.
                let _ = workbench.update(cx, |workbench, cx| workbench.take(step.clone(), window, cx));
                true
            },
        )
    });
}

/// Shows an error in the window and turns it into `None`.
fn report<T>(result: Result<T>, window: &mut Window, cx: &mut Context<Workbench>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            show_error(format!("{error:#}"), window, cx);
            None
        }
    }
}

fn show_error(text: String, window: &mut Window, cx: &mut Context<Workbench>) {
    window.push_notification(Notification::error(text), cx);
}

/// Remarks need time to read, so they stay until they are closed.
fn show_done(text: String, notes: Vec<String>, window: &mut Window, cx: &mut Context<Workbench>) {
    let has_notes = !notes.is_empty();
    let text = std::iter::once(text).chain(notes).collect::<Vec<_>>().join(". ");
    window.push_notification(Notification::success(text).autohide(!has_notes), cx);
}
