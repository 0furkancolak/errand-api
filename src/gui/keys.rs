//! Keyboard shortcuts: Cmd on macOS, Ctrl elsewhere.

use gpui::KeyBinding;

use super::{
    CancelSending, CloseWindow, DeleteRequest, FocusAddress, NewRequest, NextRequest, PreviousRequest, Quit,
    Save, SearchResponse, Send,
};

pub const CONTEXT: &str = "Workbench";
/// Text fields handle Enter themselves, so sending needs a binding that is just as specific.
const FIELD_CONTEXT: &str = "Workbench > Input";
pub const LIST_CONTEXT: &str = "RequestList";

#[cfg(target_os = "macos")]
pub const HINT: &str = "Cmd+Enter send, Cmd+S save, Cmd+N new, Alt+Up/Down switch";
#[cfg(not(target_os = "macos"))]
pub const HINT: &str = "Ctrl+Enter send, Ctrl+S save, Ctrl+N new, Alt+Up/Down switch";

#[cfg(target_os = "macos")]
macro_rules! main_modifier {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! main_modifier {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new(main_modifier!("enter"), Send, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("enter"), Send, Some(FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("."), CancelSending, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("s"), Save, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("n"), NewRequest, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("l"), FocusAddress, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-f"), SearchResponse, Some(CONTEXT)),
        KeyBinding::new("alt-up", PreviousRequest, Some(CONTEXT)),
        KeyBinding::new("alt-down", NextRequest, Some(CONTEXT)),
        KeyBinding::new("up", PreviousRequest, Some(LIST_CONTEXT)),
        KeyBinding::new("down", NextRequest, Some(LIST_CONTEXT)),
        KeyBinding::new("delete", DeleteRequest, Some(LIST_CONTEXT)),
        KeyBinding::new("backspace", DeleteRequest, Some(LIST_CONTEXT)),
        KeyBinding::new(main_modifier!("w"), CloseWindow, None),
        KeyBinding::new(main_modifier!("q"), Quit, None),
    ]
}

#[cfg(test)]
mod tests;
