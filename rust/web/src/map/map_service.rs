//! `MapService`: the world map of fastrsc's realms, served over HTTP: each realm's 2D and 3D world, baked ahead of time
//! ([`BakedTree`]), under a root of the realm's own named by their content ([`RealmAddress`]; [`RealmsEndpoint`] lists
//! them, [`RealmFiles`] serves them); the tokens a viewer reads the worlds with, over each world's JVM link
//! ([`MapTokens`]); the game process, which serves the worlds live ([`GameSite`]); and the browser game client's page
//! ([`PlayEndpoints`]) when the settings name one. [`CachePolicy`] says how long each answer may be kept.
//! It runs until [`MapService::close`]; the map's sessions are the [`StaffLogins`]', and outlive it.
//!
//! A host application adds to the same server through [`Extensions`]: its own routes and filters, which may use the
//! service's beans ([`Beans`]), and pages of its own under paths of their own.
//!
//! Spring Boot's application context becomes [`MapService::start`]: the beans made in the order the context makes
//! them, the filters in their orders, and the request mappings in the order Spring registers them: the host's
//! configurations first (the application's own sources), then the map's imports (`AuthEndpoints`, `RealmsEndpoint`,
//! `PlayEndpoints`); the resource handlers Spring Boot's own first (its
//! `WebMvcAutoConfigurationAdapter` is `@Order(0)`), then the host's, the client's files and the host pages'.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

use fastrsc_map_bake::baked_tree::BakedTree;

use crate::http::{Resources, Server, Site, Stopper};
use crate::logger::{Level, Logger};
use crate::map::auth_endpoints::AuthEndpoints;
use crate::map::cache_policy::CachePolicy;
use crate::map::game_site::{self, GameSite};
use crate::map::map_settings::{MapSettings, Realm};
use crate::map::map_tokens::MapTokens;
use crate::map::page_build::{self, PageBuild};
use crate::map::realm_address::RealmAddress;
use crate::map::realm_addresses::RealmAddresses;
use crate::map::realm_files::{self, RealmFiles};
use crate::map::realms_endpoint::RealmsEndpoint;
use crate::map::staff_auth::StaffAuth;
use crate::map::staff_logins::StaffLogins;
use crate::map::{host_pages, map_web};
use crate::timer::Timer;

/// A realm of the settings, and its bake.
pub struct RealmData {
    pub realm: Realm,
    pub tree: Arc<BakedTree>,
}

/// A page a host serves at `path` and under it (a single-page application): the files of `location`, a directory,
/// and its `index.html` for any path below that names no file and has no extension. Its `assets/`, named by their
/// content as a bundler names them, may be kept for good; everything else of it is `no-store`, so a staff session's
/// page is never kept by a cache in front of the service.
///
/// The root page, at `/`, takes only what it names, as every other path is someone else's: its `index.html`, its
/// `assets/` at `/assets/`, and its `routes`, path patterns (`/play/{world}`) each of which loads its `index.html`.
/// Its path itself is the host's to serve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostPage {
    pub path: String,
    pub location: PathBuf,
    pub routes: Vec<String>,
}

/// Paths the map serves itself.
const MAPS: [&str; 3] = ["/api", "/c", "/play"];

impl HostPage {
    /// - `path`: `/`, or `/` and one or more segments, with no `/` at the end, under neither `/api` nor a path of the
    ///   map's own
    /// - `routes`: the root page's routes, none under `/api`, `/c` or the browser client's paths; none for another
    ///   page, which takes every path below its own
    ///
    /// Refused (`IllegalArgumentException`) with why otherwise.
    pub fn new(path: &str, location: PathBuf, routes: &[&str]) -> Result<HostPage, String> {
        let root = path == "/";
        if !root && !page_path(path) {
            return Err(format!("a page's path is /<segment>…, not {path}"));
        }
        for m in MAPS {
            if path == m || path.starts_with(&format!("{m}/")) {
                return Err(format!("the map serves {m} itself: {path}"));
            }
        }
        if !root && !routes.is_empty() {
            return Err(format!("only the root page names routes: {path}"));
        }
        for &r in routes {
            if !r.starts_with('/') || r == "/" || r.starts_with("/assets/") || r == "/index.html" {
                return Err(format!("a route is a path of the page's own below /, not {r}"));
            }
            let fixed = r.find('{').map_or(r, |i| &r[..i]);
            if fixed == "/api"
                || fixed.starts_with("/api/")
                || fixed == "/c"
                || fixed.starts_with("/c/")
                || r == "/play"
                || r == "/play/"
                || fixed == "/play/web"
                || fixed.starts_with("/play/web/")
            {
                return Err(format!("the map serves {r} itself"));
            }
        }
        Ok(HostPage { path: path.to_string(), location, routes: routes.iter().map(|r| r.to_string()).collect() })
    }

    /// A page at `path` that takes every path below it.
    pub fn page(path: &str, location: PathBuf) -> Result<HostPage, String> {
        HostPage::new(path, location, &[])
    }

    pub fn root(&self) -> bool {
        self.path == "/"
    }
}

/// `(/(?!\.\.?(/|$))[A-Za-z0-9._-]+)+`: one or more segments, each of those characters and neither `.` nor `..`.
fn page_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else { return false };
    rest.split('/').all(|s| {
        !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

/// The map's beans, which a host's routes may use.
#[derive(Clone)]
pub struct Beans {
    pub settings: Arc<MapSettings>,
    pub auth: Arc<StaffAuth>,
    pub build: Arc<PageBuild>,
    pub game: Arc<GameSite>,
    pub tokens: Arc<MapTokens>,
    pub addresses: Arc<RealmAddresses>,
    pub auth_endpoints: Arc<AuthEndpoints>,
    /// The directory holding the jar's resources (`fastrsc/web/…`).
    pub classpath: PathBuf,
}

/// The host's routes, filters and resource handlers, registered on the site with the map's beans.
pub type Configure = Box<dyn FnOnce(&mut Site, &Beans) -> Result<(), String>>;

/// What a host application adds to the map's server.
pub struct Extensions {
    /// Its routes, filters and resource handlers, registered before the map's own routes.
    pub configure: Configure,
    /// Pages served beside the map's, each under a path of its own.
    pub pages: Vec<HostPage>,
}

impl Extensions {
    /// Nothing added: the map alone.
    pub fn none() -> Extensions {
        Extensions { configure: Box::new(|_, _| Ok(())), pages: Vec::new() }
    }
}

/// Where the worlds are read: the game process, and the tokens to read them with.
pub struct Links {
    pub game: Arc<GameSite>,
    pub tokens: Arc<MapTokens>,
}

/// The loggers of the map's classes, by class name.
pub type Loggers = Arc<dyn Fn(&'static str) -> Logger + Send + Sync>;

pub struct MapService {
    port: u16,
    stopper: Stopper,
    upkeep: Timer,
    beans: Beans,
}

/// `Ordered.HIGHEST_PRECEDENCE`.
pub const HIGHEST: i32 = i32::MIN;
/// `Ordered.LOWEST_PRECEDENCE`.
pub const LOWEST: i32 = i32::MAX;

impl MapService {
    /// Starts serving `settings`' realms, whose bakes `realms` holds, in the settings' order. `classpath` the
    /// directory holding the jar's resources; `clock` epoch ms.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        settings: MapSettings,
        realms: Vec<RealmData>,
        logins: Arc<dyn StaffLogins>,
        links: Links,
        extensions: Extensions,
        classpath: PathBuf,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        loggers: Loggers,
    ) -> Result<MapService, String> {
        let settings = Arc::new(settings);
        let addresses = Arc::new(RealmAddresses::new(
            realms.iter().map(|r| RealmAddress::new(&r.realm.key, r.tree.clone())).collect(),
        ));
        let auth = Arc::new(StaffAuth::new(
            logins,
            Arc::clone(&clock),
            |_| {},
            &settings.session_cookie.name,
            &settings.session_cookie.former,
            loggers("fastrsc.web.map.StaffAuth"),
        ));
        let roots: Vec<String> = addresses.all.iter().map(RealmAddress::root).collect();
        let build =
            Arc::new(PageBuild::of(&page_build::versions(&classpath.join("fastrsc/web/pages"), &roots), clock()));

        let mut site = Site::new();
        // Spring Boot's own resource handlers: no static files of its are in the jar.
        site.resources("/webjars/**", Resources::new(Vec::<PathBuf>::new()))?;
        site.resources("/**", Resources::new(Vec::<PathBuf>::new()))?;

        let cache = CachePolicy::new(&addresses.all, Arc::clone(&auth), &extensions.pages)?;
        let files = RealmFiles::new(&addresses.all, Arc::clone(&auth));
        let auth_endpoints = Arc::new(AuthEndpoints::new(Arc::clone(&auth), Arc::clone(&settings)));
        let beans = Beans {
            settings: Arc::clone(&settings),
            auth: Arc::clone(&auth),
            build: Arc::clone(&build),
            game: links.game,
            tokens: links.tokens,
            addresses: Arc::clone(&addresses),
            auth_endpoints: Arc::clone(&auth_endpoints),
            classpath: classpath.clone(),
        };

        (extensions.configure)(&mut site, &beans)?;
        site.filter(HIGHEST, &["/*"], map_web::write_guard());
        site.filter(HIGHEST + 1, &["/*"], cache);
        site.filter(LOWEST, &["/*"], map_web::build_header(Arc::clone(&build)));
        site.filter(LOWEST, &["/*"], game_site::forwarding(Arc::clone(&beans.game)));
        site.servlet_at(realm_files::MAPPING, move |req, res| files.get(req, res));

        auth_endpoints.routes(&mut site)?;
        Arc::new(RealmsEndpoint::new(Arc::clone(&settings), Arc::clone(&addresses))).routes(&mut site)?;
        map_web::play(&beans, &mut site)?;
        host_pages::resource_handlers(&extensions.pages, &mut site)?;
        host_pages::view_controllers(&extensions.pages, &mut site)?;

        // Spring Boot's `PortInUseException` for a port taken, as the JVM's site fails to start on one.
        let server = Server::bind(settings.listen, site).map_err(|e| match e.kind() {
            std::io::ErrorKind::AddrInUse => format!("Port {} is already in use", settings.listen.port()),
            _ => e.to_string(),
        })?;
        let port = server.local_addr().map_err(|e| e.to_string())?.port();
        let stopper = server.stopper().map_err(|e| e.to_string())?;
        std::thread::Builder::new()
            .name("http acceptor".into())
            .spawn(move || server.run())
            .map_err(|e| e.to_string())?;

        // Its own thread: the sessions' upkeep waits on the database.
        let upkeep = Timer::new("world map upkeep");
        let log = loggers("fastrsc.web.map.MapService");
        beat(&upkeep, Arc::clone(&auth), Arc::new(AtomicI32::new(0)), log);
        Ok(MapService { port, stopper, upkeep, beans })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn auth(&self) -> &Arc<StaffAuth> {
        &self.beans.auth
    }

    /// The game process as the website reads it.
    pub fn game(&self) -> &Arc<GameSite> {
        &self.beans.game
    }

    pub fn settings(&self) -> &Arc<MapSettings> {
        &self.beans.settings
    }

    /// The server's beans.
    pub fn beans(&self) -> &Beans {
        &self.beans
    }

    /// The realms' content addresses.
    pub fn addresses(&self) -> &Arc<RealmAddresses> {
        &self.beans.addresses
    }

    pub fn close(&self) {
        self.upkeep.shutdown_now();
        self.beans.auth.stop();
        self.stopper.stop();
    }
}

/// Every 5 s from 5 s on, with a fixed delay: the sessions' sweep, and every third their revalidation. A beat that
/// fails is logged, and the next one runs.
fn beat(upkeep: &Timer, auth: Arc<StaffAuth>, beats: Arc<AtomicI32>, log: Logger) {
    let t = upkeep.clone();
    upkeep.schedule(Duration::from_secs(5), move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            auth.sweep();
            if beats.fetch_add(1, Ordering::SeqCst) % 3 == 2 {
                auth.revalidate();
            }
        }));
        if let Err(e) = r {
            let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            log(Level::Warn, &format!("world map upkeep failed\n{}", why.unwrap_or_default()));
        }
        beat(&t, auth, beats, log);
    });
}
