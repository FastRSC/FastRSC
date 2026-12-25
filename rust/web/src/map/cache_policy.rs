//! `CachePolicy`: how long each response may be kept, by a browser or a cache in front of the service, and who may
//! have a realm's staff files:
//!
//! - a realm's assets under its root ([`RealmAddress`]), `/c/<key>/<hash>/…`: for good ([`FOREVER`]); its staff's 2D
//!   floors (`BakedTree.staffOnly`) only to a staff session, kept by its browser alone and revalidated each time
//!   ([`STAFF`]), so a browser whose session ended is refused them, as anyone else is, 403; under a root the service
//!   does not serve, 404; both [`NEVER`];
//! - `/api/…`, the logins and every other answer of the moment: [`NEVER`], but where an endpoint says otherwise
//!   (`/api/realms`, which names the roots, is revalidated each time);
//! - a host's page ([`HostPage`]), the world map's among them: its `assets/`, named by their content, for good, and
//!   everything else of it [`NEVER`], so a reload always loads the build the service serves, whatever the dates of the
//!   page it had and of the one served; the root page's are its `/index.html`, `/assets/` and routes;
//! - `/`, the root page or a redirect, and `/play/web`, the browser client's page (the host's root page there, as a
//!   page of a session's own): [`NEVER`];
//! - anything else: revalidated each time.
//!
//! An error is never kept. Every decision reads the path the servlet container mapped the request by, decoded,
//! normalised and without its path parameters, never the raw request URI: the path [`realm_files`] reads
//! ([`Asked`]), so no spelling of a staff's floor is a realm asset here and a staff's file there.

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_live_map::assets::baked_files;

use crate::http::pattern::{PathContainer, PathPattern};
use crate::http::{Chain, Filter, Head, Request, Response, Thrown, Wrapper};
use crate::map::map_service::HostPage;
use crate::map::realm_address::RealmAddress;
use crate::map::realm_files::{self, Asked};
use crate::map::staff_auth::StaffAuth;

pub const FOREVER: &str = "public, max-age=31536000, immutable";
pub const STAFF: &str = "private, no-cache";
pub const NEVER: &str = "no-store";
pub const REVALIDATE: &str = "no-cache";
const CLIENT_PAGE: &str = "/play/web";

pub struct CachePolicy {
    realms: HashMap<String, RealmAddress>,
    auth: Arc<StaffAuth>,
    host_paths: Vec<String>,
    root_routes: Vec<PathPattern>,
}

impl CachePolicy {
    pub fn new(realms: &[RealmAddress], auth: Arc<StaffAuth>, host_pages: &[HostPage]) -> Result<CachePolicy, String> {
        let root_routes = host_pages
            .iter()
            .filter(|p| p.root())
            .flat_map(|p| p.routes.iter())
            .map(|r| PathPattern::parse(r))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CachePolicy {
            realms: realms.iter().map(|r| (r.key.clone(), r.clone())).collect(),
            auth,
            host_paths: host_pages.iter().filter(|p| !p.root()).map(|p| p.path.clone()).collect(),
            root_routes,
        })
    }

    fn root_route(&self, path: &str) -> bool {
        if self.root_routes.is_empty() {
            return false;
        }
        let c = PathContainer::parse(path);
        self.root_routes.iter().any(|r| r.match_and_extract(&c).is_some())
    }

    fn host_path(&self, path: &str) -> Option<&str> {
        if path == "/index.html" || path.starts_with("/assets/") || self.root_route(path) {
            return Some("/");
        }
        self.host_paths.iter().find(|p| path == p.as_str() || path.starts_with(&format!("{p}/"))).map(String::as_str)
    }

    fn realm_asset(
        &self,
        asked: Option<Asked>,
        req: &mut Request,
        res: &mut Response,
        chain: Chain<'_>,
    ) -> Result<(), Thrown> {
        let Some((asked, realm)) = asked.and_then(|a| self.realms.get(&a.key).map(|r| (a, r))) else {
            refuse(res, 404);
            return Ok(());
        };
        if !realm.serves(&asked.hash) {
            refuse(res, 404);
            return Ok(());
        }
        let staff_only = asked.staff_only();
        if staff_only && !realm_files::staff(self.auth.session_of(req).as_deref()) {
            refuse(res, 403);
            return Ok(());
        }
        let policy = if staff_only { STAFF } else { FOREVER };
        if let Some(tag) = req.header("If-None-Match")
            && baked_files::matches(Some(tag), &asked.hash)
        {
            let etag = tag.strip_prefix("W/").unwrap_or(tag).to_string();
            res.set_header("Cache-Control", Some(policy));
            res.set_header("ETag", Some(&etag));
            res.set_status(304);
            return Ok(());
        }
        keep(req, res, chain, policy)
    }
}

/// The path within the application the container mapped the request by: its servlet's path and the rest.
pub fn mapped_path(req: &Request) -> &str {
    req.servlet_path()
}

fn keep(req: &mut Request, res: &mut Response, chain: Chain<'_>, policy: &'static str) -> Result<(), Thrown> {
    let (kept, r) = res.wrapped(Kept { policy, decided: false }, |res| chain.next(req, res));
    r?;
    if !res.is_committed() && !kept.decided {
        let ok = res.status() < 300 || res.status() == 304;
        res.set_header("Cache-Control", Some(if ok { policy } else { NEVER }));
    }
    Ok(())
}

fn refuse(res: &mut Response, status: u16) {
    res.set_header("Cache-Control", Some(NEVER));
    res.set_status(status);
}

/// A response kept as `policy` says if it succeeds, and never kept if it does not: the header goes on at its first
/// byte, when its status is known, and whatever the handler sets in its place is dropped.
struct Kept {
    policy: &'static str,
    decided: bool,
}

impl Wrapper for Kept {
    fn passes(&self, name: &str) -> bool {
        !["Cache-Control", "Expires", "Pragma"].iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    fn body_begins(&mut self, head: &mut Head) {
        if self.decided {
            return;
        }
        self.decided = true;
        let ok = head.status < 300 || head.status == 304;
        head.set("Cache-Control", Some(if ok { self.policy } else { NEVER }));
    }

    fn send_error(&mut self, head: &mut Head) {
        self.decided = true;
        head.set("Cache-Control", Some(NEVER));
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

impl Filter for CachePolicy {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        let path = mapped_path(req).to_string();
        let asked = Asked::of(req);
        let host = self.host_path(&path);
        if asked.is_some() || path == "/c" || path.starts_with("/c/") {
            self.realm_asset(asked, req, res, chain)
        } else if let Some(host) = host {
            if path.starts_with(&format!("{}/assets/", if host == "/" { "" } else { host })) {
                keep(req, res, chain, FOREVER)
            } else {
                res.set_header("Cache-Control", Some(NEVER));
                chain.next(req, res)
            }
        } else if path.starts_with("/api/") || path == "/" || path == CLIENT_PAGE || path == format!("{CLIENT_PAGE}/") {
            res.set_header("Cache-Control", Some(NEVER));
            chain.next(req, res)
        } else {
            keep(req, res, chain, REVALIDATE)
        }
    }
}
