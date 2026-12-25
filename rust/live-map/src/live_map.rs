//! `LiveMap`: the live map's web endpoints and stream, registered on an application's [`Site`]: the world assets its
//! 2D and 3D maps draw, the live feed of the bots and what they see at `/api/ws`, and logging in at `/api/auth`. The
//! feed's threads start with [`LiveMap::start`].
//!
//! The application provides what [`Application`] holds, and parks each bot's record in [`LiveMap::store`] as its
//! session ticks. The route planner at `/api/pathfinder` is not here: it needs nav's planner, which Rust does not have
//! yet.

use std::path::PathBuf;
use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;
use fastrsc_http::Site;

use crate::assets::{self, BakedWorld, MapNav, WorldAssets};
use crate::auth::{self, AuthPolicy, PasswordAuth};
use crate::items::{ItemHoldings, ItemTopics};
use crate::live::{
    AnonymousView, BotLiveStore, DetailFanout, LiveFeed, LiveOverlay, LiveRoster, LiveSeeder, SeedHistory,
    StreamHandler, StreamOps,
};
use crate::live_map_web_config;
use crate::panel::{BotPanelTopic, BotPanels};
use crate::stream::{StreamRegistry, TopicHub};

/// What the application provides: its beans, as Spring would find them.
pub struct Application {
    pub server_data: &'static ServerData,
    pub nav: Arc<dyn MapNav>,
    pub assets: WorldAssets,
    /// The `map-bake` program ([`assets::baked_world::default_program`] for the usual one).
    pub bake_program: PathBuf,
    pub auth: Arc<PasswordAuth>,
    pub roster: Arc<dyn LiveRoster>,
    pub anonymous: Arc<dyn AnonymousView>,
    pub policy: Option<AuthPolicy>,
    pub overlays: Vec<Arc<dyn LiveOverlay>>,
    pub history: Option<Arc<dyn SeedHistory>>,
    pub ops: Option<Arc<dyn StreamOps>>,
    pub holdings: Option<Arc<dyn ItemHoldings>>,
    pub panels: Option<Arc<dyn BotPanels>>,
    /// `openrsc.web.flushMs`.
    pub flush_ms: Option<i64>,
}

/// The live map's parts, as the application reaches them.
pub struct LiveMap {
    pub registry: Arc<StreamRegistry>,
    pub topics: Arc<TopicHub>,
    pub store: Arc<BotLiveStore>,
    pub detail: Arc<DetailFanout>,
    pub feed: Arc<LiveFeed>,
    pub stream: Arc<StreamHandler>,
    pub items: Arc<ItemTopics>,
    pub panel: BotPanelTopic,
    pub world: Arc<BakedWorld>,
}

impl LiveMap {
    /// Builds the parts and registers their filter, mappings, interceptor and WebSocket endpoint on `site`.
    pub fn register(site: &mut Site, app: Application) -> Result<LiveMap, String> {
        let registry = Arc::new(StreamRegistry::new());
        let topics = TopicHub::new();
        let store = Arc::new(BotLiveStore::new());
        let anonymous = Arc::clone(&app.anonymous);
        let detail = Arc::new(DetailFanout::new(Arc::new(move |bot: &str| anonymous.shows_detail(bot))));
        let feed = LiveFeed::new(
            Arc::clone(&registry),
            Arc::clone(&store),
            Arc::clone(&detail),
            Arc::clone(&app.roster),
            Arc::clone(&app.anonymous),
            app.overlays.clone(),
            app.flush_ms,
        );
        let seeder = Arc::new(LiveSeeder::new(
            Arc::clone(&feed),
            Arc::clone(&app.roster),
            Arc::clone(&store),
            Arc::clone(&registry),
            app.history.clone(),
            app.overlays.clone(),
        ));
        let stream = Arc::new(StreamHandler::new(
            Arc::clone(&registry),
            seeder,
            Arc::clone(&topics),
            Arc::clone(&detail),
            app.ops.clone(),
        ));
        let items = ItemTopics::new(app.holdings.clone(), app.server_data, &topics);
        let panel = BotPanelTopic::new(app.panels.clone(), Arc::clone(&topics));
        let world = BakedWorld::new(app.assets.clone(), app.server_data, app.bake_program.clone())
            .map_err(|e| e.to_string())?;
        auth::auth_filter::register(site, Arc::clone(&app.auth), app.policy.clone());
        auth::auth_controller::register(site, Arc::clone(&app.auth))?;
        assets::baked_assets_controller::register(site, Arc::clone(&world))?;
        assets::map_controller::register(site, Arc::clone(&app.nav))?;
        assets::nav_layers_controller::register(site, Arc::clone(&app.nav))?;
        live_map_web_config::register(site, Arc::clone(&app.auth), Arc::clone(&stream), Arc::clone(&topics))?;
        Ok(LiveMap { registry, topics, store, detail, feed, stream, items, panel, world })
    }

    /// The `@PostConstruct`s: the topics' tick, the feed's flushes, and the world's bake opened or started.
    pub fn start(&self) {
        self.topics.start();
        self.feed.start();
        self.world.open_or_bake();
    }

    /// The `@PreDestroy`s.
    pub fn stop(&self) {
        self.world.stop();
        self.feed.stop();
        self.topics.stop();
    }
}
