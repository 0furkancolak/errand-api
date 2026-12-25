use super::*;

#[test]
fn a_capsule_knows_its_value_but_hides_secrets() {
    let variables = Variables::parse("base_url=http://h.test\ntoken=hunter2\nid=1").unwrap();
    let mut session = Session::open(None).unwrap();
    session.keep(&[("id".to_owned(), "7".to_owned())]);
    let awaited = ["order".to_owned()];
    let values = Values { variables: &variables, session: &session, awaited: &awaited };

    let describe = |name: &str| {
        let capsule = values.capsule(name);
        (capsule.origin, capsule.shown_value)
    };
    assert_eq!(describe("base_url"), (Origin::Environment, "http://h.test".to_owned()));
    assert_eq!(describe("token"), (Origin::Environment, MASK.to_owned()));
    assert_eq!(describe("id"), (Origin::Captured, "7".to_owned()));
    assert_eq!(describe("order"), (Origin::Awaited, String::new()));
    assert_eq!(describe("nope"), (Origin::Missing, String::new()));
}

#[test]
fn splits_a_text_around_its_variables() {
    let (variables, session) = (Variables::default(), Session::open(None).unwrap());
    let values = Values { variables: &variables, session: &session, awaited: &[] };
    let pieces = values.split("{{base}}/a/{{id|url}}");
    assert!(matches!(&pieces[0], Piece::Capsule(capsule) if capsule.name == "base"));
    assert_eq!(pieces[1], Piece::Text("/a/".to_owned()));
    assert_eq!(pieces.len(), 3);
    assert_eq!(values.split("a{{b"), [Piece::Text("a{{b".to_owned())]);
}
