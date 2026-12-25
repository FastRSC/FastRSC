//! `SharedCache`: how long a shared cache in front of the service, and no browser, may keep a public answer that is
//! the same for every caller: `CDN-Cache-Control` (RFC 9213). A browser ignores it and goes by the endpoint's own
//! `Cache-Control`. Only an answer that reads nothing of its request but its path and query, and sets no cookie,
//! carries it; an error never does.

pub const HEADER: &str = "CDN-Cache-Control";

/// The header's value for an answer kept `seconds`.
pub fn keep(seconds: i32) -> String {
    format!("public, max-age={seconds}")
}
