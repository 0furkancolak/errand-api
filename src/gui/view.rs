//! How the window looks. What its controls do is in `workbench`.

mod editor;
mod parts;
mod response;
mod sidebar;
mod toolbar;

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Styled, Window, deferred,
    div, px,
};
use gpui_component::{ActiveTheme, resizable_panel, v_resizable};

use super::keys::CONTEXT;
use super::theme::BODY;
use super::workbench::{Direction, Drawer, Workbench};
use super::{
    CancelSending, DeleteRequest, FocusAddress, NewRequest, NextRequest, PreviousRequest, Save,
    SearchResponse, Send, ToggleTheme,
};

const SIDEBAR_WIDTH: Pixels = px(232.);
/// Below this width the request list no longer has its own column.
const WIDE_ENOUGH_FOR_SIDEBAR: Pixels = px(860.);

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Wide,
    Narrow,
}

impl Layout {
    fn of(window: &Window) -> Self {
        if window.viewport_size().width < WIDE_ENOUGH_FOR_SIDEBAR { Self::Narrow } else { Self::Wide }
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = Layout::of(window);
        let cards = v_resizable("request-response")
            .child(
                resizable_panel()
                    .size(px(260.))
                    .size_range(px(150.)..px(900.))
                    .child(div().size_full().pb_2().child(self.render_request_card(cx))),
            )
            .child(
                resizable_panel()
                    .size_range(px(150.)..px(4000.))
                    .child(div().size_full().pt_2().child(self.render_response_card(cx))),
            );
        let request = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(self.render_title_line(layout, cx))
            .child(self.render_address_line(cx))
            .child(div().flex_1().min_h_0().child(cards));
        let has_column = layout == Layout::Wide;
        let has_drawer = layout == Layout::Narrow && self.drawer == Drawer::Open;
        let content = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .when(has_column, |content| {
                content.child(self.render_sidebar(cx).w(SIDEBAR_WIDTH).flex_none().h_full())
            })
            .child(request)
            .when(has_drawer, |content| {
                let drawer = self.render_sidebar(cx).w(SIDEBAR_WIDTH).absolute().top_0().bottom_0().left_0();
                content.child(deferred(drawer.occlude()))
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
            .child(self.render_toolbar(layout, cx))
            .child(content)
    }
}

impl Workbench {
    fn with_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &Send, window, cx| this.send(window, cx)))
            .on_action(cx.listener(|this, _: &CancelSending, _, cx| this.cancel(cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &NewRequest, window, cx| this.start_new(window, cx)))
            .on_action(cx.listener(|this, _: &DeleteRequest, window, cx| this.delete(window, cx)))
            .on_action(cx.listener(|this, _: &SearchResponse, window, cx| this.search_response(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| this.toggle_theme(window, cx)))
            .on_action(cx.listener(|this, _: &FocusAddress, window, cx| {
                this.editor.url.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &PreviousRequest, window, cx| {
                this.select_neighbour(Direction::Previous, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextRequest, window, cx| {
                this.select_neighbour(Direction::Next, window, cx);
            }))
    }
}
