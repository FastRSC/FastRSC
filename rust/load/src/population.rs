//! `Population`: the clients of one world, what they share (where the server is, how to log in, the world's atlas
//! and rules) and what they count: logins, the bytes they received, what they did, and for one client in
//! [`sample`] the server messages they were sent, digits folded, which shows the activities working.

use crate::atlas::Atlas;
use crate::client::{Client, Shared};
use crate::props;
use fastrsc_server::login::skill_table::SkillTable;
use num_bigint::BigUint;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// `Integer.getInteger("load.sample", 20)`.
pub fn sample() -> i32 {
    props::get_integer("load.sample", 20)
}

/// What a world's conf decides for its clients.
pub struct Rules {
    pub atlas: Arc<Atlas>,
    pub skills: SkillTable,
    pub stackable: Arc<Vec<bool>>,
    pub notes: bool,
    pub drop_x: bool,
    pub right_click_bank: bool,
    pub batching: bool,
    pub custom_banks: bool,
    pub banker_command: i32,
    pub limitations: Vec<u8>,
}

pub struct Population {
    pub host: String,
    pub port: u16,
    pub password: String,
    pub client_version: i32,
    pub exponent: BigUint,
    pub modulus: BigUint,
    pub rules: Rules,
    /// The first two octets of a loopback network each client connects from an address of its own in, or None for
    /// the host's: a world's per-address rules (logins a second, players an address) then never set its clients
    /// against each other, as they do from 127.0.0.1 when a whole crowd logs in again at once after its world's death.
    pub local_net: Option<String>,

    pub bytes_in: AtomicI64,
    /// Client-ticks by the number of players in view.
    pub in_view: Vec<AtomicI64>,
    pub sent: AtomicI64,
    pub logins: AtomicI64,
    pub login_nanos: AtomicI64,
    pub login_max_nanos: AtomicI64,
    pub unanswered: AtomicI64,
    pub disconnects: AtomicI64,
    pub errors: AtomicI64,
    refusals: Mutex<BTreeMap<i32, i64>>,
    actions: Mutex<BTreeMap<String, i64>>,
    /// A `ConcurrentHashMap`'s order, which the most frequent's ties keep.
    messages: Mutex<fastrsc_java::ConcurrentHashMap<String, i64>>,
    clients: Mutex<Vec<Arc<Shared>>>,
    running: Mutex<usize>,
    finished: Condvar,
    stopping: AtomicBool,
    still: AtomicBool,
}

impl Population {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        host: &str,
        port: u16,
        password: &str,
        client_version: i32,
        exponent: BigUint,
        modulus: BigUint,
        rules: Rules,
        local_net: Option<String>,
    ) -> Population {
        Population {
            host: host.to_string(),
            port,
            password: password.to_string(),
            client_version,
            exponent,
            modulus,
            rules,
            local_net,
            bytes_in: AtomicI64::new(0),
            in_view: (0..256).map(|_| AtomicI64::new(0)).collect(),
            sent: AtomicI64::new(0),
            logins: AtomicI64::new(0),
            login_nanos: AtomicI64::new(0),
            login_max_nanos: AtomicI64::new(0),
            unanswered: AtomicI64::new(0),
            disconnects: AtomicI64::new(0),
            errors: AtomicI64::new(0),
            refusals: Mutex::new(BTreeMap::new()),
            actions: Mutex::new(BTreeMap::new()),
            messages: Mutex::new(fastrsc_java::ConcurrentHashMap::new()),
            clients: Mutex::new(Vec::new()),
            running: Mutex::new(0),
            finished: Condvar::new(),
            stopping: AtomicBool::new(false),
            still: AtomicBool::new(false),
        }
    }

    pub fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Whether the clients stand where they are, doing nothing but their heartbeat.
    pub fn still(&self) -> bool {
        self.still.load(Ordering::SeqCst)
    }

    pub fn stand_still(&self) {
        self.still.store(true, Ordering::SeqCst);
    }

    pub fn refused(&self, code: i32) {
        *self.refusals.lock().expect("refusals").entry(code).or_insert(0) += 1;
    }

    pub fn logged_in(&self, nanos: i64) {
        self.logins.fetch_add(1, Ordering::SeqCst);
        self.login_nanos.fetch_add(nanos, Ordering::SeqCst);
        self.login_max_nanos.fetch_max(nanos, Ordering::SeqCst);
    }

    pub fn did(&self, action: &str) {
        let mut a = self.actions.lock().expect("actions");
        match a.get_mut(action) {
            Some(n) => *n += 1,
            None => {
                a.insert(action.to_string(), 1);
            }
        }
    }

    pub fn message(&self, text: &str) {
        let mut b: Vec<u16> = Vec::new();
        for ch in text.encode_utf16() {
            if b.len() >= 64 {
                break;
            }
            b.push(if fastrsc_java::character::is_digit(u32::from(ch)) { u16::from(b'#') } else { ch });
        }
        let key = String::from_utf16_lossy(&b);
        *self.messages.lock().expect("messages").compute_if_absent(key, |_| 0) += 1;
    }

    pub fn in_view(&self) -> Vec<i64> {
        self.in_view.iter().map(|a| a.load(Ordering::SeqCst)).collect()
    }

    pub fn refusals(&self) -> BTreeMap<i32, i64> {
        self.refusals.lock().expect("refusals").clone()
    }

    /// By name, in a `TreeMap`'s order: the names are ASCII, where it is the bytes'.
    pub fn actions(&self) -> BTreeMap<String, i64> {
        self.actions.lock().expect("actions").clone()
    }

    /// The `n` most frequent sampled messages.
    pub fn top_messages(&self, n: usize) -> Vec<(String, i64)> {
        let mut l: Vec<(String, i64)> =
            self.messages.lock().expect("messages").iter().map(|(k, v)| (k.clone(), *v)).collect();
        l.sort_by_key(|e| std::cmp::Reverse(e.1));
        l.truncate(n);
        l
    }

    pub fn client(&self, i: i32) -> Option<Arc<Shared>> {
        let c = self.clients.lock().expect("clients");
        if i >= 0 && (i as usize) < c.len() { Some(c[i as usize].clone()) } else { None }
    }

    pub fn started(&self) -> usize {
        self.clients.lock().expect("clients").len()
    }

    pub fn online(&self) -> usize {
        self.clients.lock().expect("clients").iter().filter(|c| c.online.load(Ordering::SeqCst)).count()
    }

    /// One more client, started now on a thread of its own.
    pub fn add(self: &Arc<Population>, c: Client) {
        let mut clients = self.clients.lock().expect("clients");
        clients.push(c.shared.clone());
        *self.running.lock().expect("running") += 1;
        let pop = self.clone();
        std::thread::Builder::new()
            .name(format!("client {}", clients.len()))
            .stack_size(256 * 1024)
            .spawn(move || {
                c.run();
                let mut running = pop.running.lock().expect("running");
                *running -= 1;
                pop.finished.notify_all();
            })
            .expect("a client thread");
    }

    /// Asks every client to log out, and waits up to `millis` for them.
    pub fn stop(&self, millis: u64) {
        self.stopping.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_millis(millis);
        let mut running = self.running.lock().expect("running");
        while *running > 0 {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            running = self.finished.wait_timeout(running, deadline - now).expect("running").0;
        }
    }
}
