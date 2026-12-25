//! Questions, errors and remarks that lie over the window.

use anyhow::Result;
use gpui::{Context, SharedString, Window};
use gpui_component::WindowExt;
use gpui_component::button::ButtonVariant;
use gpui_component::notification::Notification;

use super::{Step, Workbench};

/// Asks first, then takes the step. An open question is not replaced by another one.
pub fn confirm(
    question: &str,
    yes: &'static str,
    step: Step,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    if window.has_active_dialog(cx) {
        return;
    }
    let question = SharedString::from(question.to_owned());
    let workbench = cx.weak_entity();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (workbench, step) = (workbench.clone(), step.clone());
        dialog.title(question.clone()).ok_text(yes).ok_variant(ButtonVariant::Danger).show_cancel(true).on_ok(
            move |_, window, cx| {
                // The window may have been closed in the meantime.
                let _ = workbench.update(cx, |workbench, cx| workbench.take(step.clone(), window, cx));
                true
            },
        )
    });
}

/// Shows an error in the window and turns it into `None`.
pub fn report<T>(result: Result<T>, window: &mut Window, cx: &mut Context<Workbench>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            show_error(format!("{error:#}"), window, cx);
            None
        }
    }
}

pub fn show_error(text: String, window: &mut Window, cx: &mut Context<Workbench>) {
    window.push_notification(Notification::error(text), cx);
}

/// Remarks need time to read, so they stay until they are closed.
pub fn show_done(text: String, notes: Vec<String>, window: &mut Window, cx: &mut Context<Workbench>) {
    let has_notes = !notes.is_empty();
    let text = std::iter::once(text).chain(notes).collect::<Vec<_>>().join(". ");
    window.push_notification(Notification::success(text).autohide(!has_notes), cx);
}

pub fn show_notes(notes: Vec<String>, window: &mut Window, cx: &mut Context<Workbench>) {
    if !notes.is_empty() {
        window.push_notification(Notification::info(notes.join(". ")).autohide(false), cx);
    }
}
