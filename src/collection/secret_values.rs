use crate::code::secrets::variable_name;
use crate::mask::is_sensitive;
use crate::template::{self, is_variable_name, variable};

/// The variables of an import. Secrets that were written into requests move here.
#[derive(Default)]
pub struct VariableList(Vec<(String, String)>);

impl VariableList {
    /// The first value of a name stays.
    pub fn add(&mut self, name: &str, value: &str) {
        if is_variable_name(name) && self.value_of(name).is_none() {
            self.0.push((name.to_owned(), value.to_owned()));
        }
    }

    /// Returns `{{name}}` in place of a literal value, under a name that is free or holds the same.
    pub fn move_in(&mut self, name: &str, value: &str) -> String {
        if value.is_empty() || template::has_variables(value) {
            return value.to_owned();
        }
        let base = variable_name(name);
        let mut name = base.clone();
        let mut number = 2;
        while self.value_of(&name).is_some_and(|known| known != value) {
            name = format!("{base}_{number}");
            number += 1;
        }
        self.add(&name, value);
        variable(&name)
    }

    pub fn move_in_if_secret(&mut self, name: &str, value: &str) -> String {
        if is_sensitive(name) { self.move_in(name, value) } else { value.to_owned() }
    }

    pub fn into_values(self) -> Vec<(String, String)> {
        self.0
    }

    fn value_of(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }
}
