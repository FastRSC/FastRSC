//! `WriteGuard`: keeps other sites' pages from acting for a logged-in viewer: a write (`POST`, …) must carry JSON,
//! which a page of another site cannot send without the browser asking first, and, when it has an `Origin`, the
//! map's own. No page of another site may frame the map.

use fastrsc_http::media::MediaType;
use fastrsc_http::{Chain, Request, Response, Thrown};

use crate::same_origin;

const READ_METHODS: [&str; 3] = ["GET", "HEAD", "OPTIONS"];

pub fn filter(req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
    res.set_header("Content-Security-Policy", Some("frame-ancestors 'self'"));
    res.set_header("X-Frame-Options", Some("SAMEORIGIN"));
    res.set_header("Referrer-Policy", Some("same-origin"));
    if let Some(refused) = refusal(req.method(), req.header("Host"), req.header("Origin"), req.content_type()) {
        res.set_status(403);
        res.set_content_type(Some("text/plain;charset=UTF-8"));
        res.print(&refused);
        return Ok(());
    }
    chain.next(req, res)
}

/// Why a request with these headers is refused; none when it is let through.
pub fn refusal(method: &str, host: Option<&str>, origin: Option<&str>, content_type: Option<&str>) -> Option<String> {
    if READ_METHODS.contains(&method.to_uppercase().as_str()) {
        return None;
    }
    if !json(content_type) {
        return Some("a write to the map carries JSON".to_string());
    }
    match origin {
        Some(o) if !same_origin::allowed(o, host) => Some(format!("a page of {o} cannot write to the map")),
        _ => None,
    }
}

fn json(content_type: Option<&str>) -> bool {
    content_type
        .and_then(|t| MediaType::parse(t).ok())
        .is_some_and(|t| MediaType::new("application", "json").is_compatible_with(&t))
}
