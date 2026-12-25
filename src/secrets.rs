//! Finds known secret values in text, also when a server sends them back in another notation.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};

use crate::mask::MASK;

/// Shorter values are too likely to be a part of something harmless.
pub const MIN_SECRET_CHARS: usize = 4;

/// A match of this length counts even when the rest differs. A server may cut a secret, and
/// without this limit a hostile text could make the search very slow.
const CERTAIN_CHARS: usize = 128;

const BYTE_VALUES: usize = 256;

pub struct Secrets {
    patterns: Vec<Pattern>,
    /// For every byte the patterns that can start with it.
    by_first_byte: Vec<Vec<usize>>,
}

struct Pattern {
    characters: Vec<char>,
    notation: Notation,
    surroundings: Surroundings,
}

/// How a character can be written other than as itself.
#[derive(Clone, Copy, PartialEq)]
enum Notation {
    Plain,
    Json,
    Percent,
    Html,
}

#[derive(Clone, Copy, PartialEq)]
enum Surroundings {
    Keep,
    /// The neighbours in Base64 hold a few bits of the secret and whatever was encoded with it.
    HideBase64,
}

struct Match {
    length: usize,
    surroundings: Surroundings,
}

impl Secrets {
    pub fn new<'v>(values: impl IntoIterator<Item = &'v str>) -> Self {
        let mut patterns = Vec::new();
        for value in values {
            let value = value.trim();
            if value.chars().count() < MIN_SECRET_CHARS {
                continue;
            }
            patterns.extend(Pattern::in_all_notations(value, Surroundings::Keep));
            for encoded in base64_forms(value) {
                patterns.extend(Pattern::in_all_notations(&encoded, Surroundings::HideBase64));
            }
        }
        let mut by_first_byte = vec![Vec::new(); BYTE_VALUES];
        for (index, pattern) in patterns.iter().enumerate() {
            for byte in pattern.first_bytes() {
                by_first_byte[usize::from(byte)].push(index);
            }
        }
        Self { patterns, by_first_byte }
    }

    pub fn hide(&self, text: &str) -> String {
        let mut hidden = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(character) = rest.chars().next() {
            let Some(found) = self.longest_match(rest) else {
                hidden.push(character);
                rest = &rest[character.len_utf8()..];
                continue;
            };
            rest = &rest[found.length..];
            if found.surroundings == Surroundings::HideBase64 {
                hidden.truncate(hidden.trim_end_matches(is_base64).len());
                rest = rest.trim_start_matches(is_base64);
            }
            hidden.push_str(MASK);
        }
        hidden
    }

    fn longest_match(&self, text: &str) -> Option<Match> {
        let first_byte = usize::from(*text.as_bytes().first()?);
        let candidates = self.by_first_byte[first_byte].iter().map(|index| &self.patterns[*index]);
        candidates.filter_map(|pattern| pattern.match_start(text)).max_by_key(|found| found.length)
    }
}

impl Pattern {
    fn in_all_notations(text: &str, surroundings: Surroundings) -> impl Iterator<Item = Self> {
        Notation::ALL.into_iter().map(move |notation| Self {
            characters: text.chars().collect(),
            notation,
            surroundings,
        })
    }

    fn first_bytes(&self) -> Vec<u8> {
        let first = self.characters[0];
        let mut bytes = vec![first.to_string().as_bytes()[0]];
        bytes.extend(self.notation.escape_byte());
        if self.notation == Notation::Percent && first == ' ' {
            bytes.push(b'+');
        }
        bytes.dedup();
        bytes
    }

    fn match_start(&self, text: &str) -> Option<Match> {
        let mut length = 0;
        for (index, character) in self.characters.iter().enumerate() {
            match self.notation.read(&text[length..], *character) {
                Some(read) => length += read,
                None if index >= CERTAIN_CHARS => break,
                None => return None,
            }
        }
        Some(Match { length, surroundings: self.surroundings })
    }
}

impl Notation {
    const ALL: [Self; 4] = [Self::Plain, Self::Json, Self::Percent, Self::Html];

    fn escape_byte(self) -> Option<u8> {
        match self {
            Self::Plain => None,
            Self::Json => Some(b'\\'),
            Self::Percent => Some(b'%'),
            Self::Html => Some(b'&'),
        }
    }

    /// The length of `expected` at the start of `text`, escaped or as itself.
    fn read(self, text: &str, expected: char) -> Option<usize> {
        let escaped = match self {
            Self::Plain => None,
            Self::Json => read_json_escape(text, expected),
            Self::Percent => read_percent_escape(text, expected),
            Self::Html => read_html_escape(text, expected),
        };
        escaped.or_else(|| text.starts_with(expected).then_some(expected.len_utf8()))
    }
}

fn read_json_escape(text: &str, expected: char) -> Option<usize> {
    if !text.starts_with('\\') {
        return None;
    }
    let short = match expected {
        '\n' => r"\n",
        '\r' => r"\r",
        '\t' => r"\t",
        '\u{8}' => r"\b",
        '\u{c}' => r"\f",
        '"' => r#"\""#,
        '\\' => r"\\",
        '/' => r"\/",
        _ => "",
    };
    if !short.is_empty() && text.starts_with(short) {
        return Some(short.len());
    }
    let mut units = [0; 2];
    let long: String =
        expected.encode_utf16(&mut units).iter().map(|unit| format!("\\u{unit:04x}")).collect();
    starts_with_ignoring_case(text, &long).then_some(long.len())
}

fn read_percent_escape(text: &str, expected: char) -> Option<usize> {
    if expected == ' ' && text.starts_with('+') {
        return Some(1);
    }
    if !text.starts_with('%') {
        return None;
    }
    let mut bytes = [0; 4];
    let escaped: String =
        expected.encode_utf8(&mut bytes).bytes().map(|byte| format!("%{byte:02X}")).collect();
    starts_with_ignoring_case(text, &escaped).then_some(escaped.len())
}

fn read_html_escape(text: &str, expected: char) -> Option<usize> {
    if !text.starts_with('&') {
        return None;
    }
    let name = match expected {
        '&' => "&amp;",
        '<' => "&lt;",
        '>' => "&gt;",
        '"' => "&quot;",
        '\'' => "&apos;",
        _ => "",
    };
    let code = u32::from(expected);
    let forms = [name.to_owned(), format!("&#{code};"), format!("&#x{code:x};"), format!("&#x{code:02x};")];
    let found = forms.iter().find(|form| !form.is_empty() && starts_with_ignoring_case(text, form));
    found.map(String::len)
}

fn starts_with_ignoring_case(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|text| text.eq_ignore_ascii_case(start))
}

/// Base64 takes three bytes at a time, so a value looks different at each of the three places where
/// it can start inside a longer text such as `user:password`. Only the characters that do not depend
/// on the text around the value are returned.
fn base64_forms(value: &str) -> Vec<String> {
    const BYTES_IN_GROUP: usize = 3;
    const BITS_IN_BYTE: usize = 8;
    const BITS_IN_CHARACTER: usize = 6;
    let mut forms = Vec::new();
    for bytes_before in 0..BYTES_IN_GROUP {
        let mut bytes = vec![0; bytes_before];
        bytes.extend(value.bytes());
        let start = (bytes_before * BITS_IN_BYTE).div_ceil(BITS_IN_CHARACTER);
        let end = bytes.len() * BITS_IN_BYTE / BITS_IN_CHARACTER;
        for encoded in [STANDARD_NO_PAD.encode(&bytes), URL_SAFE_NO_PAD.encode(&bytes)] {
            let fixed_part = encoded[start..end].to_owned();
            if !forms.contains(&fixed_part) {
                forms.push(fixed_part);
            }
        }
    }
    forms
}

fn is_base64(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '+' | '/' | '-' | '_' | '=')
}

#[cfg(test)]
mod tests;
