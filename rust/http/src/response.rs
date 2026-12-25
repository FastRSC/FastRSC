//! A response as Tomcat's `Response` keeps it and writes it: its headers in the order set (MimeHeaders.java: `set`
//! replaces the first of a name in its place and drops the rest, `add` appends, a `null` value removes), the
//! headers Tomcat holds apart (`Content-Type` with its charset, `Content-Language`, `Content-Length`) and writes after
//! the others, and the body through an 8 KiB buffer (OutputBuffer.java:653): a body that ends within it is sent with
//! a `Content-Length`; once the buffer fills or is flushed the head goes out, chunked on HTTP/1.1 (Http11Processor.java:875,
//! `prepareResponse`), each full buffer a chunk of 8192 bytes.
//!
//! A filter that wraps the response (a servlet `HttpServletResponseWrapper`) is a [`Wrapper`]: it sees each header the
//! code inside it sets, the moment the body begins, and a `sendError`.

use super::connector::Wire;
use super::date;
use std::any::Any;

/// Tomcat's output buffer: `Connector`'s default `bufferSize`.
pub const BUFFER: usize = 8192;

/// A response's head before it is sent.
#[derive(Debug, Default)]
pub struct Head {
    pub status: u16,
    headers: Vec<(String, String)>,
    content_type: Option<String>,
    charset: Option<String>,
    /// catalina Response.java's `isCharacterEncodingSet`: a locale no longer sets the charset.
    charset_set: bool,
    content_language: Option<String>,
    content_length: i64,
    /// `getWriter` was called: the charset is fixed (Response.java's `usingWriter`).
    using_writer: bool,
}

impl Head {
    fn new() -> Head {
        Head { status: 200, content_length: -1, ..Head::default() }
    }

    /// `setHeader`: `Content-Type` and `Content-Length` go to their own places (Response.java's
    /// `checkSpecialHeader`); `None` removes every header of the name.
    pub fn set(&mut self, name: &str, value: Option<&str>) {
        if self.special(name, value) {
            return;
        }
        match value {
            None => self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name)),
            Some(v) => match self.headers.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) {
                Some(i) => {
                    self.headers[i].1 = v.to_string();
                    let mut j = i + 1;
                    while j < self.headers.len() {
                        if self.headers[j].0.eq_ignore_ascii_case(name) {
                            self.headers.remove(j);
                        } else {
                            j += 1;
                        }
                    }
                }
                None => self.headers.push((name.to_string(), v.to_string())),
            },
        }
    }

    /// `addHeader`.
    pub fn add(&mut self, name: &str, value: &str) {
        if !self.special(name, Some(value)) {
            self.headers.push((name.to_string(), value.to_string()));
        }
    }

    fn special(&mut self, name: &str, value: Option<&str>) -> bool {
        if name.eq_ignore_ascii_case("Content-Type") {
            self.set_content_type(value);
            return true;
        }
        if name.eq_ignore_ascii_case("Content-Length") {
            match value {
                None => self.content_length = -1,
                Some(v) => match v.parse::<i64>() {
                    Ok(n) => self.content_length = n,
                    Err(_) => return false,
                },
            }
            return true;
        }
        false
    }

    /// `getHeader`: the first value of the name, the held-apart ones included.
    pub fn header(&self, name: &str) -> Option<String> {
        if name.eq_ignore_ascii_case("Content-Type") {
            return self.content_type();
        }
        if name.eq_ignore_ascii_case("Content-Length") {
            return (self.content_length >= 0).then(|| self.content_length.to_string());
        }
        if name.eq_ignore_ascii_case("Content-Language") {
            return self.content_language.clone();
        }
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.header(name).is_some()
    }

    /// The headers set, in order, without the held-apart ones.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// `getContentType`: the type set, with `;charset=` and the charset when one is set.
    pub fn content_type(&self) -> Option<String> {
        let t = self.content_type.as_ref()?;
        Some(match &self.charset {
            Some(c) => format!("{t};charset={c}"),
            None => t.clone(),
        })
    }

    /// catalina Response.java's `setContentType`: a `charset` parameter becomes the charset, the rest the type;
    /// `None` clears both.
    pub fn set_content_type(&mut self, value: Option<&str>) {
        let Some(v) = value else {
            self.content_type = None;
            self.charset = None;
            self.charset_set = false;
            return;
        };
        match split_charset(v) {
            Some((t, c)) => {
                self.content_type = Some(t);
                self.charset = Some(c);
                self.charset_set = true;
            }
            None => self.content_type = Some(v.to_string()),
        }
    }

    /// `setCharacterEncoding`, ignored once the writer is in use.
    pub fn set_charset(&mut self, charset: Option<&str>) {
        if self.using_writer {
            return;
        }
        self.charset = charset.map(str::to_string);
        self.charset_set = charset.is_some();
    }

    pub fn charset(&self) -> Option<&str> {
        self.charset.as_deref()
    }

    /// `setLocale` as Spring's `DispatcherServlet.render` calls it: `Content-Language`, and the locale's charset
    /// unless one was set (Response.java's `setLocale`); Spring Boot maps English, French and Japanese to UTF-8
    /// (TomcatServletWebServerFactory.java:230-232).
    pub fn set_locale(&mut self, tag: &str) {
        self.content_language = Some(tag.to_string());
        if self.charset_set || self.using_writer {
            return;
        }
        let language = tag.split('-').next().unwrap_or("");
        if matches!(language, "en" | "fr" | "ja") {
            self.charset = Some("UTF-8".into());
        }
    }

    pub fn set_content_language(&mut self, tag: &str) {
        self.content_language = Some(tag.to_string());
    }

    pub fn content_length(&self) -> i64 {
        self.content_length
    }

    pub fn set_content_length(&mut self, n: i64) {
        self.content_length = n;
    }
}

/// A charset parameter of a media type: the type without it and the charset (Tomcat's `MediaTypeCache.parse`).
fn split_charset(v: &str) -> Option<(String, String)> {
    let mut parts = v.split(';');
    let base = parts.next()?.trim().to_string();
    let mut rest = Vec::new();
    let mut charset = None;
    for p in parts {
        let p = p.trim();
        match p.split_once('=') {
            Some((n, c)) if n.trim().eq_ignore_ascii_case("charset") => {
                let c = c.trim().trim_matches('"').to_string();
                charset = Some(c);
            }
            _ if !p.is_empty() => rest.push(p.to_string()),
            _ => {}
        }
    }
    let charset = charset?;
    let mut t = base;
    for r in rest {
        t.push(';');
        t.push_str(&r);
    }
    Some((t, charset))
}

/// `text` in `charset`: UTF-8 unless the charset is ISO-8859-1 or US-ASCII, a character outside those written `?`.
pub(crate) fn encode(text: &str, charset: Option<&str>) -> Vec<u8> {
    let top = match charset.map(str::to_ascii_uppercase).as_deref() {
        Some("ISO-8859-1") => 0x100,
        Some("US-ASCII") => 0x80,
        _ => return text.as_bytes().to_vec(),
    };
    text.chars().map(|c| if (c as u32) < top { c as u32 as u8 } else { b'?' }).collect()
}

/// A filter's `HttpServletResponseWrapper`, active while the code inside the filter runs.
pub trait Wrapper: Any + Send {
    /// Whether a header set or added inside reaches the response.
    fn passes(&self, _name: &str) -> bool {
        true
    }

    /// The body is about to begin: the output stream or writer asked for, the buffer flushed, or the content length
    /// set. Called before every write; a wrapper acts once.
    fn body_begins(&mut self, _head: &mut Head) {}

    /// `sendError` inside, before the response's own.
    fn send_error(&mut self, _head: &mut Head) {}

    fn into_any(self: Box<Self>) -> Box<dyn Any>;
}

/// A response being written: its head until committed, then its body on the connection.
pub struct Response {
    head: Head,
    wrappers: Vec<Box<dyn Wrapper>>,
    buf: Vec<u8>,
    /// Bytes the code wrote, sent or held (`getContentWritten`).
    written: u64,
    committed: bool,
    /// After `sendError` or `sendRedirect`: the response takes nothing more until the error page
    /// (Response.java's `setSuspended`).
    suspended: bool,
    error: bool,
    /// The connection's end: what the request was, and where the bytes go.
    pub(crate) wire: Wire,
    /// What takes the connection over once this response is out (Tomcat's `UpgradeToken`).
    pub(crate) upgrade: Option<Upgrade>,
}

/// Takes an upgraded connection over: its socket, and the bytes read past the request.
pub type Upgrade = Box<dyn FnOnce(std::net::TcpStream, Vec<u8>) + Send>;

impl Response {
    pub(crate) fn new(wire: Wire) -> Response {
        Response {
            head: Head::new(),
            wrappers: Vec::new(),
            buf: Vec::new(),
            written: 0,
            committed: false,
            suspended: false,
            error: false,
            wire,
            upgrade: None,
        }
    }

    pub fn head(&self) -> &Head {
        &self.head
    }

    pub fn status(&self) -> u16 {
        self.head.status
    }

    /// `ResponseFacade.isCommitted`: sent, suspended, or its content length written whole.
    pub fn is_committed(&self) -> bool {
        self.committed
            || self.suspended
            || (self.head.content_length > 0 && self.written >= self.head.content_length as u64)
    }

    /// Whether `sendError` was called (`Response.isError`).
    pub fn is_error(&self) -> bool {
        self.error
    }

    pub fn set_status(&mut self, status: u16) {
        if !self.is_committed() {
            self.head.status = status;
        }
    }

    pub fn set_header(&mut self, name: &str, value: Option<&str>) {
        if self.is_committed() || !self.wrappers.iter().all(|w| w.passes(name)) {
            return;
        }
        self.head.set(name, value);
    }

    pub fn add_header(&mut self, name: &str, value: &str) {
        if self.is_committed() || !self.wrappers.iter().all(|w| w.passes(name)) {
            return;
        }
        self.head.add(name, value);
    }

    pub fn header(&self, name: &str) -> Option<String> {
        self.head.header(name)
    }

    pub fn set_content_type(&mut self, value: Option<&str>) {
        if !self.is_committed() {
            self.head.set_content_type(value);
        }
    }

    pub fn set_charset(&mut self, charset: Option<&str>) {
        if !self.is_committed() {
            self.head.set_charset(charset);
        }
    }

    pub fn set_locale(&mut self, tag: &str) {
        if !self.is_committed() {
            self.head.set_locale(tag);
        }
    }

    /// `setContentLengthLong`.
    pub fn set_content_length(&mut self, n: i64) {
        self.body_begins();
        if !self.is_committed() {
            self.head.content_length = n;
        }
    }

    /// Runs `inside` with `wrapper` wrapping the response, and gives the wrapper back.
    pub fn wrapped<W: Wrapper, R>(&mut self, wrapper: W, inside: impl FnOnce(&mut Response) -> R) -> (W, R) {
        self.wrappers.push(Box::new(wrapper));
        let r = inside(self);
        let w = self.wrappers.pop().expect("the wrapper pushed").into_any();
        (*w.downcast::<W>().expect("the wrapper's own type"), r)
    }

    fn body_begins(&mut self) {
        if self.suspended || self.wrappers.is_empty() {
            return;
        }
        let mut ws = std::mem::take(&mut self.wrappers);
        for w in ws.iter_mut().rev() {
            if !self.committed {
                w.body_begins(&mut self.head);
            }
        }
        self.wrappers = ws;
    }

    /// `sendError(status)`: the buffer dropped, the response suspended until the error page is written.
    pub fn send_error(&mut self, status: u16) {
        if self.committed {
            return;
        }
        let mut ws = std::mem::take(&mut self.wrappers);
        for w in ws.iter_mut().rev() {
            w.send_error(&mut self.head);
        }
        self.wrappers = ws;
        self.error = true;
        self.head.status = status;
        self.buf.clear();
        self.suspended = true;
    }

    /// `sendRedirect(location)` with Tomcat making the location absolute (Response.java's `toAbsolute`).
    pub fn send_redirect(&mut self, absolute: &str) {
        if self.is_committed() {
            return;
        }
        self.buf.clear();
        self.head.status = 302;
        self.head.set("Location", Some(absolute));
        self.suspended = true;
    }

    /// The container's answer to an exception that left the servlet (StandardWrapperValve's `exception`): `status`,
    /// and the error page to come.
    pub(crate) fn thrown(&mut self, status: u16) {
        self.set_status(status);
        self.error = true;
    }

    /// The response takes nothing more: `ResponseFacade.finish` after a forward, or its output stream closed.
    pub fn suspend(&mut self) {
        self.suspended = true;
    }

    /// Writes text through `getWriter`, which fixes the charset as it stands, ISO-8859-1 when none is set
    /// (Response.java's `getWriter`); a character the charset lacks is written `?`.
    pub fn print(&mut self, text: &str) {
        if !self.head.using_writer {
            if !self.is_committed() {
                let charset = self.head.charset.clone().unwrap_or_else(|| "ISO-8859-1".into());
                self.head.set_charset(Some(&charset));
            }
            self.head.using_writer = true;
        }
        let bytes = encode(text, self.head.charset.as_deref());
        self.write(&bytes);
    }

    /// `resetBuffer`: what is held is dropped.
    pub fn reset_buffer(&mut self) {
        if !self.committed {
            self.buf.clear();
        }
    }

    /// What the error page starts from (StandardHostValve.java:372): the buffer dropped, the content length unknown,
    /// the response taking writes again, the charset no longer set by the code.
    pub(crate) fn for_error_page(&mut self) {
        self.buf.clear();
        self.head.content_length = -1;
        self.head.charset_set = false;
        self.suspended = false;
        self.written = 0;
    }

    /// Writes body bytes: held in the buffer, sent a buffer at a time once it fills.
    pub fn write(&mut self, mut data: &[u8]) {
        self.body_begins();
        if self.suspended {
            return;
        }
        self.written += data.len() as u64;
        while !data.is_empty() {
            let n = (BUFFER - self.buf.len()).min(data.len());
            self.buf.extend_from_slice(&data[..n]);
            data = &data[n..];
            if !data.is_empty() && self.buf.len() == BUFFER {
                self.send_buffer();
            }
        }
    }

    /// `flushBuffer`: commits the response and sends what is held.
    pub fn flush(&mut self) {
        self.body_begins();
        if self.suspended {
            return;
        }
        self.send_buffer();
    }

    fn send_buffer(&mut self) {
        if !self.committed {
            self.commit();
        }
        let data = std::mem::take(&mut self.buf);
        self.wire.body(&data);
    }

    fn commit(&mut self) {
        self.committed = true;
        let bytes = self.wire.prepare(&mut self.head, date::now_ms());
        self.wire.send(&bytes);
    }

    /// Finishes the response (OutputBuffer.java's `close`): a response not yet sent gets the held bytes' length.
    pub(crate) fn finish(&mut self) {
        if !self.committed {
            if self.head.content_length == -1 {
                self.head.content_length = self.buf.len() as i64;
            }
            self.commit();
        }
        let data = std::mem::take(&mut self.buf);
        self.wire.body(&data);
        self.wire.end();
    }

    /// Ends the connection where the response stands: nothing held or written after is sent, so the client sees a body
    /// cut short, never one that looks whole.
    pub fn abort(&mut self) {
        self.buf.clear();
        self.suspended = true;
        self.wire.abort();
    }

    /// `HttpServletRequest.upgrade`: answers 101, and hands the connection to `upgrade` once the response is out.
    pub fn upgrade(&mut self, upgrade: Upgrade) {
        self.set_status(101);
        self.upgrade = Some(upgrade);
    }

    pub(crate) fn into_wire(self) -> Wire {
        self.wire
    }

    /// The bytes the code wrote so far.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Whether the head has gone out.
    pub fn is_sent(&self) -> bool {
        self.committed
    }

    pub(crate) fn head_mut(&mut self) -> &mut Head {
        &mut self.head
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_as_tomcat_keeps_them() {
        let mut h = Head::new();
        h.add("X-A", "1");
        h.add("Cache-Control", "no-store");
        h.add("x-a", "2");
        h.set("X-A", Some("3"));
        assert_eq!(h.headers(), [("X-A".to_string(), "3".to_string()), ("Cache-Control".into(), "no-store".into())]);
        h.set("x-a", None);
        h.set("Content-Type", Some("text/plain;charset=UTF-8"));
        assert_eq!(h.content_type().as_deref(), Some("text/plain;charset=UTF-8"));
        h.set("Content-Type", None);
        h.set_locale("en-US");
        h.set_content_type(Some("text/html"));
        assert_eq!(h.content_type().as_deref(), Some("text/html;charset=UTF-8"));
        assert_eq!(h.headers().len(), 1);
    }
}
