//! Asks the system for a file. The dialog belongs to the system, so it may be missing.

use std::path::PathBuf;

use gpui::{AsyncWindowContext, PathPromptOptions, Window};
use gpui_component::WindowExt;

/// Returns nothing if the user cancelled, or after saying that there is no dialog.
pub async fn choose_file(cx: &mut AsyncWindowContext) -> Option<PathBuf> {
    let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
    let answer = cx.update(|_, cx| cx.prompt_for_paths(options)).ok()?;
    match answer.await.ok()? {
        Ok(paths) => paths?.into_iter().next(),
        Err(error) => {
            // The window may have been closed in the meantime.
            let _ = cx.update(|window: &mut Window, cx| {
                window.push_notification(format!("Cannot open a file dialog: {error:#}"), cx);
            });
            None
        }
    }
}
