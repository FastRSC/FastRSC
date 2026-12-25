//! `AuthController`: logging in to the map. `POST /api/auth/login` with `{"password": …}` sets the [`PasswordAuth`]
//! cookie, `POST /api/auth/logout` clears it, and `GET /api/auth/status` says whether the viewer is logged in and
//! whether there is a password at all.

use std::sync::Arc;

use fastrsc_http::bind;
use fastrsc_http::{Body, Entity, Reply, Request, Response, Site};

use super::PasswordAuth;

/// 3650 days, in seconds.
const TTL_SECONDS: i64 = 3650 * 86_400;

/// Registers the three mappings on `site`.
pub fn register(site: &mut Site, auth: Arc<PasswordAuth>) -> Result<(), String> {
    let a = Arc::clone(&auth);
    site.route(&["POST"], &["/api/auth/login"], move |req: &mut Request, _: &mut Response| {
        let body = bind::json_body(req)?;
        let pw = bind::record(body.as_ref())?.map(|r| r.string("password")).transpose()?.flatten();
        if !a.check_password(pw.as_deref()) {
            return Ok(Reply::Entity(Entity::new(401).body(state(false, a.auth_enabled()))));
        }
        let cookie = cookie(a.cookie(), a.session_token().unwrap_or(""), TTL_SECONDS);
        Ok(Reply::Entity(Entity::new(200).header("Set-Cookie", &cookie).body(state(true, true))))
    })?;
    let a = Arc::clone(&auth);
    site.route(&["POST"], &["/api/auth/logout"], move |_: &mut Request, _: &mut Response| {
        let cleared = cookie(a.cookie(), "", 0);
        Ok(Reply::Entity(Entity::new(200).header("Set-Cookie", &cleared).body(state(false, a.auth_enabled()))))
    })?;
    site.route(&["GET"], &["/api/auth/status"], move |req: &mut Request, _: &mut Response| {
        Ok(Reply::Body(state(auth.authed(req), auth.auth_enabled())))
    })
}

/// `Map.of("authed", …, "authEnabled", …)` as Jackson writes it. A `Map.of`'s order is the JVM's (its `SALT`);
/// this writes the order of the call.
fn state(authed: bool, auth_enabled: bool) -> Body {
    Body::Json(format!("{{\"authed\":{authed},\"authEnabled\":{auth_enabled}}}"))
}

/// `ResponseCookie.toString()` of a cookie that is `HttpOnly`, `SameSite=Strict`, at `/`, kept `max_age` seconds:
/// `Expires` is now plus that, or the epoch for 0.
fn cookie(name: &str, value: &str, max_age: i64) -> String {
    let expires = if max_age > 0 { fastrsc_http::date::now_ms() + max_age * 1000 } else { 0 };
    format!(
        "{name}={value}; Path=/; Max-Age={max_age}; Expires={}; HttpOnly; SameSite=Strict",
        fastrsc_http::date::format(expires)
    )
}
