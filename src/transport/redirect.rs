use anyhow::{Context, Result};
use ureq::http::{HeaderMap, HeaderName, Method, StatusCode, header};

use crate::address::{join, same_origin};
use crate::request::ResolvedRequest;

const BODY_HEADERS: [HeaderName; 4] =
    [header::CONTENT_TYPE, header::CONTENT_ENCODING, header::CONTENT_LANGUAGE, header::CONTENT_LOCATION];

/// The request that a redirect asks for, or `None` when the response is the final one.
///
/// A redirect that would carry the body to another server is not followed either: the body may hold
/// secrets, and there is no way to tell.
pub fn next_request(
    request: &ResolvedRequest,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Option<ResolvedRequest>> {
    let Some(location) = headers.get(header::LOCATION).filter(|_| is_redirect(status)) else {
        return Ok(None);
    };
    let location = std::str::from_utf8(location.as_bytes()).ok().context("redirect address is not text")?;
    let target = join(request.uri(), location).context("cannot follow the redirect")?;

    let mut next = request.clone();
    if becomes_get(status, request.method()) {
        *next.method_mut() = Method::GET;
        *next.body_mut() = None;
        BODY_HEADERS.iter().for_each(|name| drop(next.headers_mut().remove(name)));
    }
    if !same_origin(request.uri(), &target) {
        if next.body().as_ref().is_some_and(|body| !body.is_empty()) {
            return Ok(None);
        }
        remove_private_headers(next.headers_mut());
    }
    *next.uri_mut() = target;
    Ok(Some(next))
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    )
}

/// The same choices that browsers and curl make.
fn becomes_get(status: StatusCode, method: &Method) -> bool {
    match status {
        StatusCode::SEE_OTHER => method != Method::HEAD,
        StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND => method == Method::POST,
        _ => false,
    }
}

/// `Host` names the first server, so it must not reach another one either.
fn remove_private_headers(headers: &mut HeaderMap) {
    let is_private = |(name, value): (&HeaderName, &ureq::http::HeaderValue)| {
        (value.is_sensitive() || name == header::HOST).then(|| name.clone())
    };
    let private: Vec<HeaderName> = headers.iter().filter_map(is_private).collect();
    private.iter().for_each(|name| drop(headers.remove(name)));
}

#[cfg(test)]
mod tests;
