//! A JSON document as lines that can be folded and searched.

use std::collections::HashSet;

use serde_json::Value;

use crate::display::escape_controls;
use crate::json_path::{JsonPath, Step};

/// More lines than this take too much memory. The text view still has everything.
const MAX_LINES: usize = 50_000;
const MAX_PREVIEW_CHARS: usize = 300;
/// A longer value is not what somebody wants to compare word by word.
const MAX_EXPECTED_BYTES: usize = 200;
/// A long document starts with only its first levels open.
const OPEN_LINES: usize = 200;
const OPEN_LEVELS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Object,
    Array,
    Text,
    Number,
    /// `true`, `false` and `null`
    Word,
}

#[derive(Debug)]
pub struct Line {
    pub depth: usize,
    /// The name or the position in the parent. The document itself has none.
    pub label: Option<String>,
    pub kind: Kind,
    /// The value, or the number of values inside.
    pub preview: String,
    pub path: JsonPath,
    /// The position after the last line inside this one.
    end: usize,
}

#[derive(Debug, Default)]
pub struct JsonTree {
    lines: Vec<Line>,
    folded: HashSet<usize>,
    is_cut: bool,
}

impl Line {
    pub fn is_container(&self) -> bool {
        matches!(self.kind, Kind::Object | Kind::Array)
    }
}

impl JsonTree {
    pub fn new(document: &Value) -> Self {
        let mut tree = Self::default();
        tree.add(document, None, JsonPath::default(), 0);
        if tree.lines.len() > OPEN_LINES {
            let is_deep = |line: &Line| line.is_container() && line.depth >= OPEN_LEVELS;
            tree.folded = (0..tree.lines.len()).filter(|&index| is_deep(&tree.lines[index])).collect();
        }
        tree
    }

    /// Whether the document has more lines than the tree.
    pub fn is_cut(&self) -> bool {
        self.is_cut
    }

    pub fn line(&self, index: usize) -> Option<&Line> {
        self.lines.get(index)
    }

    pub fn is_folded(&self, index: usize) -> bool {
        self.folded.contains(&index)
    }

    pub fn toggle(&mut self, index: usize) {
        if !self.folded.remove(&index) {
            self.folded.insert(index);
        }
    }

    pub fn has_folded(&self) -> bool {
        !self.folded.is_empty()
    }

    pub fn fold_all(&mut self) {
        let inner = self.lines.iter().enumerate().skip(1).filter(|(_, line)| line.is_container());
        self.folded = inner.map(|(index, _)| index).collect();
    }

    pub fn unfold_all(&mut self) {
        self.folded.clear();
    }

    /// The lines to show. A search opens what is folded: `$.path` finds one value, words find
    /// every line that holds all of them.
    pub fn visible(&self, search: &str) -> Vec<usize> {
        let search = search.trim();
        if search.is_empty() {
            return self.unfolded();
        }
        if search.starts_with('$') {
            // While a path is still being typed it leads nowhere.
            let path = JsonPath::parse(search).ok();
            let found = path.and_then(|path| self.lines.iter().position(|line| line.path == path));
            return found.map(|start| (start..self.lines[start].end).collect()).unwrap_or_default();
        }
        let words: Vec<_> = search.split_whitespace().map(str::to_lowercase).collect();
        let is_match = |line: &Line| {
            let text =
                format!("{} {}", line.label.as_deref().unwrap_or_default(), line.preview).to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        self.with_parents((0..self.lines.len()).filter(|&index| is_match(&self.lines[index])))
    }

    fn unfolded(&self) -> Vec<usize> {
        let mut visible = Vec::new();
        let mut index = 0;
        while let Some(line) = self.lines.get(index) {
            visible.push(index);
            index = if self.is_folded(index) { line.end } else { index + 1 };
        }
        visible
    }

    /// Every match with the lines that lead to it.
    fn with_parents(&self, matches: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut shown = Vec::new();
        let mut parents: Vec<usize> = Vec::new();
        let mut next = 0;
        for found in matches {
            for (index, line) in self.lines.iter().enumerate().take(found + 1).skip(next) {
                parents.truncate(line.depth);
                parents.push(index);
            }
            next = found + 1;
            let last_shown = shown.last().copied();
            shown.extend(
                parents.iter().copied().filter(|&parent| last_shown.is_none_or(|last| parent > last)),
            );
        }
        shown
    }

    fn add(&mut self, value: &Value, label: Option<String>, path: JsonPath, depth: usize) {
        if self.lines.len() == MAX_LINES {
            self.is_cut = true;
            return;
        }
        let index = self.lines.len();
        let (kind, preview) = describe(value);
        self.lines.push(Line { depth, label, kind, preview, path: path.clone(), end: 0 });
        match value {
            Value::Array(items) => {
                for (position, item) in items.iter().enumerate() {
                    if self.is_cut {
                        break;
                    }
                    self.add(item, Some(position.to_string()), path.child(Step::Index(position)), depth + 1);
                }
            }
            Value::Object(fields) => {
                for (name, field) in fields {
                    if self.is_cut {
                        break;
                    }
                    let label = escape_controls(name).replace(['\n', '\t'], " ");
                    self.add(field, Some(label), path.child(Step::Key(name.clone())), depth + 1);
                }
            }
            _ => {}
        }
        self.lines[index].end = self.lines.len();
    }
}

fn describe(value: &Value) -> (Kind, String) {
    let count =
        |count: usize, one: &str, many: &str| format!("{count} {}", if count == 1 { one } else { many });
    match value {
        Value::Object(fields) => (Kind::Object, count(fields.len(), "field", "fields")),
        Value::Array(items) => (Kind::Array, count(items.len(), "item", "items")),
        Value::Number(number) => (Kind::Number, number.to_string()),
        Value::Bool(_) | Value::Null => (Kind::Word, value.to_string()),
        Value::String(text) => {
            let start: String = text.chars().take(MAX_PREVIEW_CHARS).collect();
            let is_whole = start.len() == text.len();
            // Written as JSON, so that line ends and quotes stay on one line.
            let shown = escape_controls(&Value::from(start).to_string());
            (Kind::Text, if is_whole { shown } else { format!("{shown}…") })
        }
    }
}

/// A variable name for the value behind a path: `$.user["first name"]` becomes `first_name`.
pub fn variable_name(path: &JsonPath) -> String {
    let key = path.last_key().unwrap_or("value");
    let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if name.starts_with(|c: char| c.is_ascii_digit()) { format!("_{name}") } else { name }
}

/// A rule that holds for this value: long texts and whole objects only have to exist.
pub fn expectation_for(path: &JsonPath, value: &Value) -> String {
    let is_container = value.is_array() || value.is_object();
    // As JSON, so that an empty text and line ends stay on one line.
    let written = value.to_string();
    // Two braces would be read as the start of a variable.
    if is_container || written.len() > MAX_EXPECTED_BYTES || written.contains("{{") {
        format!("json {path} exists")
    } else {
        format!("json {path} == {written}")
    }
}

#[cfg(test)]
mod tests;
