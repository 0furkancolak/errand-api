use super::*;

fn row(name: &str, value: &str) -> Row {
    Row { name: name.to_owned(), value: value.to_owned() }
}

fn draft() -> Draft {
    Draft { url: "http://h.test/".to_owned(), ..Draft::default() }
}

#[test]
fn a_saved_request_survives_the_editor() {
    let header = Header::try_from("X-A: 1".to_owned()).unwrap();
    let plain = SavedRequest { headers: vec![header], ..draft().to_request().unwrap() };
    let with_body = SavedRequest { body: Some("a\nb".to_owned()), ..plain.clone() };
    // The editor makes a path absolute, and this one is already.
    let file = if cfg!(windows) { r"f=@C:\x.png;type=image/png" } else { "f=@/x.png;type=image/png" };
    let fields = ["a=\\@b", file];
    let form = fields.map(|field| FormField::try_from(field.to_owned()).unwrap()).to_vec();
    let with_form = SavedRequest { form, ..plain.clone() };
    let with_rules = SavedRequest {
        auth: Some(Auth::try_from("basic ada:{{password}}".to_owned()).unwrap()),
        capture: vec![Capture::try_from("id = json $.id".to_owned()).unwrap()],
        expect: vec![Expectation::try_from("status 2xx".to_owned()).unwrap()],
        order: Some(3),
        graphql: Some(GraphQl { query: "{ a }".to_owned(), variables: Some("{}".to_owned()) }),
        ..plain.clone()
    };
    for request in [plain, with_body, with_form, with_rules] {
        let draft = Draft::from(&request);
        assert_eq!(draft.to_request().unwrap(), request);
        assert!(!draft.differs_from(Some(&request)));
    }
}

#[test]
fn skips_blank_rows_but_not_half_filled_ones() {
    let blank = Draft { headers: vec![row("", ""), row(" ", "")], ..draft() };
    assert!(blank.to_request().unwrap().headers.is_empty());
    let half = Draft { headers: vec![row("", "hunter2")], ..draft() };
    let message = half.to_request().unwrap_err().to_string();
    assert!(message.contains("header name") && !message.contains("hunter2"), "{message}");
}

#[test]
fn a_name_cannot_spill_into_the_value() {
    assert!(Draft { headers: vec![row("a:b", "c")], ..draft() }.to_request().is_err());
    let form = Draft { form: vec![row("a=b", "c")], ..draft() };
    assert!(form.to_request().is_err());
}

#[test]
fn a_body_and_a_form_together_are_refused() {
    let both = Draft { body: "text".to_owned(), form: vec![row("a", "b")], ..draft() };
    assert!(both.to_request().unwrap_err().to_string().contains("not both"));
}

#[test]
fn refuses_unfinished_rules() {
    let secret = AuthDraft { kind: AuthKind::Bearer, secret: "hunter2".to_owned(), ..Default::default() };
    let message = format!("{:#}", Draft { auth: secret, ..draft() }.to_request().unwrap_err());
    assert!(message.starts_with("login: ") && !message.contains("hunter2"), "{message}");
    assert!(Draft { captures: vec![row("id", "")], ..draft() }.to_request().is_err());
    assert!(Draft { expectations: vec![row("", "status")], ..draft() }.to_request().is_err());
    assert!(Draft { query_variables: "{}".to_owned(), ..draft() }.to_request().is_err());
}

#[test]
fn lists_variables_of_every_part_once() {
    let auth = AuthDraft { kind: AuthKind::Bearer, secret: "{{token}}".to_owned(), ..Default::default() };
    let draft = Draft {
        url: "{{base}}/{{id|url}}".to_owned(),
        headers: vec![row("X-A", "{{base}}")],
        body: "{{unfinished".to_owned(),
        auth,
        ..Default::default()
    };
    assert_eq!(draft.variable_names(), ["base", "id", "token"]);
}

#[test]
fn notices_changes_worth_keeping() {
    assert!(!Draft::default().differs_from(None));
    assert!(!Draft { headers: vec![row("", "")], ..Draft::default() }.differs_from(None));
    assert!(draft().differs_from(None));
    let saved = draft().to_request().unwrap();
    assert!(Draft { body: "x".to_owned(), ..draft() }.differs_from(Some(&saved)));
    assert!(Draft { url: "not finished".to_owned(), ..draft() }.differs_from(Some(&saved)));
}

#[test]
fn an_empty_row_is_not_a_form() {
    let mut draft = Draft { form: vec![Row::default()], ..Default::default() };
    assert!(!draft.has_form());
    draft.form[0].name = "title".to_owned();
    assert!(draft.has_form());
}
