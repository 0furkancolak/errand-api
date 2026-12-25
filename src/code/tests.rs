use super::*;
use crate::auth::Auth;
use crate::form::FormField;
use crate::graphql::GraphQl;
use crate::request::{Header, Method};

fn request() -> SavedRequest {
    SavedRequest {
        method: Method::Post,
        url: "{{base_url}}/users?q={{q|url}}&token=hunter2".to_owned(),
        headers: vec![Header::try_from("X-A: \"1\"".to_owned()).unwrap()],
        body: Some("{\"name\": \"{{name|json}}\", \"c\": \"`${x}\\\\\"}".to_owned()),
        auth: Some(Auth::try_from("basic ada:{{password}}".to_owned()).unwrap()),
        ..Default::default()
    }
}

fn code(request: &SavedRequest, language: Language) -> String {
    generate(request, language).unwrap().value
}

#[test]
fn no_language_shows_a_secret() {
    for language in Language::value_variants() {
        let generated = generate(&request(), *language).unwrap();
        assert!(!generated.value.contains("hunter2"), "{}", generated.value);
        assert!(generated.notes[0].contains("{{token}} was written in its place"));
    }
}

#[test]
fn writes_javascript() {
    let code = code(&request(), Language::Fetch);
    for expected in [
        r#"fetch(`${variable("base_url")}/users?q=${encodeURIComponent(variable("q"))}&token=${variable("token")}`"#,
        r#"["X-A", "\"1\""]"#,
        r#"`{"name": "${JSON.stringify(variable("name")).slice(1, -1)}", "c": "\`\${x}\\\\"}`"#,
        r#"Buffer.from(`ada:${variable("password")}`)"#,
        "const variable = ",
    ] {
        assert!(code.contains(expected), "{expected}\n{code}");
    }
}

#[test]
fn writes_python() {
    let code = code(&request(), Language::Python);
    for expected in [
        "import json\nimport os\nimport urllib.parse\n\nimport requests\n",
        r#"os.environ["base_url"] + "/users?q=" + urllib.parse.quote(os.environ["q"], safe="") + "&token=""#,
        r#"json.dumps(os.environ["name"])[1:-1]"#,
        r#"auth=(("ada").encode(), (os.environ["password"]).encode())"#,
    ] {
        assert!(code.contains(expected), "{expected}\n{code}");
    }
}

#[test]
fn writes_rust() {
    let code = code(&request(), Language::Rust);
    for expected in [
        "fn variable(",
        "fn encode_for_url(",
        "fn escape_for_json(",
        r#"[&variable("base_url"), "/users?q=", &encode_for_url(variable("q")), "&token=", &variable("token")].concat()"#,
        r#".basic_auth("ada", Some(variable("password")))"#,
        r#".header("X-A", "\"1\"")"#,
    ] {
        assert!(code.contains(expected), "{expected}\n{code}");
    }
}

#[test]
fn leaves_out_what_is_not_needed() {
    let simple = SavedRequest { url: "http://h.test/".to_owned(), ..Default::default() };
    for language in [Language::Fetch, Language::Python, Language::Rust] {
        let code = code(&simple, language);
        assert!(!code.contains("variable(") && !code.contains("environ"), "{code}");
    }
}

#[test]
fn writes_forms_and_queries() {
    let field = |text: &str| FormField::try_from(text.to_owned()).unwrap();
    let form = vec![field("a=1"), field("f=@/x.png;type=image/png")];
    let form = SavedRequest { method: Method::Post, url: "http://h/".to_owned(), form, ..Default::default() };
    assert!(
        code(&form, Language::Fetch)
            .contains(r#"new Blob([await readFile("/x.png")], { type: "image/png" })"#)
    );
    assert!(code(&form, Language::Python).contains(r#"("a", (None, "1"))"#));
    assert!(code(&form, Language::Rust).contains(r#"Part::file("/x.png")?.mime_str("image/png")?"#));

    let graphql = Some(GraphQl { query: "{ a }".to_owned(), variables: None });
    let query =
        SavedRequest { method: Method::Post, url: "http://h/".to_owned(), graphql, ..Default::default() };
    assert!(code(&query, Language::Curl).contains(r#"--data-raw '{"query": "{ a }"}'"#));
}
