use std::ops::Range;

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

/// Everything that can stand in front of a parameter name in an address or a header value.
const NAME_BOUNDARIES: [char; 9] = ['?', '&', '#', ';', '/', ',', '<', '"', ' '];

const ENCODED_EQUALS: &str = "%3D";

pub fn mask_header(name: &str, value: &str) -> String {
    if is_sensitive(name) {
        return MASK.to_owned();
    }
    // Headers such as Location carry addresses with their own secrets.
    mask_url(value)
}

/// Hides `user:password@` and everything after the name of the first sensitive parameter.
///
/// Where a secret ends cannot be known, since it may hold separators itself, so the rest is hidden too.
pub fn mask_url(url: &str) -> String {
    let url = mask_user_info(url);
    let mut name_start = 0;
    while let Some(equals) = find_equals(&url[name_start..]) {
        let value_start = name_start + equals.end;
        if is_sensitive(parameter_name(&percent_decode(&url[name_start..name_start + equals.start]))) {
            return format!("{}{MASK}", &url[..value_start]);
        }
        name_start = value_start;
    }
    url
}

pub fn is_sensitive(name: &str) -> bool {
    let name = name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    SENSITIVE_NAMES.contains(&name.trim_matches('-'))
        || SENSITIVE_PARTS.iter().any(|part| name.contains(part))
}

/// An address inside a parameter has its own `=` encoded.
fn find_equals(text: &str) -> Option<Range<usize>> {
    text.char_indices().find_map(|(start, character)| match character {
        '=' => Some(start..start + 1),
        '%' => {
            let end = start + ENCODED_EQUALS.len();
            text.get(start..end)?.eq_ignore_ascii_case(ENCODED_EQUALS).then_some(start..end)
        }
        _ => None,
    })
}

fn parameter_name(text: &str) -> &str {
    text.rsplit(NAME_BOUNDARIES).next().unwrap_or(text)
}

fn percent_decode(text: &str) -> String {
    let mut decoded = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let encoded = (byte == b'%').then(|| after.get(..2)).flatten().and_then(parse_hex);
        decoded.push(encoded.unwrap_or(byte));
        rest = if encoded.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn parse_hex(digits: &[u8]) -> Option<u8> {
    u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}

/// A header may hold several addresses, so every `//` is checked.
pub fn mask_user_info(text: &str) -> String {
    let mut masked = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("//") {
        masked.push_str(before);
        masked.push_str("//");
        rest = match user_info_end(after) {
            Some(at) => {
                masked.push_str(MASK);
                &after[at..]
            }
            None => after,
        };
    }
    masked + rest
}

/// Position of the `@` that ends `user:password`, if there is one.
fn user_info_end(address: &str) -> Option<usize> {
    let address = &address[..address.find(char::is_whitespace).unwrap_or(address.len())];
    let authority = &address[..address.find(['/', '?', '#']).unwrap_or(address.len())];
    authority.rfind('@').or_else(|| {
        // `user:pa/ss@host` is not a valid address, but it still shows a password.
        let (_, port) = authority.rsplit_once(':')?;
        let is_port = port.chars().all(|c| c.is_ascii_digit());
        if is_port { None } else { address.rfind('@') }
    })
}

#[cfg(test)]
mod tests;
