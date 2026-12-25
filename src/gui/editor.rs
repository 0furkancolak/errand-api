//! The text fields of the cell that is being edited.

use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Window};
use gpui_component::IndexPath;
use gpui_component::input::{EditorState, InputEvent, InputState};
use gpui_component::select::{SelectEvent, SelectState};

use super::draft::{AuthDraft, AuthKind, Draft};
use super::query;
use super::rows::{RowKind, RowList, RowsEdited};
use super::workbench::Workbench;
use crate::request::Method;

pub const METHODS: [Method; 7] =
    [Method::Get, Method::Post, Method::Put, Method::Patch, Method::Delete, Method::Head, Method::Options];
const AUTH_KINDS: [(AuthKind, &str); 5] = [
    (AuthKind::None, "No login"),
    (AuthKind::Bearer, "Bearer token"),
    (AuthKind::Basic, "User and password"),
    (AuthKind::Header, "Key in a header"),
    (AuthKind::Query, "Key in the address"),
];

pub const JSON: &str = "json";
pub const PLAIN: &str = "text";

pub type Choices = SelectState<Vec<SharedString>>;

/// The parts of a request that open below its address, one at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Section {
    Parameters,
    Headers,
    Login,
    Body,
    Form,
    GraphQl,
    Captures,
    Expectations,
}

pub struct CellEditor {
    pub name: Entity<InputState>,
    pub method: Entity<Choices>,
    pub url: Entity<InputState>,
    pub parameters: Entity<RowList>,
    pub headers: Entity<RowList>,
    pub body: Entity<EditorState>,
    pub form: Entity<RowList>,
    pub auth_kind: Entity<Choices>,
    pub auth_name: Entity<InputState>,
    pub auth_secret: Entity<InputState>,
    pub query: Entity<EditorState>,
    pub query_variables: Entity<EditorState>,
    pub captures: Entity<RowList>,
    pub expectations: Entity<RowList>,
    pub section: Option<Section>,
}

impl CellEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        let methods = METHODS.iter().map(|method| method.to_string().into()).collect();
        let auth_kinds = AUTH_KINDS.iter().map(|(_, label)| SharedString::from(*label)).collect();
        Self {
            name: new_input("folder/name", window, cx),
            method: new_choices(methods, window, cx),
            url: new_input("https://… or {{base_url}}/…", window, cx),
            parameters: new_rows(RowKind::Parameter, window, cx),
            headers: new_rows(RowKind::Header, window, cx),
            body: cx.new(|cx| new_editor(JSON, window, cx).placeholder("{\"name\": \"{{name|json}}\"}")),
            form: new_rows(RowKind::FormField, window, cx),
            auth_kind: new_choices(auth_kinds, window, cx),
            auth_name: new_input("Name", window, cx),
            auth_secret: new_input("{{token}}", window, cx),
            query: cx.new(|cx| new_editor(PLAIN, window, cx).placeholder("query { user { name } }")),
            query_variables: cx.new(|cx| new_editor(JSON, window, cx).placeholder("{\"id\": 1}")),
            captures: new_rows(RowKind::Capture, window, cx),
            expectations: new_rows(RowKind::Expectation, window, cx),
            section: None,
        }
    }

    /// Tells the workbench about every change, and keeps the address and its parameters the same.
    pub fn watch(&self, window: &mut Window, cx: &mut Context<Workbench>) -> Vec<Subscription> {
        let mut subscriptions = vec![
            cx.subscribe_in(&self.url, window, |workbench, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => workbench.send_active(window, cx),
                InputEvent::Change => {
                    workbench.editor.read_parameters(window, cx);
                    workbench.read_editor(cx);
                }
                _ => {}
            }),
            cx.subscribe_in(&self.parameters, window, |workbench, _, _: &RowsEdited, window, cx| {
                workbench.editor.write_parameters(window, cx);
                workbench.read_editor(cx);
            }),
            cx.subscribe_in(&self.auth_secret, window, |workbench, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    workbench.editor.hide_typed_secret(window, cx);
                    workbench.read_editor(cx);
                }
            }),
        ];
        for input in [&self.name, &self.auth_name] {
            subscriptions.push(cx.observe(input, |workbench, _, cx| workbench.read_editor(cx)));
        }
        for editor in [&self.body, &self.query, &self.query_variables] {
            subscriptions.push(cx.observe(editor, |workbench, _, cx| workbench.read_editor(cx)));
        }
        for choices in [&self.method, &self.auth_kind] {
            let on_choice =
                |workbench: &mut Workbench, _, _: &SelectEvent<Vec<SharedString>>, cx: &mut Context<_>| {
                    workbench.read_editor(cx);
                };
            subscriptions.push(cx.subscribe(choices, on_choice));
        }
        for rows in [&self.headers, &self.form, &self.captures, &self.expectations] {
            subscriptions
                .push(cx.subscribe(rows, |workbench, _, _: &RowsEdited, cx| workbench.read_editor(cx)));
        }
        subscriptions
    }

    pub fn draft(&self, cx: &App) -> Draft {
        let text = |input: &Entity<InputState>| input.read(cx).unmask_value().to_string();
        Draft {
            method: METHODS.get(chosen(&self.method, cx)).copied().unwrap_or_default(),
            url: self.url.read(cx).value().to_string(),
            headers: self.headers.read(cx).rows(cx),
            body: self.body.read(cx).value().to_string(),
            form: self.form.read(cx).rows(cx),
            auth: AuthDraft {
                kind: self.auth_kind(cx),
                name: text(&self.auth_name),
                secret: text(&self.auth_secret),
            },
            query: self.query.read(cx).value().to_string(),
            query_variables: self.query_variables.read(cx).value().to_string(),
            captures: self.captures.read(cx).rows(cx),
            expectations: self.expectations.read(cx).rows(cx),
            // Only moving the cell changes its position.
            order: None,
        }
    }

    pub fn auth_kind(&self, cx: &App) -> AuthKind {
        AUTH_KINDS.get(chosen(&self.auth_kind, cx)).map_or(AuthKind::None, |(kind, _)| *kind)
    }

    pub fn show(&mut self, name: &str, draft: &Draft, window: &mut Window, cx: &mut Context<Workbench>) {
        let method = METHODS.iter().position(|method| *method == draft.method);
        let auth_kind = AUTH_KINDS.iter().position(|(kind, _)| *kind == draft.auth.kind);
        choose(&self.method, method, window, cx);
        choose(&self.auth_kind, auth_kind, window, cx);
        for (input, text) in [
            (&self.name, name),
            (&self.url, &draft.url),
            (&self.auth_name, &draft.auth.name),
            (&self.auth_secret, &draft.auth.secret),
        ] {
            input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        }
        for (editor, text) in [
            (&self.body, &draft.body),
            (&self.query, &draft.query),
            (&self.query_variables, &draft.query_variables),
        ] {
            editor.update(cx, |editor, cx| editor.set_value(text.clone(), window, cx));
        }
        for (list, rows) in [
            (&self.parameters, &query::parameters(&draft.url)),
            (&self.headers, &draft.headers),
            (&self.form, &draft.form),
            (&self.captures, &draft.captures),
            (&self.expectations, &draft.expectations),
        ] {
            list.update(cx, |list, cx| list.set(rows, window, cx));
        }
        self.hide_typed_secret(window, cx);
    }

    fn read_parameters(&self, window: &mut Window, cx: &mut Context<Workbench>) {
        let rows = query::parameters(&self.url.read(cx).value());
        self.parameters.update(cx, |list, cx| list.set(&rows, window, cx));
    }

    fn write_parameters(&self, window: &mut Window, cx: &mut Context<Workbench>) {
        let rows = self.parameters.read(cx).rows(cx);
        let url = query::with_parameters(&self.url.read(cx).value(), &rows);
        self.url.update(cx, |input, cx| input.set_value(url, window, cx));
    }

    /// The name of a variable may be seen, a secret that is typed here by mistake may not.
    fn hide_typed_secret(&self, window: &mut Window, cx: &mut Context<Workbench>) {
        self.auth_secret.update(cx, |input, cx| {
            let text = input.unmask_value();
            let is_secret = !text.is_empty() && !text.starts_with('{') && !text.contains("{{");
            input.set_masked(is_secret, window, cx);
        });
    }
}

pub fn new_editor(language: &'static str, window: &mut Window, cx: &mut Context<EditorState>) -> EditorState {
    EditorState::new(window, cx).language(language).folding(false)
}

pub fn new_input(hint: &'static str, window: &mut Window, cx: &mut Context<Workbench>) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(hint))
}

fn new_rows(kind: RowKind, window: &mut Window, cx: &mut Context<Workbench>) -> Entity<RowList> {
    cx.new(|cx| RowList::new(kind, window, cx))
}

fn new_choices(
    labels: Vec<SharedString>,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) -> Entity<Choices> {
    cx.new(|cx| SelectState::new(labels, Some(IndexPath::new(0)), window, cx))
}

fn chosen(choices: &Entity<Choices>, cx: &App) -> usize {
    choices.read(cx).selected_index(cx).map_or(0, |index| index.row)
}

fn choose(choices: &Entity<Choices>, row: Option<usize>, window: &mut Window, cx: &mut Context<Workbench>) {
    choices.update(cx, |select, cx| select.set_selected_index(row.map(IndexPath::new), window, cx));
}
