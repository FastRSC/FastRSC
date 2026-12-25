//! `SameOrigin`: refuses a browser's WebSocket handshake from a page of another origin, whose request would still carry
//! the viewer's cookie. Host and port only are compared, as TLS may end at a proxy in front; a handshake without an
//! `Origin` header comes from no browser page.

use fastrsc_java::string;
use fastrsc_java::uri::Uri;

use fastrsc_http::{Request, Response};

/// Whether a page of `origin` is the site a request with `host` as its `Host` header went to.
pub fn allowed(origin: &str, host: Option<&str>) -> bool {
    let Ok(uri) = Uri::parse(origin) else { return false };
    let (Some(uri_host), Some(host)) = (uri.host(), host) else { return false };
    let authority = if uri.port() < 0 { uri_host.to_string() } else { format!("{uri_host}:{}", uri.port()) };
    string::equals_ignore_case(&authority, string::trim(host))
}

/// `SameOrigin.beforeHandshake`: whether the handshake goes on; one from a page of another origin is answered 403
/// and logged at info through `log`.
pub fn before_handshake(request: &Request, response: &mut Response, log: &dyn Fn(&str)) -> bool {
    let Some(origin) = request.header("Origin") else { return true };
    let host = request.header("Host");
    if allowed(origin, host) {
        return true;
    }
    log(&format!("ws handshake refused: Origin {origin} is not Host {}", host.unwrap_or("null")));
    response.set_status(403);
    false
}
