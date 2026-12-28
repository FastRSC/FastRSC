//! The routes answer as the website answered them before they moved here: a fixed realm scene (the worlds' feeds, the
//! clock, the shots' random) served by [`RealmSite`], each exchange byte for byte the website's recording of the same
//! scene (`vectors/realm_pairs.pairs`, its dates masked), the cards' JPEGs among them.

#[path = "../../world/tests/common/mod.rs"]
mod common;
mod support;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use fastrsc_http::Server;
use fastrsc_map::feed_world::FeedWorld;
use fastrsc_realm_http::RealmSite;
use fastrsc_realm_http::live::{self, Realm, Realms};
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::worlds_endpoint::WorldsEndpoint;
#[path = "support/realm_pairs.rs"]
mod realm_pairs;

const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/realm_pairs.pairs");

/// None in the public mode without the data root.
fn served() -> Option<std::net::SocketAddr> {
    let root = common::data_root()?;
    let cache = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/openrsc/Client_Base/Cache"));
    let realms = Arc::new(Realms {
        realms: vec![
            Realm {
                key: "kimchi".to_string(),
                worlds: vec![1001, 1002],
                inputs: live::inputs(&root, "rsccoleslaw.conf", Some(&cache)),
                bake_dir: None,
            },
            Realm { key: "radium".to_string(), worlds: vec![1], inputs: None, bake_dir: None },
        ],
        capacity: WorldCapacity { max_players: HashMap::from([("kimchi".to_string(), 5)]) },
        browser: false,
        card_nice: 0,
    });
    let mut fed = support::FedLive::default();
    for n in [1001, 1002, 1] {
        let mut w = FeedWorld::walking(n);
        realm_pairs::feed(&mut w);
        fed = fed.with(w);
    }
    fed.links = HashMap::from([
        (1001, "ws://127.0.0.1:1/ws/kimchi-a".to_string()),
        (1002, "ws://127.0.0.1:1/ws/kimchi-a".to_string()),
    ]);
    let live: Arc<dyn live::Live> = Arc::new(fed);
    let worlds = Arc::new(
        WorldsEndpoint::new(realms.clone(), live.clone())
            .with_random(Box::new(|| fastrsc_java::SplittableRandom::new(realm_pairs::SEED))),
    );
    let site = RealmSite::with(realms, live, worlds, fastrsc_realm_http::log::none(), Arc::new(|| realm_pairs::NOW_MS))
        .expect("the routes");
    let server = Server::bind("127.0.0.1:0", site.site).expect("bind");
    let addr = server.local_addr().expect("address");
    std::thread::spawn(move || server.run());
    Some(addr)
}

#[test]
fn the_routes_answer_as_the_website_did() {
    let Some(addr) = served() else { return };
    let recorded = realm_pairs::masked(&realm_pairs::record(addr));
    if let Ok(out) = std::env::var("REALM_PAIRS_OUT") {
        std::fs::write(out, &recorded).expect("the recording");
    }
    let want = std::fs::read_to_string(VECTORS).expect("the website's recording");
    let (got, want): (Vec<&str>, Vec<&str>) = (recorded.lines().collect(), want.lines().collect());
    assert_eq!(want.len(), got.len(), "as many exchanges");
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!(
            g == w,
            "exchange {}: {}\nwant {}\ngot  {}",
            i / 2,
            if i % 2 == 0 { "request" } else { "response" },
            &w[..w.len().min(400)],
            &g[..g.len().min(400)]
        );
    }
}
