//! Shortcuts for the usual ways to log in. The secret itself always comes from a variable.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::template;

/// Written as `bearer {{token}}`, `basic user:{{password}}`, `header X-API-Key: {{key}}` or
/// `query api_key={{key}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Auth {
    Bearer(String),
    Basic { user: String, password: String },
    Header { name: String, value: String },
    Query { name: String, value: String },
}

impl Auth {
    /// Always holds a variable.
    pub fn secret(&self) -> &str {
        match self {
            Self::Bearer(token) => token,
            Self::Basic { password, .. } => password,
            Self::Header { value, .. } | Self::Query { value, .. } => value,
        }
    }
}

impl TryFrom<String> for Auth {
    type Error = anyhow::Error;

    /// Errors never repeat the text, because it may hold a secret.
    fn try_from(text: String) -> Result<Self> {
        let (kind, rest) = text.trim().split_once(char::is_whitespace).unwrap_or((text.trim(), ""));
        let pair = |separator: char, hint: &'static str| {
            let (name, value) = rest.split_once(separator).context(hint)?;
            anyhow::Ok((name.trim().to_owned(), value.trim().to_owned()))
        };
        let auth = match kind.to_ascii_lowercase().as_str() {
            "bearer" => Self::Bearer(rest.trim().to_owned()),
            "basic" => {
                let (user, password) = pair(':', "write it as `basic user:{{password}}`")?;
                Self::Basic { user, password }
            }
            "header" => {
                let (name, value) = pair(':', "write it as `header X-API-Key: {{key}}`")?;
                Self::Header { name, value }
            }
            "query" => {
                let (name, value) = pair('=', "write it as `query api_key={{key}}`")?;
                Self::Query { name, value }
            }
            _ => bail!("start with `bearer`, `basic`, `header` or `query`"),
        };
        template::check_syntax(rest)?;
        ensure!(
            template::has_variables(auth.secret()),
            "the secret must come from a variable, such as {{{{token}}}}, to stay out of the file"
        );
        Ok(auth)
    }
}

impl From<Auth> for String {
    fn from(auth: Auth) -> Self {
        match auth {
            Auth::Bearer(token) => format!("bearer {token}"),
            Auth::Basic { user, password } => format!("basic {user}:{password}"),
            Auth::Header { name, value } => format!("header {name}: {value}"),
            Auth::Query { name, value } => format!("query {name}={value}"),
        }
    }
}

#[cfg(test)]
mod tests;
