//! Spring's `MediaType` (spring-core's `MimeType`, spring-web's `MediaType`): parsing as `MimeTypeUtils.parseMimeType`
//! parses (MimeTypeUtils.java's `parseMimeTypeInternal`), compatibility (`isCompatibleWith`, `includes`), and the
//! order `MimeTypeUtils.sortBySpecificity` puts a list in (a bubble sort by `isLessSpecific`, quality first for media
//! types).

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct MediaType {
    /// Lower-cased.
    pub kind: String,
    /// Lower-cased.
    pub subtype: String,
    /// Names as given, values as given (quotes kept), in their order.
    pub params: Vec<(String, String)>,
}

fn is_token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c > 0x20 && c < 0x7f && !b"()<>@,;:\\\"/[]?={}".contains(&c))
}

impl MediaType {
    pub fn new(kind: &str, subtype: &str) -> MediaType {
        MediaType { kind: kind.to_string(), subtype: subtype.to_string(), params: Vec::new() }
    }

    pub fn with_param(mut self, name: &str, value: &str) -> MediaType {
        self.params.push((name.to_string(), value.to_string()));
        self
    }

    /// `MediaType.parseMediaType`; `Err` where Spring throws `InvalidMediaTypeException`.
    pub fn parse(text: &str) -> Result<MediaType, String> {
        let index = text.find(';');
        let mut full = index.map_or(text, |i| &text[..i]).trim().to_string();
        if full.is_empty() {
            return Err("'mimeType' must not be empty".into());
        }
        if full == "*" {
            full = "*/*".into();
        }
        let Some(slash) = full.find('/') else { return Err("does not contain '/'".into()) };
        if slash == full.len() - 1 {
            return Err("does not contain subtype after '/'".into());
        }
        let kind = &full[..slash];
        let subtype = &full[slash + 1..];
        if kind == "*" && subtype != "*" {
            return Err("wildcard type is legal only in '*/*' (all mime types)".into());
        }
        let mut params = Vec::new();
        if let Some(mut i) = index {
            let chars: Vec<char> = text.chars().collect();
            let mut at = text[..i].chars().count();
            loop {
                let mut next = at + 1;
                let mut quoted = false;
                while next < chars.len() {
                    let c = chars[next];
                    if c == ';' && !quoted {
                        break;
                    }
                    if c == '"' {
                        quoted = !quoted;
                    }
                    next += 1;
                }
                let parameter: String = chars[(at + 1).min(chars.len())..next].iter().collect();
                let parameter = parameter.trim();
                if let Some(eq) = parameter.find('=') {
                    let name = parameter[..eq].trim();
                    let value = parameter[eq + 1..].trim();
                    if let Some(p) =
                        params.iter_mut().find(|(n, _): &&mut (String, String)| n.eq_ignore_ascii_case(name))
                    {
                        p.1 = value.to_string();
                    } else {
                        params.push((name.to_string(), value.to_string()));
                    }
                }
                at = next;
                i = next;
                if at >= chars.len() {
                    break;
                }
            }
            let _ = i;
        }
        if !is_token(kind) {
            return Err(format!("Invalid token character in token \"{kind}\""));
        }
        if !is_token(subtype) {
            return Err(format!("Invalid token character in token \"{subtype}\""));
        }
        for (name, value) in &params {
            if !is_token(name) {
                return Err(format!("Invalid token character in token \"{name}\""));
            }
            let quoted = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
            if !quoted && !is_token(value) {
                return Err(format!("Invalid token character in token \"{value}\""));
            }
            if name.eq_ignore_ascii_case("q") {
                let q: f64 = unquote(value).parse().map_err(|_| format!("Invalid quality value \"{value}\""))?;
                if !(0.0..=1.0).contains(&q) {
                    return Err(format!("Invalid quality value \"{value}\": should be between 0.0 and 1.0"));
                }
            }
        }
        Ok(MediaType { kind: kind.to_ascii_lowercase(), subtype: subtype.to_ascii_lowercase(), params })
    }

    /// `MediaType.parseMediaTypes` over each header value, each split at commas outside quotes.
    pub fn parse_list(values: &[&str]) -> Result<Vec<MediaType>, String> {
        let mut out = Vec::new();
        for v in values {
            for part in split_commas(v) {
                if !part.trim().is_empty() {
                    out.push(MediaType::parse(part)?);
                }
            }
        }
        Ok(out)
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn quality(&self) -> f64 {
        self.param("q").and_then(|q| unquote(q).parse().ok()).unwrap_or(1.0)
    }

    pub fn is_wildcard_type(&self) -> bool {
        self.kind == "*"
    }

    pub fn is_wildcard_subtype(&self) -> bool {
        self.subtype == "*" || self.subtype.starts_with("*+")
    }

    pub fn is_concrete(&self) -> bool {
        !self.is_wildcard_type() && !self.is_wildcard_subtype()
    }

    fn suffix(&self) -> Option<&str> {
        self.subtype.rfind('+').map(|i| &self.subtype[i + 1..])
    }

    pub fn includes(&self, other: &MediaType) -> bool {
        if self.is_wildcard_type() {
            return true;
        }
        if self.kind != other.kind {
            return false;
        }
        if self.subtype == other.subtype {
            return true;
        }
        if self.is_wildcard_subtype() {
            let Some(plus) = self.subtype.rfind('+') else { return true };
            if let Some(other_plus) = other.subtype.rfind('+') {
                return self.subtype[plus + 1..] == other.subtype[other_plus + 1..] && &self.subtype[..plus] == "*";
            }
        }
        false
    }

    pub fn is_compatible_with(&self, other: &MediaType) -> bool {
        if self.is_wildcard_type() || other.is_wildcard_type() {
            return true;
        }
        if self.kind != other.kind {
            return false;
        }
        if self.subtype == other.subtype {
            return true;
        }
        if self.is_wildcard_subtype() || other.is_wildcard_subtype() {
            let (this_suffix, other_suffix) = (self.suffix(), other.suffix());
            if self.subtype == "*" || other.subtype == "*" {
                return true;
            }
            if self.is_wildcard_subtype() && this_suffix.is_some() {
                return this_suffix == Some(other.subtype.as_str()) || this_suffix == other_suffix;
            }
            if other.is_wildcard_subtype() && other_suffix.is_some() {
                return Some(self.subtype.as_str()) == other_suffix || other_suffix == this_suffix;
            }
        }
        false
    }

    /// `MediaType.isMoreSpecific`: quality first, then `MimeType`'s.
    pub(crate) fn is_more_specific(&self, other: &MediaType) -> bool {
        let (q1, q2) = (self.quality(), other.quality());
        if q1 > q2 {
            return true;
        }
        if q1 < q2 {
            return false;
        }
        let (w1, w2) = (self.is_wildcard_type(), other.is_wildcard_type());
        if w1 && !w2 {
            return false;
        }
        if !w1 && w2 {
            return true;
        }
        let (s1, s2) = (self.is_wildcard_subtype(), other.is_wildcard_subtype());
        if s1 && !s2 {
            return false;
        }
        if !s1 && s2 {
            return true;
        }
        if self.kind == other.kind && self.subtype == other.subtype {
            return self.params.len() > other.params.len();
        }
        false
    }

    /// `MimeType.isLessSpecific`.
    pub(crate) fn is_less_specific(&self, other: &MediaType) -> bool {
        other.is_more_specific(self)
    }

    /// `MediaType.removeQualityValue`.
    pub fn without_quality(&self) -> MediaType {
        let mut m = self.clone();
        m.params.retain(|(n, _)| !n.eq_ignore_ascii_case("q"));
        m
    }

    /// `MimeType.equalsTypeAndSubtype`.
    pub fn same_type(&self, other: &MediaType) -> bool {
        self.kind == other.kind && self.subtype == other.subtype
    }
}

impl fmt::Display for MediaType {
    /// `MimeType.toString`: `type/subtype;name=value`, no spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.kind, self.subtype)?;
        for (n, v) in &self.params {
            write!(f, ";{n}={v}")?;
        }
        Ok(())
    }
}

fn unquote(s: &str) -> &str {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') { &s[1..s.len() - 1] } else { s }
}

/// `MimeTypeUtils.tokenize`: split at commas outside quotes.
fn split_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => quoted = !quoted,
            b'\\' if quoted => i += 1,
            b',' if !quoted => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

/// `MimeTypeUtils.sortBySpecificity`: more than 50 refused.
pub fn sort_by_specificity(list: &mut [MediaType]) -> Result<(), String> {
    if list.len() > 50 {
        return Err("Too many elements".into());
    }
    let len = list.len();
    for i in 0..len {
        for j in 1..len - i {
            if list[j - 1].is_less_specific(&list[j]) {
                list.swap(j - 1, j);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_order() {
        let m = MediaType::parse("Application/JSON; charset=UTF-8").unwrap();
        assert_eq!(m.to_string(), "application/json;charset=UTF-8");
        assert!(MediaType::parse("nonsense").is_err());
        let mut l =
            MediaType::parse_list(&["text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"]).unwrap();
        sort_by_specificity(&mut l).unwrap();
        let names: Vec<String> = l.iter().map(|m| format!("{}/{}", m.kind, m.subtype)).collect();
        assert_eq!(names, ["text/html", "application/xhtml+xml", "application/xml", "*/*"]);
        assert!(
            MediaType::new("application", "*+json").is_compatible_with(&MediaType::new("application", "vnd.x+json"))
        );
    }
}
