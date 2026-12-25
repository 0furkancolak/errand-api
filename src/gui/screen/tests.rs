use super::*;

#[test]
fn needs_one_variable_with_a_value() {
    assert!(is_named(|variable| (variable == "DISPLAY").then(|| ":0".into())));
    assert!(is_named(|variable| (variable == "WAYLAND_DISPLAY").then(|| "wayland-0".into())));
    assert!(!is_named(|_| Some(OsString::new())));
    assert!(!is_named(|_| None));
}
