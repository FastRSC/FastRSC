//! `WebMain`: `fastrsc-web <web.properties>`: the website ([`WebSettings`]), until it is stopped. One process serves the
//! world map of every realm and the logins to it, in process over the admin module's accounts ([`WebSessions`]), the
//! users' sign-up and sign-in (`SiteEndpoints`, `OAuthEndpoints`), the staff routes under `/api/staff` ([`StaffGuard`],
//! `StaffEndpoints`, `UserAdminEndpoints`, `IpSanctionEndpoints`) and the website's pages ([`pages`]): the home page
//! at `/` ([`home`]), the map's at `/map`; with `admin.bind` set, the admin API's HTTP surface on loopback too. The
//! realms run without it.
//!
//! The map needs no database. Started while the database cannot be reached, it serves the map and opens the
//! deployment once the database answers ([`Backend`]); meanwhile a session the map answered for before stays served, a
//! cookie it never answered for is shown the public's map with a notice, and a staff route answers 503
//! `database_unavailable`. Exits 2 on settings it cannot use, a realm whose bake is missing, stale or changed, and a
//! deployment the database refuses.
//!
//! The routes of `SiteEndpoints`, `OAuthEndpoints`, `UserAdminEndpoints`, `IpSanctionEndpoints`, `StaffEndpoints`,
//! `StaffEditEndpoints`, `AuctionEndpoints`, `LauncherEndpoints`, `HostedEndpoints` and `MemoryEndpoints`, and what a
//! page boots with of `SiteEndpoints`', are given [`start`] as [`SiteRoutes`], registered in WebMain's order.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use fastrsc_admin::admin_api::{AdminApi, shown};
use fastrsc_admin::operator::{OpenError, Operator};
use fastrsc_map_bake::baked_tree::BakedTree;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::auction_endpoints::AuctionEndpoints;
use crate::backend::{Backend, CallError, Opener, Refused};
use crate::hosted_endpoints::HostedEndpoints;
use crate::http::Site;
use crate::ip_sanction_endpoints::IpSanctionEndpoints;
use crate::launcher_endpoints::LauncherEndpoints;
use crate::logger::{self, Level, Logger};
use crate::map::game_site::GameSite;
use crate::map::map_service::{Beans, Extensions, HostPage, Links, MapService, RealmData};
use crate::map::map_tokens::MapTokens;
use crate::map_token_endpoint::MapTokenEndpoint;
use crate::memory_endpoints::MemoryEndpoints;
use crate::oauth_endpoints::OAuthEndpoints;
use crate::rate_limit::{self, RateLimit};
use crate::site_boot::{BootFacts, SiteBoot};
use crate::site_endpoints::SiteEndpoints;
use crate::slow_requests::{self, SlowRequests};
use crate::staff_edit_endpoints::StaffEditEndpoints;
use crate::staff_edits_hub::StaffEditsHub;
use crate::staff_endpoints::StaffEndpoints;
use crate::staff_guard::{self, StaffGuard};
use crate::staff_posts::StaffPosts;
use crate::stall_watch::StallWatch;
use crate::user_admin_endpoints::UserAdminEndpoints;
use crate::web_sessions::WebSessions;
use crate::web_settings::WebSettings;
use crate::{home, site_icons};

/// The bot program builder's demo: public, linked from nowhere, kept out of search engines by its own page.
pub const LAB: &str = "/lab/bots";

/// How long the website waits for a database connection, from its pool or the server, before it gives up a call.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// An API request this long or longer is logged with where its time went ([`SlowRequests`]), and so is the process
/// not running this long ([`StallWatch`]).
pub const SLOW: Duration = Duration::from_secs(1);

/// `HIGHEST_PRECEDENCE`.
const HIGHEST: i32 = i32::MIN;
/// `SiteBoot`'s `@Order(LOWEST_PRECEDENCE - 10)`.
const SITE_BOOT: i32 = i32::MAX - 10;

/// The website's pages (web/frontend, docs/web-frontend.md), each a bundle the jar holds under `fastrsc/web/pages/`,
/// served at its path; `classpath` the directory holding the jar's resources.
pub fn pages(classpath: &Path) -> Vec<HostPage> {
    let p = classpath.join("fastrsc/web/pages");
    vec![
        HostPage::new("/", p.join("home"), &home::ROUTES).expect("the home page"),
        HostPage::page(home::MAP, p.join("world")).expect("the map's page"),
        HostPage::page(LAB, p.join("lab")).expect("the lab's page"),
    ]
}

/// The website's beans, beside the map's, which its routes use.
#[derive(Clone)]
pub struct WebBeans {
    pub map: Beans,
    pub settings: Arc<WebSettings>,
    pub backend: Arc<Backend>,
    pub sessions: Arc<WebSessions>,
    pub posts: Arc<StaffPosts>,
    pub edits: Arc<StaffEditsHub>,
    /// The sign-up routes' clock, epoch ms.
    pub clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

/// Routes registered on the site with the website's beans.
pub type Routes = Box<dyn FnOnce(&mut Site, &WebBeans) -> Result<(), String>>;

/// Makes what a page boots with of `SiteEndpoints`' answers.
pub type MakeFacts = Box<dyn FnOnce(&WebBeans) -> Arc<dyn BootFacts>>;

/// The website's endpoints that are registered from outside this module, in WebMain's order.
pub struct SiteRoutes {
    /// `SiteEndpoints`, `OAuthEndpoints`, `UserAdminEndpoints`, `IpSanctionEndpoints`, `StaffEndpoints`.
    pub before_map_token: Routes,
    /// `StaffEditEndpoints`, `AuctionEndpoints`, `LauncherEndpoints`, `HostedEndpoints`, `MemoryEndpoints`.
    pub after_map_token: Routes,
    /// What a page boots with of `SiteEndpoints`' answers, made with the website's beans.
    pub boot_facts: MakeFacts,
}

/// The endpoints [`SiteRoutes`] names, each made with the website's beans and its routes registered in its class's
/// order; `SiteEndpoints` one bean, its routes' and the pages' boot facts'.
pub fn site_routes() -> SiteRoutes {
    let site_endpoints: Arc<OnceLock<Arc<SiteEndpoints>>> = Arc::new(OnceLock::new());
    let made = site_endpoints.clone();
    let errors = || logger::console("fastrsc.web.StaffErrors");
    SiteRoutes {
        before_map_token: Box::new(move |site, web| {
            let (b, s) = (&web.map, &web.settings);
            let site_settings = Arc::new(s.site.clone());
            let endpoints = Arc::new(SiteEndpoints::new(
                site_settings.clone(),
                web.backend.clone(),
                b.auth.clone(),
                b.auth_endpoints.clone(),
                b.settings.clone(),
                s.map_policy,
                b.game.clone(),
                logger::console("fastrsc.web.SiteEndpoints"),
                errors(),
            ));
            endpoints.routes(site)?;
            let _ = made.set(endpoints);
            Arc::new(OAuthEndpoints::new(
                site_settings,
                web.backend.clone(),
                web.sessions.clone(),
                b.auth.clone(),
                b.auth_endpoints.clone(),
                b.settings.clone(),
                logger::console("fastrsc.web.OAuthEndpoints"),
                errors(),
            ))
            .routes(site)?;
            Arc::new(UserAdminEndpoints::new(
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                web.posts.clone(),
                errors(),
            ))
            .routes(site)?;
            Arc::new(IpSanctionEndpoints::new(
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                web.posts.clone(),
                errors(),
            ))
            .routes(site)?;
            Arc::new(StaffEndpoints::new(
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                errors(),
            ))
            .routes(site)
        }),
        after_map_token: Box::new(move |site, web| {
            let (b, s) = (&web.map, &web.settings);
            Arc::new(StaffEditEndpoints::new(
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                web.edits.clone(),
                errors(),
            ))
            .routes(site)?;
            Arc::new(AuctionEndpoints::new(
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                web.edits.clone(),
                errors(),
            ))
            .routes(site)?;
            Arc::new(LauncherEndpoints::new(
                Arc::new(s.site.clone()),
                web.backend.clone(),
                b.auth.clone(),
                b.settings.clone(),
                s.map_policy,
                b.game.clone(),
                errors(),
            ))
            .routes(site)?;
            Arc::new(HostedEndpoints::new(
                &s.site,
                web.backend.clone(),
                b.auth.clone(),
                s.map_policy,
                b.settings.clone(),
                &b.classpath,
                logger::console("fastrsc.web.HostedMigrations"),
                logger::console("fastrsc.web.HostedUpdates"),
                errors(),
            ))
            .routes(site)?;
            Arc::new(MemoryEndpoints::new(web.backend.clone(), b.auth.clone(), s.map_policy, b.game.clone(), errors()))
                .routes(site)
        }),
        boot_facts: Box::new(move |_| {
            let facts: Arc<dyn BootFacts> =
                site_endpoints.get().expect("SiteEndpoints made before the boot facts").clone();
            facts
        }),
    }
}

/// `Files.createDirectories`' `IOException` for `e`, by its kind: Java's class and message where the kind names one
/// (the path), else a `FileSystemException` of the path and the system's reason.
fn directories_failed(path: &Path, e: &std::io::Error) -> OpenError {
    let shown = path.display().to_string();
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => OpenError::thrown("java.nio.file.AccessDeniedException", shown),
        std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::NotADirectory => {
            OpenError::thrown("java.nio.file.FileAlreadyExistsException", shown)
        }
        _ => OpenError::thrown("java.nio.file.FileSystemException", format!("{shown}: {e}")),
    }
}

/// Why the website did not start.
#[derive(Debug)]
pub enum StartError {
    /// `Backend.Refused`: the database answered but refused the deployment.
    Refused(Refused),
    /// A `RuntimeException`.
    Failed(String),
}

struct State {
    closing: bool,
    http: Option<AdminApi>,
}

struct Inner {
    state: Mutex<State>,
    posts: Arc<StaffPosts>,
    edits: Arc<StaffEditsHub>,
    log: Logger,
}

pub struct WebMain {
    map: MapService,
    backend: Arc<Backend>,
    timer: crate::timer::Timer,
    stalls: StallWatch,
    inner: Arc<Inner>,
}

/// `main`: the exit status the process ends with, after the website stops at a signal. `routes`: more routes beside
/// the website's own, as [`start`] takes them; none in `fastrsc-web`.
pub fn main(args: &[String], routes: Vec<Routes>, site_routes: SiteRoutes, classpath: PathBuf) -> i32 {
    let log = logger::console("fastrsc.web.WebMain");
    if args.len() != 1 {
        eprintln!("usage: fastrsc-web <web.properties>");
        return 2;
    }
    let settings = match WebSettings::load(Path::new(&args[0])) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{}: {e}", args[0]);
            return 2;
        }
    };
    let mut realms = Vec::new();
    let mut unusable = Vec::new();
    for r in &settings.map.realms {
        match BakedTree::open(&r.bake_dir) {
            Ok(tree) => realms.push(RealmData { realm: r.clone(), tree: Arc::new(tree) }),
            Err(e) => unusable.push(format!("realm {}: {}; bake it with\n  {}", r.key, e, r.bake.command(&r.bake_dir))),
        }
    }
    if !unusable.is_empty() {
        eprintln!("{}: the map serves only a bake made ahead of time (docs/deploy.md, Baking the map)", args[0]);
        for u in unusable {
            eprintln!("{u}");
        }
        return 2;
    }
    let listen = settings.map.listen;
    let keys: Vec<String> = settings.map.realms.iter().map(|r| r.key.clone()).collect();
    let web = match start(settings, realms, routes, site_routes, classpath, Arc::new(crate::http::date::now_ms)) {
        Ok(w) => w,
        Err(StartError::Refused(e)) => {
            eprintln!("{}: the database refused the deployment: {e}", args[0]);
            return 2;
        }
        Err(StartError::Failed(e)) => {
            log(Level::Error, &format!("the website could not start\n{e}"));
            return 1;
        }
    };
    log(
        Level::Info,
        &format!("the website serves http://{}:{}/map: the map of {}", listen.ip(), web.port(), keys.join(", ")),
    );
    wait_for_stop();
    web.close();
    0
}

/// Waits for SIGINT or SIGTERM, on which the JVM runs its shutdown hooks.
fn wait_for_stop() {
    let mut signals = Signals::new([SIGINT, SIGTERM]).expect("the stop signals");
    let _ = signals.forever().next();
}

/// `System.nanoTime`'s stand-in: nanoseconds since the process's first ask of it.
fn nano_time() -> i64 {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    ORIGIN.elapsed().as_nanos() as i64
}

/// Starts the website: the map at once, and the deployment as soon as the database answers.
///
/// - `routes`: more routes for the map's server, beside the website's own
/// - `clock`: the sign-up routes' rate limit ([`RateLimit`]) counts its minutes by it, epoch ms
pub fn start(
    settings: WebSettings,
    realms: Vec<RealmData>,
    routes: Vec<Routes>,
    site_routes: SiteRoutes,
    classpath: PathBuf,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
) -> Result<WebMain, StartError> {
    let (file, scratch) = (settings.file.clone(), settings.scratch.clone());
    start_with(
        settings,
        realms,
        routes,
        site_routes,
        classpath,
        Box::new(move || {
            std::fs::create_dir_all(&scratch).map_err(|e| directories_failed(&scratch, &e))?;
            Operator::open_waiting(&file, &scratch, CONNECT_TIMEOUT)
        }),
        clock,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn start_with(
    settings: WebSettings,
    realms: Vec<RealmData>,
    routes: Vec<Routes>,
    site_routes: SiteRoutes,
    classpath: PathBuf,
    opener: Opener,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
) -> Result<WebMain, StartError> {
    let settings = Arc::new(settings);
    let timer = crate::timer::Timer::new("website upkeep");
    let log = logger::console("fastrsc.web.WebMain");
    let info: Arc<dyn Fn(&str) + Send + Sync> = {
        let log = log.clone();
        Arc::new(move |l: &str| log(Level::Info, l))
    };
    // The website, once made, is told the deployment opened: always after, as the backend starts only then.
    let made: Arc<OnceLock<Arc<Inner>>> = Arc::new(OnceLock::new());
    // The website's public_clients_only holds for what the deployment relates and holds by address as the worlds' does.
    let public_only = settings.map.client_address.public_only();
    let open: Opener = Box::new(move || {
        let op = opener()?;
        if public_only {
            op.accounts().public_clients_only();
        }
        Ok(op)
    });
    let backend_log = logger::console("fastrsc.web.Backend");
    let backend = Arc::new(Backend::new(
        open,
        {
            let (made, settings) = (made.clone(), settings.clone());
            Box::new(move |op: &Operator| made.get().expect("the website made").opened(op, &settings))
        },
        {
            let info = info.clone();
            Box::new(move |l: &str| info(l))
        },
        Box::new(move |l: &str| backend_log(Level::Warn, l)),
        Arc::new(nano_time),
    ));
    let sessions = Arc::new(WebSessions::new(backend.clone(), settings.map_policy));
    let posts = Arc::new(StaffPosts::new(info.clone()));
    let edits = Arc::new(StaffEditsHub::new(posts.clone(), info.clone()));
    let tokens = {
        let b = backend.clone();
        Arc::new(MapTokens::new(
            Box::new(move || b.call(|op| op.deployment().map_token_key(&random_secret))),
            Box::new(crate::http::date::now_ms),
        ))
    };
    let game = {
        let t = tokens.clone();
        Arc::new(GameSite::new(
            settings.map.game_origin.clone(),
            settings.map.game_origin_local.clone(),
            settings.map.realms.iter().map(|r| r.key.clone()).collect(),
            Box::new(move |realm| t.site(realm).ok()),
            Box::new(nano_time),
        ))
    };
    let configure = {
        let (settings, backend, sessions, posts, edits) =
            (settings.clone(), backend.clone(), sessions.clone(), posts.clone(), edits.clone());
        Box::new(move |site: &mut Site, beans: &Beans| -> Result<(), String> {
            let web = WebBeans { map: beans.clone(), settings, backend, sessions, posts, edits, clock };
            let s = &web.settings;
            let slow_log = logger::console("fastrsc.web.SlowRequests");
            site.filter(
                HIGHEST,
                &slow_requests::PATTERNS,
                SlowRequests::new(SLOW, move |l: &str| slow_log(Level::Warn, l)),
            );
            let limit_clock = web.clock.clone();
            site.filter(
                HIGHEST + 5,
                &rate_limit::PATTERNS,
                RateLimit::new(
                    beans.settings.client_address.clone(),
                    move || limit_clock(),
                    s.site.rate_reads,
                    s.site.rate_writes,
                ),
            );
            site.filter(HIGHEST + 10, &staff_guard::PATTERNS, StaffGuard::new(web.backend.clone(), beans.auth.clone()));

            home::routes(site)?;
            (site_routes.before_map_token)(site, &web)?;
            Arc::new(MapTokenEndpoint::new(
                web.backend.clone(),
                beans.auth.clone(),
                beans.settings.clone(),
                s.map_policy,
                beans.tokens.clone(),
                &s.site,
                logger::console("fastrsc.web.StaffErrors"),
            ))
            .routes(site)?;
            (site_routes.after_map_token)(site, &web)?;
            let facts = (site_routes.boot_facts)(&web);
            site.filter(
                SITE_BOOT,
                &["/*"],
                SiteBoot::new(
                    facts,
                    beans.auth_endpoints.clone(),
                    beans.build.clone(),
                    beans.game.clone(),
                    beans.settings.clone(),
                    Arc::new(s.site.clone()),
                    beans.classpath.clone(),
                    logger::console("fastrsc.web.SiteBoot"),
                ),
            );
            site_icons::configure(&beans.classpath, site)?;
            for r in routes {
                r(site, &web)?;
            }
            Ok(())
        })
    };
    let map = MapService::start(
        settings.map.clone(),
        realms,
        sessions.clone(),
        Links { game, tokens },
        Extensions { configure, pages: pages(&classpath) },
        classpath,
        Arc::new(crate::http::date::now_ms),
        Arc::new(|name: &'static str| logger::console(name)),
    )
    .map_err(|e| {
        timer.shutdown_now();
        StartError::Failed(e)
    })?;
    // A session the logins answer for in another scope: the worlds end its map links, whose pages ask for tokens in
    // it (docs/2026-11-24-world-map.md §7.2). Its end is the logins' own news.
    let map_auth = map.auth().clone();
    {
        let (auth, timer, backend, log) = (Arc::downgrade(&map_auth), timer.clone(), backend.clone(), log.clone());
        map_auth.on_rescope(move |token| {
            let Some(s) = auth.upgrade().and_then(|a| a.known(token)) else { return };
            let session = s.login().session;
            let at = s.checked_ms();
            let (backend, log) = (backend.clone(), log.clone());
            timer.schedule(Duration::ZERO, move || {
                if let Err(e) = backend.call(|op| op.accounts().map_session_rescoped(&session, at)) {
                    log(
                        Level::Warn,
                        &format!(
                            "map session {session}: its change could not be told the worlds: {}",
                            call_error_string(&e)
                        ),
                    );
                }
            });
        });
    }
    let stall_log = logger::console("fastrsc.web.StallWatch");
    let inner = Arc::new(Inner { state: Mutex::new(State { closing: false, http: None }), posts, edits, log });
    let web = WebMain {
        map,
        backend: backend.clone(),
        timer: timer.clone(),
        stalls: StallWatch::new(SLOW, move |l: &str| stall_log(Level::Warn, l)),
        inner: inner.clone(),
    };
    let _ = made.set(inner);
    if let Err(e) = backend.start(&timer) {
        web.close();
        return Err(StartError::Refused(e));
    }
    Ok(web)
}

/// 32 bytes from the system's random source: a new map token key's secret.
fn random_secret() -> [u8; 32] {
    let mut b = [0; 32];
    getrandom::fill(&mut b).expect("the system's random source");
    b
}

/// A failed call's `toString()`: its class and message.
fn call_error_string<E: std::fmt::Display>(e: &CallError<E>) -> String {
    match e {
        CallError::Unavailable(u) => format!("fastrsc.web.Backend$Unavailable: {u}"),
        CallError::Failed(f) => f.to_string(),
    }
}

impl Inner {
    /// Once the deployment opens: the staff Discord channel's webhooks its confs name ([`StaffPosts`]), and the admin
    /// API's HTTP surface, when the settings ask for it, unless closing.
    fn opened(&self, op: &Operator, settings: &WebSettings) {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !st.closing {
            self.posts.opened(op);
            self.edits.opened(op);
        }
        let Some(s) = &settings.admin_http else { return };
        if st.http.is_some() || st.closing {
            return;
        }
        let log = self.log.clone();
        match AdminApi::start(op.accounts().clone(), s, Arc::new(move |line: &str| log(Level::Info, line))) {
            Ok(h) => {
                (self.log)(Level::Info, &format!("the admin API listens on {}", shown(h.address())));
                st.http = Some(h);
            }
            Err(e) => (self.log)(Level::Error, &format!("the admin API could not start on {}\n{e:?}", s.bind)),
        }
    }
}

impl WebMain {
    pub fn port(&self) -> u16 {
        self.map.port()
    }

    pub fn map(&self) -> &MapService {
        &self.map
    }

    pub fn backend(&self) -> &Arc<Backend> {
        &self.backend
    }

    /// The admin API's address while it serves.
    pub fn http(&self) -> Option<std::net::SocketAddr> {
        self.inner.state.lock().unwrap_or_else(PoisonError::into_inner).http.as_ref().map(AdminApi::address)
    }

    /// Stops the map, then the deployment; the backend's close waits for an opening in flight, so the admin API it
    /// may have started is closed after it.
    pub fn close(&self) {
        self.inner.state.lock().unwrap_or_else(PoisonError::into_inner).closing = true;
        self.timer.shutdown_now();
        self.stalls.close();
        self.map.close();
        self.inner.edits.close();
        self.inner.posts.close();
        self.backend.close();
        let h = self.inner.state.lock().unwrap_or_else(PoisonError::into_inner).http.take();
        if let Some(mut h) = h {
            h.close();
        }
    }
}
