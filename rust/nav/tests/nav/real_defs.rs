//! `RealDefs` (nav's test fixtures): the real server data, loaded once per test binary and shared, since a whole-world
//! load takes seconds and hundreds of MB. A missing server conf tree fails the test.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::pathfinder::Pathfinder;

pub const COLESLAW: &str = "rsccoleslaw";

/// The authentic world.
pub fn server_data() -> &'static ServerData {
    static AUTHENTIC: OnceLock<&'static ServerData> = OnceLock::new();
    AUTHENTIC.get_or_init(|| Box::leak(Box::new(load(None))))
}

/// The world of server conf `world`, such as [`COLESLAW`].
pub fn server_data_of(world: &str) -> &'static ServerData {
    static WORLDS: OnceLock<Mutex<HashMap<String, &'static ServerData>>> = OnceLock::new();
    let mut worlds = WORLDS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    worlds.entry(world.to_string()).or_insert_with(|| Box::leak(Box::new(load(Some(world)))))
}

/// The authentic world's pathfinder (`RealDefs.pathfinder()`), loaded once.
pub fn pathfinder() -> &'static Pathfinder<'static> {
    static PF: OnceLock<&'static Pathfinder<'static>> = OnceLock::new();
    PF.get_or_init(|| Box::leak(Box::new(Pathfinder::load(server_data(), NavCaches::none()).expect("the pathfinder"))))
}

/// The pathfinder of server conf `world` (`RealDefs.pathfinder(world)`), loaded once.
pub fn pathfinder_of(world: &str) -> &'static Pathfinder<'static> {
    static PFS: OnceLock<Mutex<HashMap<String, &'static Pathfinder<'static>>>> = OnceLock::new();
    let env = server_data_of(world);
    let mut pfs = PFS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    pfs.entry(world.to_string())
        .or_insert_with(|| Box::leak(Box::new(Pathfinder::load(env, NavCaches::none()).expect("the pathfinder"))))
}

/// The authentic world loaded anew, apart from the shared one: a graph built over it is no other test's.
pub fn fresh_server_data() -> ServerData {
    load(None)
}

pub fn collision_map() -> &'static CollisionMap {
    server_data().collision_map()
}

fn load(world: Option<&str>) -> ServerData {
    let conf = ServerConf::resolve().expect("the server conf tree");
    let profile = match world {
        None => WorldProfile::authentic().clone(),
        Some(w) => WorldProfile::from_conf(&conf, w).expect("the world's conf"),
    };
    let landscape = LandscapeSource::resolve(&conf, &profile).expect("the landscape");
    ServerData::load(&conf, &profile, &landscape).expect("the server data")
}
