//! Spring's `PathPattern` (spring-web's `org.springframework.web.util.pattern`) as the website's mappings use it, and
//! the request path it matches (`PathContainer.parsePath`, `Options.HTTP_PATH`).
//!
//! The path matched is the request URI as sent (`getRequestURI`: still encoded, path parameters in it), split at `/`
//! with empty segments dropped (DefaultPathContainer.java's `parsePath`): `//a` is two separators and a segment. A
//! segment is matched by its value cut at its first `;` and %-decoded as UTF-8 (`valueToMatch`). So a path Tomcat
//! normalised (`/a/./b`, `//a`) is matched as sent, and fails a pattern of the normalised spelling.
//!
//! A pattern is separators, literal segments (case-sensitive), `{name}` and `{name:regex}` captures (a whole
//! non-empty segment, the regex matching all of it), `*` (one segment), and at the end `/**` (the rest, none
//! included: `/a/**` matches `/a`) or `/{*name}`. A segment mixing text with `*`, `?` or captures (`{n}.jpg`) is
//! Spring's `RegexPathElement`: the text quoted, `?` any character, `*` any run, a capture `(.*)` or its own regex,
//! matching the whole segment, a capture's value possibly empty.

use regex::Regex;

/// One element of a request path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathElement {
    Separator,
    Segment {
        /// As sent: encoded, path parameters included.
        value: String,
        /// Cut at the first `;` and %-decoded.
        to_match: String,
    },
}

/// A request path as `PathContainer.parsePath` splits it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathContainer {
    pub elements: Vec<PathElement>,
}

impl PathContainer {
    pub fn parse(path: &str) -> PathContainer {
        let mut elements = Vec::new();
        let mut begin = 0;
        if path.starts_with('/') {
            begin = 1;
            elements.push(PathElement::Separator);
        }
        while begin < path.len() {
            let end = path[begin..].find('/').map(|i| i + begin);
            let segment = &path[begin..end.unwrap_or(path.len())];
            if !segment.is_empty() {
                let cut = segment.find(';').map_or(segment, |i| &segment[..i]);
                elements.push(PathElement::Segment { value: segment.to_string(), to_match: uri_decode(cut) });
            }
            let Some(end) = end else { break };
            elements.push(PathElement::Separator);
            begin = end + 1;
        }
        PathContainer { elements }
    }

    /// The elements' values joined: the path as it was given.
    pub fn value(&self) -> String {
        self.elements
            .iter()
            .map(|e| match e {
                PathElement::Separator => "/",
                PathElement::Segment { value, .. } => value.as_str(),
            })
            .collect()
    }
}

/// `StringUtils.uriDecode(s, UTF_8)`: each `%XX` its byte, the bytes read as UTF-8 with replacement; a `%` without
/// two hex digits after it is kept as it is (the container has refused such a path before).
pub fn uri_decode(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (b.get(i + 1).and_then(|&c| hex(c)), b.get(i + 2).and_then(|&c| hex(c))) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Clone, Debug)]
enum Element {
    Separator,
    Literal(String),
    Capture {
        name: String,
        regex: Option<Regex>,
    },
    Wildcard,
    /// `/**` at the end, its separator included.
    WildcardRest,
    /// `/{*name}` at the end, its separator included.
    CaptureRest(String),
    /// A segment mixing text with wildcards or captures (`RegexPathElement`): its regex, its captures' names in order,
    /// its `*`s, and its text.
    Regex {
        regex: Regex,
        names: Vec<String>,
        wildcards: usize,
        text: String,
    },
}

/// Java's `.`: any character but a line terminator.
const JAVA_DOT: &str = "[^\\n\\r\\u{85}\\u{2028}\\u{2029}]";

/// `RegexPathElement.buildPattern`: the segment's text quoted between its globs (`?`, `*`, `{name}`,
/// `{name:regex}`), each glob as Spring writes it.
fn regex_element(pattern: &str, segment: &str) -> Result<Element, String> {
    let mut out = String::from("\\A(?:");
    let mut names = Vec::new();
    let mut wildcards = 0;
    let mut rest = segment;
    while let Some(at) = rest.find(['?', '*', '{']) {
        out.push_str(&regex::escape(&rest[..at]));
        let glob = &rest[at..];
        if let Some(after) = glob.strip_prefix('?') {
            out.push_str(JAVA_DOT);
            rest = after;
        } else if let Some(after) = glob.strip_prefix('*') {
            out.push_str(JAVA_DOT);
            out.push('*');
            wildcards += 1;
            rest = after;
        } else {
            let end = glob.find('}').ok_or_else(|| format!("{pattern}: an unclosed capture"))?;
            let inner = &glob[1..end];
            let (name, own) = match inner.split_once(':') {
                Some((n, r)) => (n, Some(r)),
                None => (inner, None),
            };
            if name.is_empty() || names.iter().any(|n| n == name) {
                return Err(format!("{pattern}: a capture's name"));
            }
            names.push(name.to_string());
            out.push('(');
            match own {
                Some(r) => out.push_str(r),
                None => {
                    out.push_str(JAVA_DOT);
                    out.push('*');
                }
            }
            out.push(')');
            rest = &glob[end + 1..];
        }
    }
    out.push_str(&regex::escape(rest));
    out.push_str(")\\z");
    let regex = Regex::new(&out).map_err(|e| format!("{pattern}: {e}"))?;
    Ok(Element::Regex { regex, names, wildcards, text: segment.to_string() })
}

/// A parsed mapping pattern.
#[derive(Clone, Debug)]
pub struct PathPattern {
    text: String,
    elements: Vec<Element>,
}

/// What a match binds: each capture's decoded value, in the pattern's order.
pub type Variables = Vec<(String, String)>;

impl PathPattern {
    /// Parses `text`; a pattern of a form the website does not use is refused.
    pub fn parse(text: &str) -> Result<PathPattern, String> {
        let mut elements = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            if let Some(r) = rest.strip_prefix('/') {
                if r == "**" {
                    elements.push(Element::WildcardRest);
                    break;
                }
                if let Some(name) = r.strip_prefix("{*").and_then(|n| n.strip_suffix('}')) {
                    elements.push(Element::CaptureRest(name.to_string()));
                    break;
                }
                elements.push(Element::Separator);
                rest = r;
                continue;
            }
            let end = segment_end(rest);
            let segment = &rest[..end];
            rest = &rest[end..];
            if segment == "*" {
                elements.push(Element::Wildcard);
            } else if let Some(inner) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                let (name, regex) = match inner.split_once(':') {
                    Some((n, r)) => {
                        let re = Regex::new(&format!("^(?:{r})$")).map_err(|e| format!("{text}: {e}"))?;
                        (n, Some(re))
                    }
                    None => (inner, None),
                };
                if name.is_empty() || name.contains(['{', '}', '*']) {
                    return Err(format!("{text}: a capture's name"));
                }
                elements.push(Element::Capture { name: name.to_string(), regex });
            } else if segment.contains(['*', '?', '{', '}']) {
                elements.push(regex_element(text, segment)?);
            } else {
                elements.push(Element::Literal(segment.to_string()));
            }
        }
        Ok(PathPattern { text: text.to_string(), elements })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The variables of a match of all of `path`; none for no match.
    pub fn match_and_extract(&self, path: &PathContainer) -> Option<Variables> {
        let mut vars = Vec::new();
        if self.elements.is_empty() {
            return path.elements.is_empty().then_some(vars);
        }
        let p = &path.elements;
        if p.is_empty() && !matches!(self.elements[0], Element::WildcardRest | Element::CaptureRest(_)) {
            return None;
        }
        let mut pi = 0;
        for (ei, e) in self.elements.iter().enumerate() {
            let last = ei + 1 == self.elements.len();
            match e {
                Element::Separator => {
                    if !matches!(p.get(pi), Some(PathElement::Separator)) {
                        return None;
                    }
                    pi += 1;
                }
                Element::Literal(l) => match p.get(pi) {
                    Some(PathElement::Segment { to_match, .. }) if to_match == l => pi += 1,
                    _ => return None,
                },
                Element::Capture { name, regex } => match p.get(pi) {
                    Some(PathElement::Segment { to_match, .. })
                        if !to_match.is_empty() && regex.as_ref().is_none_or(|r| r.is_match(to_match)) =>
                    {
                        vars.push((name.clone(), to_match.clone()));
                        pi += 1;
                    }
                    _ => return None,
                },
                Element::Wildcard => match p.get(pi) {
                    Some(PathElement::Segment { .. }) => pi += 1,
                    None if last => {}
                    _ => return None,
                },
                Element::Regex { regex, names, .. } => {
                    let Some(PathElement::Segment { to_match, .. }) = p.get(pi) else { return None };
                    let caught = regex.captures(to_match)?;
                    if last && !names.is_empty() && to_match.is_empty() {
                        return None;
                    }
                    for (i, name) in names.iter().enumerate() {
                        vars.push((name.clone(), caught.get(i + 1).map_or("", |m| m.as_str()).to_string()));
                    }
                    pi += 1;
                }
                Element::WildcardRest => {
                    if pi < p.len() && p[pi] != PathElement::Separator {
                        return None;
                    }
                    pi = p.len();
                }
                Element::CaptureRest(name) => {
                    if pi < p.len() && p[pi] != PathElement::Separator {
                        return None;
                    }
                    let rest: String = p[pi..]
                        .iter()
                        .map(|e| match e {
                            PathElement::Separator => "/".to_string(),
                            PathElement::Segment { to_match, .. } => to_match.clone(),
                        })
                        .collect();
                    vars.push((name.clone(), rest));
                    pi = p.len();
                }
            }
        }
        (pi == p.len()).then_some(vars)
    }

    /// `extractPathWithinPattern`: the path after the pattern's leading literal part, without separators at either
    /// end and with adjacent separators made one, as sent (encoded).
    pub fn path_within(&self, path: &PathContainer) -> String {
        let p = &path.elements;
        let mut start = 0;
        for e in &self.elements {
            match e {
                Element::Separator | Element::Literal(_) => start += 1,
                _ => break,
            }
        }
        if start >= self.elements.len() {
            return String::new();
        }
        while start < p.len() && p[start] == PathElement::Separator {
            start += 1;
        }
        let mut end = p.len();
        while end > 0 && p[end - 1] == PathElement::Separator {
            end -= 1;
        }
        if start >= end {
            return String::new();
        }
        let mut out = String::new();
        let mut i = start;
        while i < end {
            match &p[i] {
                PathElement::Separator => {
                    out.push('/');
                    while i + 1 < end && p[i + 1] == PathElement::Separator {
                        i += 1;
                    }
                }
                PathElement::Segment { value, .. } => out.push_str(value),
            }
            i += 1;
        }
        out
    }

    /// The key `PathPattern.SPECIFICITY_COMPARATOR` (PathPattern.java:97) orders by, most specific first: a
    /// catch-all (`/**`, `/{*name}`) last, longer catch-alls first; then the score (a capture 1, a `*` 100), lower
    /// first; then longer first.
    pub fn specificity(&self) -> (bool, i64, usize, i64) {
        let catch_all = self.elements.iter().any(|e| matches!(e, Element::WildcardRest | Element::CaptureRest(_)));
        let score = self
            .elements
            .iter()
            .map(|e| match e {
                Element::Capture { .. } => 1,
                Element::Wildcard => 100,
                Element::Regex { names, wildcards, .. } => names.len() + wildcards * 100,
                _ => 0,
            })
            .sum();
        let length = -(self.normalized_length() as i64);
        (catch_all, if catch_all { length } else { 0 }, score, length)
    }

    /// The pattern's length with each capture counted as one character (`PathPattern.getNormalizedLength`).
    fn normalized_length(&self) -> usize {
        self.elements
            .iter()
            .map(|e| match e {
                Element::Separator => 1,
                Element::Literal(l) => l.chars().count(),
                Element::Capture { .. } | Element::Wildcard => 1,
                Element::WildcardRest | Element::CaptureRest(_) => 1,
                Element::Regex { names, text, .. } => {
                    text.chars().count() - names.iter().map(|n| n.chars().count() + 1).sum::<usize>()
                }
            })
            .sum()
    }
}

/// Where a pattern segment ends: at the next `/` outside a capture's braces.
fn segment_end(s: &str) -> usize {
    let mut depth = 0i32;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '/' if depth <= 0 => return i,
            _ => {}
        }
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(p: &str, path: &str) -> Option<Variables> {
        PathPattern::parse(p).unwrap().match_and_extract(&PathContainer::parse(path))
    }

    #[test]
    fn as_spring_matches() {
        assert_eq!(vars("/api/x/{id}", "/api/x/42"), Some(vec![("id".into(), "42".into())]));
        assert_eq!(vars("/api/x/{id}", "/api/x/a%20b;v=1"), Some(vec![("id".into(), "a b".into())]));
        assert_eq!(vars("/api/x/{id}", "/api/x/42/"), None);
        assert_eq!(vars("/api/x", "/api//x"), None);
        assert_eq!(vars("/api/x", "/API/x"), None);
        assert_eq!(vars("/d/{n:[0-9]+}", "/d/12a"), None);
        assert!(vars("/assets/**", "/assets").is_some());
        assert!(vars("/assets/**", "/assets/a/b").is_some());
        assert!(vars("/assets/**", "/assetsx").is_none());
        assert_eq!(vars("/c/{n}.jpg", "/c/12.jpg"), Some(vec![("n".into(), "12".into())]));
        assert_eq!(vars("/c/{n}.jpg", "/c/12.jpg.jpg"), Some(vec![("n".into(), "12.jpg".into())]));
        assert_eq!(vars("/c/{n}.jpg", "/c/.jpg"), Some(vec![("n".into(), "".into())]));
        assert_eq!(vars("/c/{n}.jpg", "/c/12xjpg"), None);
        assert_eq!(vars("/c/{n}.jpg", "/c/12.JPG"), None);
        let p = PathPattern::parse("/assets/**").unwrap();
        assert_eq!(p.path_within(&PathContainer::parse("/assets//sub/a%20b.js")), "sub/a%20b.js");
    }
}
