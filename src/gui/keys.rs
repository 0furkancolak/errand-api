//! Keyboard shortcuts: Cmd on macOS, Ctrl elsewhere.

use gpui::KeyBinding;

use super::{
    CancelSending, CloseWindow, DeleteCell, DuplicateCell, FirstMatch, FocusCommand, LeaveCommand, NewCell,
    NextCell, NextChapter, NextEnvironment, NextMatch, PreviousCell, PreviousChapter, PreviousMatch, Quit,
    RunChapter, Save, SearchAnswer, Send, ToggleMargin,
};

pub const CONTEXT: &str = "Workbench";
/// Text fields handle Enter themselves, so sending needs a binding that is just as specific.
const FIELD_CONTEXT: &str = "Workbench > Input";
/// Lists open on the same keys, so they need the same treatment.
const LIST_CONTEXT: &str = "Workbench > Select";
pub const COMMAND_CONTEXT: &str = "CommandLine";
const COMMAND_FIELD_CONTEXT: &str = "CommandLine > Input";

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
        KeyBinding::new(main_modifier!("enter"), Send, Some(LIST_CONTEXT)),
        KeyBinding::new(main_modifier!("shift-enter"), RunChapter, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-enter"), RunChapter, Some(FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("."), CancelSending, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("s"), Save, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("n"), NewCell, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("d"), DuplicateCell, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-backspace"), DeleteCell, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("l"), FocusCommand, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("e"), NextEnvironment, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("e"), NextEnvironment, Some(FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("b"), ToggleMargin, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-f"), SearchAnswer, Some(CONTEXT)),
        KeyBinding::new("alt-up", PreviousCell, Some(CONTEXT)),
        KeyBinding::new("alt-down", NextCell, Some(CONTEXT)),
        KeyBinding::new("alt-pageup", PreviousChapter, Some(CONTEXT)),
        KeyBinding::new("alt-pagedown", NextChapter, Some(CONTEXT)),
        KeyBinding::new("up", PreviousMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("down", NextMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("tab", FirstMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("escape", LeaveCommand, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("w"), CloseWindow, None),
        KeyBinding::new(main_modifier!("q"), Quit, None),
    ]
}

#[cfg(test)]
mod tests;
