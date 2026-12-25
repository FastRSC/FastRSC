//! `AuthFilter`: records under [`AUTHED_ATTR`] whether a request to `/api` comes from a logged-in viewer, and refuses
//! one that needs a logged-in viewer and has none: every write, and the reads the [`AuthPolicy`] names. A request whose
//! path is not canonical (a dot segment, a doubled or encoded slash) is refused outright, since the rules match on the
//! path the request is routed by.

use std::collections::BTreeSet;
use std::sync::Arc;

use fastrsc_http::pattern::{PathContainer, PathElement};
use fastrsc_http::{Chain, Request, Response, Site, Thrown};

use super::password_auth::{AUTHED_ATTR, PasswordAuth};

const READ_METHODS: [&str; 3] = ["GET", "HEAD", "OPTIONS"];

/// Which requests to `/api` need a logged-in viewer, beyond every write: reads under any of `privileged_reads`, each
/// a path such as `/api/kv` that also covers its sub-paths. None when the application provides no policy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthPolicy {
    pub privileged_reads: BTreeSet<String>,
}

impl AuthPolicy {
    pub fn new<S: AsRef<str>>(privileged_reads: &[S]) -> AuthPolicy {
        AuthPolicy { privileged_reads: privileged_reads.iter().map(|s| s.as_ref().to_string()).collect() }
    }
}

/// Registers the filter on `site` as Spring Boot registers the `@Component @Order(1)` one: for every path.
pub fn register(site: &mut Site, auth: Arc<PasswordAuth>, policy: Option<AuthPolicy>) {
    let privileged = policy.unwrap_or_default().privileged_reads;
    site.filter(1, &["/*"], move |req: &mut Request, res: &mut Response, chain: Chain<'_>| {
        filter(&auth, &privileged, req, res, chain)
    });
}

fn filter(
    auth: &PasswordAuth,
    privileged: &BTreeSet<String>,
    req: &mut Request,
    res: &mut Response,
    chain: Chain<'_>,
) -> Result<(), Thrown> {
    let path = routed_path(req);
    if path.as_deref().is_some_and(|p| !p.starts_with("/api/")) {
        return chain.next(req, res);
    }
    let Some(path) = path else {
        res.send_error(400);
        return Ok(());
    };
    let authed = auth.authed(req);
    req.set_attribute(AUTHED_ATTR, authed);
    if !authed && requires_auth(&path, req.method(), privileged) {
        res.send_error(401);
        return Ok(());
    }
    chain.next(req, res)
}

/// The path within the application Spring routes by, each segment as it matches (decoded, its parameters cut);
/// none when it is not the path the container mapped (`getServletPath()`), which a dot segment or a doubled slash
/// makes it.
pub fn routed_path(req: &Request) -> Option<String> {
    let routed = PathContainer::parse(req.uri());
    let mut joined = String::new();
    for e in &routed.elements {
        match e {
            PathElement::Separator => joined.push('/'),
            PathElement::Segment { to_match, .. } => joined.push_str(to_match),
        }
    }
    (joined == req.servlet_path()).then_some(joined)
}

/// Whether a request to `path` by `method` needs a logged-in viewer.
pub fn requires_auth<S: AsRef<str>>(path: &str, method: &str, privileged_reads: impl IntoIterator<Item = S>) -> bool {
    if path.starts_with("/api/auth/") {
        return false;
    }
    if !READ_METHODS.contains(&method) {
        return true;
    }
    for prefix in privileged_reads {
        let prefix = prefix.as_ref();
        if path == prefix || path.starts_with(&format!("{prefix}/")) || path.starts_with(&format!("{prefix}.")) {
            return true;
        }
    }
    false
}
