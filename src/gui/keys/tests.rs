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

/// The components claim these keys for themselves in the same places.
#[test]
fn sending_also_works_from_a_text_field_and_a_list() {
    let sending: Vec<_> = bindings()
        .iter()
        .filter(|binding| binding.action().partial_eq(&Send))
        .filter_map(|binding| Some(binding.predicate()?.to_string()))
        .collect();
    assert_eq!(sending, [CONTEXT, FIELD_CONTEXT, LIST_CONTEXT]);
}
