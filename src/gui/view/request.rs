//! The request that is being edited: name, address, and one open part of it.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Editor, EditorState, Input};
use gpui_component::menu::DropdownMenu;
use gpui_component::select::Select;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Disableable};
use gpui_kit_assets::IconName;

use super::parts::{
    bar, choice, explain, icon_button, menu_item, origin_color, small, text_button, value_text,
};
use crate::code::Language;
use crate::gui::capsule::Origin;
use crate::gui::draft::{AuthKind, Draft, Row};
use crate::gui::editor::Section;
use crate::gui::notebook::{Cell, Direction};
use crate::gui::query;
use crate::gui::theme::{BODY_SIZE, CONTROL_HEIGHT, SMALL_SIZE, TITLE_SIZE};
use crate::gui::workbench::Workbench;
use crate::gui::{
    CancelSending, DeleteRequest, DuplicateRequest, MoveDown, MoveUp, Save, Send as SendRequest, keys,
};

const LINE_HEIGHT: gpui::Pixels = px(20.);
const MIN_TEXT_LINES: usize = 3;
const MAX_TEXT_LINES: usize = 14;
/// The part of the window that the request may take from its response.
const LARGEST_SHARE: f32 = 0.5;

const SECTIONS: [Section; 8] = [
    Section::Parameters,
    Section::Headers,
    Section::Login,
    Section::Body,
    Section::Form,
    Section::GraphQl,
    Section::Captures,
    Section::Expectations,
];

impl Section {
    fn label(self) -> &'static str {
        match self {
            Self::Parameters => "Params",
            Self::Headers => "Headers",
            Self::Login => "Login",
            Self::Body => "Body",
            Self::Form => "Form",
            Self::GraphQl => "GraphQL",
            Self::Captures => "Keep values",
            Self::Expectations => "Expect",
        }
    }

    /// What the section is for, when that is not obvious.
    fn explanation(self) -> Option<&'static str> {
        match self {
            Self::Login => Some("The secret always comes from a variable, so it is never saved here."),
            Self::Captures => {
                Some("Values taken from the response. The next requests use them as {{variable}}.")
            }
            Self::Expectations => Some("What must be true about the response, one rule per line."),
            _ => None,
        }
    }

    /// How much is filled in, so that it can be seen while the section is closed.
    fn count(self, draft: &Draft) -> usize {
        let used = |rows: &[Row]| rows.iter().filter(|row| !row.is_blank()).count();
        match self {
            Self::Parameters => used(&query::parameters(&draft.url)),
            Self::Headers => used(&draft.headers),
            Self::Login => usize::from(draft.auth.kind != AuthKind::None),
            Self::Body => usize::from(!draft.body.is_empty()),
            Self::Form => used(&draft.form),
            Self::GraphQl => usize::from(!draft.query.is_empty()),
            Self::Captures => used(&draft.captures),
            Self::Expectations => used(&draft.expectations),
        }
    }
}

impl Workbench {
    pub(super) fn render_request(
        &self,
        cell: &Cell,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let parts = div()
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.render_address(cell, cx))
            .children(self.render_used_variables(cell, cx))
            .child(self.render_section_choices(&cell.draft, cx))
            .children(self.editor.section.map(|section| self.render_section(section, cx)));
        div().flex_none().flex().flex_col().child(self.render_title(cell, cx)).child(
            div()
                .id("request-parts")
                .max_h(window.viewport_size().height * LARGEST_SHARE)
                .overflow_y_scroll()
                .child(parts),
        )
    }

    fn render_title(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = Input::new(&self.editor.name)
            .appearance(false)
            .px(px(4.))
            .text_size(TITLE_SIZE)
            .font_weight(FontWeight::SEMIBOLD)
            .aria_label("Name");
        let has_changes = cell.has_changes();
        let warning = cx.theme().warning;
        bar(cx)
            .child(div().flex_1().min_w(px(80.)).child(name))
            .when(has_changes, |bar| {
                bar.child(div().flex_none().text_size(SMALL_SIZE).text_color(warning).child("Not saved"))
            })
            .child(
                text_button("save", "Save")
                    .icon(IconName::Save)
                    .tooltip_with_action("Save this request", &Save, Some(keys::CONTEXT))
                    .disabled(!has_changes)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
            .child(self.render_code_menu(cx))
            .child(self.render_request_menu(cell))
    }

    fn render_code_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workbench = cx.weak_entity();
        icon_button("code", IconName::Code, "Copy as code")
            .tooltip("Copy as code, with the names of the variables")
            .dropdown_menu(move |menu, _, cx| {
                let items = workbench.update(cx, |_, cx| {
                    [
                        ("Copy as curl", Language::Curl),
                        ("Copy as JavaScript (fetch)", Language::Fetch),
                        ("Copy as Python (requests)", Language::Python),
                        ("Copy as Rust (reqwest)", Language::Rust),
                    ]
                    .map(|(label, language)| {
                        menu_item(label, IconName::Copy, cx, move |this, window, cx| {
                            this.copy_code(language, window, cx);
                        })
                    })
                });
                items.into_iter().flatten().fold(menu, |menu, item| menu.item(item))
            })
    }

    fn render_request_menu(&self, cell: &Cell) -> impl IntoElement + use<> {
        let is_stuck = |direction| self.notebook.moved(cell.id, direction).is_empty();
        let (is_first, is_last) = (is_stuck(Direction::Previous), is_stuck(Direction::Next));
        let focus = self.focus.clone();
        icon_button("request-menu", IconName::Ellipsis, "More for this request")
            .tooltip("More for this request")
            .dropdown_menu(move |menu, _, _| {
                menu.action_context(focus.clone())
                    .menu("Duplicate", Box::new(DuplicateRequest))
                    .menu_with_disabled("Move up, to run earlier", Box::new(MoveUp), is_first)
                    .menu_with_disabled("Move down, to run later", Box::new(MoveDown), is_last)
                    .separator()
                    .menu("Delete", Box::new(DeleteRequest))
            })
    }

    fn render_address(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mono = cx.theme().mono_font_family.clone();
        let method = Select::new(&self.editor.method).h(CONTROL_HEIGHT).accessibility_label("Method");
        let address = Input::new(&self.editor.url)
            .h(CONTROL_HEIGHT)
            .aria_label("Address")
            .text_size(SMALL_SIZE)
            .font_family(mono.clone());
        div()
            .flex()
            .gap(px(8.))
            .items_center()
            .child(div().flex_none().w(px(108.)).font_family(mono).child(method))
            .child(div().flex_1().min_w(px(100.)).child(address))
            .child(self.render_send_button(cell, cx))
    }

    fn render_send_button(&self, cell: &Cell, cx: &mut Context<Self>) -> Button {
        let id = cell.id;
        if cell.exchange.is_running() {
            return text_button("send", "Stop")
                .icon(IconName::Close)
                .outline()
                .tooltip_with_action("Stop waiting", &CancelSending, Some(keys::CONTEXT))
                .on_click(cx.listener(move |this, _, _, cx| this.cancel(id, cx)));
        }
        text_button("send", "Send")
            .icon(IconName::Send)
            .primary()
            .tooltip_with_action("Send this request", &SendRequest, Some(keys::CONTEXT))
            .on_click(cx.listener(move |this, _, window, cx| this.send(id, window, cx)))
    }

    /// The names in the request with the values they stand for. A click sets another value.
    fn render_used_variables(&self, cell: &Cell, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let (mono, muted, hover) = (theme.mono_font_family.clone(), theme.muted_foreground, theme.muted);
        let variables = self.capsules_of(cell);
        if variables.is_empty() {
            return None;
        }
        let variables = variables.into_iter().enumerate().map(|(index, variable)| {
            let (hint, value) = (explain(&variable), value_text(&variable));
            let name = variable.name.clone();
            div()
                .id(("used", index))
                .flex()
                .gap(px(8.))
                .max_w(px(320.))
                .cursor_pointer()
                .hover(|variable| variable.bg(hover))
                .child(div().flex_none().font_family(mono.clone()).child(name.clone()))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(match variable.origin {
                            Origin::Missing => origin_color(Origin::Missing, cx),
                            Origin::Environment | Origin::Captured | Origin::Awaited => muted,
                        })
                        .child(value),
                )
                .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_assignment(name.clone(), window, cx);
                }))
        });
        let variables: Vec<_> = variables.collect();
        let line = div()
            .flex()
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(4.))
            .text_size(SMALL_SIZE)
            .child(small("Variables", cx))
            .children(variables);
        Some(line.into_any_element())
    }

    fn render_section_choices(&self, draft: &Draft, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let choices = SECTIONS.map(|section| {
            let is_open = self.editor.section == Some(section);
            let label = match section.count(draft) {
                0 => section.label().to_owned(),
                count => format!("{} {count}", section.label()),
            };
            choice(section.label(), label, is_open, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(section, cx)))
        });
        // The text of the first choice stands below the other fields.
        div().ml(px(-8.)).flex().flex_wrap().gap(px(4.)).children(choices)
    }

    fn render_section(&self, section: Section, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let content = match section {
            Section::Parameters => self.editor.parameters.clone().into_any_element(),
            Section::Headers => self.editor.headers.clone().into_any_element(),
            Section::Form => self.editor.form.clone().into_any_element(),
            Section::Captures => self.editor.captures.clone().into_any_element(),
            Section::Expectations => self.editor.expectations.clone().into_any_element(),
            Section::Login => self.render_login(cx),
            Section::Body => self.render_text(&self.editor.body, "Request body", cx),
            Section::GraphQl => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.render_text(&self.editor.query, "GraphQL query", cx))
                .child(self.render_text(&self.editor.query_variables, "GraphQL variables", cx))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(section.explanation().map(|text| small(text, cx)))
            .child(content)
    }

    fn render_text(
        &self,
        editor: &gpui::Entity<EditorState>,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lines = editor.read(cx).value().lines().take(MAX_TEXT_LINES).count().max(MIN_TEXT_LINES);
        div()
            .h(LINE_HEIGHT * (lines + 1) as f32)
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .child(
                Editor::new(editor)
                    .appearance(false)
                    .h(relative(1.))
                    .text_size(cx.theme().mono_font_size)
                    .aria_label(label),
            )
            .into_any_element()
    }

    fn render_login(&self, cx: &mut Context<Self>) -> AnyElement {
        let kind = self.editor.auth_kind(cx);
        let has_name = matches!(kind, AuthKind::Basic | AuthKind::Header | AuthKind::Query);
        let field = |input, label: &'static str| {
            div()
                .flex_1()
                .min_w(px(120.))
                .child(Input::new(input).h(CONTROL_HEIGHT).text_size(BODY_SIZE).aria_label(label))
        };
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(
                div().w(px(176.)).child(
                    Select::new(&self.editor.auth_kind).h(CONTROL_HEIGHT).accessibility_label("Login"),
                ),
            )
            .when(has_name, |row| row.child(field(&self.editor.auth_name, "User, header or parameter")))
            .when(kind != AuthKind::None, |row| {
                row.child(field(&self.editor.auth_secret, "Variable with the secret"))
            })
            .into_any_element()
    }
}
