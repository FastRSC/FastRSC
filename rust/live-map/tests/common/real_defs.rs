//! `RealDefs`: the real server data and pathfinder, loaded once per test binary and kept for its life. A missing
//! server conf tree fails the test.

use std::sync::OnceLock;

use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::pathfinder::Pathfinder;

/// The authentic world.
pub fn server_data() -> &'static ServerData {
    static DATA: OnceLock<&'static ServerData> = OnceLock::new();
    DATA.get_or_init(|| {
        let conf = ServerConf::resolve().expect("the server conf tree");
        let profile = WorldProfile::authentic().clone();
        let landscape = LandscapeSource::resolve(&conf, &profile).expect("the landscape");
        Box::leak(Box::new(ServerData::load(&conf, &profile, &landscape).expect("the server data")))
    })
}

#[allow(dead_code)]
pub fn pathfinder() -> &'static Pathfinder<'static> {
    static PF: OnceLock<&'static Pathfinder<'static>> = OnceLock::new();
    PF.get_or_init(|| Box::leak(Box::new(Pathfinder::load(server_data(), NavCaches::none()).expect("the pathfinder"))))
}
