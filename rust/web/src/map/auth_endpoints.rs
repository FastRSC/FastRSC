//! `AuthEndpoints`: the map's session, which a provider's sign-in starts (`OAuthEndpoints`): `POST /api/auth/logout`
//! ends it and drops the cookie; and `GET /api/auth/status` says whether the viewer is logged in, and as whom, as the
//! logins answer now, setting the cookie again with the session's renewed end, or dropping one the API holds no
//! session for; 503, the cookie left as it is, when the API cannot be asked about the cookie's session and no answer
//! of its is held.
//!
//! The cookie, [`StaffAuth::cookie`] (`session_cookie`), holds the session's token: `HttpOnly`, `SameSite=Lax`,
//! `Path=/`, `Max-Age` until the session's end, and `Secure` as [`CookieSecure`] says. The page never sees the token,
//! and no other part of a request is read for one but a View as tab's [`staff_auth::HEADER`], whose session is the
//! tab's alone: its logout ends that session, and neither answer sets or drops the cookie.
//!
//! Each answer is `{"authed", "authEnabled", "username", "staff", "characters", "unchecked", "viewAsUntil"}`,
//! live-map's own shape with the name added, whether the session is staff's, the names of the characters it owns,
//! whether a login could not be checked (false here; [`AuthEndpoints::session_of`] sets it), and when a View as
//! session ends (epoch ms; null for any other).

use std::sync::Arc;

use fastrsc_map::json::Value;

use crate::http::{Body, Entity, Failure, Reply, Request, Site, date};
use crate::map::map_settings::{CookieSecure, MapSettings};
use crate::map::staff_auth::{self, Session, StaffAuth};

pub struct AuthEndpoints {
    auth: Arc<StaffAuth>,
    settings: Arc<MapSettings>,
}

impl AuthEndpoints {
    pub fn new(auth: Arc<StaffAuth>, settings: Arc<MapSettings>) -> AuthEndpoints {
        AuthEndpoints { auth, settings }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/auth/logout"], move |req, _| me.logout(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/auth/status"], move |req, _| me.status(req))
    }

    pub fn logout(&self, request: &mut Request) -> Result<Reply, Failure> {
        self.auth.logout(self.auth.token(request).as_deref());
        let mut ok = Entity::new(200);
        for c in self.cookies(request, None).map_err(|_| Failure::Thrown(500))? {
            ok = ok.header("Set-Cookie", &c);
        }
        Ok(Reply::Entity(ok.body(Body::Json(answer_for(None, false).to_json()))))
    }

    pub fn status(&self, request: &mut Request) -> Result<Reply, Failure> {
        let token = self.auth.token(request);
        let check = self.auth.check(token.as_deref());
        if check.unknown() {
            return Ok(Reply::Entity(Entity::new(503)));
        }
        let s = check.session;
        let mut ok = Entity::new(200);
        if s.is_some() || self.auth.refused(token.as_deref()) {
            for c in self.cookies(request, s.as_deref()).map_err(|_| Failure::Thrown(500))? {
                ok = ok.header("Set-Cookie", &c);
            }
        }
        Ok(Reply::Entity(ok.body(Body::Json(answer_for(s.as_deref(), false).to_json()))))
    }

    /// The answer for the request's session, as the status gives it, for a page's boot block: never refused, the
    /// public's with `unchecked` set while the API cannot be asked about the cookie's session.
    pub fn session_of(&self, request: &Request) -> Value {
        let token = self.auth.token(request);
        let c = self.auth.check(token.as_deref());
        let unchecked = c.session.is_none() && c.unknown() && token.is_some();
        answer_for(c.session.as_deref(), unchecked)
    }

    /// The cookie of session `s`, or the cookie dropped for none; and each cookie of a former name the request
    /// carried dropped, so a browser moves to the cookie's name at its first answer. None for a View as tab's request
    /// ([`staff_auth::tab_scoped`]): the cookie is the browser's sign-in, never the tab's. Fails as
    /// [`secure`](Self::secure) does.
    pub fn cookies(&self, request: &Request, s: Option<&Session>) -> Result<Vec<String>, IndexOutOfBounds> {
        if staff_auth::tab_scoped(request) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        match s {
            Some(s) => {
                let left = s.expires_ms() - date::now_ms();
                out.push(self.cookie(request, self.auth.cookie(), s.token(), 0.max(left))?);
            }
            None => out.push(self.cookie(request, self.auth.cookie(), "", 0)?),
        }
        for former in self.auth.former_cookies_to_drop(request) {
            out.push(self.cookie(request, &former, "", 0)?);
        }
        Ok(out)
    }

    fn cookie(&self, request: &Request, name: &str, value: &str, max_age_ms: i64) -> Result<String, IndexOutOfBounds> {
        let secure = self.secure(request)?;
        Ok(response_cookie(name, value, max_age_ms / 1000, secure, "Lax", date::now_ms()))
    }

    /// Whether the request's cookies are set `Secure`, as [`CookieSecure`] says. A `X-Forwarded-Proto` of commas
    /// alone fails it, as `forwardedHttps` throws.
    pub fn secure(&self, request: &Request) -> Result<bool, IndexOutOfBounds> {
        match self.settings.secure_cookie {
            CookieSecure::Always => Ok(true),
            CookieSecure::Never => Ok(false),
            CookieSecure::Auto => self.settings.client_address.forwarded_https_request(request),
        }
    }
}

pub use crate::map::client_address::IndexOutOfBounds;

/// Spring's `ResponseCookie.from(name, value).httpOnly(true).secure(secure).sameSite(same_site).path("/")
/// .maxAge(max_age_s)`, as its `toString` writes it: `Expires` the end of `Max-Age` from `now_ms`, or the epoch for
/// none.
pub fn response_cookie(name: &str, value: &str, max_age_s: i64, secure: bool, same_site: &str, now_ms: i64) -> String {
    response_cookie_at(name, value, "/", max_age_s, secure, same_site, now_ms)
}

/// [`response_cookie`] with `.path(path)`.
pub fn response_cookie_at(
    name: &str,
    value: &str,
    path: &str,
    max_age_s: i64,
    secure: bool,
    same_site: &str,
    now_ms: i64,
) -> String {
    let mut c = format!("{name}={value}; Path={path}");
    if max_age_s >= 0 {
        let expires = if max_age_s > 0 { now_ms + max_age_s * 1000 } else { 0 };
        c.push_str(&format!("; Max-Age={max_age_s}; Expires={}", date::format(expires)));
    }
    if secure {
        c.push_str("; Secure");
    }
    c.push_str("; HttpOnly");
    if !same_site.is_empty() {
        c.push_str(&format!("; SameSite={same_site}"));
    }
    c
}

/// The answer for session `s`, logged out for none; `unchecked` when there may be a login the logins could not be
/// asked about.
pub fn answer_for(s: Option<&Session>, unchecked: bool) -> Value {
    let l = s.map(Session::login);
    let chars = l.as_ref().map_or_else(Vec::new, |l| l.characters.iter().map(|c| Value::str(c.as_str())).collect());
    let view_as = match (&l, s) {
        (Some(l), Some(s)) if l.view_as => Value::Int(s.expires_ms()),
        _ => Value::Null,
    };
    Value::object(vec![
        ("authed", Value::Bool(l.is_some())),
        ("authEnabled", Value::Bool(true)),
        ("username", l.as_ref().map_or(Value::Null, |l| Value::str(l.username.as_str()))),
        ("staff", Value::Bool(l.as_ref().is_some_and(|l| l.staff))),
        ("characters", Value::Array(chars)),
        ("unchecked", Value::Bool(unchecked)),
        ("viewAsUntil", view_as),
    ])
}
