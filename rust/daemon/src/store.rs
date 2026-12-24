//! The world's rows, a world on its own's (`fastrsc_backbone::one_world`).

use fastrsc_backbone::one_world::OneWorld;
use fastrsc_backbone::social::PgClanTables;
use fastrsc_backbone::store::RealmDefaults;
use fastrsc_server::game_server::GameServer;
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::market::auction_store::AuctionStore;
use fastrsc_server::persist::CharacterStore;
use std::sync::Arc;

/// What the store's boot reads of the booted world.
pub struct Boot {
    name: String,
    test: bool,
    defaults: RealmDefaults,
}

impl Boot {
    pub fn of(server: &mut GameServer) -> Result<Boot, String> {
        let config = &server.config;
        let skills = SkillTable::of(config);
        // `DeploymentHost.defaults`: a new character arrives at the configured respawn tile, or at 216, 744.
        let lumbridge = config.retro.arrive_lumbridge;
        Ok(Boot {
            name: config.game.server_name.clone(),
            test: server.settings.test_capability,
            defaults: RealmDefaults {
                x: if lumbridge { config.custom.respawn_location_x } else { 216 },
                y: if lumbridge { config.custom.respawn_location_y } else { 744 },
                xp: skills.new_xp(),
                level: skills.min_levels,
            },
        })
    }
}

pub struct WorldStore(OneWorld);

impl WorldStore {
    pub fn open(host: &str, user: &str, boot: Boot) -> Result<WorldStore, String> {
        OneWorld::open(host, user, &boot.name, boot.test, boot.defaults).map(WorldStore).map_err(|e| e.to_string())
    }

    /// The store, for the world's logins and saves.
    pub fn characters(&self) -> Arc<dyn CharacterStore> {
        self.0.store().clone()
    }

    /// The store, for the realm's auction house.
    pub fn auctions(&self) -> Arc<dyn AuctionStore> {
        self.0.store().clone()
    }

    /// The world's record of its clans.
    pub fn clans(&self) -> PgClanTables {
        self.0.clan_tables()
    }

    pub fn close(self) {
        if let Err(e) = self.0.close() {
            eprintln!("could not drop the world's scratch database: {e}");
        }
    }
}
