use super::*;

fn field(text: &str) -> FormField {
    FormField::try_from(text.to_owned()).unwrap()
}

fn file(path: &str, content_type: Option<&str>) -> FieldContent {
    FieldContent::File { path: path.to_owned(), content_type: content_type.map(str::to_owned) }
}

#[test]
fn reads_text_and_files_and_writes_them_back() {
    for (text, content) in [
        ("a=b=c", FieldContent::Text("b=c".to_owned())),
        ("a=", FieldContent::Text(String::new())),
        ("a=\\@b", FieldContent::Text("@b".to_owned())),
        ("a=\\\\b", FieldContent::Text("\\b".to_owned())),
        ("a=@/x/y.png", file("/x/y.png", None)),
        ("a=@/x/y;type=image/png", file("/x/y", Some("image/png"))),
    ] {
        let parsed = field(text);
        assert_eq!(parsed.content, content);
        assert_eq!(String::from(parsed), text);
    }
}

#[test]
fn rejects_broken_fields_without_echoing_them() {
    for text in ["hunter2", "=hunter2", "a=@", "a=@hunter2;type=x\r\ny/z"] {
        let message = format!("{:#}", FormField::try_from(text.to_owned()).unwrap_err());
        assert!(!message.contains("hunter2"), "{message}");
    }
}

#[test]
fn a_relative_path_becomes_absolute_unless_a_variable_starts_it() {
    let FieldContent::File { path, .. } = field("a=@x.txt").with_absolute_path().unwrap().content else {
        panic!("not a file");
    };
    assert!(Path::new(&path).is_absolute() && Path::new(&path).ends_with("x.txt"));
    assert_eq!(field("a=@{{dir}}/x").with_absolute_path().unwrap(), field("a=@{{dir}}/x"));
}

#[test]
fn a_name_cannot_add_a_header() {
    let form = encode(&[field("a\"\r\nX: 1=b")], |text| Ok(text.to_owned())).unwrap();
    let body = String::from_utf8(form.body).unwrap();
    assert!(body.contains("name=\"a%22%0D%0AX: 1\"\r\n\r\nb\r\n"), "{body}");
}

#[test]
fn every_body_gets_its_own_boundary() {
    assert_ne!(random_boundary(), random_boundary());
}
