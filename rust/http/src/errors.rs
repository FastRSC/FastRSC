//! Spring Boot's `/error` (BasicErrorController, DefaultErrorAttributes, ErrorMvcAutoConfiguration's whitelabel
//! `StaticView`), as the container's error page dispatch reaches it: to a request that prefers `text/html` the
//! whitelabel page, to any other `{"timestamp","status","error","path"}` as a `ResponseEntity`.

use super::date;
use super::media::MediaType;
use super::request::Request;
use super::response::Response;
use super::site::{Body, Entity, Failure, Site, acceptable};

/// Answers the error page dispatch for the response's status.
pub(crate) fn error(site: &Site, req: &mut Request, res: &mut Response, locale: &str) {
    let code = res.status();
    let status = if reason(code).is_some() { code } else { 500 };
    let error = reason(code).map_or_else(|| format!("Http Status {code}"), str::to_string);
    if wants_html(req) {
        res.set_status(status);
        res.set_locale(locale);
        if res.is_committed() {
            return;
        }
        res.set_content_type(Some("text/html;charset=UTF-8"));
        let page = format!(
            "<html><body><h1>Whitelabel Error Page</h1><p>This application has no explicit mapping for /error, so you are seeing this as a fallback.</p><div id='created'>{}</div><div>There was an unexpected error (type={}, status={}).</div></body></html>",
            date::java_date(date::now_ms()),
            escape_html(&error),
            code
        );
        res.print(&page);
        return;
    }
    let entity = if status == 204 {
        Entity::new(status)
    } else {
        let mut body = String::from("{\"timestamp\":\"");
        body.push_str(&date::iso_millis(date::now_ms()));
        body.push_str(&format!("\",\"status\":{code},\"error\":"));
        json_string(&error, &mut body);
        body.push_str(",\"path\":");
        json_string(req.original_uri(), &mut body);
        body.push('}');
        Entity::new(status).body(Body::Json(body))
    };
    req.best_pattern = Some("/error".into());
    if let Err(Failure::Status { status: 406, .. }) = site.entity(req, res, entity) {
        if !res.is_committed() {
            res.set_header("Content-Type", None);
            res.set_header("Content-Disposition", None);
            res.reset_buffer();
        }
        let _ = site.entity(req, res, Entity::new(status));
    }
}

/// Whether the request's `Accept` chooses `errorHtml` (`produces = text/html`) over `error` (any type):
/// ProducesRequestCondition's `compareTo`, the first accepted type that is `text/html`, includes it, or is `*/*`
/// deciding.
fn wants_html(req: &Request) -> bool {
    let Ok(accepted) = acceptable(req) else { return false };
    let html = MediaType::new("text", "html");
    let all = MediaType::new("*", "*");
    if !accepted.iter().any(|a| a.is_compatible_with(&html)) {
        return false;
    }
    for a in &accepted {
        if a.same_type(&html) {
            return true;
        }
        if a.same_type(&all) {
            return false;
        }
        if a.includes(&html) {
            return true;
        }
    }
    false
}

/// `HttpStatus.valueOf(code).getReasonPhrase()`: the first constant of the code.
pub(crate) fn reason(code: u16) -> Option<&'static str> {
    Some(match code {
        100 => "Continue",
        101 => "Switching Protocols",
        102 => "Processing",
        103 => "Early Hints",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        203 => "Non-Authoritative Information",
        204 => "No Content",
        205 => "Reset Content",
        206 => "Partial Content",
        207 => "Multi-Status",
        208 => "Already Reported",
        226 => "IM Used",
        300 => "Multiple Choices",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        407 => "Proxy Authentication Required",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        412 => "Precondition Failed",
        413 => "Content Too Large",
        414 => "URI Too Long",
        415 => "Unsupported Media Type",
        416 => "Requested range not satisfiable",
        417 => "Expectation Failed",
        418 => "I'm a teapot",
        421 => "Misdirected Request",
        422 => "Unprocessable Content",
        423 => "Locked",
        424 => "Failed Dependency",
        425 => "Too Early",
        426 => "Upgrade Required",
        428 => "Precondition Required",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        505 => "HTTP Version not supported",
        506 => "Variant Also Negotiates",
        507 => "Insufficient Storage",
        508 => "Loop Detected",
        509 => "Bandwidth Limit Exceeded",
        510 => "Not Extended",
        511 => "Network Authentication Required",
        _ => return None,
    })
}

/// `HtmlUtils.htmlEscape`.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A string as Jackson writes it.
fn json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
