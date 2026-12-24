//! A world on its own (`fastrsc.backbone.OneWorld`): a deployment of one world in a scratch database of its own on the
//! Postgres server its `store_host` names, made from the schema's template as the world boots and dropped once it
//! stops. The realm `world` is declared, the world registered as its number 1 and its store opened.
//!
//! The world's backbone, a database that is no scratch one and its password file are not built; nor is the
//! heartbeat a live world's instance beats with.

use crate::bus::Mode;
use crate::bus::no_bus::NoBus;
use crate::database::{self, Config, Database};
use crate::deployment::{Deployment, Node};
use crate::social::PgClanTables;
use crate::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::persist::{CharacterStore, StoreError};
use std::sync::Arc;
use std::time::Duration;

/// The realm and the world number a world on its own registers as.
pub const REALM: &str = "world";
pub const NUMBER: i32 = 1;
/// Live: how stale the instance's heartbeat may grow before its sessions are let go.
const EXPIRY: Duration = Duration::from_secs(30);
/// In test mode no heartbeat runs, and the instance stays up for as long as a host could hold the world.
const HELD: Duration = Duration::from_secs(86_400);

pub struct OneWorld {
    server: Config,
    scratch: Config,
    db: Database,
    node: Node,
    store: Arc<PgCharacterStore>,
    clans: PgClanTables,
}

impl OneWorld {
    /// The world `name`'s store on the server at `host` (`host:port`) as the role `user`; `test` is the world's
    /// test capability.
    pub fn open(
        host: &str,
        user: &str,
        name: &str,
        test: bool,
        defaults: RealmDefaults,
    ) -> Result<OneWorld, StoreError> {
        let server =
            Config::of(host, "postgres", user, None, &format!("fastrsc {name}")).with_pool(if test { 4 } else { 8 });
        let scratch = database::scratch(&server, "world")?;
        let opened = (|| {
            let db = Database::open(scratch.clone())?;
            let mode = if test { Mode::Stepped } else { Mode::Live };
            let deployment =
                Deployment::new(db.clone(), Arc::new(NoBus::new(mode)), if test { HELD } else { EXPIRY }, HELD);
            deployment.define_realm(REALM)?;
            let node = deployment.register(NUMBER, name, REALM, true)?;
            let store = PgCharacterStore::new(node.clone(), Some(defaults), if test { 1 } else { 8 })?;
            Ok::<_, StoreError>((db, node, store))
        })();
        match opened {
            Ok((db, node, store)) => {
                let clans = PgClanTables::new(db.clone(), name);
                Ok(OneWorld { server, scratch, db, node, store: Arc::new(store), clans })
            }
            Err(e) => {
                let _ = database::drop_scratch(&server, &scratch);
                Err(e)
            }
        }
    }

    pub fn store(&self) -> &Arc<PgCharacterStore> {
        &self.store
    }

    /// The world's record of its clans.
    pub fn clan_tables(&self) -> PgClanTables {
        self.clans.clone()
    }

    /// The scratch database's name.
    pub fn database(&self) -> &str {
        &self.scratch.database
    }

    /// The clans' writes, then the store's, then the instance down and the database closed and dropped.
    pub fn close(self) -> Result<(), StoreError> {
        self.clans.close();
        self.store.close();
        self.node.close();
        self.db.close();
        database::drop_scratch(&self.server, &self.scratch)
    }
}
