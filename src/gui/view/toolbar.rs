//! The bar on top: what is shown, the field that finds and sends requests, and the environment.

use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::Input;
use gpui_component::kbd::Kbd;
use gpui_component::menu::DropdownMenu;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::{
    add_entry, bar, icon_button, menu_item, template_line, text_button, title, window_handle,
};
use super::{METHOD_WIDTH, WindowWidth};
use crate::env_file::Variables;
use crate::gui::command_line::{self, Input as Recognized};
use crate::gui::theme::{CONTROL_HEIGHT, SMALL_SIZE};
use crate::gui::workbench::Workbench;
use crate::gui::{CancelSending, FocusCommand, RunAll, ToggleSidePanel, keys};

/// For the buttons that macOS draws into the transparent title bar.
const WINDOW_BUTTONS_WIDTH: gpui::Pixels = px(76.);
const COMMAND_WIDTH: gpui::Pixels = px(460.);
const MENU_WIDTH: gpui::Pixels = px(280.);
pub const EVERYTHING: &str = "All requests";

impl Workbench {
    pub(super) fn render_toolbar(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_window_buttons = cfg!(target_os = "macos") && !window.is_fullscreen();
        let shown = self.notebook.chapter().unwrap_or(EVERYTHING).to_owned();
        bar(cx)
            .when(has_window_buttons, |bar| bar.pl(WINDOW_BUTTONS_WIDTH))
            .child(
                icon_button("side-panel", IconName::PanelLeft, "Show or hide the side panel")
                    .tooltip_with_action("Show or hide the side panel", &ToggleSidePanel, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_side_panel(window, cx))),
            )
            .when(width == WindowWidth::Wide, |bar| bar.child(title(shown).px(px(4.)).max_w(px(200.))))
            .child(window_handle())
            .child(self.render_command_line(window, cx))
            .child(self.render_environment_menu(width, cx))
            .children((!self.visible.is_empty()).then(|| self.render_run_button(width, cx)))
            .child(self.render_menu_button())
    }

    fn render_command_line(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let line = self.command.input.read(cx).value().to_string();
        let shortcut = Kbd::binding_for_action(&FocusCommand, Some(keys::CONTEXT), window)
            .filter(|_| line.is_empty())
            .map(|shortcut| shortcut.appearance(false));
        let field = Input::new(&self.command.input)
            .h(CONTROL_HEIGHT)
            .prefix(Icon::new(IconName::Search).small().text_color(theme.muted_foreground))
            .when_some(shortcut, |field, shortcut| field.suffix(shortcut))
            .cleanable(true)
            .aria_label("Find a request or type a new one");
        div()
            .relative()
            .w(COMMAND_WIDTH)
            .min_w(px(120.))
            .flex_shrink(1.)
            .key_context(keys::COMMAND_CONTEXT)
            .child(field)
            .when(!line.trim().is_empty(), |bar| {
                bar.child(deferred(self.render_suggestions(&line, cx)).with_priority(1))
            })
    }

    fn render_suggestions(&self, line: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let preview = self.render_preview(line, cx);
        let theme = cx.theme();
        let hint =
            |text: &'static str| div().px(px(8.)).py(px(4.)).text_color(theme.muted_foreground).child(text);
        let list = div()
            .occlude()
            .absolute()
            .top(px(32.))
            .left_0()
            .right_0()
            .p(px(4.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .shadow_md();
        match command_line::recognize(line) {
            Recognized::Curl => {
                list.child(hint("Enter turns this curl command into a request and sends it."))
            }
            Recognized::Request => list
                .child(preview)
                .child(hint("Enter sends this as a new request. Text after the address is the body.")),
            Recognized::Search if self.command.matches.is_empty() => list
                .child(hint("No saved request matches. Start with GET, POST or an address for a new one.")),
            Recognized::Search => {
                list.children((0..self.command.matches.len()).map(|index| self.render_match(index, cx)))
            }
        }
    }

    /// The typed request with its variables marked.
    fn render_preview(&self, line: &str, cx: &mut Context<Self>) -> AnyElement {
        let Ok(read) = command_line::read_request(line) else { return div().into_any_element() };
        let (method, url) = (read.value.method, read.value.url);
        let none = Variables::default();
        let pieces = self.values(self.current_variables(&none), &[]).split(&url);
        div()
            .px(px(8.))
            .h(CONTROL_HEIGHT)
            .flex()
            .gap(px(8.))
            .items_center()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(SMALL_SIZE)
            .child(method.to_string())
            .child(template_line(&pieces, cx))
            .into_any_element()
    }

    fn render_match(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let entry = &self.command.matches[index];
        let theme = cx.theme();
        let is_chosen = index == self.command.chosen;
        let muted = theme.muted_foreground;
        div()
            .id(("match", index))
            .px(px(8.))
            .h(CONTROL_HEIGHT)
            .flex()
            .gap(px(8.))
            .items_center()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(is_chosen, |row| row.bg(theme.muted))
            .hover(|row| row.bg(theme.muted))
            .child(
                div()
                    .flex_none()
                    .w(METHOD_WIDTH)
                    .text_size(SMALL_SIZE)
                    .font_family(theme.mono_font_family.clone())
                    .text_color(muted)
                    .child(entry.method.to_string()),
            )
            .child(div().flex_none().child(entry.name.to_string()))
            .child(div().flex_1().min_w_0().truncate().text_color(muted).child(entry.masked_url.clone()))
            .when(is_chosen, |row| row.child(div().text_size(SMALL_SIZE).text_color(muted).child("Enter")))
            .on_click(cx.listener(move |this, _, window, cx| this.open_match(index, window, cx)))
    }

    /// Sends everything that the side panel lists, or stops it.
    fn render_run_button(&self, width: WindowWidth, cx: &mut Context<Self>) -> Button {
        if self.notebook.is_running() {
            return labeled("stop", IconName::Close, "Stop", width)
                .tooltip_with_action("Stop waiting", &CancelSending, Some(keys::CONTEXT))
                .on_click(cx.listener(|this, _, _, cx| this.cancel_all(cx)));
        }
        let label = if self.notebook.chapter().is_some() { "Run folder" } else { "Run all" };
        labeled("run", IconName::Play, label, width)
            .tooltip_with_action("Send the listed requests from top to bottom", &RunAll, Some(keys::CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.run_chapter(window, cx)))
    }

    fn render_environment_menu(
        &self,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let names: Vec<_> =
            self.environments.all().iter().map(|environment| environment.name.clone()).collect();
        let current = self.environments.current().map_or("none", |environment| &environment.name);
        let label = match width {
            WindowWidth::Wide => format!("Environment: {current}"),
            WindowWidth::Narrow => current.to_owned(),
        };
        let workbench = cx.weak_entity();
        text_button("environment", SharedString::from(label))
            .tooltip("The file with the values of the variables")
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, cx| {
                let items = workbench.update(cx, |workbench, cx| {
                    let environments = names.iter().enumerate().map(|(index, name)| {
                        let is_current = workbench.environments.is_current(index);
                        menu_item(name.clone(), IconName::Variable, cx, move |this, _, cx| {
                            this.switch_environment(index, cx);
                        })
                        .checked(is_current)
                    });
                    let other =
                        menu_item("Another file…", IconName::FolderOpen, cx, Self::choose_environment);
                    environments.chain([other]).collect::<Vec<_>>()
                });
                for item in items.unwrap_or_default() {
                    menu = menu.item(item);
                }
                menu
            })
    }

    /// Everything that is not needed often.
    fn render_menu_button(&self) -> impl IntoElement + use<> {
        let focus = self.focus.clone();
        icon_button("menu", IconName::Ellipsis, "More actions")
            .tooltip("More actions")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let menu = menu.min_w(MENU_WIDTH).action_context(focus.clone());
                let menu = keys::import_menu().into_iter().fold(menu, add_entry).separator();
                let menu = keys::view_menu().into_iter().fold(menu, add_entry).separator();
                keys::update_menu().into_iter().fold(menu, add_entry)
            })
    }
}

/// Narrow windows have room for the icon only.
fn labeled(id: &'static str, icon: IconName, label: &'static str, width: WindowWidth) -> Button {
    match width {
        WindowWidth::Wide => text_button(id, label).icon(icon),
        WindowWidth::Narrow => icon_button(id, icon, label),
    }
}
