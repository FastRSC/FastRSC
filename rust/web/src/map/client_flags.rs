//! `ClientFlags`: the flags of a realm's conf that the stock game GUI on the map draws by
//! (docs/2026-12-09-map-client.md §13.2), as the server's config packet sends them to the client: `/api/realms`'
//! `client`. Read once per realm, on its first ask.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use fastrsc_server::fault::{Fault, Kind};
use fastrsc_server::host::live_check;
use fastrsc_server::protocol::client_flags::{self, Flag};
use fastrsc_world::config::ConfigParser;

use crate::map::map_settings::Realm;

/// A realm's flags, in the GUI's order.
pub type Flags = Arc<Vec<(&'static str, Flag)>>;

#[derive(Default)]
pub struct ClientFlags {
    by_realm: Mutex<HashMap<String, Flags>>,
}

impl ClientFlags {
    pub fn new() -> ClientFlags {
        ClientFlags::default()
    }

    /// The realm's flags, or none where the settings name no conf for it (the page then draws the client's
    /// defaults).
    pub fn of(&self, realm: &Realm) -> Result<Option<Flags>, Fault> {
        let (Some(data_root), Some(realm_conf)) = (&realm.bake.data_root, &realm.bake.realm_conf) else {
            return Ok(None);
        };
        let mut by_realm = self.by_realm.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(f) = by_realm.get(&realm.key) {
            return Ok(Some(f.clone()));
        }
        let f = Arc::new(read(data_root, realm_conf)?);
        by_realm.insert(realm.key.clone(), f.clone());
        Ok(Some(f))
    }
}

/// The flags of the conf `realm_conf`, relative to `data_root` unless absolute.
pub fn read(data_root: &Path, realm_conf: &Path) -> Result<Vec<(&'static str, Flag)>, Fault> {
    let conf = if realm_conf.is_absolute() { realm_conf.to_path_buf() } else { data_root.join(realm_conf) };
    if !conf.is_file() {
        return Err(Fault::illegal_state(format!("the realm's conf is not there: {}", conf.display())));
    }
    let settings = live_check::confs(data_root, &conf.to_string_lossy(), &BTreeMap::new())
        .map_err(|e| Fault::new(Kind::Runtime, "java.io.UncheckedIOException", Some(e.to_string())))?;
    let name = conf.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let c = ConfigParser::parse(&settings, data_root, &name)
        .map_err(|e| Fault::new(Kind::Runtime, "fastrsc.world.config.ConfigException", Some(e.message)))?;
    Ok(client_flags::of(&c))
}
