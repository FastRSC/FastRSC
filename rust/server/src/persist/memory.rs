//! A store in memory, for tests of what calls a store: every account a character of one realm, every claim granted,
//! every save the row as given. It keeps no sessions and no security rows.

use crate::persist::character_row::{Appearance, CacheMap, CharacterRow, Counts, RowRef, Settings};
use crate::persist::character_store::{Account, CharacterStore, LoginData};
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use crate::persist::new_character::NewCharacter;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct MemoryStore {
    rows: Mutex<Vec<RowRef>>,
}

impl MemoryStore {
    pub fn new() -> MemoryStore {
        MemoryStore::default()
    }

    fn rows(&self) -> std::sync::MutexGuard<'_, Vec<RowRef>> {
        self.rows.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl CharacterStore for MemoryStore {
    fn load(&self, username: &str) -> Completion<Option<RowRef>> {
        Completion::done(self.rows().iter().find(|r| r.username.eq_ignore_ascii_case(username)).cloned())
    }

    fn create(&self, n: NewCharacter) -> Completion<RowRef> {
        let mut rows = self.rows();
        if rows.iter().any(|r| r.username.eq_ignore_ascii_case(&n.username)) {
            return Completion::failed(StoreError::NameTaken(n.username));
        }
        let row = Arc::new(CharacterRow {
            id: rows.len() as i64 + 1,
            username: n.username,
            password: n.password,
            group_id: n.group_id,
            x: n.x,
            y: n.y,
            created_at: n.created_at,
            last_login: n.last_login,
            last_ip: n.last_ip,
            fatigue: 0,
            combat_style: 0,
            quest_points: 0,
            level: n.level.clone(),
            max_level: n.level,
            xp: CharacterRow::xp(&n.xp),
            inventory: Vec::new(),
            equipment: Vec::new(),
            bank: Vec::new(),
            cache: CacheMap::new(),
            quests: Vec::new(),
            kills: Vec::new(),
            appearance: Appearance {
                hair_colour: 2,
                top_colour: 8,
                trouser_colour: 14,
                skin_colour: 0,
                head_sprite: 1,
                body_sprite: 2,
                male: true,
            },
            counts: Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
            settings: Settings::DEFAULT,
            iron_man: None,
            friends: Vec::new(),
            ignores: Vec::new(),
            presets: None,
            exp_caps: None,
            account_version: 0,
            account_banned: 0,
            user_flags: Default::default(),
            recovery_change_set: 0,
            socials: Default::default(),
        });
        rows.push(row.clone());
        Completion::done(row)
    }

    fn registered_since(&self, _ip: &str, _since_sec: i64) -> Completion<i32> {
        Completion::done(0)
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        let mut out: Vec<String> = self.rows().iter().map(|r| r.username.clone()).collect();
        out.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        Completion::done(out)
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        Completion::done(
            self.rows()
                .iter()
                .map(|r| Account { username: r.username.clone(), former_name: String::new(), group_id: r.group_id })
                .collect(),
        )
    }

    fn save(&self, row: RowRef) -> Completion<()> {
        let mut rows = self.rows();
        match rows.iter_mut().find(|r| r.id == row.id) {
            Some(r) => {
                *r = row;
                Completion::done(())
            }
            None => Completion::failed(StoreError::IllegalState(format!("no character {}", row.id))),
        }
    }

    fn save_max_skill(&self, id: i64, skill: i32, max: i32) -> Completion<()> {
        let mut rows = self.rows();
        if let Some(r) = rows.iter_mut().find(|r| r.id == id) {
            let mut next = (**r).clone();
            if let Some(m) = usize::try_from(skill).ok().and_then(|s| next.max_level.get_mut(s)) {
                *m = max;
            }
            *r = Arc::new(next);
        }
        Completion::done(())
    }

    fn login_data(&self, username: &str) -> Completion<Option<LoginData>> {
        Completion::done(self.rows().iter().find(|r| r.username.eq_ignore_ascii_case(username)).map(|r| LoginData {
            password: r.password.clone(),
            salt: String::new(),
            banned: 0,
        }))
    }

    fn close(&self) {}
}
