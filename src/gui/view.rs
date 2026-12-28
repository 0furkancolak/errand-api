//! How the window looks. What its controls do is in `workbench`.

mod parts;
mod request;
mod request_list;
mod response;
mod toolbar;
mod tree;
mod variables;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Styled, Window,
    div, px,
};
use gpui_component::ActiveTheme;
use gpui_component::button::ButtonVariants;
use gpui_kit_assets::IconName;

use self::parts::{empty_state, text_button, title};
use super::keys::CONTEXT;
use super::notebook::Direction;
use super::theme::{BODY_SIZE, SMALL_SIZE};
use super::update_bar;
use super::workbench::{SidePanel, SideView, Workbench};
use super::{
    CancelSending, DeleteRequest, DuplicateRequest, FirstMatch, FocusCommand, ImportCurl, ImportFile,
    LeaveCommand, MoveDown, MoveUp, NewRequest, NextEnvironment, NextFolder, NextMatch, NextRequest,
    PreviousFolder, PreviousMatch, PreviousRequest, ReadFolderAgain, RunAll, Save, SearchResponse, Send,
    ShowVariables, ToggleSidePanel, ToggleTheme,
};

const SIDE_PANEL_WIDTH: Pixels = px(288.);
/// The longest method in the small monospace font.
const METHOD_WIDTH: Pixels = px(56.);
/// Below this width the side panel takes the place of the request instead of standing beside it.
const NARROW: Pixels = px(760.);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum WindowWidth {
    Wide,
    Narrow,
}

impl WindowWidth {
    pub fn of(window: &Window) -> Self {
        if window.viewport_size().width < NARROW { Self::Narrow } else { Self::Wide }
    }
}

impl Workbench {
    pub(super) fn shows_side_panel(&self, window: &Window) -> bool {
        match self.side_panel {
            SidePanel::Automatic => WindowWidth::of(window) == WindowWidth::Wide,
            SidePanel::Shown => true,
            SidePanel::Hidden => false,
        }
    }

    /// The request with its response below, or how to begin.
    fn render_main(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(cell) = self.active_cell() else { return self.render_welcome(cx).into_any_element() };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_request(cell, window, cx))
            .child(self.render_response(cell, WindowWidth::of(window), cx))
            .into_any_element()
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let examples = ["GET https://example.com/", "POST {{base_url}}/users {\"name\": \"Ada\"}"];
        let examples = div()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .font_family(theme.mono_font_family.clone())
            .text_size(SMALL_SIZE)
            .children(examples);
        let buttons = div()
            .pt(px(8.))
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(8.))
            .child(
                text_button("first-request", "New request")
                    .primary()
                    .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
            )
            .child(
                text_button("import-curl", "Paste a curl command")
                    .on_click(cx.listener(|this, _, window, cx| this.import_curl(window, cx))),
            )
            .child(
                text_button("import-file", "Import an OpenAPI or Postman file")
                    .on_click(cx.listener(|this, _, window, cx| this.import_collection(window, cx))),
            );
        let text = "To send a first request, type a method and an address into the field at the top and \
                    press Enter. The response appears here. Saved requests are text files that you can \
                    read, edit and share. For example:";
        empty_state(
            IconName::Send,
            theme.muted_foreground,
            title("Send HTTP requests and keep them as files"),
            text,
            vec![examples.into_any_element(), buttons.into_any_element()],
            cx,
        )
    }
}

/// The colours for the bar about updates.
pub fn update_look(cx: &gpui::App) -> update_bar::Look {
    let theme = cx.theme();
    update_bar::Look {
        background: theme.background,
        border: theme.border,
        text: theme.foreground,
        accent: theme.primary,
        accent_text: theme.primary_foreground,
        hover: theme.muted,
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = update_look(cx);
        self.updates.update(cx, |bar, _| bar.set_look(look));
        let width = WindowWidth::of(window);
        let shows_side_panel = self.shows_side_panel(window);
        let border = cx.theme().border;
        let content = div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(shows_side_panel, |content| {
                let panel = self.render_side_panel(cx).h_full();
                content.child(match width {
                    WindowWidth::Wide => {
                        panel.flex_none().w(SIDE_PANEL_WIDTH).border_r_1().border_color(border)
                    }
                    WindowWidth::Narrow => panel.flex_1().min_w_0(),
                })
            })
            .when(!shows_side_panel || width == WindowWidth::Wide, |content| {
                content.child(div().flex_1().min_w_0().h_full().child(self.render_main(window, cx)))
            });
        self.with_actions(div(), cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_size(BODY_SIZE)
            .child(self.render_toolbar(width, window, cx))
            .child(content)
            .child(self.updates.clone())
            .child(self.render_status_bar(cx))
    }
}

impl Workbench {
    fn with_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &Send, window, cx| this.send_active(window, cx)))
            .on_action(cx.listener(|this, _: &RunAll, window, cx| this.run_chapter(window, cx)))
            .on_action(cx.listener(|this, _: &CancelSending, _, cx| this.cancel_all(cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &NewRequest, window, cx| this.start_new(window, cx)))
            .on_action(cx.listener(|this, _: &DuplicateRequest, window, cx| this.duplicate(window, cx)))
            .on_action(cx.listener(|this, _: &DeleteRequest, window, cx| this.delete(window, cx)))
            .on_action(cx.listener(|this, _: &SearchResponse, window, cx| this.search_answer(window, cx)))
            .on_action(cx.listener(|this, _: &FocusCommand, window, cx| this.focus_command(window, cx)))
            .on_action(cx.listener(|this, _: &LeaveCommand, window, cx| this.leave_command(window, cx)))
            .on_action(cx.listener(|this, _: &NextEnvironment, _, cx| this.switch_to_next_environment(cx)))
            .on_action(
                cx.listener(|this, _: &ToggleSidePanel, window, cx| this.toggle_side_panel(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowVariables, window, cx| {
                this.open_side_view(SideView::Variables, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| this.toggle_theme(window, cx)))
            .on_action(cx.listener(|this, _: &ImportCurl, window, cx| this.import_curl(window, cx)))
            .on_action(cx.listener(|this, _: &ImportFile, window, cx| this.import_collection(window, cx)))
            .on_action(cx.listener(|this, _: &ReadFolderAgain, window, cx| this.ask_to_reload(window, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.move_active(Direction::Previous, window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &MoveDown, window, cx| this.move_active(Direction::Next, window, cx)),
            )
            .on_action(cx.listener(|this, _: &FirstMatch, window, cx| {
                // Without matches Tab goes on to the next control, as everywhere else.
                if this.command.matches.is_empty() {
                    cx.propagate();
                } else {
                    this.open_match(this.command.chosen, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &PreviousMatch, _, cx| this.choose_match(Direction::Previous, cx)),
            )
            .on_action(cx.listener(|this, _: &NextMatch, _, cx| this.choose_match(Direction::Next, cx)))
            .on_action(cx.listener(|this, _: &PreviousRequest, window, cx| {
                this.activate_neighbour(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextRequest, window, cx| {
                this.activate_neighbour(Direction::Next, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PreviousFolder, window, cx| {
                this.open_neighbour_chapter(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextFolder, window, cx| {
                this.open_neighbour_chapter(Direction::Next, window, cx);
            }))
    }
}
