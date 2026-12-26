use super::*;
use crate::auth::Auth;
use crate::form::FormField;
use crate::graphql::GraphQl;
use crate::request::{Header, Method};
use crate::rule::{Capture, Expectation};

#[test]
fn rejects_names_that_could_leave_the_folder() {
    for name in [
        "",
        ".",
        "..",
        "../x",
        "/a",
        "a/",
        "a//b",
        "a/../b",
        "a/b/c/d/e/f",
        "a.toml/b",
        ".hidden",
        "-x",
        "a b",
        "ş",
        &"a".repeat(65),
    ] {
        assert!(RequestName::parse(name).is_err(), "{name:?}");
    }
    assert!(RequestName::parse("users.list-v2_x").is_ok());
    let name = RequestName::parse("shop/users/create").unwrap();
    assert_eq!(name.folder(), "shop/users");
    assert!(name.is_in("shop") && name.is_in("") && !name.is_in("sho") && !name.is_in("shop/users/create"));
}

#[test]
fn knows_the_names_that_windows_treats_differently() {
    for name in ["con", "NUL", "aux.users", "com1", "lpt9.v2", "users."] {
        assert!(is_special_on_windows(name), "{name}");
        assert_eq!(RequestName::parse(&format!("shop/{name}/x")).is_err(), cfg!(windows), "{name}");
    }
    for name in ["console", "null", "com", "com0", "com10", "users.con"] {
        assert!(!is_special_on_windows(name), "{name}");
    }
}

#[test]
fn ignores_files_that_are_not_requests() {
    assert_eq!(name_of("", Path::new("requests/.a.toml.12.tmp")), None);
    assert_eq!(name_of("", Path::new("requests/notes.txt")), None);
    assert_eq!(name_of("", Path::new("requests/v1.users.toml")).unwrap().as_str(), "v1.users");
}

#[test]
fn a_request_survives_being_written_and_read() {
    let request = SavedRequest {
        method: Method::Post,
        url: "{{base_url}}/a".to_owned(),
        headers: vec![Header::try_from("X-A: \"ğ\" 'b'".to_owned()).unwrap()],
        body: Some("{\n  \"a\": \"\"\"\\n'''\"\n}\r\n".to_owned()),
        form: vec![FormField::try_from("a=@/x.png;type=image/png".to_owned()).unwrap()],
        auth: Some(Auth::try_from("bearer {{token}}".to_owned()).unwrap()),
        capture: vec![Capture::try_from("id = json $.id".to_owned()).unwrap()],
        expect: vec![Expectation::try_from("status 2xx".to_owned()).unwrap()],
        order: Some(2),
        graphql: Some(GraphQl { query: "{\n  a\n}".to_owned(), variables: Some("{}".to_owned()) }),
    };
    assert_eq!(parse(&toml::to_string_pretty(&request).unwrap()).unwrap(), request);
}

#[test]
fn a_broken_file_reports_its_line_but_not_its_content() {
    for text in [
        "method = \"GET\"\nheaders = \"Authorization: hunter2\"\nurl = \"http://h\"",
        "method = \"GET\"\nhunter2\n",
        "method = \"GET\"\nhunter2 = 1\nurl = \"http://h\"",
    ] {
        let message = format!("{:#}", parse(text).unwrap_err());
        assert!(message.starts_with("line 2 "), "{message}");
        assert!(!message.contains("hunter2"), "{message}");
    }
}
