//! `fastrsc.backbone.store.CacheKeys`.

use crate::database::Database;
use crate::sql::{Conn, P, SqlError, get};
use fastrsc_server::persist::StoreError;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct Known {
    ids: HashMap<String, i16>,
    names: HashMap<i16, String>,
}

/// The deployment's cache key dictionary (`cache_keys`) as one world holds it: every key a character row names by
/// id. A key new to the deployment is added by a durable statement of its own before the transaction that writes
/// it, so no row ever names an id the dictionary lacks, even when that transaction rolls back; a key another world
/// added is read the first time a row names it.
pub struct CacheKeys {
    db: Database,
    known: Mutex<Known>,
}

impl CacheKeys {
    pub fn new(db: Database) -> CacheKeys {
        CacheKeys { db, known: Mutex::new(Known::default()) }
    }

    fn known(&self) -> std::sync::MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The id of `name`, which [`CacheKeys::add`] has made known.
    pub fn id(&self, name: &str) -> Result<i16, StoreError> {
        self.known()
            .ids
            .get(name)
            .copied()
            .ok_or_else(|| StoreError::IllegalState(format!("cache key {name} has no id yet")))
    }

    /// Every name of `keys` the dictionary lacks, added to the deployment's and to this world's.
    pub fn add<'a>(&self, keys: impl IntoIterator<Item = &'a str>) -> Result<(), StoreError> {
        let wanted: Vec<String> = {
            let known = self.known();
            keys.into_iter().filter(|k| !known.ids.contains_key(*k)).map(str::to_string).collect()
        };
        if wanted.is_empty() {
            return Ok(());
        }
        // Run again after a lost answer, the insert adds nothing and the read gives the same ids; only the
        // identity's values the second insert draws are skipped.
        self.db.idempotent(|c| {
            c.update(
                "INSERT INTO cache_keys (name) SELECT unnest(?::text[]) ON CONFLICT (name) DO NOTHING",
                &[P::Texts(wanted.clone())],
            )?;
            for row in
                c.query("SELECT id, name FROM cache_keys WHERE name = ANY (?::text[])", &[P::Texts(wanted.clone())])?
            {
                self.put(get::short(&row, 1)?, get::string(&row, 2)?);
            }
            Ok(())
        })
    }

    /// The name of `id`, read from `c`'s database the first time a row names it.
    pub fn name(&self, c: &mut Conn, id: i16) -> Result<String, SqlError> {
        if let Some(name) = self.known().names.get(&id) {
            return Ok(name.clone());
        }
        for row in c.query("SELECT id, name FROM cache_keys", &[])? {
            self.put(get::short(&row, 1)?, get::string(&row, 2)?);
        }
        self.known()
            .names
            .get(&id)
            .cloned()
            .ok_or_else(|| SqlError::new(None, format!("cache key id {id} is not in cache_keys")))
    }

    fn put(&self, id: i16, name: String) {
        let mut known = self.known();
        known.ids.insert(name.clone(), id);
        known.names.insert(id, name);
    }
}
