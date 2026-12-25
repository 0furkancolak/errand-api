//! The cell that is being edited: name, address, and one open part of the request.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::input::{Editor, EditorState, Input};
use gpui_component::select::Select;
use gpui_component::{ActiveTheme, Sizable};

use super::parts::capsule;
use crate::gui::draft::{AuthKind, Draft, Row};
use crate::gui::editor::Section;
use crate::gui::notebook::Cell;
use crate::gui::query;
use crate::gui::theme::{BODY, SECONDARY, SECTION};
use crate::gui::workbench::Workbench;

const LINE_HEIGHT: gpui::Pixels = px(20.);
const MIN_TEXT_LINES: usize = 3;
const MAX_TEXT_LINES: usize = 14;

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
            Self::Captures => Some("Values taken from the answer. The next cells use them as {{variable}}."),
            Self::Expectations => Some("What must be true about the answer, one rule per line."),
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
    pub(super) fn render_active_request(
        &self,
        cell: &Cell,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = Input::new(&self.editor.name)
            .appearance(false)
            .px_0()
            .text_size(SECTION)
            .font_weight(FontWeight::SEMIBOLD)
            .aria_label("Name");
        let title = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().flex_1().min_w(px(160.)).child(name))
            .children(self.render_badges(cell, cx))
            .child(self.render_cell_actions(cell, cx));
        let theme = cx.theme();
        div()
            .p_3()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.primary.opacity(0.5))
            .rounded(theme.radius_lg)
            .flex()
            .flex_col()
            .gap_2()
            .child(title)
            .child(self.render_address(cx))
            .child(self.render_used_variables(cell, cx))
            .child(self.render_section_chips(&cell.draft, cx))
            .children(self.editor.section.map(|section| self.render_section(section, cx)))
    }

    fn render_address(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let method = Select::new(&self.editor.method).accessibility_label("Method");
        let address = Input::new(&self.editor.url)
            .aria_label("Address")
            .text_size(BODY)
            .font_family(cx.theme().mono_font_family.clone());
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(div().flex_none().w(px(112.)).font_weight(FontWeight::SEMIBOLD).child(method))
            .child(div().flex_1().min_w(px(100.)).child(address))
    }

    fn render_used_variables(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let capsules: Vec<_> = self
            .capsules_of(cell)
            .iter()
            .enumerate()
            .map(|(index, variable)| capsule(("used", index).into(), variable, cx))
            .collect();
        let muted = cx.theme().muted_foreground;
        div().when(!capsules.is_empty(), |line| {
            line.flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .text_size(SECONDARY)
                .child(div().text_color(muted).child("Uses"))
                .children(capsules)
        })
    }

    fn render_section_chips(&self, draft: &Draft, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chips: Vec<_> = SECTIONS.map(|section| self.render_section_chip(section, draft, cx)).into();
        div().flex().flex_wrap().gap_1().children(chips)
    }

    fn render_section_chip(&self, section: Section, draft: &Draft, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let is_open = self.editor.section == Some(section);
        let count = section.count(draft);
        let color = if is_open || count > 0 { theme.foreground } else { theme.muted_foreground };
        let label: SharedString =
            if count > 1 { format!("{} {count}", section.label()).into() } else { section.label().into() };
        div()
            .id(section.label())
            .px_3()
            .h(px(28.))
            .flex()
            .gap_1()
            .items_center()
            .rounded(theme.radius)
            .cursor_pointer()
            .text_color(color)
            .when(is_open, |chip| chip.bg(theme.muted).font_weight(FontWeight::SEMIBOLD))
            .hover(|chip| chip.bg(theme.muted))
            .when(count > 0, |chip| chip.child(div().size(px(4.)).rounded_full().bg(theme.primary)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(section, cx)))
            .into_any_element()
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
                .gap_2()
                .child(self.render_text(&self.editor.query, "GraphQL query", cx))
                .child(self.render_text(&self.editor.query_variables, "GraphQL variables", cx))
                .into_any_element(),
        };
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(section.explanation(), |section, text| {
                section.child(div().text_size(SECONDARY).text_color(muted).child(text))
            })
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
            div().flex_1().min_w(px(120.)).child(Input::new(input).text_size(BODY).aria_label(label))
        };
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .w(px(176.))
                    .child(Select::new(&self.editor.auth_kind).with_size(gpui_component::Size::Medium)),
            )
            .when(has_name, |row| row.child(field(&self.editor.auth_name, "User, header or parameter")))
            .when(kind != AuthKind::None, |row| {
                row.child(field(&self.editor.auth_secret, "Variable with the secret"))
            })
            .into_any_element()
    }
}
