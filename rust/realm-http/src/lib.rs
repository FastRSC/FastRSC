//! The game process's own HTTP (docs/2026-11-24-world-map.md §7.7): what pages read of the worlds live, served from
//! the worlds the process runs rather than from a copy of them at the website ([`process_live`]), on the process's
//! WebSocket ports beside its endpoints, under the paths [`PREFIXES`] (fastrsc-net's `ws::HttpService`):
//!
//! - `GET /api/worlds` and `GET /api/realms/players` ([`worlds_endpoint`]);
//! - `GET /api/realms/{key}/card3d/{n}.jpg` and `GET /api/realms/{key}/card.jpg` ([`realm_card3d`]), each realm's
//!   scene read at its first card, drawn on threads below the worlds' priority ([`nice`]);
//! - `POST /api/realms/{realm}/memory`, the website's memory asks ([`memory_asks`]).
//!
//! The website's other routes stay the website's: the pages, accounts and everything else of its database. Its pages
//! read these from the origin `/api/realms` and the pages' boot facts name.
//!
//! Every answer goes through the website's filters for its `/api/` answers, in their order: `WriteGuard` (no framing,
//! JSON writes of the site's own pages alone), then `CachePolicy` (`no-store` unless the endpoint says otherwise). As
//! the website's, no answer lets a page of another origin read it: the site's pages read these at its own origin. The
//! website's `Fastrsc-Build` header, which names its pages' build, is not sent: the process serves no page.

#![forbid(unsafe_code)]

pub mod card3d;
pub mod crowds_apart;
pub mod live;
pub mod log;
pub mod memory_asks;
pub mod nice;
pub mod process_live;
pub mod realm_card3d;
pub mod realm_cards;
pub mod realm_shot;
pub mod settings;
pub mod world_capacity;
pub mod world_links;
pub mod worlds_endpoint;

use std::sync::Arc;

use fastrsc_http::{Chain, Request, Response, Site, SiteService, Thrown};

use crate::live::{Live, Realms};
use crate::realm_card3d::RealmCard3d;
use crate::realm_cards::RealmCards;
use crate::worlds_endpoint::WorldsEndpoint;

/// Spring's `Ordered.HIGHEST_PRECEDENCE`, the filters' order.
const HIGHEST: i32 = i32::MIN;

pub use fastrsc_map::game_paths::PREFIXES;

/// `CachePolicy` as it decides every answer under `/api/`.
fn api_never(req: &mut Request, res: &mut Response, chain: Chain<'_>) -> Result<(), Thrown> {
    res.set_header("Cache-Control", Some("no-store"));
    chain.next(req, res)
}

/// The routes over `live`, and their worlds' endpoint and cards.
pub struct RealmSite {
    pub worlds: Arc<WorldsEndpoint>,
    pub cards: Arc<RealmCard3d>,
    pub site: Site,
}

impl RealmSite {
    pub fn new(realms: Arc<Realms>, live: Arc<dyn Live>, log: log::Log) -> Result<RealmSite, String> {
        let worlds = Arc::new(WorldsEndpoint::new(realms.clone(), live.clone()));
        Self::with(realms, live, worlds, log, Arc::new(fastrsc_http::date::now_ms))
    }

    /// The routes, the cards drawn by `clock` over `worlds`.
    pub fn with(
        realms: Arc<Realms>,
        live: Arc<dyn Live>,
        worlds: Arc<WorldsEndpoint>,
        log: log::Log,
        clock: realm_card3d::Clock,
    ) -> Result<RealmSite, String> {
        let cards = Arc::new(RealmCard3d::new(realms, worlds.clone(), log).with_clock(clock));
        worlds.cards_made(cards.clone() as Arc<dyn RealmCards>);
        let mut site = Site::new();
        site.filter(HIGHEST, &["/*"], fastrsc_live_map::write_guard::filter);
        site.filter(HIGHEST + 1, &["/*"], api_never);
        worlds.routes(&mut site)?;
        cards.clone().routes(&mut site)?;
        memory_asks::routes(live, &mut site)?;
        Ok(RealmSite { worlds, cards, site })
    }

    /// The site as a service a listener hands its connections to.
    pub fn service(self) -> SiteService {
        SiteService::new(self.site)
    }
}
