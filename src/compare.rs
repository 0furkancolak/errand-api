//! Finds what differs between two kept responses.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::history::Entry;
use crate::json_path::{JsonPath, Step};

/// These change with every response and say nothing about it.
const IGNORED_HEADERS: [&str; 2] = ["date", "age"];
/// The comparison of lines takes time proportional to the product of both counts.
const MAX_COMPARED_LINES: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    pub place: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

pub fn compare(before: &Entry, after: &Entry) -> Vec<Difference> {
    let mut differences = Vec::new();
    if before.status != after.status {
        differences.push(difference("status", &before.status, &after.status));
    }
    differences.extend(compare_named(header_values(before), header_values(after)));
    differences.extend(compare_bodies(before, after));
    differences
}

fn difference(place: &str, before: &str, after: &str) -> Difference {
    Difference { place: place.to_owned(), before: Some(before.to_owned()), after: Some(after.to_owned()) }
}

/// A header can appear more than once, so its values are joined.
fn header_values(entry: &Entry) -> Vec<(String, String)> {
    let mut values: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for line in &entry.headers {
        let (name, value) = line.split_once(": ").unwrap_or((line, ""));
        if !IGNORED_HEADERS.contains(&name) {
            values.entry(name).or_default().push(value);
        }
    }
    values.into_iter().map(|(name, values)| (format!("header {name}"), values.join(", "))).collect()
}

fn compare_bodies(before: &Entry, after: &Entry) -> Vec<Difference> {
    match (&before.body, &after.body) {
        (Some(before), Some(after)) => {
            let read = |text: &str| serde_json::from_str::<Value>(text).ok();
            match (read(before), read(after)) {
                (Some(before), Some(after)) => compare_named(json_values(&before), json_values(&after)),
                _ => compare_lines(before, after),
            }
        }
        (None, None) if before.size == after.size => Vec::new(),
        _ => vec![difference("body size", &before.size.to_string(), &after.size.to_string())],
    }
}

/// Every value with its path, in the order of the document.
fn json_values(document: &Value) -> Vec<(String, String)> {
    let mut values = Vec::new();
    collect_json(&JsonPath::default(), document, &mut values);
    values
}

fn collect_json(path: &JsonPath, value: &Value, values: &mut Vec<(String, String)>) {
    match value {
        Value::Array(items) if !items.is_empty() => {
            for (index, item) in items.iter().enumerate() {
                collect_json(&path.child(Step::Index(index)), item, values);
            }
        }
        Value::Object(fields) if !fields.is_empty() => {
            for (name, field) in fields {
                collect_json(&path.child(Step::Key(name.clone())), field, values);
            }
        }
        other => values.push((path.to_string(), other.to_string())),
    }
}

fn compare_named(before: Vec<(String, String)>, after: Vec<(String, String)>) -> Vec<Difference> {
    let old: HashMap<&str, &str> =
        before.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let new: HashMap<&str, &str> =
        after.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let changed_or_gone =
        before.iter().filter(|(name, value)| new.get(name.as_str()) != Some(&value.as_str()));
    let added = after.iter().filter(|(name, _)| !old.contains_key(name.as_str()));
    changed_or_gone
        .chain(added)
        .map(|(name, _)| Difference {
            place: name.clone(),
            before: old.get(name.as_str()).map(|value| (*value).to_owned()),
            after: new.get(name.as_str()).map(|value| (*value).to_owned()),
        })
        .collect()
}

fn compare_lines(before: &str, after: &str) -> Vec<Difference> {
    let (old, new): (Vec<_>, Vec<_>) = (before.lines().collect(), after.lines().collect());
    let same_start = old.iter().zip(&new).take_while(|(old, new)| old == new).count();
    let (old, new) = (&old[same_start..], &new[same_start..]);
    let same_end = old.iter().rev().zip(new.iter().rev()).take_while(|(old, new)| old == new).count();
    let (old, new) = (&old[..old.len() - same_end], &new[..new.len() - same_end]);
    if old.len() > MAX_COMPARED_LINES || new.len() > MAX_COMPARED_LINES {
        let count = |lines: &[&str]| format!("{} lines", lines.len());
        return vec![difference(&format!("text from line {}", same_start + 1), &count(old), &count(new))];
    }

    let lengths = common_lengths(old, new);
    let (mut left, mut right) = (0, 0);
    let mut differences = Vec::new();
    while left < old.len() || right < new.len() {
        if left < old.len() && right < new.len() && old[left] == new[right] {
            (left, right) = (left + 1, right + 1);
        } else if right == new.len()
            || (left < old.len() && lengths[left + 1][right] >= lengths[left][right + 1])
        {
            let place = format!("line {}", same_start + left + 1);
            differences.push(Difference { place, before: Some(old[left].to_owned()), after: None });
            left += 1;
        } else {
            let place = format!("line {}", same_start + right + 1);
            differences.push(Difference { place, before: None, after: Some(new[right].to_owned()) });
            right += 1;
        }
    }
    differences
}

/// `lengths[i][j]` is the length of the longest common part of `old[i..]` and `new[j..]`.
fn common_lengths(old: &[&str], new: &[&str]) -> Vec<Vec<u32>> {
    let mut lengths = vec![vec![0; new.len() + 1]; old.len() + 1];
    for left in (0..old.len()).rev() {
        for right in (0..new.len()).rev() {
            lengths[left][right] = if old[left] == new[right] {
                lengths[left + 1][right + 1] + 1
            } else {
                lengths[left + 1][right].max(lengths[left][right + 1])
            };
        }
    }
    lengths
}

#[cfg(test)]
mod tests;
