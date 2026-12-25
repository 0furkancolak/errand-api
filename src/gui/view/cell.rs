//! One cell: the gutter with its button, the request, and the answer below it.

use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::DropdownMenu;
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::{menu_item, method_name, pill, template_line};
use crate::code::Language;
use crate::env_file::Variables;
use crate::gui::capsule::{Capsule, Origin};
use crate::gui::draft::AuthKind;
use crate::gui::exchange::{Outcome, State};
use crate::gui::notebook::{Cell, Direction};
use crate::gui::theme::{SECONDARY, SECTION};
use crate::gui::workbench::Workbench;
use crate::gui::{DuplicateCell, Save, keys};

pub const GUTTER: Pixels = px(56.);

impl Workbench {
    pub(super) fn render_cell(
        &self,
        index: usize,
        cell: &Cell,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_active = self.active == Some(cell.id);
        let rule = cx.theme().info.opacity(0.4);
        let request = if is_active {
            self.render_active_request(cell, cx).into_any_element()
        } else {
            self.render_quiet_request(cell, cx).into_any_element()
        };
        div().id(("cell", cell.id.key())).flex().child(self.render_gutter(index, cell, cx)).child(
            // The line down the page, like the margin of a paper notebook.
            div()
                .flex_1()
                .min_w_0()
                .pl_3()
                .py_2()
                .border_l_1()
                .border_color(rule)
                .flex()
                .flex_col()
                .gap_2()
                .child(request)
                .children(self.render_answer(cell, cx)),
        )
    }

    fn render_gutter(&self, index: usize, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let id = cell.id;
        let is_running = cell.exchange.is_running();
        let color = match cell.exchange.state() {
            State::Idle | State::Cancelled => theme.muted_foreground,
            State::Running(_) => theme.primary,
            State::Failed(_) => theme.danger,
            State::Answered(answer) if answer.has_failed_checks() => theme.danger,
            State::Answered(answer) => match answer.outcome {
                Outcome::Success => theme.success,
                Outcome::Redirect => theme.warning,
                Outcome::Error => theme.danger,
            },
        };
        let mark = if is_running {
            Spinner::new().small().color(color).into_any_element()
        } else {
            Icon::new(IconName::Play).small().text_color(color).into_any_element()
        };
        let hint: SharedString = if is_running { "Stop waiting" } else { "Send this cell" }.into();
        let button = div()
            .id("send")
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(color.opacity(0.5))
            .bg(theme.popover)
            .cursor_pointer()
            .hover(|button| button.bg(color.opacity(0.12)))
            .child(mark)
            .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(hint.clone()).build(window, cx))
            .on_click(cx.listener(
                move |this, _, window, cx| {
                    if is_running { this.cancel(id, cx) } else { this.send(id, window, cx) }
                },
            ));
        div().flex_none().w(GUTTER).pt_3().flex().flex_col().items_center().gap_1().child(button).child(
            div().text_size(SECONDARY).text_color(theme.muted_foreground).child(format!("{}", index + 1)),
        )
    }

    fn render_quiet_request(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let none = Variables::default();
        let awaited = self.notebook.awaited_by(cell.id);
        let pieces = self.values(self.current_variables(&none), &awaited).split(&cell.draft.url);
        let theme = cx.theme();
        let (id, hover) = (cell.id, theme.list_hover);
        let title = if cell.title().is_empty() { "Untitled" } else { cell.title() };
        div()
            .id("request")
            .px_3()
            .py_2()
            .rounded(theme.radius_lg)
            .cursor_pointer()
            .hover(|request| request.bg(hover))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(SECTION)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(title.to_owned())),
                    )
                    .children(self.render_badges(cell, cx))
                    .child(self.render_rule_summary(cell, cx)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(method_name(cell.draft.method, cx))
                    .child(template_line(&pieces, cx)),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.activate(id, window, cx)))
    }

    /// Unsaved changes, and variables that would stop the request.
    pub(super) fn render_badges(&self, cell: &Cell, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut badges = Vec::new();
        if cell.has_changes() {
            badges.push(pill("Unsaved", cx.theme().warning).into_any_element());
        }
        let missing =
            self.capsules_of(cell).iter().filter(|capsule| capsule.origin == Origin::Missing).count();
        if missing > 0 {
            badges.push(pill(format!("{missing} missing"), cx.theme().danger).into_any_element());
        }
        badges
    }

    pub(super) fn capsules_of(&self, cell: &Cell) -> Vec<Capsule> {
        let none = Variables::default();
        let awaited = self.notebook.awaited_by(cell.id);
        let values = self.values(self.current_variables(&none), &awaited);
        cell.variables().iter().map(|name| values.capsule(name)).collect()
    }

    fn render_rule_summary(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let expectations = cell.draft.expectations.iter().filter(|row| !row.is_blank()).count();
        let captured: Vec<_> = cell.captured_names().collect();
        let mut facts = Vec::new();
        if cell.draft.auth.kind != AuthKind::None {
            facts.push("login".to_owned());
        }
        if !captured.is_empty() {
            facts.push(format!("keeps {}", captured.join(", ")));
        }
        match expectations {
            0 => {}
            1 => facts.push("1 expectation".to_owned()),
            count => facts.push(format!("{count} expectations")),
        }
        div()
            .min_w_0()
            .truncate()
            .text_size(SECONDARY)
            .text_color(cx.theme().muted_foreground)
            .child(facts.join(" · "))
    }

    pub(super) fn render_cell_actions(&self, cell: &Cell, cx: &mut Context<Self>) -> Div {
        let can_move = |direction| !self.notebook.moved(cell.id, direction).is_empty();
        let (can_rise, can_sink) = (can_move(Direction::Previous), can_move(Direction::Next));
        let workbench = cx.weak_entity();
        div()
            .flex_none()
            .flex()
            .items_center()
            .child(
                Button::new("up")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowUp)
                    .accessibility_label("Move up")
                    .tooltip("Move up; this is the order of a run")
                    .disabled(!can_rise)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.move_active(Direction::Previous, window, cx);
                    })),
            )
            .child(
                Button::new("down")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowDown)
                    .accessibility_label("Move down")
                    .tooltip("Move down; this is the order of a run")
                    .disabled(!can_sink)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.move_active(Direction::Next, window, cx)),
                    ),
            )
            .child(
                Button::new("duplicate")
                    .ghost()
                    .small()
                    .icon(IconName::CopyPlus)
                    .accessibility_label("Duplicate")
                    .tooltip_with_action("Duplicate", &DuplicateCell, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.duplicate(window, cx))),
            )
            .child(
                Button::new("code")
                    .ghost()
                    .small()
                    .icon(IconName::Code)
                    .accessibility_label("Copy as code")
                    .tooltip("Copy as code, with the names of the variables")
                    .dropdown_menu(move |menu, _, cx| {
                        let items = workbench.update(cx, |_, cx| {
                            [
                                ("curl", Language::Curl),
                                ("JavaScript (fetch)", Language::Fetch),
                                ("Python (requests)", Language::Python),
                                ("Rust (reqwest)", Language::Rust),
                            ]
                            .map(|(label, language)| {
                                menu_item(label, IconName::Copy, cx, move |this, window, cx| {
                                    this.copy_code(language, window, cx);
                                })
                            })
                        });
                        items.into_iter().flatten().fold(menu, |menu, item| menu.item(item))
                    }),
            )
            .child(
                Button::new("delete")
                    .ghost()
                    .small()
                    .icon(IconName::Trash)
                    .accessibility_label("Delete")
                    .tooltip("Delete")
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
            )
            .child(
                Button::new("save")
                    .outline()
                    .small()
                    .ml_2()
                    .icon(IconName::Save)
                    .label("Save")
                    .tooltip_with_action("Save this cell", &Save, Some(keys::CONTEXT))
                    .disabled(!cell.has_changes())
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
    }
}
