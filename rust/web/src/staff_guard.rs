//! `StaffGuard`: what every staff route (`/api/staff/…`, `staff-api.yaml`) answers before its own work: 503
//! `database_unavailable` while the database cannot be reached (every staff answer is read from it, and its audit
//! written to it), 401 `unauthorized` to a request whose cookie names no live session; otherwise the request goes on
//! with its session at [`SESSION`], never kept by a cache (`no-store`). Which ranks may have which answer is each
//! route's.

use std::sync::Arc;

use crate::backend::Backend;
use crate::http::{Chain, Filter, Request, Response, Thrown};
use crate::map::staff_auth::StaffAuth;
use crate::staff_errors;

/// The request attribute holding the request's `Arc<staff_auth::Session>`.
pub const SESSION: &str = "fastrsc.staff.session";

pub const PATH: &str = "/api/staff";

/// The servlet container's patterns the guard is registered for: matched against the request's path as the routes
/// are, decoded and with its path parameters left out, so that no spelling of a staff route passes it by.
pub const PATTERNS: [&str; 2] = [PATH, "/api/staff/*"];

/// What the guard asks of the backend: whether the database can be reached now ([`Backend::available`]).
pub trait Available: Send + Sync {
    fn available(&self) -> bool;
}

impl Available for Backend {
    fn available(&self) -> bool {
        Backend::available(self)
    }
}

pub struct StaffGuard {
    backend: Arc<dyn Available>,
    auth: Arc<StaffAuth>,
}

impl StaffGuard {
    pub fn new(backend: Arc<dyn Available>, auth: Arc<StaffAuth>) -> StaffGuard {
        StaffGuard { backend, auth }
    }
}

pub fn unavailable(res: &mut Response) {
    error(res, 503, staff_errors::UNAVAILABLE, staff_errors::UNAVAILABLE_MESSAGE);
}

fn error(res: &mut Response, status: u16, kind: &str, message: &str) {
    res.set_status(status);
    res.set_content_type(Some("application/json"));
    res.set_charset(Some("UTF-8"));
    res.print(&format!(r#"{{"error":"{kind}","message":"{message}"}}"#));
}

impl Filter for StaffGuard {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        res.set_header("Cache-Control", Some("no-store"));
        if !self.backend.available() {
            unavailable(res);
            return Ok(());
        }
        let c = self.auth.check(self.auth.token(req).as_deref());
        if c.unknown() {
            unavailable(res);
            return Ok(());
        }
        let Some(s) = c.session else {
            error(res, 401, "unauthorized", "no session: log in first");
            return Ok(());
        };
        req.set_attribute(SESSION, s);
        chain.next(req, res)
    }
}
