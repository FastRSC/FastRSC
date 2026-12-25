//! The auction house against the Java server's own `Market` and `Logins`: tests/vectors/MarketVectors.java ran each
//! script's tasks on players built directly in a world of the data root, on an auction store that keeps the realm's
//! rows in memory and answers as the script says, and wrote what the store was asked, with each character row's
//! containers and the hand-overs it carries, the saves asked for, the world's log, the bytes each player's outbox
//! took, each player's line where it changed, the market's cache and what is in flight, and the streams drawn; the
//! same tasks run here, and every line is compared.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::countdown::{Countdown, Process};
use fastrsc_server::digest;
use fastrsc_server::fault::Fault;
use fastrsc_server::game_server::GameServer;
use fastrsc_server::handoff::Handoff;
use fastrsc_server::login::Logins;
use fastrsc_server::login::logins::Cx;
use fastrsc_server::login::pre_login::PreLogin;
use fastrsc_server::market::auction_news::AuctionNews;
use fastrsc_server::market::auction_rows::Slot;
use fastrsc_server::market::auction_store::{Answer, Auction, AuctionStore, Claim, Failed, Op, Submitted, Tables, Why};
use fastrsc_server::market::memory::MemoryAuctions;
use fastrsc_server::market::{self, Market, Rows};
use fastrsc_server::model::game_world::Log;
use fastrsc_server::model::player::Item;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::net::packet_filter::PacketFilter;
use fastrsc_server::persist::character_row::{self, RowRef};
use fastrsc_server::persist::character_store::{Account, Asked, CharacterStore, ToSave};
use fastrsc_server::persist::clan_tables::{ClanRow, ClanTables, Loaded, MemberRow};
use fastrsc_server::persist::{Completer, Completion, Handover, NewCharacter, StoreError};
use fastrsc_server::player::clans;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::rng::Streams;
use num_bigint::BigUint;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

const PLAYERS: usize = 8;

type Lines = Arc<Mutex<Vec<String>>>;

fn put(lines: &Lines, line: String) {
    lines.lock().unwrap().push(line);
}

/// A log line without what the failure's own text adds, which is the Java exception's.
fn cut(line: &str) -> String {
    for mark in [
        "if this world dies: ",
        "once it answers (",
        "cannot be built: ",
        "operation was lost (",
        "asked again: not asked: ",
        "at the stop failed: ",
    ] {
        if let Some(at) = line.find(mark) {
            return line[..at + mark.len()].to_string();
        }
    }
    line.to_string()
}

struct WorldLog(Lines);

impl Log for WorldLog {
    /// The line without the world's "[name] tick n: ".
    fn line(&self, text: &str) {
        let line = match text.find("] tick ") {
            Some(at) => {
                let rest = &text[at..];
                let said = &rest[rest.find(": ").expect("a world's log line") + 2..];
                format!("{}{said}", if text.starts_with("ALERT ") { "ALERT " } else { "" })
            }
            None => text.to_string(),
        };
        // The departure's own line is the game server's, which the Java generator's stand-in for it does not write.
        if line.starts_with("logout name=") {
            return;
        }
        put(&self.0, format!("log {}", cut(&line)));
    }
}

fn slots(slots: &[character_row::Slot]) -> String {
    slots
        .iter()
        .map(|i| {
            format!("{}*{}{}{}.", i.id, i.amount, if i.noted { "n" } else { "" }, if i.wielded { "w" } else { "" })
        })
        .collect()
}

fn rides(rides: &[Handover]) -> String {
    rides
        .iter()
        .map(|h| {
            format!(
                "{}/{}/{}>{}/{}{}*{}/{} ",
                h.pass,
                h.pair & 0xfffff,
                h.giver,
                h.taker,
                h.item,
                if h.noted { "n" } else { "" },
                h.amount,
                h.cause
            )
        })
        .collect()
}

fn auction_row(a: &Auction) -> String {
    format!(
        "a{}:{}*{}/{}@{} by {}={}{}{} t{} v{} [{}]",
        a.id,
        a.item_id,
        a.amount,
        a.amount_left,
        a.price,
        a.seller,
        a.seller_name,
        if a.sold_out { " sold" } else { "" },
        if a.cancelled { " cancelled" } else { "" },
        a.time,
        a.version,
        a.buyers.replace('\n', "|")
    )
}

fn claim_row(c: &Claim) -> String {
    format!(
        "c{}:{} {}*{} t{}/{}{} v{} [{}]",
        c.id,
        c.player_id,
        c.item_id,
        c.amount,
        c.time,
        c.claim_time,
        if c.claimed { " claimed" } else { "" },
        c.version,
        c.explanation
    )
}

/// A list as `List.toString` writes one.
fn list(v: &[i32]) -> String {
    format!("[{}]", v.iter().map(i32::to_string).collect::<Vec<_>>().join(", "))
}

fn op_line(op: &Op) -> String {
    match op {
        Op::Buy { key, auction, buyer, buyer_name, amount, price, now_sec, item_name } => {
            format!("buy key={key} a{auction} by {buyer}={buyer_name} x{amount} for {price} t{now_sec} {item_name}")
        }
        Op::Sell { key, item_id, amount, price, seller, seller_name, time } => {
            format!("sell key={key} {item_id}*{amount}@{price} by {seller}={seller_name} t{time}")
        }
        Op::Cancel { key, auction, amount_left } => format!("cancel key={key} a{auction} left {amount_left}"),
        Op::Collect { key, player, claims, claim_time } => {
            format!("collect key={key} {player} {} t{claim_time}", list(claims))
        }
        Op::Remove { key, auction, explanation, now_sec, version, staff_request } => format!(
            "remove key={key} a{auction} [{explanation}] t{now_sec} v{version} {}",
            staff_request.as_deref().unwrap_or("null")
        ),
        Op::Return { key, player, item_ids, amounts, now_sec, explanation } => {
            format!("return key={key} {player} {} {} t{now_sec} [{explanation}]", list(item_ids), list(amounts))
        }
    }
}

fn unreachable() -> StoreError {
    StoreError::sql("08006", "out of reach")
}

type Held = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Script {
    /// How the next operations are answered, in order: empty for as decided.
    failing: VecDeque<String>,
    /// How many of the next questions whether an operation landed fail, the database out of reach.
    deaf: i32,
    /// The answers held back until the script lets them go, where the game thread does not wait.
    held: VecDeque<Held>,
    holding: bool,
}

/// The realm's auction house in memory; the script says how the next operation's answer is lost, and whether the
/// store can be asked whether one landed.
struct Auctions {
    lines: Lines,
    inner: MemoryAuctions,
    script: Mutex<Script>,
}

impl Auctions {
    fn read(&self, id: i32) -> Option<Auction> {
        self.inner.load_auctions().join().unwrap().auctions.into_iter().find(|a| a.id == id)
    }
}

impl AuctionStore for Auctions {
    fn load_auctions(&self) -> Completion<Tables> {
        put(&self.lines, "store load".to_string());
        self.inner.load_auctions()
    }

    fn auction(&self, op: Op, rows: Vec<ToSave>) -> Result<Submitted, StoreError> {
        let how = self.script.lock().unwrap().failing.pop_front().unwrap_or_default();
        put(
            &self.lines,
            format!("store {}{}", op_line(&op), if how.is_empty() { String::new() } else { format!(" !{how}") }),
        );
        for r in &rows {
            put(
                &self.lines,
                format!(
                    "  {} joint={} group={}{}{} inv={} bank={} rides={}",
                    r.row.username,
                    r.joint,
                    r.group,
                    if r.release { " release" } else { "" },
                    if r.periodic { " periodic" } else { "" },
                    slots(&r.row.inventory),
                    slots(&r.row.bank),
                    rides(&r.handovers)
                ),
            );
        }
        if how == "throw" {
            return Err(StoreError::IllegalState("not asked".to_string()));
        }
        let n = rows.len();
        let done: Result<Result<Answer, Failed>, StoreError> = match how.as_str() {
            "drop" => Err(unreachable()),
            "error" => Err(StoreError::IllegalState("refused".to_string())),
            "session" => Err(StoreError::SessionLost("lost".to_string())),
            "changed" => {
                let read = match &op {
                    Op::Buy { auction, .. } | Op::Cancel { auction, .. } => self.read(*auction),
                    _ => None,
                };
                Ok(Err(Failed::Refused {
                    why: Why::Changed,
                    rows: Answer { auctions: read.into_iter().collect(), claims: Vec::new() },
                }))
            }
            _ => {
                let decided = self.inner.auction(op, rows)?.answer.join();
                match &decided {
                    Ok(Ok(answer)) => {
                        for a in &answer.auctions {
                            put(&self.lines, format!("  = {}", auction_row(a)));
                        }
                        for c in &answer.claims {
                            put(&self.lines, format!("  = {}", claim_row(c)));
                        }
                    }
                    Ok(Err(Failed::Refused { why, .. })) => put(&self.lines, format!("  refused {}", why.name())),
                    _ => {}
                }
                if how == "lost" && matches!(decided, Ok(Ok(_))) { Err(unreachable()) } else { decided }
            }
        };
        let (completer, answer): (Completer<Result<Answer, Failed>>, _) = Completion::pair();
        let answers: Held = Box::new(move || completer.complete(done));
        let mut script = self.script.lock().unwrap();
        if script.holding {
            script.held.push_back(answers);
        } else {
            drop(script);
            answers();
        }
        Ok(Submitted { answer, rows: (0..n).map(|_| Completion::done(())).collect() })
    }

    fn auction_landed(&self, character_id: i64, key: i64) -> Completion<bool> {
        let landed = self.inner.auction_landed(character_id, key).join().unwrap();
        let mut script = self.script.lock().unwrap();
        if script.deaf > 0 {
            // A store deaf for long is asked as often as the wait allows: those askings are not written.
            if script.deaf < 100 {
                put(&self.lines, format!("store landed? {character_id} key={key} !unreachable"));
            }
            script.deaf -= 1;
            return Completion::failed(unreachable());
        }
        put(&self.lines, format!("store landed? {character_id} key={key} {landed}"));
        Completion::done(landed)
    }
}

/// A character store that writes what it was asked and answers each save written.
struct Store {
    lines: Lines,
    /// How the store fails each save of its next calls, and of how many.
    fail: Arc<Mutex<(String, i32)>>,
}

/// The clans' record: one clan loaded, each write a line.
struct ClanLines {
    lines: Lines,
}

impl ClanTables for ClanLines {
    fn load_clans(&self) -> Completion<Loaded> {
        let member = |name: &str, rank, kills, deaths| MemberRow { username: name.to_string(), rank, kills, deaths };
        Completion::done(Loaded {
            clans: vec![ClanRow {
                id: 1,
                name: "The Reds".to_string(),
                tag: "RED".to_string(),
                leader: Some("alice".to_string()),
                kick_setting: 1,
                invite_setting: 1,
                allow_search_join: 2,
                clan_points: 0,
                members: vec![member("alice", 1, 0, 0), member("bob", 0, 2, 3)],
            }],
            next_id: 2,
        })
    }

    fn create_clan(&self, c: ClanRow) -> Completion<()> {
        put(&self.lines, format!("createClan {}", c.name));
        Completion::done(())
    }

    fn save_clan(&self, c: ClanRow) -> Completion<()> {
        let leader = c.leader.as_deref().unwrap_or("null");
        put(&self.lines, format!("saveClan {} {} {} {leader} {}", c.id, c.name, c.tag, c.members.len()));
        Completion::done(())
    }

    fn delete_clan(&self, id: i32) -> Completion<()> {
        put(&self.lines, format!("deleteClan {id}"));
        Completion::done(())
    }

    fn update_rank(&self, username: &str, rank: i32) -> Completion<()> {
        put(&self.lines, format!("updateRank {username} {rank}"));
        Completion::done(())
    }
}

impl CharacterStore for Store {
    fn save_all(&self, rows: Vec<ToSave>) -> Result<Asked, StoreError> {
        let failing = {
            let mut fail = self.fail.lock().unwrap();
            let failing = (fail.1 > 0).then(|| fail.0.clone());
            fail.1 = (fail.1 - 1).max(0);
            failing
        };
        let mark = failing.as_ref().map_or(String::new(), |mode| format!(" !{mode}"));
        put(&self.lines, format!("saveAll {}{mark}", rows.len()));
        let n = rows.len();
        if let Some(mode) = failing {
            let mut saves = Vec::new();
            let mut durable = Vec::new();
            for r in rows {
                put(&self.lines, format!("  {}", r.row.username));
                let e = if mode == "lost" {
                    StoreError::SessionLost(format!("the session of {} is another world's", r.row.username))
                } else {
                    StoreError::Unreachable("unreachable: the store is out of reach".to_string())
                };
                saves.push(Completion::failed(e.clone()));
                durable.push(Completion::failed(e));
            }
            return Ok(Asked { saves, durable });
        }
        for r in rows {
            put(
                &self.lines,
                format!(
                    "  {}{}{} grouped={} joint={} inv={} bank={} rides={}",
                    r.row.username,
                    if r.release { " release" } else { "" },
                    if r.periodic { " periodic" } else { "" },
                    r.group != 0,
                    r.joint,
                    slots(&r.row.inventory),
                    slots(&r.row.bank),
                    rides(&r.handovers)
                ),
            );
        }
        Ok(Asked {
            saves: (0..n).map(|_| Completion::done(())).collect(),
            durable: (0..n).map(|_| Completion::done(())).collect(),
        })
    }

    fn load(&self, _username: &str) -> Completion<Option<RowRef>> {
        unreachable!()
    }

    fn create(&self, _n: NewCharacter) -> Completion<RowRef> {
        unreachable!()
    }

    fn registered_since(&self, _ip: &str, _since_sec: i64) -> Completion<i32> {
        unreachable!()
    }

    fn usernames(&self) -> Completion<Vec<String>> {
        unreachable!()
    }

    fn accounts(&self) -> Completion<Vec<Account>> {
        unreachable!()
    }

    fn save(&self, _row: RowRef) -> Completion<()> {
        unreachable!()
    }

    fn save_max_skill(&self, _id: i64, _skill: i32, _max: i32) -> Completion<()> {
        unreachable!()
    }

    fn close(&self) {}
}

/// What an operation reaches of the logins, and the save it asks for as a line.
struct Reached<'a> {
    logins: &'a Logins,
    lines: &'a Lines,
}

impl Rows for Reached<'_> {
    fn operation_row(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        inventory: &[Slot],
        bank: &[Slot],
    ) -> Result<ToSave, Fault> {
        self.logins.operation_row(world, p, inventory, bank)
    }

    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        put(self.lines, format!("save {}", world.player(p).username));
        Ok(())
    }
}

/// What the stop's last auction house pass reaches of the logins.
struct StopLines(Lines);

impl fastrsc_server::game_server::StopRows for StopLines {
    fn of<'a>(&'a self, logins: &'a Logins) -> Box<dyn Rows + 'a> {
        Box::new(Reached { logins, lines: &self.0 })
    }
}

struct Run {
    world: GameWorld,
    logins: Logins,
    pre: PreLogin,
    countdown: Countdown,
    auctions: Arc<Auctions>,
    players: [Option<PlayerId>; PLAYERS],
    written: [Option<String>; PLAYERS],
    cache: Option<String>,
    lines: Lines,
    save_fail: Arc<Mutex<(String, i32)>>,
}

fn build(a: &[&str], lines: &Lines) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for pair in &a[2..] {
        let (key, value) = pair.split_once('=').unwrap();
        overrides.insert(key.to_string(), value.to_string());
    }
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let config = loaded.config.clone();
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    world.log_to(Box::new(WorldLog(lines.clone())));
    let save_fail: Arc<Mutex<(String, i32)>> = Arc::default();
    let store = Arc::new(Store { lines: lines.clone(), fail: save_fail.clone() });
    let handoff = Handoff::Waiting { contain: |s: &mut GameServer, e, who, what| s.world.contain(e, who, what) };
    let keys = Arc::new(RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32)));
    let logins = Logins::new(&world, store, handoff, keys, false, 0, 0, 0);
    let pre = PreLogin::new(&world, Vec::new(), PacketFilter::new(config), None);
    let countdown = Countdown::new(Arc::new(Process::default()), Box::new(|_| {}));
    let auctions =
        Arc::new(Auctions { lines: lines.clone(), inner: MemoryAuctions::default(), script: Mutex::default() });
    Some(Run {
        world,
        logins,
        pre,
        countdown,
        auctions,
        players: [None; PLAYERS],
        written: std::array::from_fn(|_| None),
        cache: None,
        lines: lines.clone(),
        save_fail,
    })
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn items(items: impl Iterator<Item = (i32, i32, bool, bool)>) -> String {
    items
        .map(|(id, amount, noted, wielded)| {
            format!("{id}*{amount}{}{}.", if noted { "n" } else { "" }, if wielded { "w" } else { "" })
        })
        .collect()
}

fn queued(r: Result<(), Fault>) {
    r.expect("a world with a market");
}

impl Run {
    fn p(&self, k: &str) -> PlayerId {
        self.players[k.parse::<usize>().unwrap()].expect("a player")
    }

    fn line(&self, id: PlayerId) -> String {
        let p = self.world.player(id);
        let joint = match p.joint {
            None => "-".to_string(),
            Some(_) if p.mob.removed && !p.departing => "-".to_string(),
            Some(j) => {
                let mut names: Vec<String> =
                    self.world.joints.members(j).into_iter().map(|m| self.world.player(m).username.clone()).collect();
                names.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
                names.join("+")
            }
        };
        let auction = match (p.auction, &self.world.market) {
            (Some(_), Some(m)) => items(m.held(&self.world, id).iter().map(|s| (s.id, s.amount, s.noted, s.wielded))),
            _ => "-".to_string(),
        };
        format!(
            "inv={} bank={} hand={} joint={joint}{}{}{}{}{} auction={auction}",
            items(p.inventory.iter().map(|i| (i.id(), i.amount(), i.noted(), i.wielded()))),
            items(p.bank.iter().map(|i| (i.id(), i.amount(), i.noted(), i.wielded()))),
            rides(&p.handovers).replace(' ', ","),
            if p.saving { " saving" } else { "" },
            if p.save_again { " again" } else { "" },
            if p.durable_save { " durable" } else { "" },
            if p.mob.removed { " removed" } else { "" },
            if p.departing { " departing" } else { "" },
        )
    }

    fn dump(&mut self) {
        for k in 0..PLAYERS {
            let Some(p) = self.players[k] else { continue };
            let took = self.world.player_mut(p).out.take();
            if !took.is_empty() {
                let hex: String = took.iter().map(|b| format!("{b:02x}")).collect();
                put(&self.lines, format!("out {k} {hex}"));
            }
            let line = self.line(p);
            if self.written[k].as_ref() != Some(&line) {
                put(&self.lines, format!("p{k} {line}"));
                self.written[k] = Some(line);
            }
        }
        if let Some(m) = &self.world.market {
            let mut b = String::from("cache");
            for l in m.auction_items() {
                b.push_str(&format!(" {}:{}*{}@{}/{}", l.auction_id, l.catalog_id, l.amount_left, l.price, l.seller));
            }
            b.push_str(if m.idle() { " idle" } else { " busy" });
            b.push_str(" unsettled=");
            for p in m.unsettled() {
                b.push_str(&format!("{},", self.world.player(p).username));
            }
            if self.cache.as_ref() != Some(&b) {
                put(&self.lines, b.clone());
                self.cache = Some(b);
            }
        }
        put(
            &self.lines,
            format!(
                "pass {} draws {} time {}",
                self.world.save_pass,
                self.world.streams.draws(),
                self.world.game_time()
            ),
        );
    }

    fn threw(&self, r: Result<(), Fault>) {
        if let Err(e) = r {
            let simple = e.exception.rsplit(['.', '$']).next().unwrap_or(e.exception);
            put(&self.lines, format!("threw {simple}"));
        }
    }

    fn exec(&mut self, line: &str) {
        let a: Vec<&str> = line.split(' ').collect();
        put(&self.lines, format!("> {line}"));
        let first = a.get(1).and_then(|k| k.parse::<usize>().ok()).and_then(|k| self.players.get(k).copied().flatten());
        let p1 = || first.expect("a player");
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let name = a[2].replace('+', " ");
                let hash = username_to_hash(&name);
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = Player::new(name, hash, self.world.skills.count(), prayers);
                q.set_database_id(100 + k as i64);
                q.password = Some("pw".to_string());
                q.mob.x = 120 + k as i32;
                q.mob.y = 648;
                q.group_id = int(a[5]);
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(50);
                q.max_level.fill(50);
                q.xp.fill(101_333);
                let limits = LoginLimits {
                    max_item_id: int(a[4]),
                    max_npc_id: 10000,
                    max_scenery_id: 10000,
                    max_boundary_id: 10000,
                    max_animation_id: 10000,
                    max_skin_color: 100,
                    android_client: false,
                };
                let profile = ClientProfile::of(int(a[3]), limits, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k as i32 + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                let w = &mut self.world;
                let p = w.make_player(q);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                w.regions.moved_player(&mut w.players, p);
                // Logins.loaded and GameServer.join: the account fenced, the player in the world.
                self.logins.fence.loaded(&self.world, p).expect("not fenced yet");
                self.world.hold_player(p);
                // This test's own hold, to read the player once it has left.
                self.world.hold_player(p);
                self.logins.fence.admitted(&self.world, p).expect("fenced");
                self.players[k] = Some(p);
                return;
            }
            "inv" => {
                let p = self.p(a[1]);
                let noted = a.get(4) == Some(&"n");
                self.world.player_mut(p).inventory.push(Item::new(int(a[2]), int(a[3]), noted, false));
            }
            "fill" => {
                let p = self.p(a[1]);
                for _ in 0..int(a[4]) {
                    self.world.player_mut(p).inventory.push(Item::new(int(a[2]), int(a[3]), false, false));
                }
            }
            "banked" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).bank.push(Item::new(int(a[2]), int(a[3]), false, false));
            }
            "fillbank" => {
                let p = self.p(a[1]);
                let mut id = int(a[2]);
                while self.world.player(p).bank.len() < int(a[3]) as usize {
                    self.world.player_mut(p).bank.push(Item::new(id, 1, false, false));
                    id += 1;
                }
            }
            "invdel" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).inventory.remove(int(a[2]) as usize).expect("a slot");
            }
            "bankdel" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).bank.remove(int(a[2]) as usize).expect("a slot");
            }
            "group" => self.world.player_mut(self.p(a[1])).group_id = int(a[2]),
            "trading" => self.world.player_mut(self.p(a[1])).trade.active = a[2] == "1",
            "listed" => {
                let s = self.world.player(self.p(a[6]));
                self.auctions.inner.put_auction(Auction {
                    id: int(a[1]),
                    item_id: int(a[2]),
                    amount: int(a[3]),
                    amount_left: int(a[4]),
                    price: int(a[5]),
                    seller: s.database_id() as i32,
                    seller_name: s.username.clone(),
                    buyers: String::new(),
                    sold_out: false,
                    cancelled: false,
                    time: a[7].parse().unwrap(),
                    version: int(a[8]),
                });
            }
            "claim" => {
                let player = self.world.player(self.p(a[2])).database_id() as i32;
                self.auctions.inner.put_claim(Claim {
                    id: int(a[1]),
                    player_id: player,
                    item_id: int(a[3]),
                    amount: int(a[4]),
                    time: 1_749_000_000,
                    claim_time: 0,
                    claimed: false,
                    explanation: a[5].replace('+', " "),
                    version: 1,
                });
            }
            "market" => {
                let (mut live, mut staff, mut max, mut per_item) = (false, true, 0, 0);
                for arg in &a[1..] {
                    let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
                    match key {
                        "live" => live = true,
                        "nostaff" => staff = false,
                        "max" => max = int(value),
                        "peritem" => per_item = int(value),
                        other => panic!("{other}"),
                    }
                }
                self.auctions.script.lock().unwrap().holding = false;
                let mut m = Market::new(self.auctions.clone(), !live).expect("the store loads");
                m.strict = !live;
                m.staff_delete = staff;
                m.max_listings = max;
                m.max_listings_per_item = per_item;
                self.world.market = Some(Box::new(m));
            }
            "buy" => queued(market::add_buy_auction_item_task(&mut self.world, p1(), int(a[2]), int(a[3]))),
            "sell" => {
                queued(market::add_new_auction_item_task(&mut self.world, p1(), int(a[2]), int(a[3]), int(a[4])));
            }
            "cancel" => queued(market::add_cancel_auction_item_task(&mut self.world, p1(), int(a[2]))),
            "open" => queued(market::add_request_open_auction_house_task(&mut self.world, p1())),
            "notice" => {
                queued(market::add_collectable_items_notification_task(&mut self.world, p1()));
            }
            "collect" => queued(market::add_player_collect_items_task(&mut self.world, p1())),
            "moddelete" => queued(market::add_moderator_delete_item_task(&mut self.world, p1(), int(a[2]))),
            "staffdelete" => {
                queued(market::staff_delete(&mut self.world, a[1], int(a[2]), a[3], int(a[4]), int(a[5])));
            }
            "news" => {
                // Another world's purchase of a listing: its row as that world committed it, and its lines for the
                // seller.
                let was = self.auctions.read(int(a[1])).expect("a listing");
                let left = int(a[2]);
                let now = Auction {
                    amount_left: left,
                    price: int(a[3]),
                    sold_out: left == 0,
                    version: was.version + 1,
                    ..was
                };
                self.auctions.inner.put_auction(now.clone());
                if a.len() > 4 {
                    let seller = now.seller;
                    let rows =
                        AuctionNews::Rows { realm: "realm".to_string(), auctions: vec![now], claims: Vec::new() };
                    queued(market::received(&mut self.world, rows));
                    let sold = AuctionNews::Sold {
                        realm: "realm".to_string(),
                        seller,
                        lines: vec!["sold elsewhere".to_string()],
                    };
                    queued(market::received(&mut self.world, sold));
                }
            }
            "fail" => self.auctions.script.lock().unwrap().failing.push_back(a[1].to_string()),
            "deaf" => self.auctions.script.lock().unwrap().deaf = int(a[1]),
            "hold" => self.auctions.script.lock().unwrap().holding = true,
            "release" => {
                let held: Vec<Held> = {
                    let mut script = self.auctions.script.lock().unwrap();
                    script.holding = false;
                    script.held.drain(..).collect()
                };
                for answers in held {
                    answers();
                }
            }
            "digest" => {
                put(
                    &self.lines,
                    format!("digest market {:x}", digest::compute_of(&self.world, &[], &[])[digest::MARKET]),
                );
                let dump = digest::dump_of(&self.world, &[], &[]);
                put(&self.lines, format!("digest dump {}", &dump[dump.find("\"market\"").expect("the market")..]));
            }
            "ticks" => {
                for _ in 0..int(a[1]) {
                    self.world.advance_tick();
                }
            }
            "process" => {
                let mut rows = Reached { logins: &self.logins, lines: &self.lines };
                let r = market::answers(&mut self.world, &mut rows)
                    .and_then(|()| market::process(&mut self.world, &mut rows));
                self.threw(r);
            }
            "stop" => {
                let mut rows = Reached { logins: &self.logins, lines: &self.lines };
                let r = market::settle_for_stop(&mut self.world, &mut rows, i64::from(int(a[1])));
                self.threw(r);
            }
            "together" => self.world.together(self.p(a[1]), self.p(a[2])),
            "link" => self.world.link(self.p(a[1]), self.p(a[2])),
            "hand" => {
                let giver = self.world.player(self.p(a[1])).database_id();
                let pair = self.world.audit_number();
                self.world.handed_over(giver, self.p(a[2]), int(a[3]), false, i64::from(int(a[4])), "test", pair);
            }
            "save" => {
                // GameServer.autosave.
                let p = self.p(a[1]);
                let player = self.world.player_mut(p);
                player.durable_save = true;
                if player.saving {
                    player.save_again = true;
                } else {
                    player.saving = true;
                    self.logins.queue_save(&mut self.world, p, false);
                }
            }
            "logout" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).saving = true;
                self.logins.queue_save(&mut self.world, p, true);
            }
            "run" => {
                let mut cx = Cx { world: &mut self.world, pre: &mut self.pre, countdown: &self.countdown };
                if let Err(e) = self.logins.run_between_ticks(&mut cx) {
                    let simple = e.exception.rsplit(['.', '$']).next().unwrap_or(e.exception);
                    put(&self.lines, format!("threw {simple}"));
                }
            }
            "savefail" => *self.save_fail.lock().unwrap() = (a[1].to_string(), int(a[2])),
            "clans" => {
                let lines = self.lines.clone();
                let log: fastrsc_server::social::clan_book::Log =
                    Arc::new(move |line: &str| put(&lines, format!("log {line}")));
                clans::keep_in(&mut self.world, Box::new(ClanLines { lines: self.lines.clone() }), log)
                    .expect("the clans load");
            }
            "stopsave" => {
                let all: Vec<PlayerId> = a[1..].iter().map(|k| self.p(k)).collect();
                self.logins.save_at_stop(&mut self.world, &all);
            }
            "stopworld" => {
                let online: Vec<PlayerId> =
                    self.players.iter().flatten().copied().filter(|p| !self.world.player(*p).mob.removed).collect();
                let lines = self.lines.clone();
                let r = fastrsc_server::game_server::stop_world(
                    &mut self.world,
                    &mut self.logins,
                    &online,
                    a[1] == "save",
                    false,
                    false,
                    &StopLines(lines.clone()),
                    &mut |world, p| {
                        let took = world.player_mut(p).out.take();
                        let hex: String = took.iter().map(|b| format!("{b:02x}")).collect();
                        put(&lines, format!("sent {} {hex}", world.player(p).username));
                    },
                );
                self.threw(r);
            }
            "savenow" => {
                let all: Vec<PlayerId> = a[1..].iter().map(|k| self.p(k)).collect();
                let lines = self.lines.clone();
                self.logins.save_now_each(&mut self.world, &all, &mut |_, _, e| {
                    put(&lines, format!("not saved {}", e.message.unwrap_or_default()));
                });
            }
            other => panic!("the script has a step this test does not run: {other}"),
        }
        self.dump();
    }
}

fn run(name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let script = std::fs::read_to_string(dir.join(format!("{name}.script"))).expect("the script");
    let expected = std::fs::read_to_string(dir.join(format!("{name}.txt"))).expect("the vectors");
    let lines: Lines = Arc::default();
    let mut run: Option<Run> = None;
    for line in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if line.starts_with("world ") {
            let a: Vec<&str> = line.split(' ').collect();
            put(&lines, format!("> {line}"));
            let Some(built) = build(&a, &lines) else { return };
            run = Some(built);
        } else {
            run.as_mut().expect("a world first").exec(line);
        }
    }
    let actual = lines.lock().unwrap().clone();
    support::same(name, &expected, &actual);
}

macro_rules! vectors {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            run($name);
        })*
    };
}

vectors! {
    smoke => "market-smoke",
    trades => "market-trades-cabbage",
    full => "market-full-cabbage",
    bounds => "market-bounds-cabbage",
    expiry => "market-expiry-cabbage",
    outages => "market-outages-cabbage",
    returns => "market-returns-cabbage",
    live => "market-live-cabbage",
    stop => "market-stop-cabbage",
}
