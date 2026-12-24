//! The saved requests as the sidebar shows them.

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
pub fn matching(entries: &[Entry], words: &str) -> Vec<usize> {
    (0..entries.len()).filter(|&index| entries[index].matches(words)).collect()
}

#[cfg(test)]
mod tests;
