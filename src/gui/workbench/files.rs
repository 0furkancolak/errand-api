//! Saving, moving and deleting cells, and exchanging requests with other programs.

use anyhow::Result;
use gpui::{ClipboardItem, Context, Window};

use super::notices::{confirm, report, show_done, show_error};
use super::{Step, Workbench};
use crate::code::{self, Language};
use crate::gui::draft::Draft;
use crate::gui::file_dialog::choose_file;
use crate::gui::notebook::{Cell, CellId, Direction};
use crate::importer;
use crate::request::SavedRequest;
use crate::store::{IfExists, RequestName};

impl Workbench {
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.active_cell() else { return };
        let (id, saved) = (cell.id, self.write(cell));
        if let Some((name, request)) = report(saved, window, cx) {
            show_done(format!("Saved {name}"), Vec::new(), window, cx);
            // Saving can tidy the text, for example a relative file path becomes absolute.
            let is_tidied = self.active_cell().is_some_and(|cell| cell.draft.differs_from(Some(&request)));
            self.notebook.set_saved(id, name, request);
            self.refresh_cells(cx);
            self.reveal(id);
            if is_tidied {
                self.refresh_editor(window, cx);
            }
        }
    }

    /// A changed name renames the request, as `edit --rename` does.
    fn write(&self, cell: &Cell) -> Result<(RequestName, SavedRequest)> {
        let name = RequestName::parse(cell.name.trim())?;
        let request = cell.draft.to_request()?;
        let store = self.workspace.store();
        match &cell.saved {
            Some(saved) if saved.name == name => store.save(&name, &request, IfExists::Replace)?,
            Some(saved) => {
                let path = store.rename(&saved.name, &name, &request)?;
                self.workspace.history().rename(&saved.name, &name)?;
                path
            }
            None => store.save(&name, &request, IfExists::Fail)?,
        };
        Ok((name, request))
    }

    pub fn move_active(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active else { return };
        for (id, request) in self.notebook.moved(id, direction) {
            let Some(saved) = self.notebook.cell(id).and_then(|cell| cell.saved.as_ref()) else { continue };
            let written = self.workspace.store().save(&saved.name, &request, IfExists::Replace);
            if report(written, window, cx).is_some() {
                self.notebook.keep_order(id, request);
            }
        }
        self.refresh_cells(cx);
        self.reveal(id);
    }

    pub fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.active_cell() else { return };
        let question = match &cell.saved {
            Some(saved) => format!("Delete {} and its kept responses?", saved.name),
            None => "Remove this request? It was never saved.".to_owned(),
        };
        confirm(&question, "Delete", Step::Delete(cell.id), window, cx);
    }

    pub(super) fn delete_now(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.notebook.cell_mut(id) else { return };
        if let Some(saved) = &cell.saved {
            let history = self.workspace.history();
            let deleted =
                self.workspace.store().delete(&saved.name).and_then(|()| history.clear(&saved.name));
            if report(deleted, window, cx).is_none() {
                return;
            }
        }
        cell.exchange.cancel();
        let position = self.visible.iter().position(|visible| *visible == id).unwrap_or_default();
        self.notebook.remove(id);
        self.answers.remove(&id);
        self.active = None;
        self.refresh_cells(cx);
        if let Some(&next) = self.visible.get(position).or(self.visible.last()) {
            self.activate(next, window, cx);
        }
        self.focus.focus(window, cx);
    }

    /// The clipboard keeps the lines of a long command, which a single line field cannot.
    pub fn import_curl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
        if !command.trim_start().starts_with("curl") {
            return show_error("Copy a curl command first".to_owned(), window, cx);
        }
        self.add_from_line(&command, window, cx);
    }

    pub fn import_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |workbench, cx| {
            let Some(path) = choose_file(cx).await else { return };
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                let imported = importer::import_into(&workbench.workspace, &path, None, IfExists::Fail);
                let Some(imported) = report(imported, window, cx) else { return };
                workbench.add_new_files(window, cx);
                workbench.open_chapter(Some(imported.folder.clone()), window, cx);
                let summary = format!("Imported {} requests into {}", imported.count, imported.folder);
                show_done(summary, imported.notes, window, cx);
            });
        })
        .detach();
    }

    /// Unlike `reload` this keeps every cell that is there.
    fn add_new_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.workspace.store();
        for name in report(store.names(), window, cx).unwrap_or_default() {
            if self.notebook.find(&name).is_none()
                && let Some(request) = report(store.load(&name), window, cx)
            {
                let id = self.notebook.add(name.to_string(), Draft::from(&request));
                self.notebook.set_saved(id, name, request);
            }
        }
        self.environments.find_new(&self.workspace);
        self.refresh_cells(cx);
    }

    pub fn copy_code(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.active_cell() else { return };
        let code = cell.draft.to_request().and_then(|request| code::generate(&request, language));
        if let Some(code) = report(code, window, cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(code.value));
            show_done("Copied, with the names of the variables".to_owned(), code.notes, window, cx);
        }
    }
}
