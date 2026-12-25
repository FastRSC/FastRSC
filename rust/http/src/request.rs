//! A request as a servlet sees it (`HttpServletRequest`): the target as sent (`getRequestURI`, `getQueryString`), the
//! path the container mapped it by (`getServletPath`), the headers, the query's parameters (read when first asked
//! for), the cookies, the body (read when first asked for), and what the mapping found (path variables, the best
//! pattern).

use super::connector::{self, Conn, Parsed};
use super::pattern::Variables;
use super::site::Failure;
use super::uri;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::rc::Rc;

/// The query's parameters, each name with its values in order.
type Params = Vec<(String, Vec<String>)>;

pub struct Request {
    method: String,
    /// The path being dispatched: the target's as sent, a forward's path within one.
    pub(crate) uri: String,
    /// The target's path as sent, whatever the dispatch (`getOriginatingRequestUri`).
    pub(crate) original_uri: String,
    query: Option<String>,
    pub(crate) servlet_path: String,
    protocol: String,
    headers: Vec<(String, String)>,
    remote: Option<SocketAddr>,
    pub(crate) server_name: String,
    pub(crate) server_port: u16,
    pub(crate) vars: Variables,
    pub(crate) best_pattern: Option<String>,
    params: Option<Result<Params, uri::BadParameters>>,
    body: Option<Option<Vec<u8>>>,
    conn: Rc<RefCell<Conn>>,
    attributes: HashMap<String, Box<dyn Any>>,
}

impl Request {
    pub(crate) fn new(
        p: Parsed,
        conn: Rc<RefCell<Conn>>,
        remote: Option<SocketAddr>,
        _local: Option<SocketAddr>,
    ) -> Self {
        Request {
            method: p.method,
            original_uri: p.uri.clone(),
            uri: p.uri,
            query: p.query,
            servlet_path: String::new(),
            protocol: if p.protocol.is_empty() { "HTTP/0.9".into() } else { p.protocol },
            headers: p.headers,
            remote,
            server_name: p.server_name,
            server_port: p.server_port,
            vars: Vec::new(),
            best_pattern: None,
            params: None,
            body: None,
            conn,
            attributes: HashMap::new(),
        }
    }

    pub fn method(&self) -> &str {
        &self.method
    }

    /// `getRequestURI`: the target's path as sent, %-escapes and path parameters in it; during a forward, the
    /// forward's path.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The target's path as the client sent it, whatever is dispatched.
    pub fn original_uri(&self) -> &str {
        &self.original_uri
    }

    /// `getQueryString`, as sent.
    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// `getServletPath`: the target's path without path parameters, %-decoded and normalised.
    pub fn servlet_path(&self) -> &str {
        &self.servlet_path
    }

    /// `getProtocol`.
    pub fn protocol(&self) -> &str {
        &self.protocol
    }

    /// `getServerName`: the Host header's host, else the connection's local address.
    pub fn server_name(&self) -> &str {
        &self.server_name
    }

    /// `getServerPort`: the Host header's port, else the connection's local port.
    pub fn server_port(&self) -> u16 {
        self.server_port
    }

    /// `getRemoteAddr`.
    /// `getRemoteAddr`'s address and port, as the connection has them.
    pub fn remote(&self) -> Option<SocketAddr> {
        self.remote
    }

    pub fn remote_addr(&self) -> String {
        self.remote.map(|a| a.ip().to_string()).unwrap_or_default()
    }

    /// `getHeader`: the first value of the name, any case; each value its bytes read as Latin-1.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// `getHeaders`: every value of the name, in order.
    pub fn headers(&self, name: &str) -> Vec<&str> {
        self.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()).collect()
    }

    /// `getHeaderNames`: each name once, as first spelled.
    pub fn header_names(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for (n, _) in &self.headers {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                out.push(n);
            }
        }
        out
    }

    pub fn content_type(&self) -> Option<&str> {
        self.header("Content-Type")
    }

    /// A path variable of the mapping, %-decoded.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.vars.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// The pattern of the mapping that took the request (`BEST_MATCHING_PATTERN_ATTRIBUTE`).
    pub fn best_pattern(&self) -> Option<&str> {
        self.best_pattern.as_deref()
    }

    /// `getParameterMap`: the query's parameters, read on first use. A query Tomcat cannot read fails the request
    /// with 400 (StandardWrapperValve.java:204), as its `InvalidParameterException` does.
    pub fn params(&mut self) -> Result<&[(String, Vec<String>)], Failure> {
        if self.params.is_none() {
            let mut p = Vec::new();
            let r = match &self.query {
                Some(q) => uri::parse_query(q.as_bytes(), &mut p).map(|_| p),
                None => Ok(p),
            };
            self.params = Some(r);
        }
        match self.params.as_ref().expect("read above") {
            Ok(p) => Ok(p),
            Err(_) => Err(Failure::Thrown(400)),
        }
    }

    /// `getParameter`: the first value of the name.
    pub fn param(&mut self, name: &str) -> Result<Option<&str>, Failure> {
        let p = self.params()?;
        Ok(p.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.first()).map(String::as_str))
    }

    /// `getCookies`, each as its name and value.
    pub fn cookies(&self) -> Vec<(String, String)> {
        uri::parse_cookies(self.headers("Cookie").into_iter())
    }

    /// The body, read whole on first use; a body that breaks off or is malformed fails with 400, as Spring answers an
    /// unreadable `@RequestBody`, one past [`connector::MAX_BODY`] with 413, and either ends the connection.
    pub fn body(&mut self) -> Result<&[u8], Failure> {
        self.body_within(connector::MAX_BODY)
    }

    /// [`Request::body`], 413 past `most` bytes.
    pub fn body_within(&mut self, most: u64) -> Result<&[u8], Failure> {
        if self.body.is_none() {
            self.body = Some(self.conn.borrow_mut().read_body(most.min(connector::MAX_BODY)));
        }
        match self.body.as_ref().expect("read above") {
            Some(b) => Ok(b),
            None if self.conn.borrow().body_too_large => Err(Failure::status(413)),
            None => Err(Failure::status(400)),
        }
    }

    /// `setAttribute`.
    pub fn set_attribute<T: Any>(&mut self, name: &str, value: T) {
        self.attributes.insert(name.to_string(), Box::new(value));
    }

    /// `getAttribute`.
    pub fn attribute<T: Any>(&self, name: &str) -> Option<&T> {
        self.attributes.get(name).and_then(|a| a.downcast_ref())
    }
}
