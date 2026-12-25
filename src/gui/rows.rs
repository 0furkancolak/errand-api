//! An editable list of names and values, used for headers and for form fields.

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_kit_assets::IconName;

use super::draft::Row;
use super::file_dialog::choose_file;
use super::theme::{BODY_SIZE, CONTROL_HEIGHT};
use crate::mask::is_sensitive;

#[derive(Clone, Copy, PartialEq)]
pub enum RowKind {
    Parameter,
    Header,
    FormField,
    Capture,
    /// Only a value: the whole expectation.
    Expectation,
}

/// The user changed a row. Rows set by the program do not count.
pub struct RowsEdited;

impl EventEmitter<RowsEdited> for RowList {}

pub struct RowList {
    kind: RowKind,
    rows: Vec<RowInputs>,
}

struct RowInputs {
    name: Entity<InputState>,
    value: Entity<InputState>,
    _changes: [Subscription; 2],
}

impl RowKind {
    fn placeholders(self) -> (&'static str, &'static str) {
        match self {
            Self::Parameter => ("Parameter", "Value or {{variable}}"),
            Self::Header => ("Header", "Value or {{variable}}"),
            Self::FormField => ("Field", "Text, or @path of a file"),
            Self::Capture => ("Variable", "json $.id, header X-Id, status, time or body"),
            Self::Expectation => ("Expectation", "status 2xx, time < 500, json $.id exists, header X-A == 1"),
        }
    }

    fn add_label(self) -> &'static str {
        match self {
            Self::Parameter => "Add parameter",
            Self::Header => "Add header",
            Self::FormField => "Add field",
            Self::Capture => "Add variable",
            Self::Expectation => "Add expectation",
        }
    }

    /// The value of a rule only says where to look, so there is nothing to hide.
    fn hides_value_of(self, name: &str) -> bool {
        !matches!(self, Self::Capture | Self::Expectation) && is_sensitive(name)
    }
}

impl RowList {
    pub fn new(kind: RowKind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut list = Self { kind, rows: Vec::new() };
        list.set(&[], window, cx);
        list
    }

    /// One blank row is always there to type into.
    pub fn set(&mut self, rows: &[Row], window: &mut Window, cx: &mut Context<Self>) {
        self.rows = rows.iter().map(|row| self.new_row(row, window, cx)).collect();
        if self.rows.is_empty() {
            self.add(window, cx);
        }
        cx.notify();
    }

    pub fn rows(&self, cx: &gpui::App) -> Vec<Row> {
        let text = |input: &Entity<InputState>| input.read(cx).unmask_value().to_string();
        self.rows.iter().map(|row| Row { name: text(&row.name), value: text(&row.value) }).collect()
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.new_row(&Row::default(), window, cx);
        self.rows.push(row);
        cx.notify();
    }

    fn remove(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.rows.remove(index);
        if self.rows.is_empty() {
            self.add(window, cx);
        }
        cx.emit(RowsEdited);
        cx.notify();
    }

    fn new_row(&self, row: &Row, window: &mut Window, cx: &mut Context<Self>) -> RowInputs {
        let (name_hint, value_hint) = self.kind.placeholders();
        let new_input = |text: &str, hint: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let text = text.to_owned();
            cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(text))
        };
        let name = new_input(&row.name, name_hint, window, cx);
        let value = new_input(&row.value, value_hint, window, cx);
        value.update(cx, |value, cx| value.set_masked(self.kind.hides_value_of(&row.name), window, cx));

        let (masked_value, kind) = (value.clone(), self.kind);
        let name_changes = cx.subscribe_in(&name, window, move |_, name, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                let is_secret = kind.hides_value_of(&name.read(cx).value());
                masked_value.update(cx, |value, cx| value.set_masked(is_secret, window, cx));
                cx.emit(RowsEdited);
                cx.notify();
            }
        });
        let value_changes = cx.subscribe(&value, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(RowsEdited);
                cx.notify();
            }
        });
        RowInputs { name, value, _changes: [name_changes, value_changes] }
    }

    fn choose_file(&self, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |_, cx| {
            let Some(path) = choose_file(cx).await else { return };
            let text = format!("@{}", path.display());
            // The window may have been closed in the meantime.
            let _ = value.update_in(cx, |value, window, cx| value.set_value(text, window, cx));
        })
        .detach();
    }

    fn render_row(&self, index: usize, row: &RowInputs, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_secret = self.kind.hides_value_of(&row.name.read(cx).value());
        let (name_hint, _) = self.kind.placeholders();
        let name = Input::new(&row.name)
            .h(CONTROL_HEIGHT)
            .text_size(BODY_SIZE)
            .aria_label(format!("{name_hint} name"));
        let mut value = Input::new(&row.value)
            .h(CONTROL_HEIGHT)
            .text_size(BODY_SIZE)
            .aria_label(format!("{name_hint} value"));
        if is_secret {
            value = value.mask_toggle();
        }
        let mut line = div().flex().gap(px(8.)).items_center();
        if self.kind != RowKind::Expectation {
            line = line.child(div().w(px(170.)).flex_shrink(1.).min_w(px(80.)).child(name));
        }
        line = line.child(div().flex_1().min_w(px(80.)).child(value));
        if self.kind == RowKind::FormField {
            let value = row.value.clone();
            line = line.child(
                Button::new(("choose-file", index)).ghost().h(CONTROL_HEIGHT).label("Choose file…").on_click(
                    cx.listener(move |list, _, window, cx| list.choose_file(value.clone(), window, cx)),
                ),
            );
        }
        line.child(
            Button::new(("remove-row", index))
                .ghost()
                .size(CONTROL_HEIGHT)
                .icon(IconName::Close)
                .accessibility_label("Remove")
                .tooltip("Remove")
                .on_click(cx.listener(move |list, _, window, cx| list.remove(index, window, cx))),
        )
    }
}

impl Render for RowList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> =
            self.rows.iter().enumerate().map(|(index, row)| self.render_row(index, row, cx)).collect();
        let add = Button::new("add-row")
            .ghost()
            .h(CONTROL_HEIGHT)
            .px(px(8.))
            .icon(IconName::Plus)
            .label(self.kind.add_label())
            .text_size(BODY_SIZE)
            .on_click(cx.listener(|list, _, window, cx| list.add(window, cx)));
        div().flex().flex_col().gap(px(8.)).children(rows).child(div().flex().child(add))
    }
}
