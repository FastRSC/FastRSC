//! What Tomcat makes of a request's target and headers before a servlet sees them: the character classes of its
//! parser (HttpParser.java:95-160), the path a servlet is given (CoyoteAdapter.java:555, `postParseRequest`: path
//! parameters cut, %-decoded, normalised), the query's parameters (Parameters.java:204), the cookies
//! (Rfc6265CookieProcessor), the `Host` header (Host.java), and the URL patterns a filter is mapped by (the servlet
//! specification's, as ApplicationFilterFactory.java matches them).

/// RFC 9110's `tchar`, by HttpParser.java's `IS_TOKEN`.
pub fn is_token(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
}

/// HttpParser.java's `IS_CONTROL`: 0-31 and 127.
pub fn is_control(c: u8) -> bool {
    c < 0x20 || c == 0x7f
}

/// The characters of a request line's protocol (HttpParser.java's `IS_HTTP_PROTOCOL`).
pub fn is_http_protocol(c: u8) -> bool {
    matches!(c, b'H' | b'T' | b'P' | b'/' | b'.') || c.is_ascii_digit()
}

fn is_unreserved(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~')
}

fn is_subdelim(c: u8) -> bool {
    matches!(c, b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=')
}

/// HttpParser.java's `IS_USERINFO`.
pub fn is_userinfo(c: u8) -> bool {
    is_unreserved(c) || c == b'%' || is_subdelim(c) || c == b':'
}

/// A byte that may not appear in a request line's target before its `?` (`IS_NOT_REQUEST_TARGET`); every byte
/// from 0x80 is one.
pub fn is_not_request_target(c: u8) -> bool {
    c >= 0x80 || is_control(c) || b" \"#<>\\^`{|}".contains(&c)
}

/// A byte a target's path may hold (`IS_ABSOLUTEPATH_RELAXED`, no characters relaxed).
pub fn is_absolute_path(c: u8) -> bool {
    c < 0x80 && (is_userinfo(c) || c == b'@' || c == b'/')
}

/// A byte a target's query may hold (`IS_QUERY_RELAXED`).
pub fn is_query(c: u8) -> bool {
    is_absolute_path(c) || c == b'?'
}

/// The path a servlet is given (`getServletPath()` under the `/` mapping) for a target's path, or none where
/// Tomcat answers 400 itself: path parameters cut (CoyoteAdapter.java:887), %-decoded with `%2F` refused and `%5C`
/// decoded (Connector.java:293-299, UDecoder.java's `convert`), a backslash or a NUL refused (Connector.java:131),
/// normalised (CoyoteAdapter.java:1110), and read as UTF-8, malformed input refused (CoyoteAdapter.java:1044).
pub fn servlet_path(raw: &[u8]) -> Option<String> {
    let cut = cut_path_parameters(raw);
    let decoded = decode_path(&cut)?;
    let normal = normalize(decoded)?;
    String::from_utf8(normal).ok()
}

/// CoyoteAdapter.java:887: each `;` up to the next `;` or `/` removed.
pub fn cut_path_parameters(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b';' {
            i += 1;
            while i < raw.len() && raw[i] != b';' && raw[i] != b'/' {
                i += 1;
            }
            continue;
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

fn decode_path(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len());
    let mut j = 0;
    while j < b.len() {
        if b[j] != b'%' {
            out.push(b[j]);
            j += 1;
            continue;
        }
        if j + 2 >= b.len() {
            return None;
        }
        let v = hex(b[j + 1])? * 16 + hex(b[j + 2])?;
        if v == b'/' {
            return None;
        }
        out.push(v);
        j += 3;
    }
    Some(out)
}

fn normalize(mut b: Vec<u8>) -> Option<Vec<u8>> {
    if b.is_empty() || (b[0] != b'/' && b[0] != b'\\') {
        return None;
    }
    if b.iter().any(|&c| c == b'\\' || c == 0) {
        return None;
    }
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'/' && b[i + 1] == b'/' {
            b.remove(i + 1);
        } else {
            i += 1;
        }
    }
    let n = b.len();
    let mut appended = false;
    if n >= 2 && b[n - 1] == b'.' && (b[n - 2] == b'/' || (b[n - 2] == b'.' && n >= 3 && b[n - 3] == b'/')) {
        b.push(b'/');
        appended = true;
    }
    while let Some(at) = find(&b, b"/./", 0) {
        b.drain(at..at + 2);
    }
    let mut from = 0;
    while let Some(at) = find(&b, b"/../", from) {
        if at == 0 {
            return None;
        }
        let prev = b[..at].iter().rposition(|&c| c == b'/').unwrap_or(0);
        b.drain(prev..at + 3);
        from = prev;
    }
    if appended && b.len() > 1 && b[b.len() - 1] == b'/' {
        b.pop();
    }
    Some(b)
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// Why a query's parameters could not be read: Tomcat's `InvalidParameterException`, which reaches the container
/// unhandled and is answered 400 (StandardWrapperValve.java:204).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadParameters;

/// The most parameters Tomcat reads from a request (Spring Boot's `server.tomcat.max-parameter-count`).
const MAX_PARAMETERS: usize = 1000;

/// A query's parameters as `getParameterMap()` gives them, Parameters.java:204: `&`-separated, `name=value`, a name
/// alone having the value `""`, an empty piece skipped but an empty name with a value refused, `+` a space and
/// `%XX` a byte, the bytes read as UTF-8 with malformed input refused; a name's values in the order given, the names
/// in the order first given.
pub fn parse_query(query: &[u8], into: &mut Vec<(String, Vec<String>)>) -> Result<(), BadParameters> {
    let mut count = into.iter().map(|(_, v)| v.len()).sum::<usize>();
    for piece in query.split(|&c| c == b'&') {
        let (name, value) = match piece.iter().position(|&c| c == b'=') {
            Some(i) => (&piece[..i], Some(&piece[i + 1..])),
            None => (piece, None),
        };
        if name.is_empty() {
            if value.is_none() {
                continue;
            }
            return Err(BadParameters);
        }
        let name = decode_form(name)?;
        let value = match value {
            Some(v) => decode_form(v)?,
            None => String::new(),
        };
        count += 1;
        if count > MAX_PARAMETERS {
            return Err(BadParameters);
        }
        match into.iter_mut().find(|(n, _)| *n == name) {
            Some((_, values)) => values.push(value),
            None => into.push((name, vec![value])),
        }
    }
    Ok(())
}

fn decode_form(b: &[u8]) -> Result<String, BadParameters> {
    let mut out = Vec::with_capacity(b.len());
    let mut j = 0;
    while j < b.len() {
        match b[j] {
            b'+' => {
                out.push(b' ');
                j += 1;
            }
            b'%' => {
                let h = b.get(j + 1).and_then(|&c| hex(c)).ok_or(BadParameters)?;
                let l = b.get(j + 2).and_then(|&c| hex(c)).ok_or(BadParameters)?;
                out.push(h * 16 + l);
                j += 3;
            }
            c => {
                out.push(c);
                j += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| BadParameters)
}

/// The cookies of a request's `Cookie` headers, as `getCookies()` gives them (Rfc6265CookieProcessor): each header
/// split at `;`, a pair `name=value` or a name alone (value `""`), a quoted value kept with its quotes, white space
/// around each trimmed; a pair whose name is no token skipped.
pub fn parse_cookies<'h>(headers: impl Iterator<Item = &'h str>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for h in headers {
        for pair in h.split(';') {
            let pair = pair.trim_matches(|c| c == ' ' || c == '\t');
            if pair.is_empty() {
                continue;
            }
            let (name, value) = match pair.find('=') {
                Some(i) => (pair[..i].trim_end(), pair[i + 1..].trim_start()),
                None => (pair, ""),
            };
            if name.is_empty() || !name.bytes().all(is_token) {
                continue;
            }
            out.push((name.to_string(), value.to_string()));
        }
    }
    out
}

/// A `Host` header's name and port (Host.java), or none where Tomcat answers 400: a bracketed IPv6 literal or a name
/// of unreserved, sub-delimiter and `%` characters, then an optional `:` and decimal port.
pub fn parse_host(host: &str) -> Option<(String, Option<u16>)> {
    let (name, rest) = if let Some(r) = host.strip_prefix('[') {
        let end = r.find(']')?;
        (&host[..end + 2], &r[end + 1..])
    } else {
        let end = host.find(':').unwrap_or(host.len());
        let name = &host[..end];
        if !name.bytes().all(|c| is_unreserved(c) || is_subdelim(c) || c == b'%') {
            return None;
        }
        (name, &host[end..])
    };
    let port = match rest.strip_prefix(':') {
        None if rest.is_empty() => None,
        None => return None,
        Some("") => None,
        Some(p) => Some(p.parse::<u16>().ok().filter(|_| p.bytes().all(|c| c.is_ascii_digit()))?),
    };
    Some((name.to_string(), port))
}

/// Whether a servlet URL pattern maps `path` (a request's servlet path): `/*` all, `/a/*` `/a` and below it,
/// `*.ext` a last segment ending `.ext`, anything else that path exactly.
pub fn url_pattern_matches(pattern: &str, path: &str) -> bool {
    if pattern == "/*" || pattern == "/" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix("/*") {
        return path == prefix || path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/');
    }
    if let Some(ext) = pattern.strip_prefix("*.") {
        let last = path.rsplit('/').next().unwrap_or("");
        return last.rsplit_once('.').is_some_and(|(_, e)| e == ext);
    }
    pattern == path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servlet_paths() {
        assert_eq!(servlet_path(b"/api;x=1/probe/map;j=2").as_deref(), Some("/api/probe/map"));
        assert_eq!(servlet_path(b"/a/%2E%2E/b").as_deref(), Some("/b"));
        assert_eq!(servlet_path(b"/a/./b//c/.").as_deref(), Some("/a/b/c"));
        assert_eq!(servlet_path(b"/caf%C3%A9").as_deref(), Some("/caf\u{e9}"));
        assert_eq!(servlet_path(b"/../a"), None);
        assert_eq!(servlet_path(b"/a%2Fb"), None);
        assert_eq!(servlet_path(b"/a%5Cb"), None);
        assert_eq!(servlet_path(b"/a%00b"), None);
        assert_eq!(servlet_path(b"/%E9"), None);
        assert_eq!(servlet_path(b"/a%2"), None);
    }

    #[test]
    fn queries() {
        let mut p = Vec::new();
        parse_query(b"a=1&b=%20x&a=2&c&&g=a+b", &mut p).unwrap();
        assert_eq!(
            p,
            [
                ("a".to_string(), vec!["1".to_string(), "2".to_string()]),
                ("b".to_string(), vec![" x".to_string()]),
                ("c".to_string(), vec![String::new()]),
                ("g".to_string(), vec!["a b".to_string()]),
            ]
        );
        assert!(parse_query(b"a=1&=d", &mut Vec::new()).is_err());
        assert!(parse_query(b"f=%E9", &mut Vec::new()).is_err());
        assert!(parse_query(b"f=%ZZ", &mut Vec::new()).is_err());
    }
}
