//! Turns saved requests into curl commands and back.

mod export;
mod import;

pub use export::export;
pub use import::import;

/// A result with remarks that the user should see.
#[derive(Clone)]
pub struct Noted<T> {
    pub value: T,
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests;
