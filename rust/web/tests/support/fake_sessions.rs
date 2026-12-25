//! `FakeSessions`: the admin API's map sessions as a test holds them, outliving every `StaffAuth` and service over
//! it: users by name, and sessions by token, each lasting [`IDLE`] after its last resolve and [`MAX`] after its
//! sign-in, as the API's do. [`FakeSessions::start`] is a sign-in a provider's grant proved; [`FakeSessions::revoke`]
//! ends a user's sessions as the API does at an unlink or a change of group. Thread-safe.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fastrsc_server::staff::staff_rules::{Capability, StaffRules};
use fastrsc_web::http::date::now_ms;
use fastrsc_web::map::staff_logins::{Live, Login, Reads, StaffLogins, Started, Unreachable};

pub const DAY_MS: i64 = 86_400_000;
pub const IDLE: i64 = 30 * DAY_MS;
pub const MAX: i64 = 90 * DAY_MS;

#[derive(Clone)]
struct Account {
    name: String,
    group: i32,
    group_name: String,
    staff: bool,
    characters: Vec<String>,
}

struct Row {
    id: String,
    username: String,
    created_ms: i64,
    expires_ms: i64,
}

#[derive(Default)]
pub struct Held {
    accounts: HashMap<String, Account>,
    by_token: HashMap<String, Row>,
    pub ends: Vec<String>,
    pub user_agents: Vec<String>,
    pub logins: i32,
    pub resolves: i32,
}

pub struct FakeSessions {
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    pub held: Mutex<Held>,
    pub down: AtomicBool,
    pub ends_down: AtomicBool,
    pub hold: Mutex<Duration>,
}

/// What a staff member of `group` reads under upstream's split (`StaffRules.DEFAULT`).
pub fn reads(group: i32) -> Reads {
    let held = StaffRules::default().held(group);
    Reads {
        chat: held.contains(&Capability::LogsChat),
        pms: held.contains(&Capability::SeePrivate),
        details: held.contains(&Capability::Character),
    }
}

impl Default for FakeSessions {
    /// On the wall clock.
    fn default() -> FakeSessions {
        FakeSessions::new(now_ms)
    }
}

impl FakeSessions {
    pub fn new(clock: impl Fn() -> i64 + Send + Sync + 'static) -> FakeSessions {
        FakeSessions {
            clock: Box::new(clock),
            held: Mutex::default(),
            down: AtomicBool::new(false),
            ends_down: AtomicBool::new(false),
            hold: Mutex::new(Duration::from_secs(120)),
        }
    }

    fn put(&self, name: &str, group: i32, group_name: &str, staff: bool, characters: Vec<String>) {
        let a = Account { name: name.into(), group, group_name: group_name.into(), staff, characters };
        self.held.lock().unwrap().accounts.insert(name.to_lowercase(), a);
    }

    /// A staff member of `group`, owning the character of its own name.
    pub fn staff(self, name: &str, group: i32, group_name: &str) -> FakeSessions {
        self.put(name, group, group_name, true, vec![name.to_string()]);
        self
    }

    /// A player, owning `characters`.
    pub fn player(self, name: &str, characters: &[&str]) -> FakeSessions {
        self.put(name, 10, "Player", false, characters.iter().map(|c| c.to_string()).collect());
        self
    }

    /// Ends every session of `name`'s, as the API does once its login is unlinked or its group changed.
    pub fn revoke(&self, name: &str) {
        self.held.lock().unwrap().by_token.retain(|_, r| !r.username.eq_ignore_ascii_case(name));
    }

    /// Sends `name`'s sessions another scope without ending them: a player's, owning its own character.
    pub fn demote(&self, name: &str) {
        let a = self.held.lock().unwrap().accounts[&name.to_lowercase()].clone();
        self.put(&a.name, 10, "Player", false, vec![a.name.clone()]);
    }

    /// Moves `name` to `group`, a staff group, without ending its sessions, as the API does.
    pub fn regroup(&self, name: &str, group: i32, group_name: &str) {
        let a = self.held.lock().unwrap().accounts[&name.to_lowercase()].clone();
        self.put(&a.name, group, group_name, true, a.characters);
    }

    pub fn live_count(&self) -> usize {
        self.held.lock().unwrap().by_token.len()
    }

    pub fn ends(&self) -> Vec<String> {
        self.held.lock().unwrap().ends.clone()
    }

    pub fn set_down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
    }

    /// A new session of `name`'s, as a provider's sign-in starts one.
    pub fn start(&self, name: &str, user_agent: &str) -> Started {
        let mut h = self.held.lock().unwrap();
        h.logins += 1;
        let a = h.accounts.get(&name.to_lowercase()).unwrap_or_else(|| panic!("{name}")).clone();
        h.user_agents.push(user_agent.to_string());
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).unwrap();
        let token = URL_SAFE_NO_PAD.encode(b);
        let now = (self.clock)();
        let r = Row { id: format!("s{}", h.logins), username: a.name, created_ms: now, expires_ms: now + IDLE };
        let live = live(&h, &r);
        h.by_token.insert(token.clone(), r);
        Started { token, live }
    }
}

fn live(h: &Held, r: &Row) -> Live {
    let a = &h.accounts[&r.username.to_lowercase()];
    let login = Login::new(
        r.id.clone(),
        a.name.clone(),
        a.group,
        a.group_name.clone(),
        a.staff,
        a.characters.clone(),
        reads(a.group),
        false,
        false,
    );
    Live { login, expires_ms: r.expires_ms }
}

impl StaffLogins for FakeSessions {
    fn resolve(&self, token: &str) -> Result<Option<Live>, Unreachable> {
        if self.down.load(Ordering::SeqCst) {
            return Err(Unreachable("down".into()));
        }
        let mut h = self.held.lock().unwrap();
        h.resolves += 1;
        let now = (self.clock)();
        let Some(r) = h.by_token.get_mut(token) else { return Ok(None) };
        if now >= r.expires_ms || now >= r.created_ms + MAX {
            let id = r.id.clone();
            h.by_token.remove(token);
            h.ends.push(format!("{id} expired"));
            return Ok(None);
        }
        r.expires_ms = (now + IDLE).min(r.created_ms + MAX);
        let r = &h.by_token[token];
        Ok(Some(live(&h, r)))
    }

    fn logout(&self, token: &str) -> Result<(), Unreachable> {
        if self.ends_down.load(Ordering::SeqCst) {
            return Err(Unreachable("down".into()));
        }
        let mut h = self.held.lock().unwrap();
        if let Some(r) = h.by_token.remove(token) {
            h.ends.push(format!("{} logout", r.id));
        }
        Ok(())
    }

    fn held_while_unreachable(&self) -> Duration {
        *self.hold.lock().unwrap()
    }
}
