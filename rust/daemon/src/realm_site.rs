//! The deployment process's own HTTP (fastrsc-realm-http): the world list, the realms' cards and the website's memory
//! asks, read from the worlds this process runs ([`ProcessLive`] over [`DeploymentWorlds`]): each world's rows from its
//! map hub, its link from the deployment's published endpoint names, the memory asks by its map links. Served on the
//! process's WebSocket ports beside its endpoints, under [`PREFIXES`] ([`mount`]), and set by the deployment file's
//! `site.` keys ([`fastrsc_realm_http::settings`]).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Weak};

use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_bot_transport::Listener;
use fastrsc_java::properties::Properties;
use fastrsc_net::ws::HttpService;
use fastrsc_realm_http::PREFIXES;
use fastrsc_realm_http::live::{self, Live, Realm, Realms};
use fastrsc_realm_http::process_live::{self, ProcessLive};
use fastrsc_realm_http::settings::SiteSettings;
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::world_links::WorldLinks;
use fastrsc_server::host::live_check;
use fastrsc_server::net::map_links::MapLinks;
use fastrsc_world::config::ConfigParser;

use crate::deployment::Worlds;

/// The process's worlds that serve map links, in boot order.
pub struct DeploymentWorlds(pub Weak<Worlds>);

impl process_live::Worlds for DeploymentWorlds {
    fn each(&self, f: &mut dyn FnMut(&str, i32, &Arc<MapLinks>)) {
        for w in self.0.upgrade().map(|w| w.worlds()).unwrap_or_default() {
            if let Some(m) = w.server.map_links() {
                f(&w.config.realm, w.config.number, m);
            }
        }
    }
}

/// Each world's link at `origin` (`site.link_origin`), on its endpoint's port with `ports` (`site.link_ports`), its
/// endpoint as `names` reads the deployment's.
pub fn world_links(
    origin: &str,
    ports: bool,
    names: impl Fn() -> Result<BTreeMap<i32, String>, String> + Send + Sync + 'static,
) -> WorldLinks {
    WorldLinks::with_ports(
        origin,
        ports,
        Box::new(move || names().map(|m| m.into_iter().collect::<HashMap<_, _>>())),
        Box::new(fastrsc_server::host::world_thread::nano_time),
    )
}

/// What the routes are told of the deployment: its realms in its order, each one's worlds in the file's order, its
/// card's inputs from its first world's data root and conf, and its first world's `max_players`.
pub fn realms(c: &DeploymentConfig, s: &SiteSettings) -> Result<Realms, String> {
    let mut realms = Vec::new();
    let mut max_players = HashMap::new();
    for key in &c.realms {
        let worlds: Vec<_> = c.worlds.iter().filter(|w| w.realm == *key).collect();
        let first = worlds.first();
        if let Some(w) = first {
            let confs = live_check::confs(&w.data_root, &w.conf, &w.overrides_map())
                .map_err(|e| format!("world {}'s conf: {e}", w.number))?;
            let sc = ConfigParser::parse(&confs, &w.data_root, &w.conf).map_err(|e| e.message)?;
            max_players.insert(key.clone(), sc.game.max_players);
        }
        realms.push(Realm {
            key: key.clone(),
            worlds: worlds.iter().map(|w| w.number).collect(),
            inputs: first.and_then(|w| live::inputs(&w.data_root, &w.conf, s.client_cache.as_ref())),
            bake_dir: s.bake_dirs.get(key).cloned(),
        });
    }
    Ok(Realms { realms, capacity: WorldCapacity { max_players }, browser: s.browser, card_nice: s.card_nice })
}

/// The site's settings from the deployment file at `file`.
pub fn settings(file: &Path) -> Result<SiteSettings, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let p = Properties::load(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    SiteSettings::of(&p, file.parent().unwrap_or(Path::new(".")))
}

/// The routes over `worlds`, served on each of the process's WebSocket ports: the ports, which stay open while they
/// are held, a realm's restart among it.
pub fn serve(
    worlds: &Arc<Worlds>,
    c: &DeploymentConfig,
    settings: &SiteSettings,
) -> Result<Vec<Arc<Listener>>, String> {
    let realms = Arc::new(realms(c, settings)?);
    let links = settings.link_origin.as_ref().map(|origin| {
        let w = Arc::downgrade(worlds);
        world_links(origin, settings.link_ports, move || {
            w.upgrade().ok_or("the worlds are down")?.deployment().links().map_err(|e| e.to_string())
        })
    });
    let live: Arc<dyn Live> = Arc::new(ProcessLive::new(Box::new(DeploymentWorlds(Arc::downgrade(worlds))), links));
    let site =
        fastrsc_realm_http::RealmSite::new(realms, live, fastrsc_realm_http::log::console("fastrsc.realm-http"))?;
    let service: Arc<dyn HttpService> = Arc::new(site.service());
    let ports = worlds.bots().web_sockets().open();
    if ports.is_empty() {
        eprintln!(
            "WARN: no world has a WebSocket port: the world list, the realms' cards and the memory asks are not served"
        );
    }
    for l in &ports {
        mount(l, &service)?;
        println!("the world list, the realms' cards and the memory asks on port {}", l.port());
    }
    Ok(ports)
}

/// `service` served on `listener` for each path under [`PREFIXES`].
pub fn mount(listener: &Listener, service: &Arc<dyn HttpService>) -> Result<(), String> {
    for prefix in PREFIXES {
        listener.route_http(prefix, service.clone())?;
    }
    Ok(())
}
