//! `java.net.URI`'s parser (`new URI(String)`, `URI.create`): RFC 2396 with the JDK's deviations, the components as its
//! raw accessors give them, and `URISyntaxException`'s message, reason and index for a string it refuses. Positions
//! are UTF-16 units, as Java's.

use crate::character;
use crate::number;

/// A parsed URI: its components as written, none for one it does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uri {
    string: String,
    scheme: Option<String>,
    scheme_specific_part: Option<String>,
    authority: Option<String>,
    user_info: Option<String>,
    host: Option<String>,
    port: i32,
    path: Option<String>,
    query: Option<String>,
    fragment: Option<String>,
}

/// `URISyntaxException`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UriSyntaxError {
    /// The string refused, as the JDK's exception text writes it: without leading, trailing and repeated spaces.
    pub input: String,
    pub reason: String,
    /// The UTF-16 position it failed at; -1 for none.
    pub index: i32,
}

impl UriSyntaxError {
    /// `getMessage()`: the reason, ` at index <i>` when there is one, `: ` and the input.
    pub fn message(&self) -> String {
        if self.index > -1 {
            format!("{} at index {}: {}", self.reason, self.index, self.input)
        } else {
            format!("{}: {}", self.reason, self.input)
        }
    }
}

impl std::fmt::Display for UriSyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for UriSyntaxError {}

impl Uri {
    /// `new URI(s)`.
    pub fn parse(s: &str) -> Result<Uri, UriSyntaxError> {
        let mut p = Parser::new(s);
        p.parse(false)?;
        Ok(p.uri)
    }

    /// `getScheme()`.
    pub fn scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// `getRawSchemeSpecificPart()`.
    pub fn raw_scheme_specific_part(&self) -> &str {
        match &self.scheme_specific_part {
            Some(s) => s,
            None => self.raw_ssp_of_hierarchical(),
        }
    }

    // `URI.java:1238`: what lies between the scheme's ':' and the fragment's '#'.
    fn raw_ssp_of_hierarchical(&self) -> &str {
        let start = self.scheme.as_ref().map_or(0, |s| s.len() + 1);
        let end = match &self.fragment {
            Some(f) => self.string.len() - f.len() - 1,
            None => self.string.len(),
        };
        &self.string[start..end]
    }

    /// `getRawAuthority()`.
    pub fn raw_authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// `getRawUserInfo()`.
    pub fn raw_user_info(&self) -> Option<&str> {
        self.user_info.as_deref()
    }

    /// `getHost()`: an IPv6 literal with its brackets.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// `getPort()`: -1 for none.
    pub fn port(&self) -> i32 {
        self.port
    }

    /// `getRawPath()`.
    pub fn raw_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// `getRawQuery()`.
    pub fn raw_query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// `getRawFragment()`.
    pub fn raw_fragment(&self) -> Option<&str> {
        self.fragment.as_deref()
    }

    /// `isOpaque()`.
    pub fn is_opaque(&self) -> bool {
        self.path.is_none()
    }
}

/// `toString()` of a parsed URI: the string it was parsed from.
impl std::fmt::Display for Uri {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.string)
    }
}

// The character classes of `URI.java:2683`, as its masks: bit c of the low mask for c < 64, bit c - 64 of the high one
// for c < 128.
const L_DIGIT: u64 = 0x3FF000000000000;
const H_DIGIT: u64 = 0;
const L_UPALPHA: u64 = 0;
const H_UPALPHA: u64 = 0x7FFFFFE;
const L_LOWALPHA: u64 = 0;
const H_LOWALPHA: u64 = 0x7FFFFFE00000000;
const L_ALPHA: u64 = L_LOWALPHA | L_UPALPHA;
const H_ALPHA: u64 = H_LOWALPHA | H_UPALPHA;
const L_ALPHANUM: u64 = L_DIGIT | L_ALPHA;
const H_ALPHANUM: u64 = H_DIGIT | H_ALPHA;
const L_HEX: u64 = L_DIGIT;
const H_HEX: u64 = 0x7E0000007E;
const L_MARK: u64 = 0x678200000000;
const H_MARK: u64 = 0x4000000080000000;
const L_UNRESERVED: u64 = L_ALPHANUM | L_MARK;
const H_UNRESERVED: u64 = H_ALPHANUM | H_MARK;
const L_RESERVED: u64 = 0xAC00985000000000;
const H_RESERVED: u64 = 0x28000001;
const L_ESCAPED: u64 = 1;
const H_ESCAPED: u64 = 0;
const L_URIC: u64 = L_RESERVED | L_UNRESERVED | L_ESCAPED;
const H_URIC: u64 = H_RESERVED | H_UNRESERVED | H_ESCAPED;
const L_PCHAR: u64 = L_UNRESERVED | L_ESCAPED | 0x2400185000000000;
const H_PCHAR: u64 = H_UNRESERVED | H_ESCAPED | 0x1;
const L_PATH: u64 = L_PCHAR | 0x800800000000000;
const H_PATH: u64 = H_PCHAR;
const L_DASH: u64 = 0x200000000000;
const H_DASH: u64 = 0;
const L_DOT: u64 = 0x400000000000;
const H_DOT: u64 = 0;
const L_USERINFO: u64 = L_UNRESERVED | L_ESCAPED | 0x2C00185000000000;
const H_USERINFO: u64 = H_UNRESERVED | H_ESCAPED;
const L_REG_NAME: u64 = L_UNRESERVED | L_ESCAPED | 0x2C00185000000000;
const H_REG_NAME: u64 = H_UNRESERVED | H_ESCAPED | 0x1;
const L_SERVER: u64 = L_USERINFO | L_ALPHANUM | L_DASH | 0x400400000000000;
const H_SERVER: u64 = H_USERINFO | H_ALPHANUM | H_DASH | 0x28000001;
const L_SERVER_PERCENT: u64 = L_SERVER | 0x2000000000;
const H_SERVER_PERCENT: u64 = H_SERVER;
const L_SCHEME: u64 = L_ALPHA | L_DIGIT | 0x680000000000;
const H_SCHEME: u64 = H_ALPHA | H_DIGIT;
const L_SCOPE_ID: u64 = L_ALPHANUM | 0x400000000000;
const H_SCOPE_ID: u64 = H_ALPHANUM | 0x80000000;

fn matches(c: u16, low: u64, high: u64) -> bool {
    if c == 0 {
        return false;
    }
    if c < 64 {
        return (1u64 << c) & low != 0;
    }
    if c < 128 {
        return (1u64 << (c - 64)) & high != 0;
    }
    false
}

type Parsed<T> = Result<T, UriSyntaxError>;

/// `URI.Parser` (`URI.java:2988`), over the input's UTF-16 units.
struct Parser {
    input: Vec<u16>,
    text: String,
    require_server_authority: bool,
    ipv6_byte_count: i32,
    uri: Uri,
}

impl Parser {
    fn new(s: &str) -> Parser {
        Parser {
            input: s.encode_utf16().collect(),
            text: exception_text(s),
            require_server_authority: false,
            ipv6_byte_count: 0,
            uri: Uri {
                string: s.to_string(),
                scheme: None,
                scheme_specific_part: None,
                authority: None,
                user_info: None,
                host: None,
                port: -1,
                path: None,
                query: None,
                fragment: None,
            },
        }
    }

    fn substring(&self, start: usize, end: usize) -> String {
        String::from_utf16(&self.input[start..end]).expect("a substring between two ASCII positions")
    }

    fn fail<T>(&self, reason: impl Into<String>, p: Option<usize>) -> Parsed<T> {
        Err(UriSyntaxError { input: self.text.clone(), reason: reason.into(), index: p.map_or(-1, |p| p as i32) })
    }

    fn fail_expecting<T>(&self, expected: &str, p: usize) -> Parsed<T> {
        self.fail(format!("Expected {expected}"), Some(p))
    }

    fn at(&self, start: usize, end: usize, c: u8) -> bool {
        start < end && self.input[start] == u16::from(c)
    }

    fn at_str(&self, start: usize, end: usize, s: &str) -> bool {
        let s = s.as_bytes();
        if s.len() > end.saturating_sub(start) {
            return false;
        }
        s.iter().enumerate().all(|(i, &b)| self.input[start + i] == u16::from(b))
    }

    fn scan_char(&self, start: usize, end: usize, c: u8) -> usize {
        if start < end && self.input[start] == u16::from(c) { start + 1 } else { start }
    }

    /// The first position from `start` holding one of `stop`, or `end`; none for one of `err` before it.
    fn scan_err(&self, start: usize, end: usize, err: &str, stop: &str) -> Option<usize> {
        let mut p = start;
        while p < end {
            let c = self.input[p];
            if err.encode_utf16().any(|e| e == c) {
                return None;
            }
            if stop.encode_utf16().any(|s| s == c) {
                break;
            }
            p += 1;
        }
        Some(p)
    }

    fn scan_stop(&self, start: usize, end: usize, stop: &str) -> usize {
        let mut p = start;
        while p < end && !stop.encode_utf16().any(|s| s == self.input[p]) {
            p += 1;
        }
        p
    }

    fn scan_escape(&self, start: usize, n: usize, first: u16) -> Parsed<usize> {
        let p = start;
        let c = first;
        if c == u16::from(b'%') {
            if p + 3 <= n && matches(self.input[p + 1], L_HEX, H_HEX) && matches(self.input[p + 2], L_HEX, H_HEX) {
                return Ok(p + 3);
            }
            return self.fail("Malformed escape pair", Some(p));
        } else if c > 128 && !character::is_space_char(u32::from(c)) && !is_iso_control(c) {
            return Ok(p + 1);
        }
        Ok(p)
    }

    fn scan_mask(&self, start: usize, n: usize, low: u64, high: u64) -> Parsed<usize> {
        let mut p = start;
        while p < n {
            let c = self.input[p];
            if matches(c, low, high) {
                p += 1;
                continue;
            }
            if low & L_ESCAPED != 0 {
                let q = self.scan_escape(p, n, c)?;
                if q > p {
                    p = q;
                    continue;
                }
            }
            break;
        }
        Ok(p)
    }

    fn check_chars(&self, start: usize, end: usize, low: u64, high: u64, what: &str) -> Parsed<()> {
        let p = self.scan_mask(start, end, low, high)?;
        if p < end {
            return self.fail(format!("Illegal character in {what}"), Some(p));
        }
        Ok(())
    }

    fn check_char(&self, p: usize, low: u64, high: u64, what: &str) -> Parsed<()> {
        self.check_chars(p, p + 1, low, high, what)
    }

    /// `URI.java:3197`.
    fn parse(&mut self, rsa: bool) -> Parsed<()> {
        self.require_server_authority = rsa;
        let n = self.input.len();
        let scanned = self.scan_err(0, n, "/?#", ":");
        let mut p;
        match scanned {
            Some(sp) if self.at(sp, n, b':') => {
                p = sp;
                if p == 0 {
                    return self.fail_expecting("scheme name", 0);
                }
                self.check_char(0, L_ALPHA, H_ALPHA, "scheme name")?;
                self.check_chars(1, p, L_SCHEME, H_SCHEME, "scheme name")?;
                self.uri.scheme = Some(self.substring(0, p));
                p += 1;
                if self.at(p, n, b'/') {
                    p = self.parse_hierarchical(p, n)?;
                } else {
                    let q = self.scan_stop(p, n, "#");
                    if q <= p {
                        return self.fail_expecting("scheme-specific part", p);
                    }
                    self.check_chars(p, q, L_URIC, H_URIC, "opaque part")?;
                    self.uri.scheme_specific_part = Some(self.substring(p, q));
                    p = q;
                }
            }
            _ => p = self.parse_hierarchical(0, n)?,
        }
        if self.at(p, n, b'#') {
            self.check_chars(p + 1, n, L_URIC, H_URIC, "fragment")?;
            self.uri.fragment = Some(self.substring(p + 1, n));
            p = n;
        }
        if p < n {
            return self.fail("end of URI", Some(p));
        }
        Ok(())
    }

    /// `URI.java:3245`: `[//authority]<path>[?<query>]`, an empty authority allowed before a path, query or fragment.
    fn parse_hierarchical(&mut self, start: usize, n: usize) -> Parsed<usize> {
        let mut p = start;
        if self.at(p, n, b'/') && self.at(p + 1, n, b'/') {
            p += 2;
            let q = self.scan_stop(p, n, "/?#");
            if q > p {
                p = self.parse_authority(p, q)?;
            } else if q >= n {
                return self.fail_expecting("authority", p);
            }
        }
        let q = self.scan_stop(p, n, "?#");
        self.check_chars(p, q, L_PATH, H_PATH, "path")?;
        self.uri.path = Some(self.substring(p, q));
        p = q;
        if self.at(p, n, b'?') {
            p += 1;
            let q = self.scan_stop(p, n, "#");
            self.check_chars(p, q, L_URIC, H_URIC, "query")?;
            self.uri.query = Some(self.substring(p, q));
            p = q;
        }
        Ok(p)
    }

    /// `URI.java:3282`: a server-based authority if the whole of it parses as one, else a registry name.
    fn parse_authority(&mut self, start: usize, n: usize) -> Parsed<usize> {
        let p = start;
        let mut q = p;
        let mut ex = None;
        let server_chars = if self.scan_stop(p, n, "]") > p {
            self.scan_mask(p, n, L_SERVER_PERCENT, H_SERVER_PERCENT)? == n
        } else {
            self.scan_mask(p, n, L_SERVER, H_SERVER)? == n
        };
        let qreg = self.scan_mask(p, n, L_REG_NAME, H_REG_NAME)?;
        let reg_chars = qreg == n;
        if reg_chars && !server_chars {
            self.uri.authority = Some(self.substring(p, n));
            return Ok(n);
        }
        let skip_parse_exception = !self.require_server_authority && reg_chars;
        if server_chars {
            match self.parse_server(p, n, skip_parse_exception) {
                Ok(end) => {
                    q = end;
                    if q < n {
                        if skip_parse_exception {
                            self.uri.user_info = None;
                            self.uri.host = None;
                            self.uri.port = -1;
                            q = p;
                        } else {
                            return self.fail_expecting("end of authority", q);
                        }
                    } else {
                        self.uri.authority = Some(self.substring(p, n));
                    }
                }
                Err(x) => {
                    self.uri.user_info = None;
                    self.uri.host = None;
                    self.uri.port = -1;
                    if self.require_server_authority {
                        return Err(x);
                    }
                    ex = Some(x);
                    q = p;
                }
            }
        }
        if q < n {
            if reg_chars {
                self.uri.authority = Some(self.substring(p, n));
            } else if let Some(x) = ex {
                return Err(x);
            } else {
                return self.fail("Illegal character in authority", Some(if server_chars { q } else { qreg }));
            }
        }
        Ok(n)
    }

    /// `URI.java:3367`: `[<userinfo>@]<host>[:<port>]`.
    fn parse_server(&mut self, start: usize, n: usize, skip_parse_exception: bool) -> Parsed<usize> {
        let mut p = start;
        if let Some(q) = self.scan_err(p, n, "/?#", "@")
            && q >= p
            && self.at(q, n, b'@')
        {
            self.check_chars(p, q, L_USERINFO, H_USERINFO, "user info")?;
            self.uri.user_info = Some(self.substring(p, q));
            p = q + 1;
        }
        if self.at(p, n, b'[') {
            p += 1;
            let q = self.scan_err(p, n, "/?#", "]");
            match q {
                Some(q) if q > p && self.at(q, n, b']') => {
                    let r = self.scan_stop(p, q, "%");
                    if r > p {
                        self.parse_ipv6_reference(p, r)?;
                        if r + 1 == q {
                            return self.fail("scope id expected", None);
                        }
                        self.check_chars(r + 1, q, L_SCOPE_ID, H_SCOPE_ID, "scope id")?;
                    } else {
                        self.parse_ipv6_reference(p, q)?;
                    }
                    self.uri.host = Some(self.substring(p - 1, q + 1));
                    p = q + 1;
                }
                // Java's q is -1 for a '/', '?' or '#' before the ']': its index reads as -1.
                Some(q) => return self.fail_expecting_at("closing bracket for IPv6 address", q as i32),
                None => return self.fail_expecting_at("closing bracket for IPv6 address", -1),
            }
        } else {
            let mut q = self.parse_ipv4_address(p, n);
            if q <= p as i64 {
                q = self.parse_hostname(p, n, skip_parse_exception)? as i64;
            }
            p = q as usize;
        }
        if self.at(p, n, b':') {
            p += 1;
            let q = self.scan_stop(p, n, "/");
            if q > p {
                self.check_chars(p, q, L_DIGIT, H_DIGIT, "port number")?;
                match number::parse_int(&self.substring(p, q), 10) {
                    Ok(port) => self.uri.port = port,
                    Err(_) => return self.fail("Malformed port number", Some(p)),
                }
                p = q;
            }
        } else if p < n && skip_parse_exception {
            return Ok(p);
        }
        if p < n {
            return self.fail_expecting("port number", p);
        }
        Ok(p)
    }

    fn fail_expecting_at<T>(&self, expected: &str, p: i32) -> Parsed<T> {
        Err(UriSyntaxError { input: self.text.clone(), reason: format!("Expected {expected}"), index: p })
    }

    /// `URI.java:3436`: the end of a decimal byte from `start`, or `start` for none.
    fn scan_byte(&self, start: usize, n: usize) -> Parsed<usize> {
        let p = start;
        let q = self.scan_mask(p, n, L_DIGIT, H_DIGIT)?;
        if q <= p {
            return Ok(q);
        }
        let mut i = p;
        loop {
            let j = self.scan_char(i, q, b'0');
            if j > i {
                i = j;
            } else {
                break;
            }
        }
        let significant = q - i;
        if significant < 3 {
            return Ok(q);
        }
        if significant > 3 {
            return Ok(p);
        }
        if number::parse_int(&self.substring(p, q), 10).map_or(true, |b| b > 255) {
            return Ok(p);
        }
        Ok(q)
    }

    /// `URI.java:3474`: the end of a dotted quad from `start`; -1 for none.
    fn scan_ipv4_address(&self, start: usize, n: usize, strict: bool) -> Parsed<i64> {
        let mut p = start;
        let m = self.scan_mask(p, n, L_DIGIT | L_DOT, H_DIGIT | H_DOT)?;
        if m <= p || (strict && m != n) {
            return Ok(-1);
        }
        let mut q;
        'quad: {
            q = self.scan_byte(p, m)?;
            if q <= p {
                break 'quad;
            }
            p = q;
            for _ in 0..3 {
                q = self.scan_char(p, m, b'.');
                if q <= p {
                    break 'quad;
                }
                p = q;
                q = self.scan_byte(p, m)?;
                if q <= p {
                    break 'quad;
                }
                p = q;
            }
            if q < m {
                break 'quad;
            }
            return Ok(q as i64);
        }
        if strict {
            return self.fail("Malformed IPv4 address", Some(q));
        }
        Ok(-1)
    }

    fn take_ipv4_address(&self, start: usize, n: usize, expected: &str) -> Parsed<usize> {
        let p = self.scan_ipv4_address(start, n, true)?;
        if p <= start as i64 {
            return self.fail_expecting(expected, start);
        }
        Ok(p as usize)
    }

    /// `URI.java:3515`: the host's end when a dotted quad is all of it (or is followed by a port); -1 for none.
    fn parse_ipv4_address(&mut self, start: usize, n: usize) -> i64 {
        let Ok(p) = self.scan_ipv4_address(start, n, false) else { return -1 };
        if p == -1 {
            return p;
        }
        let pu = p as usize;
        if p > start as i64 && pu < n && self.input[pu] != u16::from(b':') {
            return -1;
        }
        if p > start as i64 {
            self.uri.host = Some(self.substring(start, pu));
        }
        p
    }

    /// `URI.java:3547`: `hostname = domainlabel [ "." ] | 1*( domainlabel "." ) toplabel [ "." ]`.
    fn parse_hostname(&mut self, start: usize, n: usize, skip_parse_exception: bool) -> Parsed<usize> {
        let mut p = start;
        let mut l: Option<usize> = None;
        loop {
            let q = self.scan_mask(p, n, L_ALPHANUM, H_ALPHANUM)?;
            if q <= p {
                break;
            }
            l = Some(p);
            p = q;
            let q = self.scan_mask(p, n, L_ALPHANUM | L_DASH, H_ALPHANUM | H_DASH)?;
            if q > p {
                if self.input[q - 1] == u16::from(b'-') {
                    return self.fail("Illegal character in hostname", Some(q - 1));
                }
                p = q;
            }
            let q = self.scan_char(p, n, b'.');
            if q <= p {
                break;
            }
            p = q;
            if p >= n {
                break;
            }
        }
        if p < n && !self.at(p, n, b':') {
            if skip_parse_exception {
                return Ok(p);
            }
            return self.fail("Illegal character in hostname", Some(p));
        }
        let Some(l) = l else { return self.fail_expecting("hostname", start) };
        if l > start && !matches(self.input[l], L_ALPHA, H_ALPHA) {
            return self.fail("Illegal character in hostname", Some(l));
        }
        self.uri.host = Some(self.substring(start, p));
        Ok(p)
    }

    /// `URI.java:3636`.
    fn parse_ipv6_reference(&mut self, start: usize, n: usize) -> Parsed<usize> {
        let mut p = start;
        let mut compressed_zeros = false;
        let q = self.scan_hex_seq(p, n)?;
        if q > p as i64 {
            p = q as usize;
            if self.at_str(p, n, "::") {
                compressed_zeros = true;
                p = self.scan_hex_post(p + 2, n)?;
            } else if self.at(p, n, b':') {
                p = self.take_ipv4_address(p + 1, n, "IPv4 address")?;
                self.ipv6_byte_count += 4;
            }
        } else if self.at_str(p, n, "::") {
            compressed_zeros = true;
            p = self.scan_hex_post(p + 2, n)?;
        }
        if p < n {
            return self.fail("Malformed IPv6 address", Some(start));
        }
        if self.ipv6_byte_count > 16 {
            return self.fail("IPv6 address too long", Some(start));
        }
        if !compressed_zeros && self.ipv6_byte_count < 16 {
            return self.fail("IPv6 address too short", Some(start));
        }
        if compressed_zeros && self.ipv6_byte_count == 16 {
            return self.fail("Malformed IPv6 address", Some(start));
        }
        Ok(p)
    }

    fn scan_hex_post(&mut self, start: usize, n: usize) -> Parsed<usize> {
        let mut p = start;
        if p == n {
            return Ok(p);
        }
        let q = self.scan_hex_seq(p, n)?;
        if q > p as i64 {
            p = q as usize;
            if self.at(p, n, b':') {
                p += 1;
                p = self.take_ipv4_address(p, n, "hex digits or IPv4 address")?;
                self.ipv6_byte_count += 4;
            }
        } else {
            p = self.take_ipv4_address(p, n, "hex digits or IPv4 address")?;
            self.ipv6_byte_count += 4;
        }
        Ok(p)
    }

    /// `URI.java:3720`: the end of `hex4 *( ":" hex4 )`; -1 for none, or for an IPv4 address's start.
    fn scan_hex_seq(&mut self, start: usize, n: usize) -> Parsed<i64> {
        let mut p = start;
        let q = self.scan_mask(p, n, L_HEX, H_HEX)?;
        if q <= p {
            return Ok(-1);
        }
        if self.at(q, n, b'.') {
            return Ok(-1);
        }
        if q > p + 4 {
            return self.fail("IPv6 hexadecimal digit sequence too long", Some(p));
        }
        self.ipv6_byte_count += 2;
        p = q;
        while p < n {
            if !self.at(p, n, b':') {
                break;
            }
            if self.at(p + 1, n, b':') {
                break;
            }
            p += 1;
            let q = self.scan_mask(p, n, L_HEX, H_HEX)?;
            if q <= p {
                return self.fail_expecting("digits for an IPv6 address", p);
            }
            if self.at(q, n, b'.') {
                p -= 1;
                break;
            }
            if q > p + 4 {
                return self.fail("IPv6 hexadecimal digit sequence too long", Some(p));
            }
            self.ipv6_byte_count += 2;
            p = q;
        }
        Ok(p as i64)
    }
}

/// `Exceptions.trim` (`jdk.internal.util.Exceptions`): `s` without its leading and trailing spaces, each run of them
/// within it one.
fn exception_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = true;
    for c in s.chars() {
        if c == ' ' {
            if in_space {
                continue;
            }
            in_space = true;
        } else {
            in_space = false;
        }
        out.push(c);
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// `Character.isISOControl(char)`.
fn is_iso_control(c: u16) -> bool {
    c <= 0x1F || (0x7F..=0x9F).contains(&c)
}
