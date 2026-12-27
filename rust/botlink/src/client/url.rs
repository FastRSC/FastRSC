//! A URL of a link, the website or a release: scheme, host, port and path, as the launcher and the engine read them.

/// A URL of the website or the release: scheme, host (brackets kept for IPv6), port, and the path with its query.
#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(s: &str) -> Result<Url, String> {
        let (scheme, rest) = s.split_once("://").ok_or_else(|| format!("not a URL: {}", s))?;
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find(['/', '?', '#']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = if authority.starts_with('[') {
            match authority.find(']') {
                Some(i) => (&authority[..=i], authority[i + 1..].strip_prefix(':')),
                None => return Err(format!("not a URL: {}", s)),
            }
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (authority, None),
            }
        };
        if host.is_empty() {
            return Err(format!("no host in {}", s));
        }
        let default = match scheme.as_str() {
            "https" | "wss" | "tls" => 443,
            _ => 80,
        };
        let port = match port {
            Some("") | None => default,
            Some(p) => p.parse().map_err(|_| format!("not a port in {}", s))?,
        };
        let path = path.split('#').next().unwrap_or("");
        let path = if path.is_empty() || path.starts_with('?') { format!("/{}", path) } else { path.to_string() };
        Ok(Url { scheme, host: host.to_string(), port, path })
    }

    pub fn origin(&self) -> String {
        format!("{}://{}:{}", self.scheme, self.host, self.port)
    }

    /// Its `Host` header: the port only where it is not the scheme's.
    pub fn host_header(&self) -> String {
        let default = if self.scheme == "https" { 443 } else { 80 };
        if self.port == default { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }

    /// `URI.resolve` of a relative or absolute reference, as a redirect's `Location` and a release's files need it.
    pub fn resolve(&self, r: &str) -> Result<Url, String> {
        if r.contains("://") {
            return Url::parse(r);
        }
        let path = if r.starts_with("//") {
            return Url::parse(&format!("{}:{}", self.scheme, r));
        } else if r.starts_with('/') {
            r.to_string()
        } else {
            let base = self.path.split('?').next().unwrap_or("/");
            let dir = &base[..base.rfind('/').map(|i| i + 1).unwrap_or(0)];
            format!("{}{}", dir, r)
        };
        Ok(Url { path, ..self.clone() })
    }

    pub fn host_name(&self) -> &str {
        self.host.trim_start_matches('[').trim_end_matches(']')
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let default = match self.scheme.as_str() {
            "https" | "wss" => 443,
            _ => 80,
        };
        if self.port == default {
            write!(f, "{}://{}{}", self.scheme, self.host, self.path)
        } else {
            write!(f, "{}://{}:{}{}", self.scheme, self.host, self.port, self.path)
        }
    }
}
