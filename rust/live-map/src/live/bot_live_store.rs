//! `BotLiveStore`: each bot's latest record by username, and which changed since the last
//! [`BotLiveStore::drain_dirty`]. Thread-safe.

use std::sync::Mutex;

use fastrsc_java::ConcurrentHashMap;
use fastrsc_java::ConcurrentHashSet;

use crate::dto::BotLiveDto;

#[derive(Default)]
pub struct BotLiveStore {
    latest: Mutex<ConcurrentHashMap<String, BotLiveDto>>,
    dirty: Mutex<ConcurrentHashSet<String>>,
}

impl BotLiveStore {
    pub fn new() -> BotLiveStore {
        BotLiveStore::default()
    }

    pub fn park(&self, dto: BotLiveDto) {
        let user = dto.username.clone();
        self.latest.lock().unwrap().put(user.clone(), dto);
        self.dirty.lock().unwrap().add(user);
    }

    pub fn drain_dirty(&self) -> Vec<BotLiveDto> {
        let keys: Vec<String> = {
            let dirty = self.dirty.lock().unwrap();
            if dirty.is_empty() {
                return Vec::new();
            }
            dirty.iter().cloned().collect()
        };
        let mut out = Vec::with_capacity(keys.len());
        for user in keys {
            self.dirty.lock().unwrap().remove(&user);
            if let Some(dto) = self.latest.lock().unwrap().get(&user) {
                out.push(dto.clone());
            }
        }
        out
    }

    pub fn get(&self, username: &str) -> Option<BotLiveDto> {
        self.latest.lock().unwrap().get(&username.to_string()).cloned()
    }

    pub fn all(&self) -> Vec<BotLiveDto> {
        self.latest.lock().unwrap().values().cloned().collect()
    }
}
