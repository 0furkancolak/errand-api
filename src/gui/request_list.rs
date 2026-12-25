//! The saved requests as the command line finds them.

use crate::mask::mask_url;
use crate::request::{Method, SavedRequest};
use crate::store::RequestName;

pub struct Entry {
    pub name: RequestName,
    pub method: Method,
    pub masked_url: String,
}

impl Entry {
    pub fn new(name: RequestName, request: &SavedRequest) -> Self {
        Self { name, method: request.method, masked_url: mask_url(&request.url) }
    }

    /// Searches what is visible, so a hidden secret cannot be guessed by typing.
    fn matches(&self, words: &str) -> bool {
        let text = format!("{} {} {}", self.name, self.method, self.masked_url).to_lowercase();
        words.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

/// Positions of the entries that contain every word.
pub fn matching<'e>(entries: impl IntoIterator<Item = &'e Entry>, words: &str) -> Vec<usize> {
    let entries = entries.into_iter().enumerate();
    entries.filter(|(_, entry)| entry.matches(words)).map(|(index, _)| index).collect()
}

#[cfg(test)]
mod tests;
