//! Every saved request and every one that is not saved yet, called cells here. Together they are the
//! notebook, and a folder of them that is shown alone is a chapter.

use std::collections::VecDeque;

use anyhow::Result;

use super::draft::Draft;
use super::exchange::{Exchange, Outcome, State};
use super::request_list::Entry;
use crate::request::SavedRequest;
use crate::store::RequestName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellId(u64);

impl CellId {
    /// Tells the elements of different cells apart.
    pub fn key(self) -> u64 {
        self.0
    }
}

pub struct Cell {
    pub id: CellId,
    /// As typed; it becomes the name when the cell is saved.
    pub name: String,
    pub draft: Draft,
    pub saved: Option<Saved>,
    pub exchange: Exchange,
    /// The folder in which an unsaved cell was started.
    started_in: String,
    /// Kept, because reading every text again for each frame would be slow.
    variables: Vec<String>,
}

pub struct Saved {
    pub name: RequestName,
    pub request: SavedRequest,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Direction {
    Previous,
    Next,
}

/// The requests that one click sends, one after the other.
#[derive(Default)]
pub struct Run {
    waiting: VecDeque<CellId>,
    pub passed: usize,
    pub failed: usize,
}

#[derive(Default)]
pub struct Notebook {
    cells: Vec<Cell>,
    /// The folder that is shown. `None` shows everything.
    chapter: Option<String>,
    last_id: u64,
}

impl Cell {
    pub fn has_changes(&self) -> bool {
        let saved = self.saved.as_ref();
        self.name != saved.map_or("", |saved| saved.name.as_str())
            || self.draft.differs_from(saved.map(|saved| &saved.request))
    }

    /// The folder of the saved request, so that the cell stays in place while its name is typed.
    pub fn folder(&self) -> &str {
        self.saved.as_ref().map_or(&self.started_in, |saved| saved.name.folder())
    }

    pub fn title(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or_default()
    }

    pub fn set_draft(&mut self, draft: Draft) {
        self.variables = draft.variable_names();
        self.draft = draft;
    }

    pub fn variables(&self) -> &[String] {
        &self.variables
    }

    fn is_in(&self, chapter: &str) -> bool {
        let folder = self.folder();
        folder == chapter || folder.strip_prefix(chapter).is_some_and(|rest| rest.starts_with('/'))
    }

    pub fn captured_names(&self) -> impl Iterator<Item = &str> {
        self.draft.captures.iter().map(|row| row.name.trim()).filter(|name| !name.is_empty())
    }

    pub fn failed(&self) -> bool {
        match self.exchange.state() {
            State::Failed(_) | State::Cancelled => true,
            State::Answered(answer) => answer.has_failed_checks(),
            State::Idle | State::Running(_) => false,
        }
    }

    /// Unlike `failed` this counts an error status that no rule asked about.
    pub fn needs_attention(&self) -> bool {
        match self.exchange.state() {
            State::Failed(_) => true,
            State::Answered(answer) => answer.outcome == Outcome::Error || answer.has_failed_checks(),
            State::Idle | State::Running(_) | State::Cancelled => false,
        }
    }
}

impl Notebook {
    pub fn new(requests: Vec<(RequestName, SavedRequest)>) -> Self {
        let mut notebook = Self::default();
        for (name, request) in requests {
            let id = notebook.add(name.to_string(), Draft::from(&request));
            notebook.set_saved(id, name, request);
        }
        notebook.sort();
        notebook
    }

    pub fn cell(&self, id: CellId) -> Option<&Cell> {
        self.cells.iter().find(|cell| cell.id == id)
    }

    pub fn cell_mut(&mut self, id: CellId) -> Option<&mut Cell> {
        self.cells.iter_mut().find(|cell| cell.id == id)
    }

    pub fn find(&self, name: &RequestName) -> Option<CellId> {
        let is_match = |cell: &&Cell| cell.saved.as_ref().is_some_and(|saved| saved.name == *name);
        self.cells.iter().find(is_match).map(|cell| cell.id)
    }

    pub fn chapter(&self) -> Option<&str> {
        self.chapter.as_deref()
    }

    pub fn show_chapter(&mut self, chapter: Option<String>) {
        self.chapter = chapter;
    }

    /// Every folder that holds requests or other folders with requests.
    pub fn chapters(&self) -> Vec<String> {
        let mut chapters = Vec::new();
        for cell in &self.cells {
            let folder = cell.folder();
            let ends = folder.match_indices('/').map(|(index, _)| index).chain([folder.len()]);
            chapters.extend(ends.map(|end| folder[..end].to_owned()).filter(|chapter| !chapter.is_empty()));
        }
        chapters.sort();
        chapters.dedup();
        chapters
    }

    /// The cells of the chapter from top to bottom, which is also the order in which they run.
    pub fn visible(&self) -> Vec<CellId> {
        let is_visible = |cell: &&Cell| self.chapter.as_deref().is_none_or(|chapter| cell.is_in(chapter));
        self.cells.iter().filter(is_visible).map(|cell| cell.id).collect()
    }

    /// Adds an unsaved cell at the end of the chapter.
    pub fn add(&mut self, name: String, draft: Draft) -> CellId {
        self.last_id += 1;
        let id = CellId(self.last_id);
        let started_in = self.chapter.clone().unwrap_or_default();
        let mut cell = Cell {
            id,
            name,
            draft: Draft::default(),
            saved: None,
            exchange: Exchange::default(),
            started_in,
            variables: Vec::new(),
        };
        cell.set_draft(draft);
        let last = self.cells.iter().rposition(|other| other.folder() == cell.started_in);
        self.cells.insert(last.map_or(self.cells.len(), |last| last + 1), cell);
        id
    }

    pub fn remove(&mut self, id: CellId) {
        self.cells.retain(|cell| cell.id != id);
        if self.chapter.is_some() && self.visible().is_empty() {
            self.chapter = None;
        }
    }

    pub fn set_saved(&mut self, id: CellId, name: RequestName, request: SavedRequest) {
        if let Some(cell) = self.cell_mut(id) {
            cell.name = name.to_string();
            cell.set_draft(Draft::from(&request));
            cell.saved = Some(Saved { name, request });
        }
        self.sort();
        if self.visible().is_empty() {
            self.chapter = None;
        }
    }

    /// The order of `run`: by folder, position and name. Unsaved cells come last in their folder.
    fn sort(&mut self) {
        self.cells.sort_by_cached_key(|cell| {
            let saved = cell.saved.as_ref();
            let order = saved.and_then(|saved| saved.request.order).unwrap_or(u32::MAX);
            let name = saved.map(|saved| saved.name.clone());
            (cell.folder().to_owned(), saved.is_none(), order, name)
        });
    }

    /// Swaps a saved cell with its neighbour in the folder. Returns the requests whose position
    /// changed; `keep_order` takes them over once they are on the disk.
    pub fn moved(&self, id: CellId, direction: Direction) -> Vec<(CellId, SavedRequest)> {
        let Some(cell) = self.cell(id) else { return Vec::new() };
        let is_sibling = |other: &&Cell| other.saved.is_some() && other.folder() == cell.folder();
        let mut siblings: Vec<_> = self.cells.iter().filter(is_sibling).collect();
        let Some(position) = siblings.iter().position(|other| other.id == id) else { return Vec::new() };
        let target = match direction {
            Direction::Previous => position.checked_sub(1),
            Direction::Next => Some(position + 1).filter(|next| *next < siblings.len()),
        };
        let Some(target) = target else { return Vec::new() };
        siblings.swap(position, target);
        let mut changed = Vec::new();
        for (order, sibling) in (1..).zip(siblings) {
            let Some(saved) = &sibling.saved else { continue };
            if saved.request.order != Some(order) {
                changed.push((sibling.id, SavedRequest { order: Some(order), ..saved.request.clone() }));
            }
        }
        changed
    }

    /// Only the position changes; other unsaved changes of the cell stay.
    pub fn keep_order(&mut self, id: CellId, request: SavedRequest) {
        if let Some(cell) = self.cell_mut(id) {
            cell.draft.order = request.order;
            if let Some(saved) = &mut cell.saved {
                saved.request = request;
            }
        }
        self.sort();
    }

    /// The variables that the requests above this one will set.
    pub fn awaited_by(&self, id: CellId) -> Vec<String> {
        let mut awaited = Vec::new();
        for cell in self.cells.iter().take_while(|cell| cell.id != id) {
            awaited.extend(cell.captured_names().map(str::to_owned));
        }
        awaited
    }

    pub fn unsaved(&self) -> usize {
        self.cells.iter().filter(|cell| cell.has_changes()).count()
    }

    pub fn cancel_all(&mut self) {
        self.cells.iter_mut().for_each(|cell| cell.exchange.cancel());
    }

    pub fn is_running(&self) -> bool {
        self.cells.iter().any(|cell| cell.exchange.is_running())
    }

    /// Everything that can be searched from the command line.
    pub fn entries(&self) -> Vec<Entry> {
        let saved = self.cells.iter().filter_map(|cell| cell.saved.as_ref());
        saved.map(|saved| Entry::new(saved.name.clone(), &saved.request)).collect()
    }

    /// `users/create` becomes `users/create-2` when it is taken.
    pub fn free_name(&self, wanted: &str) -> Result<RequestName> {
        let mut name = RequestName::parse(wanted)?;
        let is_taken = |name: &RequestName| {
            self.cells.iter().any(|cell| cell.name == name.as_str()) || self.find(name).is_some()
        };
        for number in 2.. {
            if !is_taken(&name) {
                break;
            }
            name = RequestName::parse(&format!("{wanted}-{number}"))?;
        }
        Ok(name)
    }
}

impl Run {
    pub fn new(cells: Vec<CellId>) -> Self {
        Self { waiting: cells.into(), passed: 0, failed: 0 }
    }

    pub fn next(&mut self) -> Option<CellId> {
        self.waiting.pop_front()
    }

    pub fn count(&mut self, failed: bool) {
        if failed {
            self.failed += 1;
        } else {
            self.passed += 1;
        }
    }
}

#[cfg(test)]
mod tests;
