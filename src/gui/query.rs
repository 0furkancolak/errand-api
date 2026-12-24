//! The parameters of an address as rows, and back.

use super::draft::Row;
use crate::template::map_literals;

const RESERVED_IN_NAMES: &str = "&#= ";
const RESERVED_IN_VALUES: &str = "&# ";

/// The rows hold the text exactly as it stands in the address.
pub fn parameters(url: &str) -> Vec<Row> {
    let (_, query, _) = split(url);
    let pairs = query.unwrap_or_default().split('&').filter(|pair| !pair.is_empty());
    pairs
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Row { name: name.to_owned(), value: value.to_owned() }
        })
        .collect()
}

/// Characters that would end a parameter are encoded. Everything else is left as typed.
pub fn with_parameters(url: &str, rows: &[Row]) -> String {
    let (address, _, fragment) = split(url);
    let pairs: Vec<_> = rows
        .iter()
        .filter(|row| !row.is_blank())
        .map(|row| {
            format!("{}={}", encode(&row.name, RESERVED_IN_NAMES), encode(&row.value, RESERVED_IN_VALUES))
        })
        .collect();
    let mut url = address.to_owned();
    if !pairs.is_empty() {
        url.push('?');
        url.push_str(&pairs.join("&"));
    }
    if let Some(fragment) = fragment {
        url.push('#');
        url.push_str(fragment);
    }
    url
}

/// Address, query and fragment, without the characters between them.
fn split(url: &str) -> (&str, Option<&str>, Option<&str>) {
    let (url, fragment) = match url.split_once('#') {
        Some((url, fragment)) => (url, Some(fragment)),
        None => (url, None),
    };
    match url.split_once('?') {
        Some((address, query)) => (address, Some(query), fragment),
        None => (url, None, fragment),
    }
}

fn encode(text: &str, reserved: &str) -> String {
    let encode_literal = |literal: &str| {
        let mut encoded = String::with_capacity(literal.len());
        for character in literal.chars() {
            if reserved.contains(character) {
                encoded.push_str(&format!("%{:02X}", u32::from(character)));
            } else {
                encoded.push(character);
            }
        }
        encoded
    };
    // While a variable is still being typed its braces do not match yet.
    map_literals(text, encode_literal).unwrap_or_else(|_| encode_literal(text))
}

#[cfg(test)]
mod tests;
