//! How the window looks. What its controls do is in `workbench`.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Editor, Input, Textarea};
use gpui_component::select::Select;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{
    ActiveTheme, Disableable, IconName, Sizable, h_resizable, resizable_panel, v_resizable,
};

use super::exchange::{Outcome, State};
use super::keys::{self, CONTEXT, LIST_CONTEXT};
use super::workbench::{Direction, EditorTab, Message, MessageKind, ResponseTab, Workbench};
use super::{
    CancelSending, DeleteRequest, FocusAddress, NewRequest, NextRequest, PreviousRequest, Save,
    SearchResponse, Send, ToggleTheme,
};

const ROW_HEIGHT: f32 = 46.;
const EDITOR_TABS: [(EditorTab, &str); 3] =
    [(EditorTab::Headers, "Headers"), (EditorTab::Body, "Body"), (EditorTab::Form, "Form")];
const RESPONSE_TABS: [(ResponseTab, &str); 2] =
    [(ResponseTab::Body, "Body"), (ResponseTab::Headers, "Headers")];

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let request_and_response = v_resizable("request-response")
            .child(
                resizable_panel()
                    .size(px(310.))
                    .size_range(px(250.)..px(900.))
                    .child(self.render_request(cx)),
            )
            .child(resizable_panel().size_range(px(100.)..px(4000.)).child(self.render_response(cx)));
        let panels = h_resizable("list-request")
            .child(
                resizable_panel().size(px(230.)).size_range(px(130.)..px(420.)).child(self.render_list(cx)),
            )
            .child(resizable_panel().size_range(px(340.)..px(4000.)).child(request_and_response));
        self.with_actions(div(), cx)
            .key_context(CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(div().flex_1().min_h_0().child(panels))
            .child(self.render_message_bar(cx))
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

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .p_2()
            .child(
                Button::new("new")
                    .small()
                    .label("New")
                    .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
            )
            .child(
                Button::new("import")
                    .small()
                    .label("Import curl")
                    .tooltip("Read a curl command from the clipboard")
                    .on_click(cx.listener(|this, _, window, cx| this.import_from_clipboard(window, cx))),
            );
        let rows = uniform_list(
            "requests",
            self.entries.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|index| this.render_entry(index, cx)).collect::<Vec<_>>()
            }),
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().sidebar)
            .child(buttons)
            .when(self.entries.is_empty(), |list| {
                list.child(div().px_3().text_color(cx.theme().muted_foreground).child("No saved requests"))
            })
            .child(
                div()
                    .id("request-list")
                    .key_context(LIST_CONTEXT)
                    .track_focus(&self.list_focus)
                    .tab_index(0)
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .focus_visible(|style| style.border_color(cx.theme().ring))
                    .child(rows.size_full()),
            )
    }

    fn render_entry(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let entry = &self.entries[index];
        let is_selected = self.selected.as_ref().is_some_and(|selected| selected.name == entry.name);
        let name = entry.name.clone();
        let title = div()
            .flex()
            .gap_2()
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(name.to_string())))
            .child(div().text_xs().text_color(theme.muted_foreground).child(entry.method.clone()));
        let address =
            div().text_xs().truncate().text_color(theme.muted_foreground).child(entry.masked_url.clone());
        div()
            .id(index)
            .w_full()
            .h(px(ROW_HEIGHT))
            .px_3()
            .py_1()
            .cursor_pointer()
            .when(is_selected, |row| row.bg(theme.list_active))
            .when(!is_selected, |row| row.hover(|style| style.bg(theme.list_hover)))
            .child(title)
            .child(address)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.list_focus.focus(window, cx);
                this.select(name.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn render_request(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .child(self.render_name_line(cx))
            .child(self.render_address_line(cx))
            .child(self.render_send_options(cx))
            .child(self.render_editor(cx))
    }

    fn render_name_line(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let has_changes = self.has_changes(cx);
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .child(Input::new(&self.editor.name).small().aria_label("Name")),
            )
            .child(
                Button::new("save")
                    .small()
                    .label(if has_changes { "Save •" } else { "Save" })
                    .tooltip("Save this request")
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
            .child(
                Button::new("copy-curl")
                    .small()
                    .label("Copy as curl")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_as_curl(cx))),
            )
            .child(
                Button::new("delete")
                    .small()
                    .label("Delete")
                    .disabled(self.selected.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
            )
            .child(
                Button::new("theme")
                    .small()
                    .ghost()
                    .icon(if cx.theme().is_dark() { IconName::Sun } else { IconName::Moon })
                    .accessibility_label("Switch between light and dark")
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
    }

    fn render_address_line(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let send = if self.exchange.is_running() {
            Button::new("cancel")
                .danger()
                .label("Cancel")
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            Button::new("send")
                .primary()
                .label("Send")
                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
        };
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(div().w(px(110.)).child(Select::new(&self.editor.method).accessibility_label("Method")))
            .child(div().flex_1().min_w(px(100.)).child(Input::new(&self.editor.url).aria_label("Address")))
            .child(send)
    }

    fn render_send_options(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().text_color(cx.theme().muted_foreground).child("Variables"))
            .child(div().w(px(150.)).child(Select::new(&self.env).small().accessibility_label("Variables")))
            .child(
                Button::new("choose-env")
                    .small()
                    .label("Other file…")
                    .on_click(cx.listener(|this, _, window, cx| this.choose_env_file(window, cx))),
            )
            .child(Checkbox::new("follow").label("Follow redirects").checked(self.options.follow).on_change(
                cx.listener(|this, checked, _, cx| {
                    this.options.follow = *checked;
                    cx.notify();
                }),
            ))
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = EDITOR_TABS.iter().position(|(tab, _)| *tab == self.editor.tab).unwrap_or(0);
        let tabs = TabBar::new("editor-tabs")
            .underline()
            .small()
            .selected_index(selected)
            .children(EDITOR_TABS.map(|(_, label)| Tab::new().label(label)))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.editor.tab = EDITOR_TABS[*index].0;
                cx.notify();
            }));
        let content = match self.editor.tab {
            EditorTab::Headers => scrolling("headers", self.editor.headers.clone()),
            EditorTab::Form => scrolling("form", self.editor.form.clone()),
            EditorTab::Body => Textarea::new(&self.editor.body)
                .h(gpui::relative(1.))
                .font_family(cx.theme().mono_font_family.clone())
                .aria_label("Request body")
                .into_any_element(),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
    }

    fn render_response(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let content = match self.exchange.state() {
            State::Idle => {
                self.render_hint("Send the request to see the response", cx.theme().muted_foreground)
            }
            State::Running(_) => self.render_hint("Waiting for the server…", cx.theme().muted_foreground),
            State::Cancelled => self.render_hint("Cancelled", cx.theme().muted_foreground),
            State::Failed(error) => self.render_hint(error, cx.theme().danger),
            State::Answered(_) => Editor::new(self.response.visible())
                .readonly(true)
                .h(gpui::relative(1.))
                .aria_label("Response")
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .children(self.render_status(cx))
            .child(div().flex_1().min_h_0().child(content))
    }

    fn render_hint(&self, text: &str, color: Hsla) -> AnyElement {
        div().id("hint").p_2().text_color(color).child(SharedString::from(text.to_owned())).into_any_element()
    }

    fn render_status(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let answer = self.exchange.answer()?;
        let color = match answer.outcome {
            Outcome::Success => cx.theme().success,
            Outcome::Redirect => cx.theme().warning,
            Outcome::Error => cx.theme().danger,
        };
        let status = div().font_weight(FontWeight::SEMIBOLD).text_color(color).child(answer.status.clone());
        let selected = RESPONSE_TABS.iter().position(|(tab, _)| *tab == self.response.tab).unwrap_or(0);
        let tabs = TabBar::new("response-tabs")
            .underline()
            .small()
            .selected_index(selected)
            .children(RESPONSE_TABS.map(|(_, label)| Tab::new().label(label)))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.response.tab = RESPONSE_TABS[*index].0;
                cx.notify();
            }));
        let line = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(tabs)
            .child(div().flex_1().min_w(px(150.)).child(status))
            .child(
                Button::new("search")
                    .small()
                    .label("Search")
                    .on_click(cx.listener(|this, _, window, cx| this.search_response(window, cx))),
            )
            .child(
                Button::new("copy")
                    .small()
                    .label("Copy")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_response(cx))),
            );
        let notes = answer.notes.iter().map(|note| {
            div().text_xs().text_color(cx.theme().muted_foreground).child(SharedString::from(note.clone()))
        });
        Some(div().flex().flex_col().gap_1().child(line).children(notes))
    }

    /// Always there, so that a message does not move the panels above it.
    fn render_message_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (text, color) = match &self.message {
            None => (keys::HINT.into(), theme.muted_foreground),
            Some(Message { text, kind: MessageKind::Info }) => (text.clone(), theme.foreground),
            Some(Message { text, kind: MessageKind::Error }) => (text.clone(), theme.danger),
        };
        let bar = div()
            .flex()
            .gap_2()
            .px_3()
            .min_h(px(32.))
            .items_center()
            .border_t_1()
            .border_color(theme.border)
            .child(div().flex_1().min_w_0().text_color(color).child(text));
        bar.when(self.message.is_some(), |bar| {
            bar.child(
                Button::new("dismiss")
                    .small()
                    .ghost()
                    .icon(IconName::Close)
                    .accessibility_label("Dismiss")
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_message(cx))),
            )
        })
    }
}

fn scrolling(id: &'static str, content: impl IntoElement) -> AnyElement {
    div().id(id).size_full().overflow_y_scroll().child(content).into_any_element()
}
