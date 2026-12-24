use super::*;
use crate::form::FormField;
use crate::request::{Header, Method};

#[test]
fn rejects_names_that_could_leave_the_folder() {
    for name in ["", ".", "..", "../x", "a/b", ".hidden", "-x", "a b", "ş", &"a".repeat(65)] {
        assert!(RequestName::parse(name).is_err(), "{name:?}");
    }
    assert!(RequestName::parse("users.list-v2_x").is_ok());
}

#[test]
fn ignores_files_that_are_not_requests() {
    assert_eq!(name_of(Path::new("requests/.a.toml.12.tmp")), None);
    assert_eq!(name_of(Path::new("requests/notes.txt")), None);
    assert_eq!(name_of(Path::new("requests/v1.users.toml")).unwrap().as_str(), "v1.users");
}

#[test]
fn a_request_survives_being_written_and_read() {
    let request = SavedRequest {
        method: Method::Post,
        url: "{{base_url}}/a".to_owned(),
        headers: vec![Header::try_from("X-A: \"ğ\" 'b'".to_owned()).unwrap()],
        body: Some("{\n  \"a\": \"\"\"\\n'''\"\n}\r\n".to_owned()),
        form: vec![FormField::try_from("a=@/x.png;type=image/png".to_owned()).unwrap()],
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
