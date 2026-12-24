use super::*;

#[test]
fn every_shortcut_is_valid_and_unique_in_its_context() {
    // An invalid shortcut panics when the binding is made.
    let mut shortcuts: Vec<_> = bindings()
        .iter()
        .map(|binding| format!("{:?} {:?}", binding.keystrokes(), binding.predicate()))
        .collect();
    let count = shortcuts.len();
    shortcuts.sort();
    shortcuts.dedup();
    assert_eq!(shortcuts.len(), count);
}
