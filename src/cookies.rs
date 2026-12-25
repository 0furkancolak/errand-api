//! Cookies that servers set, kept only when the user asked for it.
//!
//! A cookie goes back only to the host that set it. `Domain` is ignored on purpose: honouring it
//! safely needs a list of all public suffixes.

use serde::{Deserialize, Serialize};
use ureq::http::{HeaderMap, HeaderValue, Uri, header};

use crate::calendar::{now, parse_cookie_date};

const MAX_COOKIE_BYTES: usize = 4096;
const MAX_COOKIES: usize = 300;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CookieJar(Vec<Cookie>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Cookie {
    host: String,
    path: String,
    name: String,
    value: String,
    only_https: bool,
    /// Seconds since 1970, or `None` for a cookie that lives as long as the session.
    expires: Option<u64>,
}

impl CookieJar {
    #[cfg(feature = "gui")]
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn store(&mut self, url: &Uri, headers: &HeaderMap) {
        for line in headers.get_all(header::SET_COOKIE) {
            let cookie = line.to_str().ok().filter(|line| line.len() <= MAX_COOKIE_BYTES);
            if let Some(cookie) = cookie.and_then(|line| Cookie::parse(url, line)) {
                self.0.retain(|old| !old.is_replaced_by(&cookie));
                self.0.push(cookie);
            }
        }
        // An expired cookie is how a server deletes one.
        self.0.retain(Cookie::is_alive);
        let surplus = self.0.len().saturating_sub(MAX_COOKIES);
        self.0.drain(..surplus);
    }

    /// The `Cookie` header for a request to this address.
    pub fn header_for(&self, url: &Uri) -> Option<HeaderValue> {
        let mut cookies: Vec<_> =
            self.0.iter().filter(|cookie| cookie.fits(url) && cookie.is_alive()).collect();
        // The most specific path comes first, as the standard asks.
        cookies.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
        let pairs: Vec<_> =
            cookies.iter().map(|cookie| format!("{}={}", cookie.name, cookie.value)).collect();
        if pairs.is_empty() {
            return None;
        }
        let mut value = HeaderValue::from_str(&pairs.join("; ")).ok()?;
        value.set_sensitive(true);
        Some(value)
    }
}

impl Cookie {
    fn parse(url: &Uri, line: &str) -> Option<Self> {
        let mut parts = line.split(';');
        let (name, value) = parts.next()?.split_once('=')?;
        let mut cookie = Self {
            host: url.host()?.to_ascii_lowercase(),
            path: default_path(url.path()).to_owned(),
            name: Some(name.trim()).filter(|name| !name.is_empty())?.to_owned(),
            value: value.trim().to_owned(),
            only_https: false,
            expires: None,
        };
        let mut max_age = None;
        for part in parts {
            let (attribute, value) = part.split_once('=').unwrap_or((part, ""));
            let value = value.trim();
            match attribute.trim().to_ascii_lowercase().as_str() {
                "secure" => cookie.only_https = true,
                "path" if value.starts_with('/') => cookie.path = value.to_owned(),
                "expires" => cookie.expires = parse_cookie_date(value).or(cookie.expires),
                "max-age" => max_age = value.parse::<i64>().ok().or(max_age),
                _ => {}
            }
        }
        if let Some(seconds) = max_age {
            cookie.expires = Some(u64::try_from(seconds).map_or(0, |seconds| now().saturating_add(seconds)));
        }
        Some(cookie)
    }

    fn is_replaced_by(&self, new: &Self) -> bool {
        (&self.host, &self.path, &self.name) == (&new.host, &new.path, &new.name)
    }

    fn is_alive(&self) -> bool {
        self.expires.is_none_or(|expires| expires > now())
    }

    fn fits(&self, url: &Uri) -> bool {
        let same_host = url.host().is_some_and(|host| host.eq_ignore_ascii_case(&self.host));
        let secure_enough = !self.only_https || url.scheme_str() == Some("https");
        same_host && secure_enough && self.covers_path(url.path())
    }

    /// `/api` covers `/api` and `/api/users`, but not `/apis`.
    fn covers_path(&self, path: &str) -> bool {
        path.strip_prefix(self.path.as_str())
            .is_some_and(|rest| rest.is_empty() || self.path.ends_with('/') || rest.starts_with('/'))
    }
}

/// The folder of the address that set the cookie.
fn default_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(end) if end > 0 => &path[..end],
        _ => "/",
    }
}

#[cfg(test)]
mod tests;
