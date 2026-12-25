use base64::engine::general_purpose::STANDARD;

use super::*;

const SECRET: &str = "p\"a/s&s wörd\\+%<'";

fn hide(text: &str) -> String {
    Secrets::new([SECRET]).hide(text)
}

#[test]
fn hides_a_value_in_every_notation() {
    let json = serde_json::to_string(SECRET).unwrap();
    let forms = [
        SECRET.to_owned(),
        json[1..json.len() - 1].to_owned(),
        r#"p\"a\/s\u0026s w\u00F6rd\\+%\u003c'"#.to_owned(),
        crate::percent::encode(SECRET),
        "p%22a/s%26s+w%c3%b6rd%5c%2B%25%3C'".to_owned(),
        "p&quot;a/s&amp;s wörd\\+%&lt;&#39;".to_owned(),
        "p&#34;a/s&amp;s wörd\\+%&lt;&#x27;".to_owned(),
    ];
    for form in forms {
        assert_eq!(hide(&format!("<{form}> and {form}")), "<***> and ***", "{form}");
    }
}

#[test]
fn hides_base64_wherever_the_value_starts() {
    for before in ["", "a:", "ab:", "abc:"] {
        for after in ["", "x", "xy"] {
            let text = format!("{before}{SECRET}{after}");
            for encoded in [STANDARD.encode(&text), URL_SAFE_NO_PAD.encode(&text)] {
                assert_eq!(hide(&format!("Basic {encoded}, ok")), "Basic ***, ok", "{text}");
            }
        }
    }
}

#[test]
fn leaves_other_text_and_short_values_alone() {
    let text = "p\"a/s&s and 50% of \\ & é";
    assert_eq!(hide(text), text);
    assert_eq!(Secrets::new(["abc", "", "   "]).hide("abc"), "abc");
    assert_eq!(Secrets::new(["abcd"]).hide("xabcdx"), "x***x");
}

#[test]
fn prefers_the_longest_value() {
    assert_eq!(Secrets::new(["hunter", "hunter2"]).hide("hunter2 hunter"), "*** ***");
}

#[test]
fn hides_a_long_value_that_was_cut() {
    let secret = "0123456789".repeat(50);
    assert_eq!(Secrets::new([secret.as_str()]).hide(&format!("{}...", &secret[..300])), "***...");
}

#[test]
fn a_repetitive_text_does_not_take_long() {
    let secret = format!("{}b", "a".repeat(60_000));
    let hidden = Secrets::new([secret.as_str()]).hide(&"a".repeat(1_000_000));
    assert!(hidden.chars().filter(|character| *character == 'a').count() < 200);
}
