//! `fastrsc.backbone.HostedOwners`: the realm's hosted bots as their owners' open pages watch them
//! (docs/hosted-engine.md §13): each page's login's bots of the realm, read when it starts watching and again at each
//! ring of the owners' doorbell ([`CHANNEL`], V41__hosted_owner_notify.sql) for its user, which any change of one of
//! the user's bots or files rings, and sent to it whole: `{"bots": [bot], "running"}`, as `/api/me/hosted` answers, of
//! the realm alone. A lost connection is listened on again, and every page sent its bots afresh, since a ring may have
//! gone unheard meanwhile.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::database::Database;
use crate::hosted_bots::{self, Bot};
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_map::json::Value;
use fastrsc_server::net::map_links::Owners;
use fastrsc_server::persist::StoreError;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub const CHANNEL: &str = "fastrsc_hosted_owner";

type Log = Arc<dyn Fn(&str) + Send + Sync>;

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A page's watch: the names of its login's characters, lowercased, its user's ids, and where its bots go.
struct Watch {
    names: HashSet<String>,
    to: Arc<dyn Fn(Value) + Send + Sync>,
    /// Its users, and whether it is stopped: `synchronized (w)` in Java.
    state: Mutex<WatchState>,
    /// The rings not yet answered by a read begun after them: one read at a time, the last one read last.
    due: AtomicI32,
}

#[derive(Default)]
struct WatchState {
    users: Vec<i64>,
    stopped: bool,
}

struct Shared {
    db: Database,
    realm: i16,
    log: Log,
    /// The watches of each user.
    by_user: Mutex<HashMap<i64, Vec<Arc<Watch>>>>,
    closed: AtomicBool,
}

pub struct HostedOwners {
    shared: Arc<Shared>,
}

impl HostedOwners {
    /// The owners' watch of realm `realm`'s bots, listening.
    pub fn start(db: Database, realm: i16, log: Log) -> Result<HostedOwners, std::io::Error> {
        let shared =
            Arc::new(Shared { db, realm, log, by_user: Mutex::new(HashMap::new()), closed: AtomicBool::new(false) });
        let reader = shared.clone();
        std::thread::Builder::new().name(format!("hosted owners {realm}")).spawn(move || reader.read())?;
        Ok(HostedOwners { shared })
    }
}

impl Owners for HostedOwners {
    fn watch(&self, characters: Vec<String>, to: Arc<dyn Fn(Value) + Send + Sync>) -> Box<dyn FnOnce() + Send> {
        let names: HashSet<String> = characters.iter().map(|c| fastrsc_java::string::to_lower_case(c)).collect();
        let w = Arc::new(Watch { names, to, state: Mutex::new(WatchState::default()), due: AtomicI32::new(0) });
        let (s, started) = (self.shared.clone(), w.clone());
        s.clone().run(move || s.start(&started));
        let (s, stopped) = (self.shared.clone(), w);
        Box::new(move || s.stop(&stopped))
    }

    fn close(&self) {
        self.shared.closed.store(true, Ordering::SeqCst);
    }
}

impl Drop for HostedOwners {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
    }
}

impl Shared {
    /// `work` on a thread of its own, off the links' threads, as Java's executor of a virtual thread a task runs it;
    /// none once closed.
    fn run(self: Arc<Shared>, work: impl FnOnce() + Send + 'static) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        if let Err(e) = std::thread::Builder::new().name("hosted owners read".into()).spawn(work) {
            (self.log)(&format!("hosted owners: a read not started: {e}"));
        }
    }

    /// `w`'s users found, it kept under each, and its bots sent.
    fn start(self: &Arc<Shared>, w: &Arc<Watch>) {
        let users = match self.db.snapshot(|c| Ok(self.users(c, &w.names)?)) {
            Ok(u) => u,
            Err(e) => {
                (self.log)(&format!("hosted owners: a page's bots not read: {e}"));
                return;
            }
        };
        {
            let mut st = locked(&w.state);
            if st.stopped {
                return;
            }
            st.users = users.clone();
            let mut by_user = locked(&self.by_user);
            for u in users {
                by_user.entry(u).or_default().push(w.clone());
            }
        }
        self.due(w);
    }

    fn stop(&self, w: &Arc<Watch>) {
        let mut st = locked(&w.state);
        st.stopped = true;
        let mut by_user = locked(&self.by_user);
        for u in &st.users {
            if let Some(s) = by_user.get_mut(u) {
                s.retain(|x| !Arc::ptr_eq(x, w));
                if s.is_empty() {
                    by_user.remove(u);
                }
            }
        }
    }

    /// The users whose accounts of the realm are named in `names`.
    fn users(&self, c: &mut Conn, names: &HashSet<String>) -> Result<Vec<i64>, SqlError> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for r in c.query(
            "SELECT DISTINCT a.user_id FROM accounts a JOIN characters ch ON ch.account_id = a.id WHERE ch.realm = ? AND lower(a.username) = ANY(?) AND a.user_id IS NOT NULL ORDER BY a.user_id",
            &[P::Short(self.realm), P::Texts(names.iter().cloned().collect())],
        )? {
            out.push(get::long(&r, 1)?);
        }
        Ok(out)
    }

    /// `w` sent its bots as they stand after its rings so far, on a thread of its own unless one sends already.
    fn due(self: &Arc<Shared>, w: &Arc<Watch>) {
        if w.due.fetch_add(1, Ordering::SeqCst) == 0 {
            let (s, w) = (self.clone(), w.clone());
            self.clone().run(move || s.drain(&w));
        }
    }

    /// `w` sent its bots, read again while rings came during the read.
    fn drain(&self, w: &Watch) {
        loop {
            let n = w.due.load(Ordering::SeqCst);
            if let Err(e) = self.send(w) {
                (self.log)(&format!("hosted owners: bots not sent: {e}"));
            }
            if w.due.fetch_sub(n, Ordering::SeqCst) - n <= 0 {
                return;
            }
        }
    }

    /// `w` sent its bots as they stand.
    fn send(&self, w: &Watch) -> Result<(), StoreError> {
        let users = {
            let st = locked(&w.state);
            if st.stopped {
                return Ok(());
            }
            st.users.clone()
        };
        let d = self.db.snapshot(|c| {
            let mut bots = Vec::new();
            let mut running = 0;
            for &u in &users {
                bots.extend(hosted_bots::list(c, u, self.realm, &w.names).map_err(Failure::from)?);
                running += hosted_bots::running(c, u).map_err(Failure::from)?;
            }
            Ok(sent(&bots, running))
        })?;
        (w.to)(d);
        Ok(())
    }

    /// The watches of `users` sent their bots, off the reader's thread.
    fn rung(self: &Arc<Shared>, users: &HashSet<i64>) {
        let mut rung: Vec<Arc<Watch>> = Vec::new();
        {
            let by_user = locked(&self.by_user);
            for u in users {
                for w in by_user.get(u).into_iter().flatten() {
                    if !rung.iter().any(|x| Arc::ptr_eq(x, w)) {
                        rung.push(w.clone());
                    }
                }
            }
        }
        for w in &rung {
            self.due(w);
        }
    }

    fn read(self: Arc<Shared>) {
        let mut backoff: u64 = 100;
        let mut again = false;
        while !self.closed.load(Ordering::SeqCst) {
            let listened = (|| -> Result<(), SqlError> {
                let mut c = self.db.dedicated("hosted owners")?;
                c.update(&format!("LISTEN {CHANNEL}"), &[])?;
                backoff = 100;
                if again {
                    let all: HashSet<i64> = locked(&self.by_user).keys().copied().collect();
                    self.rung(&all);
                }
                again = true;
                while !self.closed.load(Ordering::SeqCst) {
                    let got = c.notifications(Duration::from_millis(1_000))?;
                    if got.is_empty() {
                        continue;
                    }
                    let mut users = HashSet::new();
                    for n in got {
                        match n.payload.parse::<i64>() {
                            Ok(u) => {
                                users.insert(u);
                            }
                            Err(_) => (self.log)(&format!("hosted owners: a ring of no user: {}", n.payload)),
                        }
                    }
                    self.rung(&users);
                }
                Ok(())
            })();
            if let Err(e) = listened {
                if self.closed.load(Ordering::SeqCst) {
                    return;
                }
                (self.log)(&format!("hosted owners: listening again after {}", StoreError::from(e)));
                std::thread::sleep(Duration::from_millis(backoff));
                backoff = (backoff * 2).min(5_000);
            }
        }
    }
}

/// What a page is sent, `{"bots": [bot], "running"}`, as the JVM's mapper writes the map of `HostedBots.Bot`s.
pub fn sent(bots: &[Bot], running: i64) -> Value {
    Value::object(vec![("bots", Value::Array(bots.iter().map(bot).collect())), ("running", Value::Int(running))])
}

/// A bot as the JVM's mapper writes `HostedBots.Bot`: its components in their order.
fn bot(b: &Bot) -> Value {
    Value::object(vec![
        ("realm", Value::str(b.realm.clone())),
        ("character", Value::str(b.character.clone())),
        ("world", Value::Int(i64::from(b.world))),
        ("entry", Value::str(b.entry.clone())),
        ("files", Value::Object(b.files.iter().map(|(k, v)| (k.clone(), Value::Int(*v))).collect())),
        ("program", Value::str(b.program.clone())),
        ("running", Value::Bool(b.running)),
        ("generation", Value::Int(b.generation)),
        ("state", Value::str(b.state.clone())),
        ("reason", Value::str(b.reason.clone())),
        ("stateMs", Value::Int(b.state_ms)),
        ("api", Value::Int(i64::from(b.api))),
        ("updateError", Value::str(b.update_error.clone())),
        ("lastStatus", b.last_status.clone().map_or(Value::Null, Value::str)),
    ])
}
