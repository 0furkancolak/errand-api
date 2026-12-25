//! The variables in the side panel: where each value comes from and what is missing.

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, div, px,
};
use gpui_component::ActiveTheme;
use gpui_component::button::ButtonVariants;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::Input;
use gpui_component::tooltip::Tooltip;

use super::parts::{explain, row, scrolling, small, text_button, value_text};
use crate::env_file::Variables;
use crate::gui::capsule::{Capsule, Origin};
use crate::gui::theme::{BODY_SIZE, CONTROL_HEIGHT, SMALL_SIZE};
use crate::gui::workbench::Workbench;
use crate::session::Cookies;

impl Workbench {
    /// The values of the chosen file, or the given ones when there is none to read.
    pub(super) fn current_variables<'a>(&'a self, none: &'a Variables) -> &'a Variables {
        self.environments
            .current()
            .and_then(|environment| environment.variables.as_ref().ok())
            .unwrap_or(none)
    }

    pub(super) fn render_variables_view(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let content = div()
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.render_environments(cx))
            .child(self.render_variables(cx))
            .child(self.render_session(cx));
        scrolling("variables", content)
    }

    fn render_environments(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let used = self.used_names();
        let awaited = self.awaited_in_chapter();
        let needed: Vec<_> = used
            .into_iter()
            .filter(|name| !self.session.captured.contains_key(name) && !awaited.contains(name))
            .collect();
        let theme = cx.theme();
        let environments = self.environments.all().iter().enumerate().map(|(index, environment)| {
            let is_current = self.environments.is_current(index);
            let missing = environment.count_missing(needed.iter());
            row(("environment", index), environment.name.clone(), cx)
                .when(is_current, |row| row.bg(theme.muted).font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1().min_w_0().truncate().child(environment.name.clone()))
                .when(missing > 0, |row| {
                    row.child(div().text_color(theme.danger).child(format!("{missing} missing")))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.switch_environment(index, cx)))
        });
        let environments: Vec<_> = environments.collect();
        let error = self.environments.current().and_then(|environment| environment.variables.as_ref().err());
        let explanation = if environments.is_empty() {
            "A default.env file with NAME=value lines beside the requests gives them values."
        } else {
            "The file that gives the variables their values"
        };
        div()
            .flex()
            .flex_col()
            .child(section_heading("Environment", explanation, cx))
            .children(environments)
            .children(error.map(|error| {
                div().px(px(12.)).text_color(theme.danger).child(SharedString::from(error.clone()))
            }))
    }

    /// Names that a cell of the chapter captures.
    fn awaited_in_chapter(&self) -> Vec<String> {
        let cells = self.visible.iter().filter_map(|id| self.notebook.cell(*id));
        cells.flat_map(|cell| cell.captured_names().map(str::to_owned)).collect()
    }

    fn render_variables(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let none = Variables::default();
        let awaited = self.awaited_in_chapter();
        let values = self.values(self.current_variables(&none), &awaited);
        let variables: Vec<_> = self.used_names().iter().map(|name| values.capsule(name)).collect();
        let explanation = if variables.is_empty() {
            "The listed requests use no {{variables}}."
        } else {
            "What the listed requests use. Click one to set its value for now."
        };
        let rows: Vec<_> = variables
            .iter()
            .enumerate()
            .map(|(index, variable)| self.render_variable(index, variable, cx))
            .collect();
        div().flex().flex_col().child(section_heading("Variables", explanation, cx)).children(rows)
    }

    fn render_variable(
        &self,
        index: usize,
        variable: &Capsule,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_assigned = self.assignment.name.as_ref() == Some(&variable.name);
        let (name, hint) = (variable.name.clone(), explain(variable));
        let value_color = match variable.origin {
            Origin::Missing => theme.danger,
            Origin::Environment | Origin::Captured | Origin::Awaited => theme.muted_foreground,
        };
        let mono = theme.mono_font_family.clone();
        let line = row(("variable", index), name.clone(), cx)
            .child(
                div()
                    .flex_none()
                    .max_w(px(140.))
                    .truncate()
                    .font_family(mono)
                    .text_size(SMALL_SIZE)
                    .child(name.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_size(SMALL_SIZE)
                    .text_color(value_color)
                    .child(value_text(variable)),
            )
            .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
            .on_click(
                cx.listener(move |this, _, window, cx| this.start_assignment(name.clone(), window, cx)),
            );
        let field =
            Input::new(&self.assignment.value).h(CONTROL_HEIGHT).text_size(BODY_SIZE).aria_label("Value");
        div().child(line).when(is_assigned, |item| {
            item.child(
                div()
                    .px(px(12.))
                    .py(px(4.))
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(field))
                    .child(
                        text_button("assign", "Set")
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| this.assign(window, cx))),
                    ),
            )
        })
    }

    fn render_session(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let cookies = Checkbox::new("cookies")
            .label("Keep cookies")
            .text_size(BODY_SIZE)
            .checked(self.cookies == Cookies::Keep)
            .on_change(cx.listener(|this, _, _, cx| this.toggle_cookies(cx)));
        let follow = Checkbox::new("follow")
            .label("Follow redirects")
            .text_size(BODY_SIZE)
            .checked(self.options.follow)
            .on_change(cx.listener(|this, checked, _, cx| {
                this.options.follow = *checked;
                cx.notify();
            }));
        let place = match &self.options.session {
            Some(name) => format!("Values from responses are kept in the session {name}."),
            None => "Values from responses are kept until the window closes.".to_owned(),
        };
        div()
            .flex()
            .flex_col()
            .child(section_heading("Session", place, cx))
            .child(div().px(px(12.)).py(px(4.)).child(cookies))
            .child(div().px(px(12.)).py(px(4.)).child(follow))
            .child(
                div().px(px(4.)).flex().child(
                    text_button("forget", "Forget values and cookies")
                        .on_click(cx.listener(|this, _, window, cx| this.forget_session(window, cx))),
                ),
            )
    }
}

/// The name of a part of the panel, with a sentence that explains it.
fn section_heading(name: &'static str, explanation: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px(px(12.))
        .py(px(4.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
        .child(small(explanation, cx))
}
