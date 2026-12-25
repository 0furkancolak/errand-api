//! The variables beside the page: where each value comes from and what is missing.

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::Input;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::{origin_color, pill};
use crate::env_file::Variables;
use crate::gui::capsule::{Capsule, Origin};
use crate::gui::theme::{BODY, SECONDARY};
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

    pub(super) fn render_margin(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (surface, border) = (theme.sidebar, theme.border);
        let content = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_environments(cx))
            .child(self.render_variables(cx))
            .child(self.render_session(cx));
        div()
            .bg(surface)
            .border_l_1()
            .border_color(border)
            .child(super::parts::scrolling("margin-content", content))
    }

    fn render_environments(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let used = self.used_names();
        let awaited = self.awaited_in_chapter();
        let needed: Vec<_> = used
            .into_iter()
            .filter(|name| !self.session.captured.contains_key(name) && !awaited.contains(name))
            .collect();
        let environments = self.environments.all().iter().enumerate().map(|(index, environment)| {
            let is_current = self.environments.is_current(index);
            let color = if is_current { cx.theme().primary } else { cx.theme().muted_foreground };
            let missing = environment.count_missing(needed.iter());
            pill(environment.name.clone(), color)
                .id(("environment", index))
                .h(px(24.))
                .gap_1()
                .cursor_pointer()
                .border_1()
                .border_color(if is_current { color } else { color.opacity(0.) })
                .hover(|pill| pill.border_color(color))
                .when(missing > 0, |pill| {
                    pill.child(div().text_color(cx.theme().danger).child(format!("{missing} missing")))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.switch_environment(index, cx)))
        });
        let environments: Vec<_> = environments.collect();
        let error = self.environments.current().and_then(|environment| environment.variables.as_ref().err());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(title("Environment"))
            .when(environments.is_empty(), |list| {
                list.child(muted("Put a default.env with NAME=value lines next to the requests.", cx))
            })
            .child(div().flex().flex_wrap().gap_2().children(environments))
            .when_some(error, |list, error| {
                list.child(div().text_color(cx.theme().danger).child(SharedString::from(error.clone())))
            })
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
        let capsules: Vec<_> = self.used_names().iter().map(|name| values.capsule(name)).collect();
        let rows: Vec<_> = capsules
            .iter()
            .enumerate()
            .map(|(index, capsule)| self.render_variable(index, capsule, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().pb_1().child(title("Variables in use")))
            .when(rows.is_empty(), |list| list.child(muted("The cells here use no {{variables}}.", cx)))
            .children(rows)
    }

    fn render_variable(
        &self,
        index: usize,
        capsule: &Capsule,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let color = origin_color(capsule.origin, cx);
        let value = match capsule.origin {
            Origin::Missing => "missing".to_owned(),
            Origin::Awaited => "from a cell".to_owned(),
            Origin::Environment | Origin::Captured if capsule.shown_value.is_empty() => "(empty)".to_owned(),
            Origin::Environment | Origin::Captured => capsule.shown_value.clone(),
        };
        let is_assigned = self.assignment.name.as_ref() == Some(&capsule.name);
        let name = capsule.name.clone();
        let line = div()
            .id(("variable", index))
            .px_2()
            .py_1()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|line| line.bg(theme.muted))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                    .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(name.clone())),
            )
            .child(
                div()
                    .pl_4()
                    .truncate()
                    .text_size(SECONDARY)
                    .text_color(if capsule.origin == Origin::Missing {
                        color
                    } else {
                        theme.muted_foreground
                    })
                    .child(value),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.start_assignment(name.clone(), window, cx)),
            );
        let field = Input::new(&self.assignment.value).small().text_size(BODY).aria_label("Value");
        div().child(line).when(is_assigned, |row| {
            row.child(
                div().px_2().pb_2().flex().gap_2().child(div().flex_1().min_w_0().child(field)).child(
                    Button::new("assign")
                        .primary()
                        .small()
                        .label("Set")
                        .on_click(cx.listener(|this, _, window, cx| this.assign(window, cx))),
                ),
            )
        })
    }

    fn render_session(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let cookies = Checkbox::new("cookies")
            .label("Keep cookies")
            .text_size(BODY)
            .checked(self.cookies == Cookies::Keep)
            .on_change(cx.listener(|this, _, _, cx| this.toggle_cookies(cx)));
        let follow = Checkbox::new("follow")
            .label("Follow redirects")
            .text_size(BODY)
            .checked(self.options.follow)
            .on_change(cx.listener(|this, checked, _, cx| {
                this.options.follow = *checked;
                cx.notify();
            }));
        let place = match &self.options.session {
            Some(name) => format!("Values from answers are kept in the session {name}."),
            None => "Values from answers are kept until the window closes.".to_owned(),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(title("Session"))
            .child(cookies)
            .child(follow)
            .child(muted(place, cx))
            .child(
                div().flex().child(
                    Button::new("forget")
                        .outline()
                        .small()
                        .icon(Icon::new(IconName::Cookie))
                        .label("Forget values and cookies")
                        .on_click(cx.listener(|this, _, window, cx| this.forget_session(window, cx))),
                ),
            )
    }
}

fn title(text: &'static str) -> impl IntoElement {
    div().text_size(SECONDARY).font_weight(FontWeight::SEMIBOLD).child(text)
}

fn muted(text: impl Into<SharedString>, cx: &gpui::App) -> impl IntoElement {
    div().text_size(SECONDARY).text_color(cx.theme().muted_foreground).child(text.into())
}
