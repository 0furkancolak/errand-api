//! A GraphQL query is sent as a JSON body.

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::template;

const VARIABLES_HINT: &str = "the graphql variables must be a JSON object";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphQl {
    pub query: String,
    /// The variables of the query as a JSON object. Not to be confused with `{{variables}}`, which
    /// may appear inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<String>,
}

impl GraphQl {
    pub fn check_syntax(&self) -> Result<()> {
        template::check_syntax(&self.query).context("graphql query")?;
        template::check_syntax(self.variables.as_deref().unwrap_or_default()).context("graphql variables")
    }

    /// The body, with `{{variables}}` still in place.
    pub fn to_body(&self) -> Result<String> {
        let query = template::into_json_string(&self.query).context("graphql query")?;
        Ok(match self.variables.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
            Some(variables) => format!(r#"{{"query": "{query}", "variables": {variables}}}"#),
            None => format!(r#"{{"query": "{query}"}}"#),
        })
    }
}

/// Checked once the variables are filled in. The message never repeats the text.
pub fn check_body(body: &str) -> Result<()> {
    let body: Value = serde_json::from_str(body).ok().context(VARIABLES_HINT)?;
    ensure!(body.get("variables").is_none_or(Value::is_object), VARIABLES_HINT);
    Ok(())
}

#[cfg(test)]
mod tests;
