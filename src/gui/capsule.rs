//! Variables inside a text, drawn as capsules that tell where their value comes from.

use crate::env_file::Variables;
use crate::mask::{MASK, is_sensitive};
use crate::session::Session;
use crate::template::{self, Segment};

const MAX_SHOWN_CHARS: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Text(String),
    Capsule(Capsule),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capsule {
    pub name: String,
    pub origin: Origin,
    /// The value for a hint, masked when the name looks secret. Empty when it is missing.
    pub shown_value: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    Environment,
    /// Kept from an earlier response.
    Captured,
    /// An earlier request of the same chapter will set it.
    Awaited,
    Missing,
}

/// Where the values come from.
pub struct Values<'a> {
    pub variables: &'a Variables,
    pub session: &'a Session,
    pub awaited: &'a [String],
}

impl Values<'_> {
    pub fn capsule(&self, name: &str) -> Capsule {
        let captured = self.session.captured.get(name).map(String::as_str);
        let (origin, value) = match (captured, self.variables.get(name)) {
            (Some(value), _) => (Origin::Captured, value),
            (None, Some(value)) => (Origin::Environment, value),
            (None, None) if self.awaited.iter().any(|awaited| awaited == name) => (Origin::Awaited, ""),
            (None, None) => (Origin::Missing, ""),
        };
        let shown_value =
            if value.is_empty() || !is_sensitive(name) { shorten(value) } else { MASK.to_owned() };
        Capsule { name: name.to_owned(), origin, shown_value }
    }

    /// A text that cannot be read as a template yet stays plain.
    pub fn split(&self, text: &str) -> Vec<Piece> {
        let Ok(segments) = template::parse(text) else {
            return vec![Piece::Text(text.to_owned())];
        };
        let pieces = segments.into_iter().filter(|segment| *segment != Segment::Literal(""));
        pieces
            .map(|segment| match segment {
                Segment::Literal(text) => Piece::Text(text.to_owned()),
                Segment::Variable(variable) => Piece::Capsule(self.capsule(variable.name)),
            })
            .collect()
    }
}

fn shorten(value: &str) -> String {
    let start: String = value.chars().take(MAX_SHOWN_CHARS).collect();
    if start.len() < value.len() { format!("{start}…") } else { start }
}

#[cfg(test)]
mod tests;
