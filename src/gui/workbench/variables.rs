//! Environments, captured values and cookies.

use std::collections::BTreeSet;

use gpui::{Context, Window};

use super::notices::{report, show_done};
use super::{Margin, Workbench};
use crate::gui::capsule::Values;
use crate::gui::file_dialog::choose_file;
use crate::mask::is_sensitive;
use crate::session::Cookies;

impl Workbench {
    pub fn values<'a>(
        &'a self,
        variables: &'a crate::env_file::Variables,
        awaited: &'a [String],
    ) -> Values<'a> {
        Values { variables, session: &self.session, awaited }
    }

    /// Everything the open chapter uses, and what is captured for later.
    pub fn used_names(&self) -> BTreeSet<String> {
        let cells = self.visible.iter().filter_map(|id| self.notebook.cell(*id));
        let used = cells.flat_map(|cell| cell.variables().iter().cloned());
        used.chain(self.session.captured.keys().cloned()).collect()
    }

    pub fn switch_environment(&mut self, index: usize, cx: &mut Context<Self>) {
        self.environments.switch_to(index);
        cx.notify();
    }

    pub fn switch_to_next_environment(&mut self, cx: &mut Context<Self>) {
        self.environments.switch_to_next();
        cx.notify();
    }

    pub fn choose_environment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |workbench, cx| {
            let Some(path) = choose_file(cx).await else { return };
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, _, cx| {
                workbench.environments.choose(path);
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the field that gives a variable a value.
    pub fn start_assignment(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.margin == Margin::Hidden || !self.margin_fits(window) {
            self.margin = Margin::Shown;
        }
        self.assignment.value.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_masked(is_sensitive(&name), window, cx);
            input.focus(window, cx);
        });
        self.assignment.name = Some(name);
        cx.notify();
    }

    pub fn assign(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.assignment.value.read(cx).unmask_value().to_string();
        if let Some(name) = self.assignment.name.take() {
            self.session.keep(&[(name, value)]);
            self.save_session(window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn toggle_cookies(&mut self, cx: &mut Context<Self>) {
        self.cookies = if self.cookies == Cookies::Keep { Cookies::Ignore } else { Cookies::Keep };
        cx.notify();
    }

    pub fn forget_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session.clear();
        self.save_session(window, cx);
        show_done("Forgot the captured values and cookies".to_owned(), Vec::new(), window, cx);
        cx.notify();
    }

    pub(super) fn save_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        report(self.session.save(), window, cx);
    }
}
