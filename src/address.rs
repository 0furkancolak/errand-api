use std::num::NonZeroU16;

use anyhow::{Context, Result, bail, ensure};
use ureq::http::Uri;

const ADDRESS_PART_STARTS: [char; 3] = ['/', '?', '#'];

/// Errors never repeat the address, because a variable may have put a secret in it.
pub fn parse_url(url: &str) -> Result<Uri> {
    // Checked before parsing, because the parser gives the same vague error for all of these.
    let (scheme, rest) = url.split_once("://").unwrap_or_default();
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        bail!("url must start with http:// or https://");
    }
    let authority = &rest[..rest.find(ADDRESS_PART_STARTS).unwrap_or(rest.len())];
    ensure!(!authority.contains('@'), "url must not hold a password; use an Authorization header");
    ensure!(authority.is_ascii(), "url host must be ASCII; write an international name in its xn-- form");

    let uri: Uri =
        encode_non_ascii(url).parse().ok().context("url is not valid; spaces must be written as %20")?;
    let authority = uri.authority().context("url has no host")?;
    ensure!(!authority.host().is_empty(), "url has no host");
    check_port(&authority.as_str()[authority.host().len()..])?;
    Ok(uri)
}

/// Whether both addresses lead to the same server, so that secrets for one may go to the other.
pub fn same_origin(left: &Uri, right: &Uri) -> bool {
    let same_host = match (left.host(), right.host()) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        _ => false,
    };
    left.scheme() == right.scheme() && same_host && effective_port(left) == effective_port(right)
}

/// Resolves the value of a `Location` header against the address that answered with it.
pub fn join(base: &Uri, location: &str) -> Result<Uri> {
    let location = location.split_once('#').map_or(location, |(address, _)| address);
    let origin = format!(
        "{}://{}",
        base.scheme_str().unwrap_or_default(),
        base.authority().context("url has no host")?
    );
    let first_part = &location[..location.find(ADDRESS_PART_STARTS).unwrap_or(location.len())];
    if first_part.contains(':') {
        return parse_url(location);
    }
    if location.starts_with("//") {
        return parse_url(&format!("{}:{location}", base.scheme_str().unwrap_or_default()));
    }

    let (path, query) = match location.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (location, None),
    };
    let path = match path {
        "" => base.path().to_owned(),
        absolute if absolute.starts_with('/') => remove_dot_segments(absolute),
        relative => {
            let folder = base.path().rsplit_once('/').map_or("", |(folder, _)| folder);
            remove_dot_segments(&format!("{folder}/{relative}"))
        }
    };
    let query = query.or(if location.is_empty() { base.query() } else { None });
    let query = query.map(|query| format!("?{query}")).unwrap_or_default();
    parse_url(&format!("{origin}{path}{query}"))
}

/// Adds to the query of an address that may still hold variables.
pub fn add_query(url: &str, query: &str) -> String {
    let (address, fragment) = url.split_once('#').map_or((url, None), |(a, f)| (a, Some(f)));
    let separator = if address.contains('?') { '&' } else { '?' };
    let fragment = fragment.map(|fragment| format!("#{fragment}")).unwrap_or_default();
    format!("{address}{separator}{query}{fragment}")
}

fn remove_dot_segments(path: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for segment in path.split('/').skip(1) {
        match segment {
            "." => {}
            ".." => drop(kept.pop()),
            other => kept.push(other),
        }
    }
    let names_a_folder = path.ends_with("/.") || path.ends_with("/..");
    if names_a_folder {
        kept.push("");
    }
    format!("/{}", kept.join("/"))
}

fn effective_port(uri: &Uri) -> Option<u16> {
    uri.port_u16().or(match uri.scheme_str() {
        Some("http") => Some(80),
        Some("https") => Some(443),
        _ => None,
    })
}

/// Leaves ASCII alone, so an existing `%20` is not encoded twice.
fn encode_non_ascii(url: &str) -> String {
    let mut encoded = String::with_capacity(url.len());
    for byte in url.bytes() {
        if byte.is_ascii() {
            encoded.push(char::from(byte));
        } else {
            encoded += &format!("%{byte:02X}");
        }
    }
    encoded
}

/// The URL parser accepts a port it cannot use, and the request would then go to the default port.
fn check_port(after_host: &str) -> Result<()> {
    if after_host.is_empty() {
        return Ok(());
    }
    let port = after_host.strip_prefix(':').and_then(|port| port.parse::<NonZeroU16>().ok());
    ensure!(port.is_some(), "url has an invalid port; use a number from 1 to {}", u16::MAX);
    Ok(())
}

#[cfg(test)]
mod tests;
