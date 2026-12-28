//! Keyboard shortcuts, Cmd on macOS and Ctrl elsewhere, and the menus that offer the same commands.

use gpui::{Action, App, KeyBinding, Menu, MenuItem};

use super::update_bar::{CHECKS_LABEL, ChangeUpdateChecks, LOOK_LABEL, LookForUpdate};
use super::{
    APP_NAME, CancelSending, CloseWindow, DeleteRequest, DuplicateRequest, FirstMatch, FocusCommand,
    ImportCurl, ImportFile, LeaveCommand, MoveDown, MoveUp, NewRequest, NextEnvironment, NextFolder,
    NextMatch, NextRequest, PreviousFolder, PreviousMatch, PreviousRequest, Quit, ReadFolderAgain, RunAll,
    Save, SearchResponse, Send, ShowVariables, ToggleSidePanel, ToggleTheme,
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
        KeyBinding::new(main_modifier!("shift-enter"), RunAll, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-enter"), RunAll, Some(FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("."), CancelSending, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("s"), Save, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("n"), NewRequest, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("d"), DuplicateRequest, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-backspace"), DeleteRequest, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("l"), FocusCommand, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("e"), NextEnvironment, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("e"), NextEnvironment, Some(FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("b"), ToggleSidePanel, Some(CONTEXT)),
        KeyBinding::new(main_modifier!("shift-f"), SearchResponse, Some(CONTEXT)),
        KeyBinding::new("alt-up", PreviousRequest, Some(CONTEXT)),
        KeyBinding::new("alt-down", NextRequest, Some(CONTEXT)),
        KeyBinding::new("alt-pageup", PreviousFolder, Some(CONTEXT)),
        KeyBinding::new("alt-pagedown", NextFolder, Some(CONTEXT)),
        KeyBinding::new("up", PreviousMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("down", NextMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("tab", FirstMatch, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new("escape", LeaveCommand, Some(COMMAND_FIELD_CONTEXT)),
        KeyBinding::new(main_modifier!("w"), CloseWindow, None),
        KeyBinding::new(main_modifier!("q"), Quit, None),
    ]
}

/// A command as the menus show it.
pub struct MenuEntry {
    pub label: &'static str,
    pub action: Box<dyn Action>,
}

fn entry(label: &'static str, action: impl Action) -> MenuEntry {
    MenuEntry { label, action: Box::new(action) }
}

pub fn import_menu() -> Vec<MenuEntry> {
    vec![
        entry("Paste a curl command", ImportCurl),
        entry("Import an OpenAPI or Postman file", ImportFile),
        entry("Read the folder again", ReadFolderAgain),
    ]
}

fn request_menu() -> Vec<MenuEntry> {
    vec![
        entry("Send", Send),
        entry("Run all shown requests", RunAll),
        entry("Stop", CancelSending),
        entry("Duplicate", DuplicateRequest),
        entry("Move up", MoveUp),
        entry("Move down", MoveDown),
        entry("Delete", DeleteRequest),
    ]
}

pub fn view_menu() -> Vec<MenuEntry> {
    vec![
        entry("Find or type a request", FocusCommand),
        entry("Search the response", SearchResponse),
        entry("Variables", ShowVariables),
        entry("Next environment", NextEnvironment),
        entry("Show or hide the side panel", ToggleSidePanel),
        entry("Switch between light and dark", ToggleTheme),
    ]
}

pub fn update_menu() -> Vec<MenuEntry> {
    vec![entry(LOOK_LABEL, LookForUpdate), entry(CHECKS_LABEL, ChangeUpdateChecks)]
}

/// The menu bar of macOS. The window has the same commands on its buttons and in its own menus.
pub fn set_menus(cx: &mut App) {
    let item = |MenuEntry { label, action }| MenuItem::Action {
        name: label.into(),
        action,
        os_action: None,
        checked: false,
        disabled: false,
    };
    let file = [entry("New request", NewRequest), entry("Save", Save)];
    let close = [entry("Close window", CloseWindow)];
    cx.set_menus([
        Menu::new(APP_NAME)
            .items(update_menu().into_iter().map(item).chain([MenuItem::action("Quit errand-api", Quit)])),
        Menu::new("File").items(file.into_iter().chain(import_menu()).chain(close).map(item)),
        Menu::new("Request").items(request_menu().into_iter().map(item)),
        Menu::new("View").items(view_menu().into_iter().map(item)),
    ]);
}

#[cfg(test)]
mod tests;
