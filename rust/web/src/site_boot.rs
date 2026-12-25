//! `SiteBoot`: what a page knows at its first paint: the home page and its routes ([`home::ROUTES`]), the browser
//! client's page ([`CLIENT`], a route of the home page's while the settings name a client), the map's page and the
//! lab's (`WebMain.LAB`) are sent from here, their `index.html` with `<script id="boot" type="application/json">{
//! "session", "build", "me", "site", "game", "worlds", "activity", "realmPlayers"}</script>` before its `</head>`: `session` the
//! login the page is served as, in `/api/auth/status`'s shape ([`AuthEndpoints::session_of`]), `build` the build it is
//! ([`PageBuild`]; absent for a dev build), `me` the `/api/me` answer for the request's session (null signed out),
//! `site` and `activity` the `/api/site` and `/api/activity` ones, `game` the origin of the game process, which serves
//! the worlds live ([`GameSite`]), and `worlds` and `realmPlayers` its `/api/worlds` and `/api/realms/players`. So the page draws who is signed in, and each realm's facts, figures and card's shot,
//! without asking first; `me` and the facts after it are left out while they cannot be read, and the page asks for them
//! itself. Beside it go the page's link-preview tags ([`link_tags`]: its title, the online counts, the absolute URL of
//! the page and of a realm's 3D card image), for the readers of a shared link that run no script. The page is never
//! kept (`no-store`), so one sent to a session is not another's; its assets are the same for all and kept as ever. A
//! page whose `index.html` the jar does not hold is left to the host pages (`HostPages`).
//!
//! `me`, `site` and `activity` are `SiteEndpoints`' answers, which the website gives this as [`BootFacts`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use fastrsc_map::json::Value;

use crate::http::pattern::{PathContainer, PathPattern};
use crate::http::{Chain, Filter, Request, Response, Thrown, date};
use crate::link_tags;
use crate::logger::{Level, Logger};
use crate::map::auth_endpoints::AuthEndpoints;
use crate::map::game_site::GameSite;
use crate::map::map_settings::MapSettings;
use crate::map::page_build::PageBuild;
use crate::site_settings::SiteSettings;
use crate::{home, web_main};

const HEAD_END: &str = "</head>";
const HOME: &str = "fastrsc/web/pages/home/index.html";
const MAP: &str = "fastrsc/web/pages/world/index.html";
const LAB: &str = "fastrsc/web/pages/lab/index.html";
/// The browser client's page, a route of the home page's; its frame and files are the map's (`PlayEndpoints`).
pub const CLIENT: &str = "/play/web";
/// The page that approves a launcher's or runner's sign-in, its code typed (docs/launcher.md §4.3).
pub const LINK: &str = "/link";

/// What `SiteEndpoints` answers that a page boots with: `/api/me` for the request's session (null signed out),
/// `/api/site` and `/api/activity`. Each fails as the Java throws a `RuntimeException`, with its `toString()`.
pub trait BootFacts: Send + Sync {
    fn me_or_null(&self, request: &Request) -> Result<Value, String>;
    fn site_facts(&self) -> Result<Value, String>;
    fn activity_facts(&self) -> Result<Value, String>;
}

pub struct SiteBoot {
    endpoints: Arc<dyn BootFacts>,
    auth: Arc<AuthEndpoints>,
    build: Arc<PageBuild>,
    worlds: Arc<GameSite>,
    settings: Arc<MapSettings>,
    site: Arc<SiteSettings>,
    client: bool,
    launcher: bool,
    /// The directory holding the jar's resources (`fastrsc/web/…`).
    classpath: PathBuf,
    pages: Mutex<HashMap<&'static str, String>>,
    log: Logger,
    home_routes: Vec<PathPattern>,
}

impl SiteBoot {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        endpoints: Arc<dyn BootFacts>,
        auth: Arc<AuthEndpoints>,
        build: Arc<PageBuild>,
        worlds: Arc<GameSite>,
        settings: Arc<MapSettings>,
        site: Arc<SiteSettings>,
        classpath: PathBuf,
        log: Logger,
    ) -> SiteBoot {
        let client = settings.play.is_some();
        let launcher = site.launcher.enabled;
        SiteBoot {
            endpoints,
            auth,
            build,
            worlds,
            settings,
            site,
            client,
            launcher,
            classpath,
            pages: Mutex::new(HashMap::new()),
            log,
            home_routes: home::ROUTES
                .iter()
                .map(|r| PathPattern::parse(r).expect("a route of the home page's"))
                .collect(),
        }
    }

    /// The page a request loads: the home page at `/` (but an old map link, `/?world=`, which `Home` redirects), at its
    /// routes, with a `client` at [`CLIENT`], and with the `launcher` at [`LINK`]; the map's at `/map` and any path
    /// below it that names no file outside its assets; the lab's at `WebMain.LAB`.
    pub fn page(&self, request: &mut Request) -> Result<Option<&'static str>, Thrown> {
        if request.method() != "GET" {
            return Ok(None);
        }
        let path = request.original_uri().to_string();
        if path == "/" {
            let world = request.param("world").map_err(|_| Thrown(400))?.is_some();
            return Ok((!world).then_some(HOME));
        }
        if path == CLIENT || path == format!("{CLIENT}/") {
            return Ok(self.client.then_some(HOME));
        }
        if path == LINK {
            return Ok(self.launcher.then_some(HOME));
        }
        if path == home::MAP || path == format!("{}/", home::MAP) {
            return Ok(Some(MAP));
        }
        if path == web_main::LAB || path == format!("{}/", web_main::LAB) {
            return Ok(Some(LAB));
        }
        if path.starts_with(&format!("{}/", home::MAP)) {
            let last = &path[path.rfind('/').expect("a slash") + 1..];
            return Ok((!(last.contains('.') || path.starts_with(&format!("{}/assets/", home::MAP)))).then_some(MAP));
        }
        let c = PathContainer::parse(&path);
        Ok(self.home_routes.iter().any(|r| r.match_and_extract(&c).is_some()).then_some(HOME))
    }

    /// The page's `index.html` as the jar holds it, read once; none for none.
    fn html(&self, name: &'static str) -> Option<String> {
        if let Some(had) = self.pages.lock().unwrap_or_else(PoisonError::into_inner).get(name) {
            return Some(had.clone());
        }
        let read = match std::fs::read(self.classpath.join(name)) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                (self.log)(Level::Warn, &format!("/{name} unreadable: java.io.IOException: {e}"));
                return None;
            }
        };
        self.pages.lock().unwrap_or_else(PoisonError::into_inner).insert(name, read.clone());
        Some(read)
    }

    /// The link-preview tags and the boot script.
    fn head(&self, request: &Request) -> String {
        let listing = self.worlds.listing();
        let has_card = |realm: &str| self.worlds.has_card(realm);
        let tags = match self.settings.client_address.forwarded_https_request(request) {
            Ok(https) => link_tags::of(
                request,
                &self.settings,
                self.site.public_url.as_ref(),
                self.worlds.origin(),
                https,
                &listing,
                &has_card,
                date::now_ms(),
            ),
            Err(e) => {
                (self.log)(Level::Warn, &format!("a page sent without its link-preview tags: {e}"));
                String::new()
            }
        };
        tags + &self.script(request, listing)
    }

    /// The boot script.
    fn script(&self, request: &Request, listing: Vec<Value>) -> String {
        let mut boot = vec![("session", self.auth.session_of(request))];
        if let Some(b) = &self.build.value {
            boot.push(("build", Value::str(b.as_str())));
        }
        let facts = (|| -> Result<Vec<(&'static str, Value)>, String> {
            Ok(vec![
                ("me", self.endpoints.me_or_null(request)?),
                ("site", self.endpoints.site_facts()?),
                ("game", Value::str(self.worlds.origin())),
                ("worlds", Value::Array(listing)),
                ("activity", self.endpoints.activity_facts()?),
                ("realmPlayers", self.worlds.realm_players_json()),
            ])
        })();
        match facts {
            Ok(f) => boot.extend(f),
            Err(e) => (self.log)(Level::Warn, &format!("a page sent without its boot facts: {e}")),
        }
        // In a script element only "</" could end it early; < escaped everywhere keeps any name from doing so.
        let json = Value::object(boot).to_json().replace('<', "\\u003c");
        format!("<script id=\"boot\" type=\"application/json\">{json}</script>")
    }
}

impl Filter for SiteBoot {
    fn filter(&self, req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
        let html = match self.page(req)? {
            Some(name) => self.html(name),
            None => None,
        };
        let Some(html) = html else {
            return chain.next(req, res);
        };
        let sent = match html.find(HEAD_END) {
            Some(at) => format!("{}{}{}", &html[..at], self.head(req), &html[at..]),
            None => html,
        };
        let out = sent.into_bytes();
        res.set_status(200);
        res.set_content_type(Some("text/html;charset=UTF-8"));
        res.set_header("Cache-Control", Some("no-store"));
        res.set_content_length(out.len() as i64);
        res.write(&out);
        Ok(())
    }
}
