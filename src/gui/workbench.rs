//! The state behind the window and what its buttons and keys do. `view` draws it.

mod answers;
mod files;
mod notices;
mod sending;
mod variables;

use std::collections::HashMap;

use gpui::{
    AppContext, Bounds, Context, Entity, FocusHandle, ListAlignment, ListOffset, ListState, Pixels,
    Subscription, Window, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{Theme, ThemeMode};

use self::notices::{confirm, report, show_error};
use super::answer_view::AnswerView;
use super::command_line::{self, Input};
use super::draft::Draft;
use super::editor::{CellEditor, Section, new_input};
use super::environment::Environments;
use super::notebook::{Cell, CellId, Direction, Notebook, Run};
use super::query;
use super::request_list::{Entry, matching};
use super::update_bar::{InstallAsked, UpdateBar};
use super::view::{WindowWidth, update_look};
use crate::cli::SendOptions;
use crate::request::SavedRequest;
use crate::session::{Cookies, Session};
use crate::store::RequestName;
use crate::workspace::Workspace;

const MAX_MATCHES: usize = 8;
/// Rows just outside of the panel are drawn too, so that scrolling is smooth.
const OVERDRAW: f32 = 400.;

pub struct Workbench {
    pub(super) options: SendOptions,
    pub(super) notebook: Notebook,
    pub(super) active: Option<CellId>,
    pub(super) editor: CellEditor,
    pub(super) answers: HashMap<CellId, AnswerView>,
    pub(super) command: CommandLine,
    pub(super) environments: Environments,
    pub(super) session: Session,
    pub(super) cookies: Cookies,
    pub(super) assignment: Assignment,
    pub(super) side_panel: SidePanel,
    pub(super) side_view: SideView,
    pub(super) run: Option<Run>,
    /// The cells of the open chapter, as the scrolling list counts them.
    pub(super) visible: Vec<CellId>,
    pub(super) list: ListState,
    pub(super) focus: FocusHandle,
    pub(super) updates: Entity<UpdateBar>,
    workspace: Workspace,
    _subscriptions: Vec<Subscription>,
}

/// The field in the toolbar and the saved requests that match it.
pub struct CommandLine {
    pub input: Entity<InputState>,
    pub matches: Vec<Entry>,
    pub chosen: usize,
}

/// A variable that gets its value by hand.
pub struct Assignment {
    pub name: Option<String>,
    pub value: Entity<InputState>,
}

/// `Automatic` shows it when there is room beside the request.
#[derive(Clone, Copy, PartialEq)]
pub enum SidePanel {
    Automatic,
    Shown,
    Hidden,
}

#[derive(Clone, Copy, PartialEq)]
pub enum SideView {
    Requests,
    Variables,
}

/// Something that cannot be taken back and is asked about first.
#[derive(Clone)]
pub(super) enum Step {
    Delete(CellId),
    Reload,
    Close,
    InstallUpdate,
}

impl Workbench {
    pub fn new(
        workspace: Workspace,
        options: SendOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = CellEditor::new(window, cx);
        let command = CommandLine {
            input: new_input("Find a request, or type GET https://… to send one", window, cx),
            matches: Vec::new(),
            chosen: 0,
        };
        let assignment = Assignment { name: None, value: new_input("Value for this session", window, cx) };
        let mut subscriptions = editor.watch(window, cx);
        subscriptions.extend([
            // Without a focused element the window would no longer react to shortcuts.
            cx.on_focus_lost(window, |workbench, window, cx| workbench.focus.focus(window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx)
            }),
            cx.subscribe_in(&command.input, window, |workbench, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => workbench.run_command(window, cx),
                InputEvent::Change => workbench.find_matches(cx),
                _ => {}
            }),
            cx.subscribe_in(&assignment.value, window, |workbench, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    workbench.assign(window, cx);
                }
            }),
        ]);
        let focus = cx.focus_handle();
        let updates = cx.new(|cx| UpdateBar::new(update_look(cx), focus.clone(), cx));
        subscriptions.push(cx.subscribe_in(
            &updates,
            window,
            |workbench, _, _: &InstallAsked, window, cx| {
                workbench.risk_unsaved("Install without saving", Step::InstallUpdate, window, cx);
            },
        ));
        let session_file = options.session.as_deref().map(|name| workspace.session_file(name)).transpose();
        let session = report(session_file.and_then(Session::open), window, cx);
        let mut workbench = Self {
            environments: Environments::open(&workspace, options.env.as_deref()),
            cookies: options.cookies(),
            options,
            notebook: Notebook::default(),
            active: None,
            editor,
            answers: HashMap::new(),
            command,
            session: session.unwrap_or_default(),
            assignment,
            side_panel: SidePanel::Automatic,
            side_view: SideView::Requests,
            run: None,
            visible: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            focus,
            updates,
            workspace,
            _subscriptions: subscriptions,
        };
        workbench.reload(window, cx);
        workbench.focus_command(window, cx);
        workbench
    }

    /// Reads all requests again. What is not saved is lost.
    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_all(cx);
        let store = self.workspace.store();
        let names = report(store.names(), window, cx).unwrap_or_default();
        let mut requests: Vec<(RequestName, SavedRequest)> = Vec::new();
        for name in names {
            if let Some(request) = report(store.load(&name), window, cx) {
                requests.push((name, request));
            }
        }
        let chapter = self.notebook.chapter().map(str::to_owned);
        self.notebook = Notebook::new(requests);
        self.active = None;
        self.answers.clear();
        self.environments.reload();
        self.environments.find_new(&self.workspace);
        let chapter = chapter.filter(|chapter| self.notebook.chapters().contains(chapter));
        self.open_chapter(chapter, window, cx);
    }

    fn take(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            Step::Delete(id) => self.delete_now(id, window, cx),
            Step::Reload => self.reload(window, cx),
            Step::Close => window.remove_window(),
            Step::InstallUpdate => self.updates.update(cx, UpdateBar::install_now),
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.risk_unsaved("Close without saving", Step::Close, window, cx);
    }

    pub fn ask_to_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.risk_unsaved("Read again", Step::Reload, window, cx);
    }

    fn risk_unsaved(&mut self, yes: &'static str, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        match self.notebook.unsaved() {
            0 => self.take(step, window, cx),
            1 => confirm("One request is not saved. Its changes would be lost.", yes, step, window, cx),
            count => {
                let question = format!("{count} requests are not saved. Their changes would be lost.");
                confirm(&question, yes, step, window, cx);
            }
        }
    }

    pub fn active_cell(&self) -> Option<&Cell> {
        self.notebook.cell(self.active?)
    }

    pub fn open_chapter(&mut self, chapter: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.notebook.show_chapter(chapter);
        self.refresh_cells(cx);
        if self.active.is_none_or(|active| !self.visible.contains(&active)) {
            self.active = None;
            if let Some(&first) = self.visible.first() {
                self.activate(first, window, cx);
            }
        }
    }

    pub fn open_neighbour_chapter(
        &mut self,
        direction: Direction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chapters: Vec<_> =
            std::iter::once(None).chain(self.notebook.chapters().into_iter().map(Some)).collect();
        let current = chapters.iter().position(|chapter| chapter.as_deref() == self.notebook.chapter());
        if let Some(chapter) = neighbour(&chapters, current, direction) {
            self.open_chapter(chapter.clone(), window, cx);
        }
    }

    /// Tells the scrolling list which cells there are now.
    fn refresh_cells(&mut self, cx: &mut Context<Self>) {
        let visible = self.notebook.visible();
        if visible != self.visible {
            self.list.splice(0..self.visible.len(), visible.len());
            self.visible = visible;
        }
        cx.notify();
    }

    /// Puts the cell into the editor. What was typed before is already in its own cell.
    pub fn activate(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        if self.active != Some(id)
            && let Some(cell) = self.notebook.cell(id)
        {
            let (name, draft) = (cell.name.clone(), cell.draft.clone());
            self.active = Some(id);
            self.editor.section = first_section(&draft);
            self.editor.show(&name, &draft, window, cx);
        }
        self.reveal(id);
        cx.notify();
    }

    /// Shows a changed draft of the active cell in the editor.
    fn refresh_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cell) = self.active_cell() {
            let (name, draft) = (cell.name.clone(), cell.draft.clone());
            self.editor.show(&name, &draft, window, cx);
        }
        cx.notify();
    }

    /// Scrolls the list to the cell unless all of it can be seen.
    fn reveal(&self, id: CellId) {
        let Some(position) = self.visible.iter().position(|visible| *visible == id) else { return };
        let page = self.list.viewport_bounds();
        let is_seen = |cell: Bounds<Pixels>| cell.top() >= page.top() && cell.bottom() <= page.bottom();
        if !self.list.bounds_for_item(position).is_some_and(is_seen) {
            self.list.scroll_to(ListOffset { item_ix: position, offset_in_item: px(0.) });
        }
    }

    /// Opens a request from the list, which gives way when it covers the request.
    pub fn choose_request(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(id, window, cx);
        if WindowWidth::of(window) == WindowWidth::Narrow {
            self.side_panel = SidePanel::Automatic;
        }
    }

    pub fn activate_neighbour(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.visible.iter().position(|id| Some(*id) == self.active);
        if let Some(&id) = neighbour(&self.visible, current, direction) {
            self.activate(id, window, cx);
            self.focus.focus(window, cx);
        }
    }

    /// Copies what was typed into the active cell.
    pub(super) fn read_editor(&mut self, cx: &mut Context<Self>) {
        let name = self.editor.name.read(cx).value().to_string();
        let draft = self.editor.draft(cx);
        if let Some(cell) = self.active.and_then(|id| self.notebook.cell_mut(id)) {
            let order = cell.draft.order;
            cell.name = name;
            cell.set_draft(Draft { order, ..draft });
        }
        cx.notify();
    }

    pub fn toggle_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.editor.section = if self.editor.section == Some(section) { None } else { Some(section) };
        cx.notify();
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.notebook.add(self.name_in_chapter(""), Draft::default());
        self.show_added(id, window, cx);
        self.editor.url.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.active_cell() else { return };
        let draft = Draft { order: None, ..cell.draft.clone() };
        let name = self.notebook.free_name(&cell.name).map(|name| name.to_string());
        let id = self.notebook.add(name.unwrap_or_default(), draft);
        self.show_added(id, window, cx);
        self.editor.name.update(cx, |input, cx| input.focus(window, cx));
    }

    fn show_added(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_cells(cx);
        self.activate(id, window, cx);
    }

    fn name_in_chapter(&self, title: &str) -> String {
        match self.notebook.chapter() {
            Some(chapter) => format!("{chapter}/{title}"),
            None => title.to_owned(),
        }
    }

    pub fn focus_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command.input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn leave_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_command(window, cx);
        self.focus.focus(window, cx);
    }

    fn clear_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.command.matches.clear();
        cx.notify();
    }

    fn find_matches(&mut self, cx: &mut Context<Self>) {
        let line = self.command.input.read(cx).value().to_string();
        self.command.chosen = 0;
        self.command.matches.clear();
        if !line.trim().is_empty() && command_line::recognize(&line) == Input::Search {
            let mut entries: Vec<_> = self.notebook.entries().into_iter().map(Some).collect();
            let found = matching(entries.iter().flatten(), &line);
            self.command.matches =
                found.into_iter().take(MAX_MATCHES).filter_map(|index| entries[index].take()).collect();
        }
        cx.notify();
    }

    pub fn choose_match(&mut self, direction: Direction, cx: &mut Context<Self>) {
        let last = self.command.matches.len().saturating_sub(1);
        self.command.chosen = match direction {
            Direction::Previous => self.command.chosen.saturating_sub(1),
            Direction::Next => (self.command.chosen + 1).min(last),
        };
        cx.notify();
    }

    pub fn open_match(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.command.matches.get(index).and_then(|entry| self.notebook.find(&entry.name))
        else {
            return;
        };
        if !self.visible.contains(&id) {
            self.open_chapter(None, window, cx);
        }
        self.activate(id, window, cx);
        self.leave_command(window, cx);
    }

    /// Opens the chosen match, or sends what was typed as a new cell.
    pub fn run_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.command.input.read(cx).value().to_string();
        if line.trim().is_empty() {
            return;
        }
        if command_line::recognize(&line) != Input::Search {
            if self.add_from_line(&line, window, cx) {
                self.clear_command(window, cx);
                self.send_active(window, cx);
            }
        } else if self.command.matches.is_empty() {
            let hint = "No saved request matches. An address starts with http://, https:// or a variable";
            show_error(hint.to_owned(), window, cx);
        } else {
            self.open_match(self.command.chosen, window, cx);
        }
    }

    /// Returns whether the line could be read.
    fn add_from_line(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(read) = report(command_line::read_request(line), window, cx) else { return false };
        let wanted = self.name_in_chapter(&command_line::suggest_name(&read.value));
        let name = self.notebook.free_name(&wanted).map(|name| name.to_string()).unwrap_or(wanted);
        let id = self.notebook.add(name, Draft::from(&read.value));
        self.show_added(id, window, cx);
        notices::show_notes(read.notes, window, cx);
        true
    }

    pub fn toggle_side_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_shown = self.shows_side_panel(window);
        self.side_panel = if is_shown { SidePanel::Hidden } else { SidePanel::Shown };
        cx.notify();
    }

    pub fn show_side_view(&mut self, view: SideView, cx: &mut Context<Self>) {
        self.side_view = view;
        cx.notify();
    }

    /// Shows the side panel too when it is hidden.
    pub fn open_side_view(&mut self, view: SideView, window: &mut Window, cx: &mut Context<Self>) {
        if !self.shows_side_panel(window) {
            self.side_panel = SidePanel::Shown;
        }
        self.show_side_view(view, cx);
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if Theme::global(cx).is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
        Theme::change(mode, Some(window), cx);
    }
}

/// The part of the request that says most about it.
fn first_section(draft: &Draft) -> Option<Section> {
    if !draft.query.is_empty() {
        Some(Section::GraphQl)
    } else if draft.has_form() {
        Some(Section::Form)
    } else if !draft.body.is_empty() {
        Some(Section::Body)
    } else if !query::parameters(&draft.url).is_empty() {
        Some(Section::Parameters)
    } else if !draft.headers.is_empty() {
        Some(Section::Headers)
    } else {
        None
    }
}

fn neighbour<T>(items: &[T], current: Option<usize>, direction: Direction) -> Option<&T> {
    let position = match (current, direction) {
        (None, _) => 0,
        (Some(position), Direction::Previous) => position.checked_sub(1)?,
        (Some(position), Direction::Next) => position + 1,
    };
    items.get(position)
}
