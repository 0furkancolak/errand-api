use std::borrow::Cow;

pub const MASK: &str = "***";

const SENSITIVE_PARTS: &[&str] = &[
    "authorization",
    "cookie",
    "token",
    "secret",
    "password",
    "passwd",
    "api-key",
    "apikey",
    "access-key",
    "private-key",
    "x-auth",
    "credential",
    "signature",
    "session",
];

/// Too short to search for inside longer names.
const SENSITIVE_NAMES: &[&str] = &["key", "sig", "auth", "code", "pwd", "pass"];

const PARAMETER_SEPARATORS: [char; 4] = ['?', '&', '#', ';'];

pub fn mask_header<'a>(name: &str, value: &'a str) -> Cow<'a, str> {
    if is_sensitive(name) {
        return Cow::Borrowed(MASK);
    }
    // Headers such as Location carry addresses with their own secrets.
    Cow::Owned(mask_url(value))
}

/// Hides `user:password@` and the values of sensitive query parameters.
pub fn mask_url(url: &str) -> String {
    let url = mask_user_info(url);
    let mut pieces = url.split_inclusive(PARAMETER_SEPARATORS);
    let mut masked = pieces.next().unwrap_or_default().to_owned();
    masked.extend(pieces.map(mask_parameter));
    masked
}

fn is_sensitive(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase().replace('_', "-");
    SENSITIVE_NAMES.contains(&name.as_str()) || SENSITIVE_PARTS.iter().any(|part| name.contains(part))
}

fn mask_user_info(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}://{MASK}{}", &rest[at..]),
        None => url.to_owned(),
    }
}

/// `piece` is `name=value` followed by the separator that ended it, if any.
fn mask_parameter(piece: &str) -> String {
    let parameter = piece.trim_end_matches(PARAMETER_SEPARATORS);
    let separator = &piece[parameter.len()..];
    match parameter.split_once('=') {
        Some((name, _)) if is_sensitive(name) => format!("{name}={MASK}{separator}"),
        _ => piece.to_owned(),
    }
}

#[cfg(test)]
mod tests;
