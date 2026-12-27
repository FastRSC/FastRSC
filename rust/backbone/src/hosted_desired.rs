//! `fastrsc.backbone.HostedDesired`: the hosted bots a realm's JVM runs (docs/hosted-engine.md §12.3): the
//! `hosted_bots` rows of its realm wanted running on the worlds it serves, read at its start, at each ring of the
//! doorbell (`fastrsc_hosted_bots`, V37__hosted_bots.sql) and every [`SWEEP_MS`], and handed to the engine's hub
//! ([`Hub::want`]), which tells its engine what changed. Each bot gets a hosted token of its character's, minted here
//! for each generation and again every [`ROTATE_MS`], held in memory alone: a process started again mints them
//! afresh. What became of each bot ([`Status`]) is written back to its row, of the generation it ran, with why in its
//! owner's words ([`Status::reason`]); a bot wanted on a world no engine's link serves is `starting` for
//! [`ENGINE_UNAVAILABLE`]. A bot held back waits, wanted running still; one the game logged out idle waits out a
//! back-off its row keeps, which the read passes over until it ends (docs/hosted-engine.md §12.5). One its owner, its
//! script or the game ended (its stop, its logout, a fault, a ban, a kick) is wanted running no more. A lost
//! connection is listened on again. A bot whose program is of another bot API than this build's engine runs
//! ([`API`]) is not run: the website compiles it again, migrated, as a deploy raises the API
//! (docs/hosted-engine.md §12.4).
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! The hub is the engine links' (`EngineLinks`), a host's, which this crate, built without the host, does not
//! reach: [`Hub`] is what of it is called here, and [`Wanted`] and [`Status`] its records.

use crate::database::Database;
use crate::sql::{Conn, P, SqlError, get};
use crate::store::session_token_rows;
use fastrsc_java::map::HashMap as JavaHashMap;
use fastrsc_server::net::engine_frames::{
    END_CLOSED, END_REFUSED, STATE_FAULTED, STATE_RUNNING, STATE_STOPPED, holds, status_reason,
};
use fastrsc_server::persist::StoreError;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CHANNEL: &str = "fastrsc_hosted_bots";
/// How often the rows are read with no ring.
pub const SWEEP_MS: i64 = 10_000;
/// How long a bot's token opens its character unused, and past each use.
pub const TOKEN_MS: i64 = 24 * 3_600_000;
/// How old a bot's token gets before the next read mints it another.
pub const ROTATE_MS: i64 = 12 * 3_600_000;
/// The statuses waiting to be written; past it one is dropped, and logged.
pub const STATUSES: usize = 16_384;
/// How long a bot wanted no more keeps its generation, for the statuses of its leaving.
pub const GONE_MS: i64 = 10 * 60_000;
/// The bot API version this build's engine runs (`HostedBots.API`).
pub use crate::hosted_bots::API;
/// The CLOSED code of a logout, the bot's own or its stop's (`EngineFrames.closedCode`).
const CLOSED_LOGOUT: i32 = 1;
/// Why a bot wanted running is not: no engine's link serves its world.
pub const ENGINE_UNAVAILABLE: &str = "Engine unavailable";
/// The most characters' names a RUN carries of a user (its `u16` count).
const MINE_MOST: usize = 0xFFFF;
/// The login answer of a token not taken: the bot's next RUN carries a token minted afresh.
const ANSWER_INVALID_CREDENTIALS: i32 = 3;
/// The CLOSED code of the game's idle logout (`EngineFrames.closedCode`).
const CLOSED_IDLE: i32 = 2;
/// A world's `idle_timer` where its hub does not say: the conf's default.
pub const IDLE_MS: i64 = 300_000;
/// The idle logout's back-off, shared with the self-hosted engine (`fastrsc_engine_link::hold`).
pub use fastrsc_server::net::engine_frames::el::{IDLE_MOST_MS, idle_wait_ms};

/// A wait as its owner reads it, to the minute up: `5m`, `1h20m`, `4h` (`HostedDesired.span`).
pub fn span(ms: i64) -> String {
    let m = (ms.max(0) + 59_999) / 60_000;
    match (m / 60, m % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h{m}m"),
    }
}

/// The bots whose token a login refused, to be minted afresh at the next read.
pub type Remint = Arc<Mutex<HashSet<i64>>>;

/// A bot a world wants run (`EngineLinks.Wanted`): the world's number for it (its character's id), its user as the
/// engine groups its bots, its character's name, the character's hosted token, its program: the SHA-256 of its IR, in
/// hex, and the IR; the hashes of the names of its user's characters, ascending; and the user's own address, as the
/// website recorded the request that last started or assigned it, empty for none, which its seat logs in from. A
/// change of any but the IR and the address is a new RUN.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub id: i64,
    pub user: String,
    pub character: String,
    pub token: String,
    pub program: String,
    pub ir: Arc<str>,
    pub mine: Vec<i64>,
    pub address: String,
}

impl PartialEq for Wanted {
    fn eq(&self, o: &Wanted) -> bool {
        o.id == self.id
            && o.user == self.user
            && o.character == self.character
            && o.token == self.token
            && o.program == self.program
            && o.mine == self.mine
    }
}

/// What became of bot `id` of world `world` (`EngineLinks.Status`, the STATUS entry); `notes` its last status's JSON
/// as a page reads it, None for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub world: i32,
    pub id: i64,
    pub state: i32,
    pub end: i32,
    pub code: i32,
    pub why: String,
    pub notes: Option<String>,
}

impl Status {
    /// Why its owner reads, where the engine's why is not for them (`EngineLinks.Status.reason`).
    pub fn reason(&self) -> String {
        status_reason(self.state, self.end, self.code, &self.why)
    }
}

/// What of the engine links' hub (`EngineLinks`) the reader calls.
pub trait Hub: Send + Sync {
    /// `EngineLinks.worldNumbers`: the numbers of the worlds attached.
    fn world_numbers(&self) -> Vec<i32>;

    /// `EngineLinks.want`: world `world` wants `bots` run, and no others.
    fn want(&self, world: i32, bots: &[Wanted]);

    /// `EngineLinks.statuses`: where what became of each wanted bot goes, on a link's reader thread; `to` never
    /// blocks.
    fn statuses(&self, to: Arc<dyn Fn(Status) + Send + Sync>);

    /// `EngineLinks.served`: whether a link welcomed and open serves world `world`.
    fn served(&self, world: i32) -> bool;

    /// `EngineLinks.idleMs`: world `world`'s `idle_timer`, [`IDLE_MS`] where it is not attached.
    fn idle_ms(&self, world: i32) -> i64 {
        let _ = world;
        IDLE_MS
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A bot as last handed to the hub: its generation and its token, and when the token was minted.
#[derive(Clone)]
struct Known {
    generation: i64,
    token: String,
    minted_ms: i64,
}

/// A row read: the bot's character, its user, the character's name, its world, generation and program's SHA-256, and
/// the user's address its seat logs in from.
struct Row {
    id: i64,
    user: i64,
    name: String,
    world: i32,
    generation: i64,
    program: String,
    address: String,
}

/// The generation of each bot as handed to the hub, which its statuses are written for, and when it was last wanted
/// (epoch ms, 0 while it is): one wanted no more is kept [`GONE_MS`] for the statuses of its leaving.
pub type Generations = Arc<Mutex<HashMap<i64, [i64; 2]>>>;

/// A token's text: `SessionTokens.mint` of the reader's `SecureRandom`.
pub type Mint = Box<dyn FnMut() -> String + Send>;

/// `SecureRandom.nextInt(bound)` of the operating system's random bytes `random`, by `Random.nextInt`'s rule.
fn secure_next_int(random: &mut std::fs::File, bound: i32) -> i32 {
    let mut next31 = || {
        let mut b = [0u8; 4];
        random.read_exact(&mut b).unwrap_or_else(|e| panic!("no random bytes for a hosted bot's token: {e}"));
        (u32::from_be_bytes(b) >> 1) as i32
    };
    let m = bound - 1;
    let mut r = next31();
    if bound & m == 0 {
        return ((i64::from(bound) * i64::from(r)) >> 31) as i32;
    }
    let mut u = r;
    loop {
        r = u % bound;
        if u.wrapping_sub(r).wrapping_add(m) >= 0 {
            return r;
        }
        u = next31();
    }
}

/// A token minted as `HostedDesired` mints them: `SessionTokens.mint(RANDOM)`.
pub fn secure_mint() -> Mint {
    Box::new(|| {
        let mut random = std::fs::File::open("/dev/urandom")
            .unwrap_or_else(|e| panic!("no random bytes for a hosted bot's token: {e}"));
        fastrsc_server::login::session_tokens::mint(&mut |bound| secure_next_int(&mut random, bound))
    })
}

/// What the reader holds between its reads of the rows.
pub struct Sweeper {
    realm: i16,
    links: Arc<dyn Hub>,
    known: HashMap<i64, Known>,
    /// Each program's IR, by its SHA-256 in hex, of the bots last read.
    programs: HashMap<String, Arc<str>>,
    generations: Generations,
    mint: Mint,
    remint: Remint,
}

impl Sweeper {
    pub fn new(realm: i16, links: Arc<dyn Hub>, generations: Generations, mint: Mint) -> Sweeper {
        let remint = Remint::default();
        Sweeper { realm, links, known: HashMap::new(), programs: HashMap::new(), generations, mint, remint }
    }

    /// Where a login's refusal of a bot's token is put: its next read mints it another.
    pub fn remint(&self) -> Remint {
        self.remint.clone()
    }

    /// The realm's bots wanted running read, the new tokens minted, and each world served told its bots.
    pub fn sweep(&mut self, c: &mut Conn) -> Result<(), SqlError> {
        for id in std::mem::take(&mut *locked(&self.remint)) {
            self.known.remove(&id);
        }
        let served_order = self.links.world_numbers();
        let served: HashSet<i32> = served_order.iter().copied().collect();
        let mut rows = Vec::new();
        for r in c.query(
            "SELECT h.character_id, h.user_id, a.username, h.world, h.generation, h.ir_sha256, h.address FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id WHERE h.realm = ? AND h.desired = 'running' AND h.api = ? AND (h.idle_until IS NULL OR h.idle_until <= now() OR h.idle_generation <> h.generation) ORDER BY h.character_id",
            &[P::Short(self.realm), P::Int(API)],
        )? {
            if served.contains(&get::int(&r, 4)?) {
                rows.push(Row {
                    id: get::long(&r, 1)?,
                    user: get::long(&r, 2)?,
                    name: get::string(&r, 3)?,
                    world: get::int(&r, 4)?,
                    generation: get::long(&r, 5)?,
                    program: hex(&get::bytes(&r, 6)?.unwrap_or_default()),
                    address: get::string(&r, 7)?,
                });
            }
        }
        let mut wanted: HashSet<&str> = HashSet::new();
        for row in &rows {
            wanted.insert(&row.program);
            if !self.programs.contains_key(&row.program) {
                let found = c.query(
                    "SELECT ir FROM hosted_bots WHERE character_id = ? AND ir_sha256 = ?",
                    &[P::Long(row.id), P::Bytes(Some(unhex(&row.program)))],
                )?;
                if let Some(r) = found.first() {
                    self.programs.insert(row.program.clone(), Arc::from(get::string(r, 1)?));
                }
            }
        }
        self.programs.retain(|k, _| wanted.contains(k.as_str()));
        let now = now_ms();
        let mut fresh: HashMap<i64, Known> = HashMap::new();
        for row in &rows {
            let mut k = self.known.get(&row.id).cloned();
            if k.as_ref().is_none_or(|k| k.generation != row.generation || now - k.minted_ms >= ROTATE_MS) {
                let token = (self.mint)();
                if !session_token_rows::keep_hosted(c, &row.name, self.realm, &token, TOKEN_MS, TOKEN_MS)? {
                    continue;
                }
                k = Some(Known { generation: row.generation, token, minted_ms: now });
            }
            if let Some(k) = k {
                fresh.insert(row.id, k);
            }
        }
        self.known = fresh;
        let mine = characters(c, &rows)?;
        let mut each: JavaHashMap<i32, Vec<Wanted>> = JavaHashMap::new();
        for &w in &served_order {
            each.put(w, Vec::new());
        }
        let mut generations = locked(&self.generations);
        for row in &rows {
            let (Some(k), Some(ir)) = (self.known.get(&row.id), self.programs.get(&row.program)) else {
                continue;
            };
            each.get_mut(&row.world).expect("a served world's list").push(Wanted {
                id: row.id,
                user: format!("u{}", row.user),
                character: row.name.clone(),
                token: k.token.clone(),
                program: row.program.clone(),
                ir: ir.clone(),
                mine: mine.get(&row.user).cloned().unwrap_or_default(),
                address: row.address.clone(),
            });
            generations.insert(row.id, [row.generation, 0]);
        }
        generations.retain(|id, g| {
            if !self.known.contains_key(id) && g[1] == 0 {
                *g = [g[0], now];
                true
            } else {
                !(g[1] != 0 && now - g[1] > GONE_MS)
            }
        });
        drop(generations);
        let worlds: Vec<i32> = each.keys().copied().collect();
        for world in worlds {
            let bots = each.remove(&world).expect("a world's list");
            self.links.want(world, &bots);
        }
        self.unserved(c, &served_order)
    }

    /// The bots wanted running on the worlds of `served` that no engine's link serves, their rows `starting` for
    /// [`ENGINE_UNAVAILABLE`]: their seats wait for an engine, as their owners read. An engine's STATUS says what
    /// became of each once one serves it. The worlds go in the hub's order, where Java's go in its set's: the update
    /// is the same whatever their order.
    fn unserved(&self, c: &mut Conn, served: &[i32]) -> Result<(), SqlError> {
        let none: Vec<i32> = served.iter().copied().filter(|&w| !self.links.served(w)).collect();
        if none.is_empty() {
            return Ok(());
        }
        c.update(
            "UPDATE hosted_bots SET state = 'starting', reason = ?, state_at = now() WHERE realm = ? AND desired = 'running' AND world = ANY(?) AND (state <> 'starting' OR reason <> ?) AND (idle_until IS NULL OR idle_until <= now() OR idle_generation <> generation)",
            &[P::str(ENGINE_UNAVAILABLE), P::Short(self.realm), P::Ints(none), P::str(ENGINE_UNAVAILABLE)],
        )?;
        Ok(())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("a hex digest")).collect()
}

/// By user of `rows`, the hashes of the names of its characters, ascending: what a bot's `myUser` reads.
fn characters(c: &mut Conn, rows: &[Row]) -> Result<HashMap<i64, Vec<i64>>, SqlError> {
    let mut out: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut seen: HashSet<i64> = HashSet::new();
    let users: Vec<i64> = rows.iter().map(|r| r.user).filter(|u| seen.insert(*u)).collect();
    if users.is_empty() {
        return Ok(out);
    }
    for r in c.query(
        "SELECT user_id, username_hash FROM accounts WHERE user_id = ANY(?) ORDER BY user_id, username_hash",
        &[P::Longs(users)],
    )? {
        let l = out.entry(get::long(&r, 1)?).or_default();
        if l.len() < MINE_MOST {
            l.push(get::long(&r, 2)?);
        }
    }
    Ok(out)
}

/// `s` written to its bot's row, of generation `generation`, on a world whose `idle_timer` is `idle_ms`. A bot held
/// back (`el::hold`: the server's trouble, a full world, its owner's online limit) is wanted running still, `starting`
/// for why it waits, while its hub wakes it (docs/hosted-engine.md §12.5); one its owner stopped meanwhile is stopped.
/// One the game logged out idle waits out its back-off ([`idle_wait_ms`]) in its row, which the reader reads past
/// once it ends: its `n`th idle logout in a row of its generation, the run broken by a stay in its world of twice
/// `idle_ms`. Any other stop or fault is for good.
pub fn written(c: &mut Conn, s: &Status, generation: i64, idle_ms: i64) -> Result<(), SqlError> {
    let waits = holds(s.state, s.end, s.code, &s.why).is_some();
    let state = match s.state {
        STATE_RUNNING => "running",
        _ if waits => "starting",
        STATE_FAULTED => "faulted",
        _ => "stopped",
    };
    let stays = s.state == STATE_RUNNING || waits;
    // A logout its owner asked for, by a stop, is no reason they need told; nor what it waited for as they stopped it.
    let asked = s.state == STATE_STOPPED && s.end == END_CLOSED && s.code == CLOSED_LOGOUT || waits;
    let idle = s.state == STATE_STOPPED && s.end == END_CLOSED && s.code == CLOSED_IDLE;
    let mut why = s.reason();
    let (mut n, mut wait) = (0, 0);
    if idle {
        let rows = c.query(
            "SELECT CASE WHEN idle_generation = generation AND online_at > now() - ?::bigint * interval '1 millisecond' THEN idle_logouts ELSE 0 END FROM hosted_bots WHERE character_id = ? AND generation = ?",
            &[P::Long(2 * idle_ms.clamp(0, i64::from(i32::MAX))), P::Long(s.id), P::Long(generation)],
        )?;
        let Some(r) = rows.first() else { return Ok(()) };
        n = get::int(r, 1)?.saturating_add(1);
        wait = idle_wait_ms(idle_ms, n);
        why = format!("{why} (retry in {})", span(wait));
    }
    let why = cut(&why, 1000);
    // The status its script last set stays with a bot stopped, until it runs again.
    let last = if s.state == STATE_RUNNING { None } else { s.notes.clone() };
    c.update(
        "UPDATE hosted_bots SET state = CASE WHEN ? AND desired = 'stopped' THEN 'stopped' ELSE ? END, reason = CASE WHEN ? AND desired = 'stopped' THEN '' ELSE ? END, state_at = now(), desired = CASE WHEN ? THEN desired ELSE 'stopped' END, last_status = ?, online_at = CASE WHEN ? AND state <> 'running' THEN now() ELSE online_at END, idle_logouts = CASE WHEN ? THEN ? ELSE idle_logouts END, idle_until = CASE WHEN ? THEN now() + ?::bigint * interval '1 millisecond' ELSE idle_until END, idle_generation = CASE WHEN ? THEN generation ELSE idle_generation END WHERE character_id = ? AND generation = ?",
        &[
            P::Bool(waits),
            P::str(state),
            P::Bool(asked),
            P::Str(Some(why)),
            P::Bool(stays),
            P::Str(last),
            P::Bool(s.state == STATE_RUNNING),
            P::Bool(idle),
            P::Int(n),
            P::Bool(idle),
            P::Long(wait),
            P::Bool(idle),
            P::Long(s.id),
            P::Long(generation),
        ],
    )?;
    Ok(())
}

/// `why.substring(0, most)` of its UTF-16 units as the driver sends it: a pair of surrogates cut in two leaves its
/// first, which goes as `?`.
fn cut(why: &str, most: usize) -> String {
    let units: Vec<u16> = why.encode_utf16().collect();
    if units.len() <= most {
        return why.to_string();
    }
    let mut kept = units[..most].to_vec();
    if kept.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
        kept.pop();
        kept.push(u16::from(b'?'));
    }
    String::from_utf16_lossy(&kept)
}

/// The statuses waiting to be written.
struct Queue {
    waiting: Mutex<VecDeque<Status>>,
    changed: Condvar,
}

struct Shared {
    db: Database,
    links: Arc<dyn Hub>,
    realm: i16,
    remint: Remint,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    generations: Generations,
    statuses: Queue,
    closed: AtomicBool,
}

/// The reader of a realm's bots for its hub, and the writer of their statuses: each a thread of its own.
pub struct HostedDesired {
    shared: Arc<Shared>,
}

impl HostedDesired {
    /// The reader of realm `realm`'s bots for `links`, started.
    pub fn start(
        db: Database,
        realm: i16,
        links: Arc<dyn Hub>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Result<HostedDesired, std::io::Error> {
        HostedDesired::start_with(db, realm, links, log, secure_mint())
    }

    /// [`start`](HostedDesired::start), its tokens minted by `mint`.
    pub fn start_with(
        db: Database,
        realm: i16,
        links: Arc<dyn Hub>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
        mint: Mint,
    ) -> Result<HostedDesired, std::io::Error> {
        let generations: Generations = Arc::new(Mutex::new(HashMap::new()));
        let sweeper = Sweeper::new(realm, links.clone(), generations.clone(), mint);
        let shared = Arc::new(Shared {
            db,
            links: links.clone(),
            realm,
            remint: sweeper.remint(),
            log,
            generations: generations.clone(),
            statuses: Queue { waiting: Mutex::new(VecDeque::new()), changed: Condvar::new() },
            closed: AtomicBool::new(false),
        });
        let to = shared.clone();
        links.statuses(Arc::new(move |s| to.status(s)));
        let reader = shared.clone();
        std::thread::Builder::new().name(format!("hosted bots {realm}")).spawn(move || reader.read(sweeper))?;
        let writer = shared.clone();
        std::thread::Builder::new().name(format!("hosted bots {realm} states")).spawn(move || writer.write())?;
        Ok(HostedDesired { shared })
    }

    /// Both threads let go: the writer at once, the reader once its wait for a ring ends.
    pub fn close(&self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        let _waiting = locked(&self.shared.statuses.waiting);
        self.shared.statuses.changed.notify_all();
    }
}

impl Drop for HostedDesired {
    fn drop(&mut self) {
        self.close();
    }
}

impl Shared {
    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn status(&self, s: Status) {
        if s.state == STATE_STOPPED && s.end == END_REFUSED && s.code == ANSWER_INVALID_CREDENTIALS {
            locked(&self.remint).insert(s.id);
        }
        let mut waiting = locked(&self.statuses.waiting);
        if waiting.len() >= STATUSES {
            drop(waiting);
            (self.log)(&format!("hosted bots: a status of bot {} dropped: {STATUSES} wait to be written", s.id));
            return;
        }
        waiting.push_back(s);
        self.statuses.changed.notify_one();
    }

    fn read(&self, mut sweeper: Sweeper) {
        let mut backoff: u64 = 100;
        while !self.closed() {
            let listened = (|| -> Result<(), SqlError> {
                let mut c = self.db.dedicated("hosted bots")?;
                c.update(&format!("LISTEN {CHANNEL}"), &[])?;
                backoff = 100;
                let mut next = 0;
                let mut rung = true;
                let mine = self.realm.to_string();
                while !self.closed() {
                    let now = now_ms();
                    if rung || now >= next {
                        sweeper.sweep(&mut c)?;
                        next = now_ms() + SWEEP_MS;
                        rung = false;
                    }
                    let wait = (next - now_ms()).max(1) as u64;
                    for n in c.notifications(Duration::from_millis(wait))? {
                        rung |= mine == n.payload;
                    }
                }
                Ok(())
            })();
            if let Err(e) = listened {
                if self.closed() {
                    return;
                }
                (self.log)(&format!("hosted bots: listening again after {}", StoreError::from(e)));
                std::thread::sleep(Duration::from_millis(backoff));
                backoff = (backoff * 2).min(5_000);
            }
        }
    }

    fn write(&self) {
        loop {
            let s = {
                let mut waiting = locked(&self.statuses.waiting);
                loop {
                    if self.closed() {
                        return;
                    }
                    if let Some(s) = waiting.pop_front() {
                        break s;
                    }
                    waiting = self.statuses.changed.wait(waiting).unwrap_or_else(|e| e.into_inner());
                }
            };
            self.write_status(&s);
        }
    }

    fn write_status(&self, s: &Status) {
        if let Err(e) = write_status(&self.db, &self.generations, s, self.links.idle_ms(s.world)) {
            (self.log)(&format!("hosted bots: the status of bot {} not written: {e}", s.id));
        }
    }
}

/// [`Sweeper::sweep`] run as the reader runs it, on a connection of `db`'s named as the reader's, after its
/// `LISTEN`: for a test of the statements, with no thread of its own.
pub fn sweep_once(db: &Database, sweeper: &mut Sweeper) -> Result<(), SqlError> {
    let mut c = db.dedicated("hosted bots")?;
    c.update(&format!("LISTEN {CHANNEL}"), &[])?;
    sweeper.sweep(&mut c)
}

/// The writer's one status, of a bot on a world whose `idle_timer` is `idle_ms`: written for the generation the bot
/// was handed to the hub at (`generations`); none of a bot never handed or gone long since, false.
pub fn write_status(db: &Database, generations: &Generations, s: &Status, idle_ms: i64) -> Result<bool, StoreError> {
    let Some(g) = locked(generations).get(&s.id).copied() else {
        return Ok(false);
    };
    db.idempotent(|c| Ok(written(c, s, g[0], idle_ms)?))?;
    Ok(true)
}
