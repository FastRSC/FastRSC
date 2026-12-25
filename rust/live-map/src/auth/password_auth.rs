//! `PasswordAuth`: one password for every viewer of the map. A viewer who logs in keeps a cookie holding a token
//! derived from the password and a context, so it survives a restart and a new password voids it. With no password
//! every viewer counts as logged in, and there is nothing to log in to.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fastrsc_http::Request;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// The request attribute [`super::auth_filter`] records whether the request's viewer is logged in under.
pub const AUTHED_ATTR: &str = "livemap.authed";

pub struct PasswordAuth {
    cookie: String,
    password: Option<String>,
    session_token: Option<String>,
}

impl PasswordAuth {
    /// `cookie`, the name of the cookie the token is kept in; `token_context`, what the token is derived for, so two
    /// applications with one password issue different tokens; `password`, none or blank for none.
    pub fn new(cookie: &str, token_context: &str, password: Option<&str>) -> PasswordAuth {
        let password = password.filter(|p| !fastrsc_java::string::is_blank(p)).map(str::to_string);
        let session_token = password.as_deref().map(|p| derive_token(p, token_context));
        PasswordAuth { cookie: cookie.to_string(), password, session_token }
    }

    pub fn cookie(&self) -> &str {
        &self.cookie
    }

    pub fn auth_enabled(&self) -> bool {
        self.password.is_some()
    }

    pub fn check_password(&self, candidate: Option<&str>) -> bool {
        match (&self.password, candidate) {
            (Some(p), Some(c)) => is_equal(p.as_bytes(), c.as_bytes()),
            _ => false,
        }
    }

    /// The cookie's value for a logged-in viewer; none with no password.
    pub fn session_token(&self) -> Option<&str> {
        self.session_token.as_deref()
    }

    pub fn authed(&self, request: &Request) -> bool {
        self.authed_by_token(self.token_from(request).as_deref())
    }

    pub fn authed_by_token(&self, token: Option<&str>) -> bool {
        if !self.auth_enabled() {
            return true;
        }
        match (token, &self.session_token) {
            (Some(t), Some(s)) => is_equal(s.as_bytes(), t.as_bytes()),
            _ => false,
        }
    }

    pub fn token_from(&self, request: &Request) -> Option<String> {
        request.cookies().into_iter().find(|(name, _)| *name == self.cookie).map(|(_, value)| value)
    }
}

/// HmacSHA256 of `context` keyed by `password`, both UTF-8, as unpadded base64url.
fn derive_token(password: &str, context: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(password.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(context.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// `MessageDigest.isEqual`: in time that depends on the lengths alone.
fn is_equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
