//! The command line on top and the chapters below it, like the index tabs of a notebook.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::menu::DropdownMenu;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::parts::{menu_item, method_name, template_line};
use crate::env_file::Variables;
use crate::gui::command_line::{self, Input as Recognized};
use crate::gui::theme::{BODY, COMMAND, SECONDARY};
use crate::gui::workbench::Workbench;
use crate::gui::{CancelSending, NewCell, RunChapter, ToggleMargin, keys};

const EVERYTHING: &str = "All cells";

impl Workbench {
    pub(super) fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (surface, border) = (theme.title_bar, theme.border);
        div()
            .flex_none()
            .bg(surface)
            .child(
                div().px_4().pt_3().flex().gap_2().items_start().child(self.render_command_line(cx)).child(
                    div()
                        .h(px(48.))
                        .flex()
                        .items_center()
                        .child(self.render_file_menu(cx))
                        .child(self.render_theme_button(cx))
                        .child(self.render_margin_button(window, cx)),
                ),
            )
            .child(
                div()
                    .px_4()
                    .pt_2()
                    .flex()
                    .gap_4()
                    .items_end()
                    .border_b_1()
                    .border_color(border)
                    .child(self.render_chapters(cx))
                    .child(self.render_run_controls(cx)),
            )
    }

    fn render_command_line(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let icon = Icon::new(IconName::ChevronRight).text_color(theme.info);
        let field = Input::new(&self.command.input)
            .prefix(icon)
            .cleanable(true)
            .appearance(false)
            .h(px(46.))
            .line_height(px(26.))
            .text_size(COMMAND)
            .aria_label("Command or address");
        let line = self.command.input.read(cx).value().to_string();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .key_context(keys::COMMAND_CONTEXT)
            .child(
                div()
                    .rounded(theme.radius_lg)
                    .border_2()
                    .border_color(theme.primary)
                    .bg(theme.popover)
                    .child(field),
            )
            .when(!line.trim().is_empty(), |bar| {
                bar.child(deferred(self.render_suggestions(&line, cx)).with_priority(1))
            })
    }

    fn render_suggestions(&self, line: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let preview = self.render_preview(line, cx);
        let theme = cx.theme();
        let hint = |text: &'static str| div().px_3().py_2().text_color(theme.muted_foreground).child(text);
        let list = div()
            .occlude()
            .absolute()
            .top(px(54.))
            .left_0()
            .right_0()
            .p_1()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .shadow_lg();
        match command_line::recognize(line) {
            Recognized::Curl => list.child(hint("Enter turns this curl command into a cell and sends it")),
            Recognized::Request => list
                .child(preview)
                .child(hint("Enter sends this as a new cell. Text after the address is the body.")),
            Recognized::Search if self.command.matches.is_empty() => list
                .child(hint("No saved request matches. Start with GET, POST or an address for a new one.")),
            Recognized::Search => {
                list.children((0..self.command.matches.len()).map(|index| self.render_match(index, cx)))
            }
        }
    }

    /// The typed request with its variables as they would be filled in.
    fn render_preview(&self, line: &str, cx: &mut Context<Self>) -> AnyElement {
        let Ok(read) = command_line::read_request(line) else { return div().into_any_element() };
        let (method, url) = (read.value.method, read.value.url);
        let none = Variables::default();
        let pieces = self.values(self.current_variables(&none), &[]).split(&url);
        div()
            .px_3()
            .py_2()
            .flex()
            .gap_2()
            .items_center()
            .font_family(cx.theme().mono_font_family.clone())
            .child(method_name(method, cx))
            .child(template_line(&pieces, cx))
            .into_any_element()
    }

    fn render_match(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let entry = &self.command.matches[index];
        let theme = cx.theme();
        let is_chosen = index == self.command.chosen;
        div()
            .id(("match", index))
            .px_3()
            .h(px(36.))
            .flex()
            .gap_3()
            .items_center()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(is_chosen, |row| row.bg(theme.list_active))
            .hover(|row| row.bg(theme.list_active))
            .child(div().w(px(64.)).text_size(SECONDARY).child(method_name(entry.method, cx)))
            .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(entry.name.to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.muted_foreground)
                    .child(entry.masked_url.clone()),
            )
            .when(is_chosen, |row| {
                row.child(div().text_size(SECONDARY).text_color(theme.muted_foreground).child("Enter"))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.open_match(index, window, cx)))
    }

    fn render_chapters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let all = self.render_chapter(0, None, cx);
        let chapters = self.notebook.chapters().into_iter().enumerate();
        let folders: Vec<_> =
            chapters.map(|(index, chapter)| self.render_chapter(index + 1, Some(chapter), cx)).collect();
        div()
            .id("chapters")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .flex()
            .gap_1()
            .items_end()
            .child(all)
            .children(folders)
    }

    /// The tab of the open chapter has the color of the page, so that it looks joined to it.
    fn render_chapter(&self, index: usize, chapter: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let is_open = self.notebook.chapter() == chapter.as_deref();
        let label: SharedString = chapter.clone().unwrap_or_else(|| EVERYTHING.to_owned()).into();
        let tab = div()
            .id(("chapter", index))
            .flex_none()
            .px_3()
            .h(px(32.))
            .flex()
            .items_center()
            .rounded_t(theme.radius)
            .cursor_pointer()
            .text_size(BODY)
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| this.open_chapter(chapter.clone(), window, cx)));
        if is_open {
            tab.bg(theme.background)
                .border_t_2()
                .border_color(theme.info)
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element()
        } else {
            let foreground = theme.foreground;
            tab.text_color(theme.muted_foreground).hover(|tab| tab.text_color(foreground)).into_any_element()
        }
    }

    fn render_run_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let run = if self.notebook.is_running() {
            Button::new("cancel")
                .danger()
                .icon(IconName::Close)
                .label("Stop")
                .tooltip_with_action("Stop waiting", &CancelSending, Some(keys::CONTEXT))
                .on_click(cx.listener(|this, _, _, cx| this.cancel_all(cx)))
        } else {
            let label = if self.notebook.chapter().is_some() { "Run chapter" } else { "Run all" };
            Button::new("run-chapter")
                .primary()
                .icon(IconName::Play)
                .label(label)
                .tooltip_with_action("Send these cells from top to bottom", &RunChapter, Some(keys::CONTEXT))
                .on_click(cx.listener(|this, _, window, cx| this.run_chapter(window, cx)))
        };
        div()
            .flex_none()
            .pb_2()
            .flex()
            .gap_2()
            .items_center()
            .child(self.render_environment_menu(cx))
            .child(
                Button::new("new")
                    .outline()
                    .small()
                    .icon(IconName::Plus)
                    .label("Cell")
                    .tooltip_with_action("Add an empty cell", &NewCell, Some(keys::CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
            )
            .child(run.small())
    }

    fn render_environment_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let names: Vec<_> =
            self.environments.all().iter().map(|environment| environment.name.clone()).collect();
        let current = self.environments.current().map_or("no variables", |environment| &environment.name);
        let workbench = cx.weak_entity();
        Button::new("environment")
            .ghost()
            .small()
            .icon(IconName::Variable)
            .label(SharedString::from(current.to_owned()))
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

    fn render_file_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workbench = cx.weak_entity();
        Button::new("file")
            .ghost()
            .icon(IconName::FileInput)
            .accessibility_label("Import")
            .tooltip("Import requests")
            .dropdown_menu(move |menu, _, cx| {
                let items = workbench.update(cx, |_, cx| {
                    [
                        menu_item("Paste a curl command", IconName::ClipboardPaste, cx, Self::import_curl),
                        menu_item(
                            "OpenAPI or Postman file…",
                            IconName::FileInput,
                            cx,
                            Self::import_collection,
                        ),
                        menu_item("Read the folder again", IconName::RefreshCw, cx, Self::ask_to_reload),
                    ]
                });
                items.into_iter().flatten().fold(menu, |menu, item| menu.item(item))
            })
    }

    fn render_theme_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Button::new("theme")
            .ghost()
            .icon(if cx.theme().is_dark() { IconName::Sun } else { IconName::Moon })
            .accessibility_label("Switch between light and dark")
            .tooltip("Switch between light and dark")
            .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx)))
    }

    fn render_margin_button(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_shown = self.shows_margin(window);
        Button::new("margin")
            .ghost()
            .icon(if is_shown { IconName::PanelRightClose } else { IconName::PanelRightOpen })
            .accessibility_label("Variables")
            .tooltip_with_action("Variables", &ToggleMargin, Some(keys::CONTEXT))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_margin(is_shown, cx)))
    }
}
