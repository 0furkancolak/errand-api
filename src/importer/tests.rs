use super::*;

#[test]
fn quotes_only_what_would_be_read_differently() {
    assert_eq!(env_line("a", "b c").unwrap(), "a=b c\n");
    assert_eq!(env_line("a", " b # c").unwrap(), "a=\" b # c\"\n");
    assert_eq!(env_line("a", "\"b\"").unwrap(), "a=\"\"b\"\"\n");
    assert_eq!(env_line("a", "b\nc"), None);
}
