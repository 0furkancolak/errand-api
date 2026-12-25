//! The side panel: the saved requests in the order in which they run, or the variables.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, list, px,
};
use gpui_component::scroll::Scrollbar;
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::METHOD_WIDTH;
use super::parts::{bar, choice, icon_button, row, small};
use super::toolbar::EVERYTHING;
use crate::env_file::Variables;
use crate::gui::capsule::{Capsule, Origin};
use crate::gui::exchange::{Outcome, State};
use crate::gui::notebook::Cell;
use crate::gui::theme::{CONTROL_HEIGHT, SMALL_SIZE};
use crate::gui::workbench::{SideView, Workbench};
use crate::gui::{NewRequest, keys};

impl Workbench {
    pub(super) fn render_side_panel(&self, cx: &mut Context<Self>) -> Div {
        let content = match self.side_view {
            SideView::Requests => self.render_request_list(cx).into_any_element(),
            SideView::Variables => self.render_variables_view(cx).into_any_element(),
        };
        let view_choice = |id, view, cx: &mut Context<Self>| {
            choice(id, id, self.side_view == view, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.show_side_view(view, cx)))
        };
        div()
            .flex()
            .flex_col()
            .bg(cx.theme().sidebar)
            .child(
                bar(cx)
                    .child(view_choice("Requests", SideView::Requests, cx))
                    .child(view_choice("Variables", SideView::Variables, cx))
                    .child(div().flex_1())
                    .child(
                        icon_button("new", IconName::Plus, "New request")
                            .tooltip_with_action("New request", &NewRequest, Some(keys::CONTEXT))
                            .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(content))
    }

    fn render_request_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows =
            list(self.list.clone(), cx.processor(|this, index: usize, _, cx| this.render_item(index, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(self.notebook.chapter().is_some(), |panel| panel.child(self.render_way_back(cx)))
            .when(self.visible.is_empty(), |panel| {
                panel.child(
                    small("No requests yet. Sent requests appear here, saved ones stay.", cx).p(px(12.)),
                )
            })
            .child(
                div().relative().flex_1().min_h_0().child(rows.size_full()).child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .bottom_0()
                        .w(px(12.))
                        .child(Scrollbar::vertical(&self.list)),
                ),
            )
    }

    fn render_way_back(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        row("all-requests", EVERYTHING, cx)
            .child(Icon::new(IconName::ArrowLeft).small())
            .child(EVERYTHING)
            .on_click(cx.listener(|this, _, window, cx| this.open_chapter(None, window, cx)))
    }

    /// One request, below the name of its folder when that is a new one.
    fn render_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(cell) = self.visible.get(index).and_then(|id| self.notebook.cell(*id)) else {
            return div().into_any_element();
        };
        let above = index.checked_sub(1).and_then(|above| self.notebook.cell(*self.visible.get(above)?));
        let is_first_of_folder = above.is_none_or(|above| above.folder() != cell.folder());
        let has_heading = is_first_of_folder && !cell.folder().is_empty();
        div()
            .w_full()
            .when(has_heading, |item| {
                item.child(self.render_folder_heading(index, cell.folder().to_owned(), cx))
            })
            .child(self.render_row(cell, cx))
            .into_any_element()
    }

    fn render_folder_heading(
        &self,
        index: usize,
        folder: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_open = self.notebook.chapter() == Some(folder.as_str());
        let label = SharedString::from(folder.clone());
        let heading = row(("folder", index), label.clone(), cx)
            .mt(px(4.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(Icon::new(IconName::Folder).small().text_color(cx.theme().muted_foreground))
            .child(div().min_w_0().truncate().child(label));
        if is_open {
            return heading.cursor_default();
        }
        heading.on_click(
            cx.listener(move |this, _, window, cx| this.open_chapter(Some(folder.clone()), window, cx)),
        )
    }

    fn render_row(&self, cell: &Cell, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (id, is_active) = (cell.id, self.active == Some(cell.id));
        let title = if cell.title().is_empty() { "Untitled" } else { cell.title() };
        let title = SharedString::from(title.to_owned());
        row(("request", id.key()), title.clone(), cx)
            .aria_selected(is_active)
            .when(is_active, |row| row.bg(theme.muted))
            .child(
                div()
                    .flex_none()
                    .w(METHOD_WIDTH)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(SMALL_SIZE)
                    .text_color(theme.muted_foreground)
                    .child(cell.draft.method.to_string()),
            )
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(cell.has_changes(), |row| {
                row.child(div().flex_none().text_size(SMALL_SIZE).text_color(theme.warning).child("Unsaved"))
            })
            .children(self.render_state(cell, cx))
            .on_click(cx.listener(move |this, _, window, cx| this.choose_request(id, window, cx)))
    }

    /// The end of the row: what came back the last time.
    fn render_state(&self, cell: &Cell, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let word = |text: String, color| {
            div().flex_none().text_size(SMALL_SIZE).text_color(color).child(text).into_any_element()
        };
        match cell.exchange.state() {
            State::Idle => None,
            State::Running(_) => Some(Spinner::new().small().color(muted).into_any_element()),
            State::Cancelled => Some(word("Stopped".to_owned(), muted)),
            State::Failed(_) => Some(word("Failed".to_owned(), danger)),
            State::Answered(answer) if answer.outcome == Outcome::Error => {
                Some(word(format!("Error {}", answer.code()), danger))
            }
            State::Answered(answer) if answer.has_failed_checks() => {
                Some(word("Check failed".to_owned(), danger))
            }
            State::Answered(answer) => Some(word(format!("{}, {}", answer.code(), answer.duration), muted)),
        }
    }

    pub(super) fn capsules_of(&self, cell: &Cell) -> Vec<Capsule> {
        let none = Variables::default();
        let awaited = self.notebook.awaited_by(cell.id);
        let values = self.values(self.current_variables(&none), &awaited);
        cell.variables().iter().map(|name| values.capsule(name)).collect()
    }

    pub(super) fn is_missing_a_value(&self, cell: &Cell) -> bool {
        self.capsules_of(cell).iter().any(|variable| variable.origin == Origin::Missing)
    }

    /// The bar at the bottom: how much there is, and how the next request is sent.
    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let failed = self
            .visible
            .iter()
            .filter_map(|id| self.notebook.cell(*id))
            .filter(|cell| cell.needs_attention());
        let failed = failed.count();
        let requests = match self.visible.len() {
            1 => "1 request".to_owned(),
            count => format!("{count} requests"),
        };
        div()
            .flex_none()
            .h(CONTROL_HEIGHT)
            .px(px(12.))
            .flex()
            .gap(px(12.))
            .items_center()
            .bg(theme.title_bar)
            .border_t_1()
            .border_color(theme.border)
            .text_size(SMALL_SIZE)
            .text_color(theme.muted_foreground)
            .child(requests)
            .when(failed > 0, |bar| {
                bar.child(div().text_color(theme.danger).child(format!("{failed} with a problem")))
            })
            .child(div().flex_1())
            .child(div().min_w_0().truncate().child(self.describe_sending()))
    }

    fn describe_sending(&self) -> String {
        let redirects = if self.options.follow { "Redirects are followed" } else { "Redirects are shown" };
        let cookies = match self.cookies {
            crate::session::Cookies::Keep => "cookies are kept",
            crate::session::Cookies::Ignore => "cookies are ignored",
        };
        format!("{redirects}, {cookies}, timeout {} s", self.options.limits().timeout.as_secs())
    }
}
