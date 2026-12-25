//! The lines of a JSON answer, which fold and lead to variables and expectations.

use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme, Icon, Sizable};
use gpui_kit_assets::IconName;

use crate::gui::answer_view::AnswerView;
use crate::gui::json_tree::{Kind, Line};
use crate::gui::notebook::CellId;
use crate::gui::theme::SECONDARY;
use crate::gui::workbench::Workbench;

const LINE_HEIGHT: Pixels = px(24.);
const INDENT: f32 = 16.;
const MAX_VISIBLE_LINES: usize = 14;
/// The other cells stay short, so that a whole chapter can be followed.
const MAX_QUIET_LINES: usize = 6;

impl Workbench {
    pub(super) fn render_tree(&self, id: CellId, view: &AnswerView, cx: &mut Context<Self>) -> AnyElement {
        if view.lines.is_empty() {
            return div()
                .p_3()
                .text_color(cx.theme().muted_foreground)
                .child("Nothing in this answer matches the search.")
                .into_any_element();
        }
        let count = view.lines.len();
        let limit = if self.active == Some(id) { MAX_VISIBLE_LINES } else { MAX_QUIET_LINES };
        let height = LINE_HEIGHT * count.min(limit) as f32;
        let render = cx.processor(move |this, range: Range<usize>, _, cx| {
            range.filter_map(|position| this.render_line(id, position, cx)).collect::<Vec<_>>()
        });
        div()
            .relative()
            .h(height)
            // Otherwise the page would move together with a long answer.
            .when(count > limit, |tree| tree.occlude())
            .child(uniform_list("tree", count, render).track_scroll(&view.scroll).size_full())
            .when(count > limit, |tree| {
                tree.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .bottom_0()
                        .w(px(12.))
                        .child(Scrollbar::vertical(&view.scroll)),
                )
            })
            .into_any_element()
    }

    fn render_line(&self, id: CellId, position: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (answer, view) = self.answer_of(id)?;
        let index = *view.lines.get(position)?;
        let line = answer.tree.line(index)?;
        let theme = cx.theme();
        let arrow = if answer.tree.is_folded(index) { IconName::ChevronRight } else { IconName::ChevronDown };
        let is_container = line.is_container();
        let label = line.label.clone().unwrap_or_else(|| "answer".to_owned());
        let row = div()
            .id(("line", index))
            .group("line")
            .w_full()
            .h(LINE_HEIGHT)
            .pl(px(8. + INDENT * line.depth as f32))
            .pr_4()
            .flex()
            .gap_1()
            .items_center()
            .rounded(px(4.))
            .font_family(theme.mono_font_family.clone())
            .text_size(theme.mono_font_size)
            .hover(|row| row.bg(theme.muted))
            .child(div().flex_none().w(px(16.)).when(is_container, |space| {
                space.child(Icon::new(arrow).xsmall().text_color(theme.muted_foreground))
            }))
            .child(div().flex_none().text_color(theme.primary).child(SharedString::from(label)))
            .child(
                div()
                    .min_w_0()
                    .px_2()
                    .truncate()
                    .text_color(self.kind_color(line.kind, cx))
                    .child(SharedString::from(line.preview.clone())),
            )
            .child(self.render_line_actions(id, line, cx))
            .when(is_container, |row| {
                row.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_line(id, index, cx)))
            });
        Some(row.into_any_element())
    }

    fn kind_color(&self, kind: Kind, cx: &Context<Self>) -> Hsla {
        let theme = cx.theme();
        match kind {
            Kind::Object | Kind::Array => theme.muted_foreground,
            Kind::Text => theme.success,
            Kind::Number => theme.info,
            Kind::Word => theme.warning,
        }
    }

    /// Seen only under the pointer, because they would be noise on every line.
    fn render_line_actions(
        &self,
        id: CellId,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let [captured, expected, copied] = [line.path.clone(), line.path.clone(), line.path.clone()];
        div()
            .flex_none()
            .flex()
            .invisible()
            .group_hover("line", |actions| actions.visible())
            .text_size(SECONDARY)
            .child(
                Button::new("keep")
                    .ghost()
                    .xsmall()
                    .icon(IconName::BookmarkPlus)
                    .accessibility_label("Use as a variable")
                    .tooltip("Use as a variable in the next cells")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.capture_value(id, &captured, window, cx);
                    })),
            )
            .child(
                Button::new("expect")
                    .ghost()
                    .xsmall()
                    .icon(IconName::ListChecks)
                    .accessibility_label("Expect this value")
                    .tooltip("Expect this value from now on")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.expect_value(id, &expected, window, cx);
                    })),
            )
            .child(
                Button::new("path")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Copy)
                    .accessibility_label("Copy the path")
                    .tooltip("Copy the path")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.copy_path(&copied, window, cx);
                    })),
            )
    }
}
