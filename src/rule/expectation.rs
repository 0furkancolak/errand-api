use std::cmp::Ordering;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Check, Evidence, Source, Verdict, plain_text};
use crate::template;

/// Longer names first, so that `<=` is not read as `<`.
const COMPARISONS: [(&str, Comparison); 7] = [
    ("==", Comparison::Equal),
    ("!=", Comparison::NotEqual),
    ("<=", Comparison::AtMost),
    (">=", Comparison::AtLeast),
    ("<", Comparison::Less),
    (">", Comparison::Greater),
    ("contains", Comparison::Contains),
];
const PRESENCES: [(&str, Demand); 2] = [("exists", Demand::Exists), ("missing", Demand::Missing)];

/// One line such as `status 2xx`, `time < 500` or `json $.name == "Ada"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Expectation {
    text: String,
    source: Source,
    demand: Demand,
}

#[derive(Debug, Clone, PartialEq)]
enum Demand {
    Exists,
    Missing,
    /// `2xx`: only the first digit counts.
    StatusClass(u64),
    Compare(Comparison, String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Comparison {
    Equal,
    NotEqual,
    Less,
    AtMost,
    Greater,
    AtLeast,
    Contains,
}

impl Expectation {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_about_status(&self) -> bool {
        self.source == Source::Status
    }

    /// `expand` replaces the variables of the expected value.
    pub fn check(&self, evidence: &Evidence, expand: impl Fn(&str) -> Result<String>) -> Check {
        let verdict = match self.is_met(evidence, expand) {
            Ok(true) => Verdict::Passed,
            Ok(false) => {
                let found = self.source.read(evidence);
                Verdict::Failed(format!("got {}", self.source.describe(found.as_ref())))
            }
            Err(error) => Verdict::Failed(format!("{error:#}")),
        };
        Check { rule: self.text.clone(), verdict }
    }

    fn is_met(&self, evidence: &Evidence, expand: impl Fn(&str) -> Result<String>) -> Result<bool> {
        let found = self.source.read(evidence);
        Ok(match (&self.demand, found) {
            (Demand::Exists, found) => found.is_some(),
            (Demand::Missing, found) => found.is_none(),
            (_, None) => false,
            (Demand::StatusClass(class), Some(status)) => {
                status.as_u64().is_some_and(|status| status / 100 == *class)
            }
            (Demand::Compare(comparison, expected), Some(found)) => {
                comparison.holds(&found, &read_expected(&expand(expected)?))
            }
        })
    }
}

impl Comparison {
    fn holds(self, found: &Value, expected: &Value) -> bool {
        let order = || compare_numbers(found, expected);
        match self {
            Self::Equal => are_equal(found, expected),
            Self::NotEqual => !are_equal(found, expected),
            Self::Less => order() == Some(Ordering::Less),
            Self::Greater => order() == Some(Ordering::Greater),
            Self::AtMost => matches!(order(), Some(Ordering::Less | Ordering::Equal)),
            Self::AtLeast => matches!(order(), Some(Ordering::Greater | Ordering::Equal)),
            Self::Contains => match found {
                Value::Array(items) => items.iter().any(|item| are_equal(item, expected)),
                Value::Object(fields) => fields.contains_key(&plain_text(expected)),
                other => plain_text(other).contains(&plain_text(expected)),
            },
        }
    }
}

/// `7` and `"7"` are equal, because a header or a variable cannot tell them apart.
fn are_equal(found: &Value, expected: &Value) -> bool {
    found == expected
        || compare_numbers(found, expected) == Some(Ordering::Equal)
        || (!found.is_array() && !found.is_object() && plain_text(found) == plain_text(expected))
}

fn compare_numbers(left: &Value, right: &Value) -> Option<Ordering> {
    let (left, right) = (plain_text(left), plain_text(right));
    // Large whole numbers would lose digits as floating point.
    if let (Ok(left), Ok(right)) = (left.parse::<i128>(), right.parse::<i128>()) {
        return Some(left.cmp(&right));
    }
    left.parse::<f64>().ok()?.partial_cmp(&right.parse::<f64>().ok()?)
}

fn read_expected(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::from(text))
}

impl TryFrom<String> for Expectation {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<Self> {
        let (source, rest) = Source::parse_start(&text)?;
        let demand = parse_demand(&source, rest.trim())?;
        Ok(Self { text: text.trim().to_owned(), source, demand })
    }
}

impl From<Expectation> for String {
    fn from(expectation: Expectation) -> Self {
        expectation.text
    }
}

fn parse_demand(source: &Source, text: &str) -> Result<Demand> {
    if let Some((_, demand)) = PRESENCES.into_iter().find(|(name, _)| *name == text) {
        return Ok(demand);
    }
    let compared = COMPARISONS.into_iter().find_map(|(name, comparison)| {
        let value = text.strip_prefix(name)?;
        let is_word = name.ends_with(char::is_alphabetic);
        (!is_word || value.starts_with(char::is_whitespace)).then_some((comparison, value.trim()))
    });
    let (comparison, value) = match (source, compared) {
        (_, Some(compared)) => compared,
        (Source::Status, None) => match text.strip_suffix("xx").map(str::parse) {
            Some(Ok(class @ 1..=5)) => return Ok(Demand::StatusClass(class)),
            _ => (Comparison::Equal, text),
        },
        _ => bail!("expected ==, !=, <, <=, >, >=, contains, exists or missing after `{source}`"),
    };
    let value = if *source == Source::Time { value.trim_end_matches("ms").trim_end() } else { value };
    ensure!(!value.is_empty(), "a value is expected at the end");
    template::check_syntax(value)?;
    if matches!(source, Source::Status | Source::Time) && !template::has_variables(value) {
        value.parse::<u64>().ok().with_context(|| format!("a number is expected for `{source}`"))?;
    }
    Ok(Demand::Compare(comparison, value.to_owned()))
}
