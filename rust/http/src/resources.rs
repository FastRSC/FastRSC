//! Static files, as Spring's `ResourceHttpRequestHandler` with a `PathResourceResolver` serves them from a mapping's
//! locations (ResourceHttpRequestHandler.java:520, `handleRequest`): the path within the mapping checked and decoded
//! (ResourceHandlerUtils' `normalizeInputPath`, `shouldIgnoreInputPath`), the file looked for in each location, the
//! request's conditions (ServletWebRequest.java:195, `checkNotModified`), the type, and the file whole or in ranges
//! (`HttpRange`, `ResourceRegionHttpMessageConverter`).

use super::date;
use super::mime;
use super::request::Request;
use super::response::Response;
use super::site::Failure;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A path within the mapping to try when the one asked for names no file: `PathResourceResolver` overridden, as the
/// website's `HostPages.OrIndex` is.
pub type Fallback = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// A resource handler's locations and settings (`ResourceHandlerRegistration`).
pub struct Resources {
    locations: Vec<PathBuf>,
    cache_control: Option<String>,
    fallback: Option<Fallback>,
}

impl Resources {
    /// Files under each of `locations`, the first that has the file serving it. No location serves nothing, as Spring
    /// Boot's `/**` serves nothing from a jar without static files.
    pub fn new<P: Into<PathBuf>>(locations: impl IntoIterator<Item = P>) -> Resources {
        Resources { locations: locations.into_iter().map(Into::into).collect(), cache_control: None, fallback: None }
    }

    /// `setCacheControl`: the `Cache-Control` the handler sets on a file it serves.
    pub fn cache_control(mut self, value: &str) -> Resources {
        self.cache_control = Some(value.to_string());
        self
    }

    /// A path to try in a location after the path asked for names no file there.
    pub fn fallback(mut self, f: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Resources {
        self.fallback = Some(Box::new(f));
        self
    }

    fn resolve(&self, within: &str) -> Option<PathBuf> {
        let path = normalize_input_path(&within.replace('\\', "/"));
        if ignore_input_path(&path) {
            return None;
        }
        for loc in &self.locations {
            if let Some(f) = file_in(loc, &path) {
                return Some(f);
            }
            if let Some(alt) = self.fallback.as_ref().and_then(|f| f(&path))
                && let Some(f) = file_in(loc, &alt)
            {
                return Some(f);
            }
        }
        None
    }

    pub(crate) fn handle(
        &self,
        req: &mut Request,
        res: &mut Response,
        within: &str,
        extra: &[(String, String)],
    ) -> Result<(), Failure> {
        let file = self.resolve(within).ok_or(Failure::status(404))?;
        let method = req.method().to_string();
        if method == "OPTIONS" {
            res.set_header("Allow", Some("GET,HEAD,OPTIONS"));
            return Ok(());
        }
        if method != "GET" && method != "HEAD" {
            return Err(Failure::Status { status: 405, headers: vec![("Allow".into(), "GET, HEAD".into())] });
        }
        let meta = fs::metadata(&file).map_err(|_| Failure::status(404))?;
        let modified =
            meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        let length = meta.len() as i64;
        if not_modified(req, res, modified) {
            return Ok(());
        }
        if let Some(cc) = &self.cache_control {
            res.set_header("Cache-Control", Some(cc));
        }
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let media = mime::media_type(&name, extra);
        if let Some(m) = &media {
            res.set_content_type(Some(m));
        }
        res.set_header("Accept-Ranges", Some("bytes"));
        let Some(range) = req.header("Range").map(str::to_string) else {
            default_type(res, &name, media.is_some());
            res.set_content_length(length);
            if method != "HEAD" {
                let bytes = fs::read(&file).map_err(|_| Failure::Thrown(500))?;
                res.write(&bytes);
                res.flush();
            }
            return Ok(());
        };
        let regions = match parse_ranges(&range).and_then(|r| regions(&r, length)) {
            Ok(r) => r,
            Err(()) => {
                res.set_content_type(None);
                res.set_header("Content-Range", Some(&format!("bytes */{length}")));
                res.send_error(416);
                return Ok(());
            }
        };
        res.set_status(206);
        if res.head().content_type().is_none() {
            if regions.is_empty() {
                return Err(Failure::Thrown(500));
            }
            default_type(res, &name, false);
        }
        let bytes = fs::read(&file).map_err(|_| Failure::Thrown(500))?;
        if let [(start, count)] = regions[..] {
            let end = (start + count - 1).min(length - 1);
            res.add_header("Content-Range", &format!("bytes {start}-{end}/{length}"));
            res.set_content_length(end - start + 1);
            res.write(&bytes[start as usize..=end as usize]);
            res.flush();
            return Ok(());
        }
        let boundary = boundary();
        let part_type = res.head().content_type();
        res.set_content_type(Some(&format!("multipart/byteranges; boundary={boundary}")));
        let mut out = Vec::new();
        for (start, count) in &regions {
            out.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
            if let Some(t) = &part_type {
                out.extend_from_slice(format!("Content-Type: {t}\r\n").as_bytes());
            }
            let end = (start + count - 1).min(length - 1);
            out.extend_from_slice(
                format!("Content-Range: bytes {start}-{}/{length}\r\n\r\n", start + count - 1).as_bytes(),
            );
            out.extend_from_slice(&bytes[*start as usize..=end as usize]);
        }
        out.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());
        res.write(&out);
        res.flush();
        Ok(())
    }
}

/// `ResourceHttpMessageConverter.addDefaultHeaders`: a file whose type neither table knows is sent as
/// `application/octet-stream`.
fn default_type(res: &mut Response, name: &str, known: bool) {
    if !known && res.head().content_type().is_none() {
        let t = mime::media_type(name, &[]).unwrap_or_else(|| "application/octet-stream".into());
        res.set_content_type(Some(&t));
    }
}

/// `checkNotModified(null, lastModified)` for a `GET` or `HEAD` (ServletWebRequest.java:195): `If-Unmodified-Since`
/// before the file's second answers 412; else `If-None-Match`, with no tag to match, means modified and
/// `If-Modified-Since` is not read; else `If-Modified-Since` at or after it answers 304. `Last-Modified` is set unless
/// the answer is 412. True when the handler is done.
fn not_modified(req: &Request, res: &mut Response, modified: i64) -> bool {
    let second = modified / 1000 * 1000;
    if modified >= 0
        && let Some(since) = date_header(req, "If-Unmodified-Since")
    {
        if since < second {
            res.set_status(412);
            return true;
        }
        set_last_modified(res, modified);
        return false;
    }
    let mut not_modified = false;
    if req.header("If-None-Match").is_none()
        && modified >= 0
        && let Some(since) = date_header(req, "If-Modified-Since")
    {
        not_modified = since >= second;
    }
    if not_modified {
        res.set_status(304);
    }
    set_last_modified(res, modified);
    not_modified
}

fn set_last_modified(res: &mut Response, modified: i64) {
    if modified > 0 && res.header("Last-Modified").and_then(|v| date::parse(&v)).is_none() {
        res.set_header("Last-Modified", Some(&date::format(modified)));
    }
}

/// `parseDateHeader`: Tomcat's `getDateHeader`, and where that fails a date before a `;`; -1 (none) otherwise.
fn date_header(req: &Request, name: &str) -> Option<i64> {
    let v = req.header(name)?;
    date::parse(v).or_else(|| v.split_once(';').and_then(|(d, _)| date::parse(d)))
}

/// `HttpRange.parseRanges`: `bytes=` and up to 100 ranges `a-b`, `a-` or `-n`.
fn parse_ranges(value: &str) -> Result<Vec<Range>, ()> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let rest = value.strip_prefix("bytes=").ok_or(())?;
    let tokens: Vec<&str> = rest.split(',').map(str::trim).filter(|t| !t.is_empty()).collect();
    if tokens.len() > 100 {
        return Err(());
    }
    tokens
        .into_iter()
        .map(|t| {
            let dash = t.find('-').ok_or(())?;
            if dash == 0 {
                let n = java_long(&t[1..])?;
                return if n < 0 { Err(()) } else { Ok(Range::Suffix(n)) };
            }
            let first = java_long(&t[..dash])?;
            let last = if dash < t.len() - 1 { Some(java_long(&t[dash + 1..])?) } else { None };
            if first < 0 || last.is_some_and(|l| l < first) {
                return Err(());
            }
            Ok(Range::Bytes(first, last))
        })
        .collect()
}

/// `Long.parseLong`: an optional sign, then decimal digits.
fn java_long(s: &str) -> Result<i64, ()> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    s.parse().map_err(|_| ())
}

#[derive(Clone, Copy, Debug)]
enum Range {
    Bytes(i64, Option<i64>),
    Suffix(i64),
}

/// `HttpRange.toResourceRegions`: each range's start and length within `length`; refused for an empty file, a start
/// past the end, or ranges that together cover the whole file.
fn regions(ranges: &[Range], length: i64) -> Result<Vec<(i64, i64)>, ()> {
    let mut out = Vec::new();
    for r in ranges {
        if length <= 0 {
            return Err(());
        }
        let (start, end) = match *r {
            Range::Bytes(first, last) => (first, last.filter(|&l| l < length).unwrap_or(length - 1)),
            Range::Suffix(n) => (if n < length { length - n } else { 0 }, length - 1),
        };
        if start >= length {
            return Err(());
        }
        out.push((start, end - start + 1));
    }
    if ranges.len() > 1 && out.iter().map(|(_, c)| c).sum::<i64>() >= length {
        return Err(());
    }
    Ok(out)
}

/// `MimeTypeUtils.generateMultipartBoundaryString`: 30 characters of its alphabet.
fn boundary() -> String {
    const CHARS: &[u8] = b"-_1234567890abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut seed = date::now_ms() as u64 ^ 0x9e37_79b9_7f4a_7c15;
    (0..30)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            CHARS[(seed % CHARS.len() as u64) as usize] as char
        })
        .collect()
}

/// ResourceHandlerUtils' `normalizeInputPath` after the backslashes: adjacent slashes made one, and the leading
/// white space and slashes made at most one slash.
fn normalize_input_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut prev = '\0';
    for c in path.chars() {
        if !(c == '/' && prev == '/') {
            out.push(c);
        }
        prev = c;
    }
    let mut slash = false;
    for (i, c) in out.char_indices() {
        if c == '/' {
            slash = true;
        } else if c > ' ' && c != '\u{7f}' {
            if i == 0 || (i == 1 && slash) {
                return out;
            }
            return if slash { format!("/{}", &out[i..]) } else { out[i..].to_string() };
        }
    }
    if slash { "/".into() } else { String::new() }
}

/// `shouldIgnoreInputPath`: blank, or invalid as it is or %-decoded (once, or twice where once leaves a `%`).
fn ignore_input_path(path: &str) -> bool {
    if path.trim().is_empty() || invalid_path(path) {
        return true;
    }
    let Some(mut decoded) = decode_strict(path) else { return true };
    if decoded.contains('%') {
        match decode_strict(&decoded) {
            Some(d) => decoded = d,
            None => return true,
        }
    }
    if decoded.trim().is_empty() || invalid_path(&decoded) {
        return true;
    }
    invalid_path(&normalize_input_path(&decoded.replace('\\', "/")))
}

/// `isInvalidPath`: `WEB-INF` or `META-INF` in it, a URL, or `../`.
fn invalid_path(path: &str) -> bool {
    if path.contains("WEB-INF") || path.contains("META-INF") || path.contains("../") {
        return true;
    }
    if path.contains(":/") {
        let rel = path.strip_prefix('/').unwrap_or(path);
        let lower = rel.to_ascii_lowercase();
        let url = ["classpath:", "url:", "http:", "https:", "ftp:", "file:", "jar:", "jrt:"];
        if url.iter().any(|p| lower.starts_with(p)) {
            return true;
        }
    }
    false
}

/// `UriUtils.decode`: each `%XX` its byte, the bytes read as UTF-8; none for a `%` without two hex digits.
pub(crate) fn decode_strict(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = (*b.get(i + 1)? as char).to_digit(16)?;
            let l = (*b.get(i + 2)? as char).to_digit(16)?;
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// The readable file `path` (decoded) names under `location`.
fn file_in(location: &Path, path: &str) -> Option<PathBuf> {
    let decoded = decode_strict(path)?;
    let rel = decoded.trim_start_matches('/');
    if rel.is_empty() || rel.split('/').any(|s| s == "..") || decoded.contains('\0') {
        return None;
    }
    let file = location.join(rel);
    let meta = fs::metadata(&file).ok()?;
    meta.is_file().then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_paths() {
        assert_eq!(normalize_input_path("//a//b"), "/a/b");
        assert_eq!(normalize_input_path("a"), "a");
        assert!(ignore_input_path("sub/../a.css"));
        assert!(ignore_input_path("%2e%2e/a.css"));
        assert!(ignore_input_path("%252e%252e/a.css"));
        assert!(ignore_input_path(""));
        assert!(ignore_input_path("a%zz"));
        assert!(!ignore_input_path("with%20space.js"));
    }

    #[test]
    fn ranges() {
        let r = |v: &str, len: i64| parse_ranges(v).and_then(|r| regions(&r, len));
        assert_eq!(r("bytes=0-3", 20), Ok(vec![(0, 4)]));
        assert_eq!(r("bytes=-4", 20), Ok(vec![(16, 4)]));
        assert_eq!(r("bytes=10-100", 20), Ok(vec![(10, 10)]));
        assert_eq!(r("bytes=50-60", 20), Err(()));
        assert_eq!(r("bytes=5-2", 20), Err(()));
        assert_eq!(r("lines=1-2", 20), Err(()));
        assert_eq!(r("bytes=0-3", 0), Err(()));
    }
}
