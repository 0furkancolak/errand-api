//! How the notebook looks. What its controls do is in `workbench`.

mod answer;
mod cell;
mod cell_editor;
mod header;
mod margin;
mod parts;
mod tree;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Window, deferred, div, list, px,
};
use gpui_component::button::Button;
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::keys::CONTEXT;
use super::notebook::Direction;
use super::theme::{BODY, SECONDARY};
use super::workbench::{Margin, Workbench};
use super::{
    CancelSending, DeleteCell, DuplicateCell, FirstMatch, FocusCommand, LeaveCommand, NewCell, NextCell,
    NextChapter, NextEnvironment, NextMatch, PreviousCell, PreviousChapter, PreviousMatch, RunChapter, Save,
    SearchAnswer, Send, ToggleMargin,
};

const MARGIN_WIDTH: Pixels = px(264.);
/// Longer lines are hard to follow, so a wide window leaves the rest free.
const PAGE_WIDTH: Pixels = px(920.);
/// Below this width the variables lie over the page instead of beside it.
const WIDE_ENOUGH_FOR_MARGIN: Pixels = px(960.);

impl Workbench {
    pub(super) fn margin_fits(&self, window: &Window) -> bool {
        window.viewport_size().width >= WIDE_ENOUGH_FOR_MARGIN
    }

    fn shows_margin(&self, window: &Window) -> bool {
        match self.margin {
            Margin::Automatic => self.margin_fits(window),
            Margin::Shown => true,
            Margin::Hidden => false,
        }
    }

    fn render_page(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.visible.is_empty() {
            return self.render_empty_page(cx).into_any_element();
        }
        let cells =
            list(self.list.clone(), cx.processor(|this, index: usize, _, cx| this.render_item(index, cx)));
        div()
            .relative()
            .size_full()
            .child(cells.size_full())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .w(px(12.))
                    .child(Scrollbar::vertical(&self.list)),
            )
            .into_any_element()
    }

    /// One cell in the middle of the page, below the name of its folder when that is a new one.
    fn render_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(cell) = self.visible.get(index).and_then(|id| self.notebook.cell(*id)) else {
            return div().into_any_element();
        };
        let above = index.checked_sub(1).and_then(|above| self.notebook.cell(*self.visible.get(above)?));
        let is_first_of_folder = above.is_none_or(|above| above.folder() != cell.folder());
        let heading = is_first_of_folder && self.notebook.chapter() != Some(cell.folder());
        let is_last = index + 1 == self.visible.len();
        let page = div()
            .w_full()
            .max_w(PAGE_WIDTH)
            .px_4()
            .when(index == 0, |page| page.pt_2())
            .when(is_last, |page| page.pb(px(48.)))
            .when(heading && !cell.folder().is_empty(), |page| {
                page.child(self.render_folder_heading(cell.folder().to_owned(), cx))
            })
            .child(self.render_cell(index, cell, cx));
        div().w_full().flex().justify_center().child(page).into_any_element()
    }

    fn render_folder_heading(&self, folder: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label = folder.clone();
        div()
            .id("folder")
            .pt_4()
            .pb_2()
            .pl(cell::GUTTER)
            .flex()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .text_size(SECONDARY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().info)
            .hover(|heading| heading.underline())
            .child(Icon::new(IconName::Folder).xsmall())
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_chapter(Some(folder.clone()), window, cx);
            }))
    }

    fn render_empty_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let example = |text: &'static str| {
            div()
                .px_3()
                .py_1()
                .rounded(theme.radius)
                .bg(theme.muted)
                .font_family(theme.mono_font_family.clone())
                .text_size(SECONDARY)
                .child(text)
        };
        let icon = parts::placeholder_icon(IconName::NotebookPen, theme.primary);
        let text = "Type a request into the line above and press Enter. It becomes the first cell, \
                    and the answer appears right below it.";
        parts::scrolling(
            "empty",
            parts::placeholder(icon, "An empty notebook", text, cx)
                .child(example("GET https://example.com/"))
                .child(example("POST {{base_url}}/users {\"name\": \"Ada\"}"))
                .child(
                    div()
                        .pt_2()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("import-curl")
                                .outline()
                                .icon(IconName::ClipboardPaste)
                                .label("Paste a curl command")
                                .on_click(cx.listener(|this, _, window, cx| this.import_curl(window, cx))),
                        )
                        .child(
                            Button::new("import-file")
                                .outline()
                                .icon(IconName::FileInput)
                                .label("Import a collection")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.import_collection(window, cx)),
                                ),
                        ),
                ),
        )
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fits = self.margin_fits(window);
        let shows_margin = self.shows_margin(window);
        let content = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .child(div().flex_1().min_w_0().h_full().child(self.render_page(cx)))
            .when(shows_margin && fits, |content| {
                content.child(self.render_margin(cx).w(MARGIN_WIDTH).flex_none().h_full())
            })
            .when(shows_margin && !fits, |content| {
                let overlay = self.render_margin(cx).w(MARGIN_WIDTH).absolute().top_0().bottom_0().right_0();
                content.child(deferred(overlay.shadow_lg().occlude()))
            });
        self.with_actions(div(), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_size(BODY)
            .child(self.render_header(window, cx))
            .child(content)
    }
}

impl Workbench {
    fn with_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &Send, window, cx| this.send_active(window, cx)))
            .on_action(cx.listener(|this, _: &RunChapter, window, cx| this.run_chapter(window, cx)))
            .on_action(cx.listener(|this, _: &CancelSending, _, cx| this.cancel_all(cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &NewCell, window, cx| this.start_new(window, cx)))
            .on_action(cx.listener(|this, _: &DuplicateCell, window, cx| this.duplicate(window, cx)))
            .on_action(cx.listener(|this, _: &DeleteCell, window, cx| this.delete(window, cx)))
            .on_action(cx.listener(|this, _: &SearchAnswer, window, cx| this.search_answer(window, cx)))
            .on_action(cx.listener(|this, _: &FocusCommand, window, cx| this.focus_command(window, cx)))
            .on_action(cx.listener(|this, _: &LeaveCommand, window, cx| this.leave_command(window, cx)))
            .on_action(cx.listener(|this, _: &NextEnvironment, _, cx| this.switch_to_next_environment(cx)))
            .on_action(cx.listener(|this, _: &ToggleMargin, window, cx| {
                this.toggle_margin(this.shows_margin(window), cx);
            }))
            .on_action(cx.listener(|this, _: &FirstMatch, window, cx| {
                this.open_match(this.command.chosen, window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &PreviousMatch, _, cx| this.choose_match(Direction::Previous, cx)),
            )
            .on_action(cx.listener(|this, _: &NextMatch, _, cx| this.choose_match(Direction::Next, cx)))
            .on_action(cx.listener(|this, _: &PreviousCell, window, cx| {
                this.activate_neighbour(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextCell, window, cx| {
                this.activate_neighbour(Direction::Next, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PreviousChapter, window, cx| {
                this.open_neighbour_chapter(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextChapter, window, cx| {
                this.open_neighbour_chapter(Direction::Next, window, cx);
            }))
    }
}
