//! `Home`: the website's root, `/`: the home page (web/frontend's `home`, `WebMain.PAGES`), and its routes
//! ([`ROUTES`]). A link to the map made when the map was at the root (`/?world=…`) is a 302 to the map's page
//! ([`MAP`]) with its query kept; no other query is.

use crate::http::{Reply, Site};

/// Where the world map's page is served (`WebMain.PAGES`).
pub const MAP: &str = "/map";

/// The home page's own routes below `/`, each of which loads it: the staff pages (`/staff`) among them.
pub const ROUTES: [&str; 27] = [
    "/worlds",
    "/worlds/{realm}",
    "/play/{world:[0-9]+}",
    "/characters",
    "/characters/{realm}/{name}",
    "/account",
    "/login",
    "/hiscores",
    "/hiscores/{realm}",
    "/hiscores/{realm}/{name}",
    "/auctions",
    "/auctions/{realm}",
    "/bots",
    "/bots/{realm}",
    "/bots/{realm}/{name}",
    "/news",
    "/welcome",
    "/faq",
    "/rules",
    "/staff",
    "/staff/p/{name}",
    "/staff/u/{user:[0-9a-z]+}",
    "/staff/characters",
    "/staff/logins",
    "/staff/audit",
    "/staff/ips",
    "/staff/c/{realm}/{name}",
];

/// The controller's mapping.
pub fn routes(site: &mut Site) -> Result<(), String> {
    site.route(&["GET"], &["/"], |req, _| {
        if req.param("world")?.is_some() {
            return Ok(Reply::Redirect(format!("{MAP}?{}", req.query().unwrap_or("null"))));
        }
        Ok(Reply::Forward("/index.html".into()))
    })
}
