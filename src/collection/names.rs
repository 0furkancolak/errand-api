use std::collections::HashSet;

use anyhow::Result;

use crate::store::RequestName;

const MAX_SLUG_LENGTH: usize = 56;
/// One level is left for the folder of the whole collection.
const MAX_FOLDERS: usize = 3;

/// Turns titles into names that are not used twice.
#[derive(Default)]
pub struct NameList(HashSet<RequestName>);

impl NameList {
    pub fn next(&mut self, folders: &[String], title: &str) -> Result<RequestName> {
        let mut path: String = folders.iter().take(MAX_FOLDERS).map(|folder| slug(folder) + "/").collect();
        path += &slug(title);
        let mut name = RequestName::parse(&path)?;
        let mut number = 2;
        while !self.0.insert(name.clone()) {
            name = RequestName::parse(&format!("{path}-{number}"))?;
            number += 1;
        }
        Ok(name)
    }
}

/// `Create a user!` becomes `create-a-user`.
pub fn slug(title: &str) -> String {
    let words = title.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty());
    let mut slug = words.collect::<Vec<_>>().join("-").to_ascii_lowercase();
    slug.truncate(MAX_SLUG_LENGTH);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { "untitled".to_owned() } else { slug.to_owned() }
}
