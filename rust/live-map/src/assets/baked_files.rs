//! `BakedFiles`: a bake's file sent with a strong `ETag` of the bake and the encoding, its gzipped copy to a browser
//! that takes gzip, with `Content-Encoding: gzip`. The caller sets how long it may be kept.

use std::io;
use std::path::Path;

use fastrsc_java::decimal;
use fastrsc_java::string;
use fastrsc_map_bake::baked_tree::{self, BakedTree};

use fastrsc_http::{Request, Response};

/// Whether an `If-None-Match` names a representation of the bake `hash`: either encoding's.
pub fn matches(asked: Option<&str>, hash: &str) -> bool {
    let Some(asked) = asked else { return false };
    let (plain, gz) = (format!("\"{hash}\""), format!("\"{hash}-gz\""));
    string::split(asked, ',').into_iter().any(|tag| {
        let t = string::trim(tag);
        let t = t.strip_prefix("W/").unwrap_or(t);
        t == plain || t == gz
    })
}

/// The exceptions [`takes_gzip`]'s Java throws on a header it cannot read, which fail the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// `NumberFormatException`: a quality that is no number.
    Number,
    /// `ArrayIndexOutOfBoundsException`: a coding of nothing but `;`s.
    Coding,
}

/// Whether a request with these `Accept-Encoding` values takes a gzipped answer: the first coding naming gzip has no
/// quality of 0.
pub fn takes_gzip<'a>(accept_encoding: impl IntoIterator<Item = &'a str>) -> Result<bool, Unreadable> {
    for value in accept_encoding {
        for coding in string::split(value, ',') {
            let parts = string::split(string::trim(coding), ';');
            let first = parts.first().ok_or(Unreadable::Coding)?;
            if !string::equals_ignore_case(string::trim(first), "gzip") {
                continue;
            }
            let mut refused = false;
            for part in &parts[1..] {
                let q = string::trim(part).replace(' ', "");
                if let Some(v) = q.strip_prefix("q=") {
                    let digits: String = v.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
                    if decimal::parse_double(&format!("0{digits}")).map_err(|_| Unreadable::Number)? == 0.0 {
                        refused = true;
                    }
                }
            }
            return Ok(!refused);
        }
    }
    Ok(false)
}

/// Sends `path` (under the bake's files, `api/…`), or 404 when the bake has no such file (BakedFiles.java:24). An
/// `Accept-Encoding` it cannot read fails the request, as the Java method's exception does.
pub fn send(
    tree: &BakedTree,
    path: &str,
    request: &Request,
    response: &mut Response,
) -> Result<io::Result<()>, Unreadable> {
    let Some(file) = tree.file(path) else {
        response.send_error(404);
        return Ok(Ok(()));
    };
    let mut gz = tree.file(&format!("{path}.gz"));
    if gz.is_some() {
        response.set_header("Vary", Some("Accept-Encoding"));
    }
    if gz.is_some() && !takes_gzip(request.headers("Accept-Encoding"))? {
        gz = None;
    }
    let etag = format!("\"{}{}\"", tree.hash(), if gz.is_some() { "-gz" } else { "" });
    response.set_header("ETag", Some(&etag));
    if matches(request.header("If-None-Match"), tree.hash()) {
        response.set_status(304);
        return Ok(Ok(()));
    }
    let sent = gz.as_deref().unwrap_or(&file);
    response.set_content_type(Some(baked_tree::content_type(path)));
    if gz.is_some() {
        response.set_header("Content-Encoding", Some("gzip"));
    }
    Ok(copy(sent, request, response))
}

fn copy(sent: &Path, request: &Request, response: &mut Response) -> io::Result<()> {
    response.set_content_length(std::fs::metadata(sent)?.len() as i64);
    if request.method() != "HEAD" {
        let bytes = std::fs::read(sent);
        if let Ok(b) = &bytes {
            response.write(b);
        }
        // `getOutputStream().close()`: the response finished, any later write dropped.
        response.flush();
        response.suspend();
        bytes?;
    }
    Ok(())
}
