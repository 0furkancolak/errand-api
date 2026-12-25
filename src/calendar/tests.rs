use super::*;

#[test]
fn converts_both_ways() {
    for (seconds, date) in [
        (0, "1970-01-01 00:00:00 UTC"),
        (951_782_400, "2000-02-29 00:00:00 UTC"),
        (1_798_156_741, "2026-12-24 23:59:01 UTC"),
    ] {
        assert_eq!(format_utc(seconds), date);
    }
    for days in (0..40_000).step_by(17) {
        let (year, month, day) = date_of(days);
        assert_eq!(days_since_1970(year, month, day), days);
    }
}

#[test]
fn reads_cookie_dates() {
    assert_eq!(parse_cookie_date("Tue, 29 Feb 2000 00:00:01 GMT"), Some(951_782_401));
    assert_eq!(parse_cookie_date("Tuesday, 29-Feb-00 00:00:01 GMT"), Some(951_782_401));
    assert_eq!(parse_cookie_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
    assert_eq!(parse_cookie_date("Mon, 01 Jan 1601 00:00:00 GMT"), Some(0));
    assert_eq!(parse_cookie_date("tomorrow"), None);
}
