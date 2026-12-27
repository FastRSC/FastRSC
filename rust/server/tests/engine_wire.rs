//! The hosted engine's WORLD sections (`fastrsc_server::feed::EngineWire`) against the Java server's.
//!
//! The session of samples made by hand that `EngineWireTest` writes is held to its vectors
//! (server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt, the `world-*` lines). Then the scripts of
//! tests/vectors/engine, run by tests/vectors/EngineWireVectors.java on the Java classes, are run here on the Rust
//! world, its recorder made for the engine (`FeedRecorder::for_engine`), and each tick's delta and snapshot is held to
//! the Java server's, line by line. A missing file fails its test.
//! A deliberate deviation (design §2, D-hosted-engine).

#![forbid(unsafe_code)]

mod support;

use fastrsc_server::feed::feed_tick::{self as ft, ChatKind, ChatRow, FeedTick, ItemRow, NpcRow, PlaceRow, PlayerRow};
use fastrsc_server::feed::{EngineWire, FeedRecorder};
use fastrsc_server::model::mob::{ChatLine, NO_DAMAGE, Projectile};
use fastrsc_server::model::npc::HITS;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::player::party::{Member, Party};
use fastrsc_server::model::{GameWorld, ItemId, MobRef, NpcId, ObjectId, Player, PlayerId};
use fastrsc_server::net::engine_frames::Out;
use fastrsc_server::persist::game_log_row::Table;
use fastrsc_server::rng::Streams;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::collections::BTreeMap;
use std::path::PathBuf;

const ALICE: i64 = 0x0123_4567_89AB_CDEF;
const BOB: i64 = 202;
const CAROL: i64 = 303;

fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

fn link_vector(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let prefix = format!("{name}\t");
    text.lines().find_map(|l| l.strip_prefix(&prefix)).unwrap_or_else(|| panic!("no vector {name}")).to_string()
}

fn check(name: &str, hex: String) {
    assert_eq!(hex, link_vector(name), "{name}: the vector differs from what is written now");
}

#[allow(clippy::too_many_arguments)]
fn player(
    t: &mut FeedTick,
    index: i32,
    name: &str,
    hash: i64,
    x: i32,
    y: i32,
    sprite: i32,
    bits: i32,
    mv: i64,
) -> usize {
    t.players.push(PlayerRow {
        index,
        x,
        y,
        sprite,
        hits: 10,
        max_hits: 12,
        combat: 3,
        bits,
        group: 10,
        damage: NO_DAMAGE,
        name: Some(name.to_string()),
        hash,
        last_move: mv,
        line_to: -1,
        ..PlayerRow::default()
    });
    t.players.len() - 1
}

/// Player `k`'s line of the tick: its line bits, its recipient's index, its text.
fn says(t: &mut FeedTick, k: usize, bits: i32, to: i32, text: &str) {
    let r = &mut t.players[k];
    r.line = ft::LINE | bits;
    r.line_to = to;
    r.line_text = Some(text.to_string());
}

#[allow(clippy::too_many_arguments)]
fn npc(t: &mut FeedTick, index: i32, id: i32, x: i32, y: i32, sprite: i32, bits: i32, mv: i64) -> usize {
    t.npcs.push(NpcRow {
        index,
        id,
        x,
        y,
        sprite,
        hits: 5,
        max_hits: 5,
        bits,
        damage: NO_DAMAGE,
        last_move: mv,
        line_to: -1,
        ..NpcRow::default()
    });
    t.npcs.len() - 1
}

#[allow(clippy::too_many_arguments)]
fn item(
    t: &mut FeedTick,
    key: i32,
    id: i32,
    x: i32,
    y: i32,
    amount: i32,
    owner: i64,
    killer: i64,
    killed_by: i64,
    spawned: i64,
    public_from: i64,
    owner_only: bool,
) {
    t.items.push(ItemRow {
        key,
        id,
        x,
        y,
        amount,
        owner_only,
        owner,
        killer,
        killed_by,
        spawned,
        public_from,
        ..ItemRow::default()
    });
}

fn place(t: &mut FeedTick, kind: i32, x: i32, y: i32, side: i32, now: i32, booted: i32) {
    t.sceneries.push(PlaceRow { kind, x, y, side, now, booted, name: None });
}

fn chat(t: &mut FeedTick, kind: ChatKind, from: &str, from_index: i32, to: Option<&str>, text: &str) {
    t.chats.push(ChatRow {
        kind,
        from: from.to_string(),
        from_index,
        to: to.map(str::to_string),
        text: text.to_string(),
        heard: Vec::new(),
    });
}

fn sample(tick: i64, full: bool) -> FeedTick {
    let mut t = FeedTick::new();
    t.reset(tick, full);
    t.game_time = 1_000_000 + tick * 640;
    t
}

#[test]
fn a_session_is_a_snapshot_then_deltas_of_what_changed_then_a_snapshot_of_where_they_left_it() {
    let mut w = EngineWire::new();
    assert!(!(w.has_delta() || w.has_snapshot()), "none before the first sample");

    // Tick 10: the first sample, full, is a snapshot alone: no delta has a sample before it.
    let mut t = sample(10, true);
    let a = player(&mut t, 3, "alice", ALICE, 120, 648, 2, ft::NEW, 5);
    t.players[a].iron_man = 1;
    t.players[a].party = 1;
    t.players[a].look_bytes = 40;
    says(&mut t, a, 0, -1, "hi");
    player(&mut t, 7, "bob", BOB, 122, 650, 4, ft::NEW | ft::IN_COMBAT, 6);
    let n = npc(&mut t, 0, 11, 130, 640, 1, ft::NEW, 3);
    t.npcs[n].line = ft::LINE | ft::LINE_TO_PLAYER;
    t.npcs[n].line_to = 3;
    t.npcs[n].overhead = Some("Hello there".to_string());
    npc(&mut t, 5, 3, 131, 641, 0, ft::NEW | ft::RESPAWNING, 4);
    item(&mut t, 1, 10, 121, 648, 25, ALICE, -1, -1, 999_000, 1_063_001, false);
    item(&mut t, 2, 20, 123, 649, 1, 0, -1, -1, 900_000, i64::MIN, true);
    place(&mut t, 0, 125, 650, 0, ft::SC_NONE, 1 << 3 | 2);
    chat(&mut t, ChatKind::Public, "alice", 3, None, "hi");
    w.sample(&t);
    assert!(!w.has_delta());
    check("world-snapshot", hex(w.snapshot()));

    // Tick 11.
    let mut t = sample(11, false);
    let a = player(&mut t, 3, "alice", ALICE, 121, 648, 2, ft::MOVED, 9);
    t.players[a].iron_man = 1;
    t.players[a].party = 1;
    t.players[a].look_bytes = 40;
    let b = player(&mut t, 7, "bob", BOB, 122, 650, 4, ft::IN_COMBAT | ft::SHARES_LOOT, 6);
    t.players[b].party = 1;
    t.players[b].damage = 3;
    t.players[b].opponent = 1 << 1 | 1;
    let n = npc(&mut t, 0, 11, 130, 640, 8, ft::IN_COMBAT, 3);
    t.npcs[n].damage = 2;
    t.npcs[n].opponent = 8 << 1;
    t.projectiles.push([2, 7, 0, 5]);
    t.items_gone.push(2);
    item(&mut t, 3, 30, 124, 650, 1, BOB, ALICE, BOB, 1_007_040, i64::MAX, true);
    w.sample(&t);
    assert!(w.has_delta() && !w.has_snapshot());
    check("world-delta-11", hex(w.delta()));

    // Tick 12.
    let mut t = sample(12, false);
    let a = player(&mut t, 3, "alice", ALICE, 121, 648, 2, ft::HIDDEN, 9);
    t.players[a].iron_man = 1;
    t.players[a].party = 1;
    t.players[a].look_bytes = 40;
    t.players_gone.push(7);
    let c = player(&mut t, 9, "carol", CAROL, 140, 660, 0, ft::NEW | ft::TELEPORTING | ft::LOGGED_OUT, 12);
    says(&mut t, c, ft::LINE_MUTED | ft::LINE_PLUGIN | ft::LINE_TO_NPC, 0, "Can I come?");
    npc(&mut t, 0, 11, 130, 640, 9, ft::IN_COMBAT | ft::TELEPORTING, 3);
    t.npcs_gone.push(5);
    place(&mut t, 0, 125, 650, 0, 1 << 3 | 2, 1 << 3 | 2);
    place(&mut t, 1, 126, 651, 1, 7 << 3 | 1, 2 << 3 | 1);
    chat(&mut t, ChatKind::Private, "carol", 9, Some("alice"), "psst");
    w.sample(&t);
    check("world-delta-12", hex(w.delta()));

    // Tick 13: a full sample, a snapshot and a delta whose gone are what the sample lacks.
    let mut t = sample(13, true);
    let a = player(&mut t, 3, "alice", ALICE, 122, 648, 2, ft::HIDDEN, 10);
    t.players[a].iron_man = 1;
    t.players[a].party = 1;
    t.players[a].look_bytes = 40;
    player(&mut t, 9, "carol", CAROL, 140, 660, 0, ft::TELEPORTING | ft::LOGGED_OUT, 12);
    npc(&mut t, 0, 11, 130, 640, 9, ft::IN_COMBAT | ft::TELEPORTING, 3);
    item(&mut t, 3, 30, 124, 650, 1, BOB, ALICE, BOB, 1_007_040, i64::MAX, true);
    w.sample(&t);
    assert!(w.has_delta() && w.has_snapshot());
    check("world-delta-13", hex(w.delta()));
    check("world-snapshot-13", hex(w.snapshot()));
}

#[test]
fn a_failed_sample_sends_nothing_and_none_follows_until_a_full_one() {
    let mut w = EngineWire::new();
    let mut t = sample(1, true);
    player(&mut t, 3, "alice", ALICE, 120, 648, 2, ft::NEW, 5);
    w.sample(&t);
    w.sent();
    w.failed();
    assert!(!(w.has_delta() || w.has_snapshot()));
    let mut t = sample(2, false);
    player(&mut t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
    w.sample(&t);
    assert!(!(w.has_delta() || w.has_snapshot()), "a delta has nothing to build on");
    let mut t = sample(3, true);
    player(&mut t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
    w.sample(&t);
    assert!(w.has_snapshot() && !w.has_delta());
}

const PLAYERS: usize = 320;
const SLOTS: usize = 64;

fn int(s: &str) -> i32 {
    s.parse().unwrap_or_else(|e| panic!("{s} is no int: {e}"))
}

fn flag(s: &str) -> bool {
    s == "1"
}

fn read(dir: &str, name: &str) -> String {
    use std::io::Read;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors").join(dir).join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text
}

/// A script's world and what its steps name, EngineWireVectors.java's.
struct Run {
    world: GameWorld,
    players: Vec<Option<PlayerId>>,
    items: Vec<Option<ItemId>>,
    objects: Vec<Option<ObjectId>>,
    tick: i32,
    out: Vec<String>,
}

fn build(a: &[&str]) -> Option<GameWorld> {
    let data_root = support::common::data_root()?;
    let overrides: BTreeMap<String, String> = a[3..]
        .iter()
        .map(|o| {
            let (key, value) = o.split_once('=').expect("an override is key=value");
            (key.to_string(), value.to_string())
        })
        .collect();
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    let feed = FeedRecorder::for_engine(&mut world, EngineWire::new());
    world.feed = Some(Box::new(feed));
    Some(world)
}

impl Run {
    fn p(&self, s: &str) -> Option<PlayerId> {
        self.players[int(s) as usize]
    }

    fn npc(&self, s: &str) -> Option<NpcId> {
        let i = int(s);
        if i >= 0 && (i as usize) < self.world.npc_count { self.world.npcs[i as usize] } else { None }
    }

    /// `p<k>`, `n<index>` or `-`.
    fn mob(&self, s: &str) -> Option<MobRef> {
        match s.as_bytes()[0] {
            b'-' => None,
            b'p' => self.p(&s[1..]).map(MobRef::Player),
            _ => self.npc(&s[1..]).map(MobRef::Npc),
        }
    }

    fn player(&mut self, s: &str) -> Option<&mut Player> {
        self.p(s).map(|p| self.world.player_mut(p))
    }

    fn feed(&mut self) -> &mut FeedRecorder {
        self.world.feed.as_mut().expect("the world's recorder")
    }

    /// A new player at index `k` of the hash, in the world's list, which the player count leaves out, as the Java
    /// world's `playerCount` does.
    fn enter(&mut self, k: usize, hash: i64, x: i32, y: i32) {
        if let Some(old) = self.players[k].take() {
            self.world.roster.take(&mut self.world.players, old);
            self.world.release_player(old);
        }
        let mut q = Player::new(format!("p{k}"), hash, 18, 14);
        q.mob.x = x;
        q.mob.y = y;
        q.logged_in = true;
        let p = self.world.make_player(q);
        self.world.hold_player(p);
        self.world.roster.put(&mut self.world.players, p, k).expect("a free index");
        self.world.regions.moved_player(&mut self.world.players, p);
        self.players[k] = Some(p);
    }

    fn log(&mut self, table: Table, s: &str, values: &[&str]) {
        if let Some(p) = self.p(s) {
            let name = self.world.player(p).username.clone();
            let mut all = vec![name.as_str()];
            all.extend_from_slice(values);
            self.world.game_log(table, Some(p), None, &all);
        }
    }

    fn exec(&mut self, a: &[&str]) {
        match a[0] {
            "check" | "seed" => {}
            "player" => self.enter(int(a[1]) as usize, 500 + i64::from(int(a[1])), int(a[3]), int(a[4])),
            "login" => {
                let hash = fastrsc_server::protocol::names::username_to_hash(&format!("p{}", a[1]));
                self.enter(int(a[1]) as usize, hash, int(a[2]), int(a[3]));
            }
            "move" | "tele" => {
                if let Some(p) = self.p(a[1]) {
                    let q = self.world.player_mut(p);
                    q.mob.x = int(a[2]);
                    q.mob.y = int(a[3]);
                    if a[0] == "move" {
                        q.mob.has_moved = true;
                    } else {
                        q.mob.teleporting = true;
                    }
                    self.world.regions.moved_player(&mut self.world.players, p);
                }
            }
            "sprite" => {
                if let Some(q) = self.player(a[1]) {
                    q.mob.sprite = int(a[2]);
                    q.mob.sprite_changed = true;
                }
            }
            "logout" => {
                if let Some(q) = self.player(a[1]) {
                    q.logged_in = false;
                }
            }
            "unreg" => {
                if let Some(q) = self.player(a[1]) {
                    q.unregistering = flag(a[2]);
                }
            }
            "gone" => {
                if let Some(p) = self.players[int(a[1]) as usize].take() {
                    self.world.regions.remove_player(&mut self.world.players, p);
                    self.world.roster.take(&mut self.world.players, p);
                    self.world.release_player(p);
                }
            }
            "look" => {
                if let Some(q) = self.player(a[1]) {
                    q.appearance_id = int(a[2]);
                    for (i, w) in a[3].split(',').enumerate() {
                        q.worn_items[i] = int(w);
                    }
                    q.hair_colour = int(a[4]);
                    q.top_colour = int(a[5]);
                    q.trouser_colour = int(a[6]);
                    q.skin_colour = int(a[7]);
                    q.appearance_changed = true;
                }
            }
            "stats" => {
                if let Some(q) = self.player(a[1]) {
                    for i in 0..q.level.len() {
                        q.level[i] = (int(a[2]) + i as i32 * 7) % 99 + 1;
                        q.max_level[i] = q.level[i];
                    }
                }
            }
            "chat" => {
                let recipient = self.mob(a[3]);
                if let Some(q) = self.player(a[1]) {
                    q.mob.chat =
                        Some(ChatLine { message: a[2].to_string(), recipient, muted: flag(a[4]), typed: !flag(a[5]) });
                    q.mob.plugin_chat = flag(a[5]);
                }
            }
            "bubble" => {
                if let Some(q) = self.player(a[1]) {
                    q.action_bubble = int(a[2]);
                }
            }
            "damage" => {
                if let Some(q) = self.player(a[1]) {
                    q.mob.damage_update = int(a[2]);
                }
            }
            "hp" => {
                if let Some(q) = self.player(a[1]) {
                    q.hp_update = q.index;
                }
            }
            "shot" => {
                if let (Some(victim), Some(q)) = (self.mob(a[2]), self.player(a[1])) {
                    q.mob.projectile = Some(Projectile { victim, r#type: int(a[3]) });
                }
            }
            "fight" => {
                if let (Some(other), Some(p)) = (self.mob(a[2]), self.p(a[1])) {
                    self.world.set_opponent(MobRef::Player(p), Some(other));
                    let q = self.world.player_mut(p);
                    q.mob.sprite = int(a[3]);
                    q.mob.sprite_changed = true;
                }
            }
            "unfight" => {
                if let Some(p) = self.p(a[1]) {
                    self.world.set_opponent(MobRef::Player(p), None);
                    let q = self.world.player_mut(p);
                    q.mob.sprite = int(a[2]);
                    q.mob.sprite_changed = true;
                }
            }
            "group" => {
                if let Some(q) = self.player(a[1]) {
                    q.group_id = int(a[2]);
                }
            }
            "cache" => {
                if let Some(q) = self.player(a[1]) {
                    let value = if a[3] == "b" { CacheValue::Bool(flag(a[4])) } else { CacheValue::Int(int(a[4])) };
                    q.cache.put(a[2], value);
                }
            }
            "privacy" => {
                if let Some(q) = self.player(a[1]) {
                    q.privacy[0] = int(a[2]);
                }
            }
            "friend" => {
                if let Some(q) = self.player(a[1]) {
                    q.friends.insert(500 + i64::from(int(a[2])), format!("p{}", a[2]));
                }
            }
            "ignore" => {
                if let Some(q) = self.player(a[1]) {
                    let hash = 500 + i64::from(int(a[2]));
                    if !q.ignores.contains(hash) {
                        q.ignores.push(hash);
                    }
                }
            }
            "ironman" => {
                if let Some(q) = self.player(a[1]) {
                    q.iron_man = int(a[2]);
                }
            }
            "changing" => {
                if let Some(q) = self.player(a[1]) {
                    q.changing_appearance = flag(a[2]);
                }
            }
            "icon" => {
                if let Some(q) = self.player(a[1]) {
                    q.preferred_icon = int(a[2]);
                }
            }
            "npcmove" | "npctele" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.x = int(a[2]);
                    s.mob.y = int(a[3]);
                    if a[0] == "npcmove" {
                        s.mob.has_moved = true;
                    } else {
                        s.mob.teleporting = true;
                    }
                    self.world.regions.moved(&mut self.world.npc_arena, n);
                }
            }
            "npcsprite" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.sprite = int(a[2]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcchat" => {
                if let Some(n) = self.npc(a[1]) {
                    let recipient = self.mob(a[3]);
                    self.world.npc_mut(n).mob.chat = Some(ChatLine::said(a[2].to_string(), recipient));
                }
            }
            "npcdamage" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.damage_update = int(a[2]);
                    s.level[HITS] = (s.level[HITS] - int(a[2]).max(0)).max(0);
                }
            }
            "npcshot" => {
                if let (Some(n), Some(victim)) = (self.npc(a[1]), self.mob(a[2])) {
                    self.world.npc_mut(n).mob.projectile = Some(Projectile { victim, r#type: int(a[3]) });
                }
            }
            "npcfight" => {
                if let (Some(n), Some(other)) = (self.npc(a[1]), self.mob(a[2])) {
                    self.world.set_opponent(MobRef::Npc(n), Some(other));
                    let s = self.world.npc_mut(n);
                    s.mob.sprite = int(a[3]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcunfight" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.set_opponent(MobRef::Npc(n), None);
                    let s = self.world.npc_mut(n);
                    s.mob.sprite = int(a[2]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcrespawn" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.npc_mut(n).respawning = flag(a[2]);
                }
            }
            "npcgone" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.unregister_npc(n).expect("an NPC unregisters");
                }
            }
            "npcnew" => {
                let (x, y) = (int(a[2]), int(a[3]));
                let loc = NpcLoc {
                    id: int(a[1]),
                    start_x: x,
                    start_y: y,
                    min_x: x - 2,
                    max_x: x + 2,
                    min_y: y - 2,
                    max_y: y + 2,
                };
                self.world.register_npc(loc).expect("an NPC registers");
            }
            "npckill" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.remove_npc(n).expect("an NPC is removed");
                }
            }
            "npcback" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.respawn_now(n).expect("an NPC respawns");
                }
            }
            "item" => {
                let slot = int(a[1]) as usize;
                let owner = if a[5] == "-" { None } else { self.p(a[5]) };
                let g = self.world.place_item(int(a[2]), int(a[3]), flag(a[4]), owner, int(a[6]), int(a[7]));
                self.world.ground.hold(g);
                if let Some(old) = self.items[slot].replace(g) {
                    self.world.ground.release(old);
                }
            }
            "take" => {
                if let Some(g) = self.items[int(a[1]) as usize].take() {
                    self.world.unregister_item(g);
                    self.world.ground.release(g);
                }
            }
            "killer" => {
                if let Some(g) = self.items[int(a[1]) as usize] {
                    let hash = |s: &str| {
                        if s == "-" { None } else { self.p(s) }.map_or(-1, |p| self.world.player(p).username_hash)
                    };
                    let (killer, killed_by) = (hash(a[2]), hash(a[3]));
                    let item = self.world.ground.get_mut(g);
                    item.killer_hash = killer;
                    item.killed_by_mob = killed_by;
                }
            }
            "restack" => {
                if let Some(g) = self.items[int(a[1]) as usize]
                    && !self.world.ground.get(g).removed
                {
                    self.world.ground.get_mut(g).amount = int(a[2]);
                    self.world.ground.touched(g);
                }
            }
            "scenery" => {
                let loc =
                    SceneryLoc { id: int(a[2]), x: int(a[3]), y: int(a[4]), direction: int(a[5]), r#type: int(a[6]) };
                self.objects[int(a[1]) as usize] = Some(self.world.register_scenery(loc).expect("a scenery registers"));
            }
            "rock" => {
                let loc = SceneryLoc { id: 98, x: int(a[2]), y: int(a[3]), direction: 0, r#type: 0 };
                let o = self.world.register_scenery(loc).expect("a scenery registers");
                self.world.scenery_changes.get_mut(o).perm_id = int(a[4]);
                self.objects[int(a[1]) as usize] = Some(o);
            }
            "unscenery" => {
                if let Some(o) = self.objects[int(a[1]) as usize].take()
                    && !self.world.scenery_changes.get(o).removed()
                {
                    self.world.unregister_scenery(o).expect("a scenery unregisters");
                }
            }
            "say" => self.log(Table::ChatLogs, a[1], &[a[2]]),
            "pm" => self.log(Table::PrivateMessageLogs, a[1], &[a[3], a[2]]),
            "global" => self.log(Table::PrivateMessageLogs, a[1], &[a[2], "Global$"]),
            "clan" => {
                if let Some(p) = self.p(a[1]) {
                    let mut feed = self.world.feed.take().expect("the world's recorder");
                    feed.clan_chat(&self.world, p, a[2], a[3]);
                    self.world.feed = Some(feed);
                }
            }
            "party" => {
                let party = Party::new();
                for k in a[2].split(',') {
                    if let Some(p) = self.p(k) {
                        let m = Member::new(self.world.player(p).username.clone());
                        party.borrow_mut().members.push(m);
                        self.world.player_mut(p).party = Some(party.clone());
                    }
                }
                let mut party = party.borrow_mut();
                if let Some(leader) = party.members.first().cloned() {
                    leader.borrow_mut().share_loot = int(a[1]);
                    party.leader = Some(leader);
                }
            }
            "unparty" => {
                if let Some(q) = self.player(a[1]) {
                    q.party = None;
                }
            }
            "wield" => {
                if let Some(p) = self.p(a[1]) {
                    let it = fastrsc_server::model::player::Item::new(int(a[2]), int(a[3]), false, true);
                    if self.world.config.custom.want_equipment_tab {
                        let at = self.world.image.definitions.item(int(a[2])).expect("a defined item").worn_item_index;
                        let q = self.world.player_mut(p);
                        if at >= 0 && (at as usize) < q.equipment.len() {
                            q.equipment[at as usize] = Some(it);
                        }
                    } else {
                        self.world.player_mut(p).inventory.push(it);
                    }
                }
            }
            "full" => self.feed().want_full(),
            "feedchat" => self.feed().engine_wire_mut().expect("the engine's wire").chat(flag(a[1])),
            "tick" => self.tick(),
            "skip" => self.world.skip_ticks(i64::from(int(a[1]))),
            other => panic!("no step {other}"),
        }
    }

    /// The cleanup phase: the sample and its sections, then the update flags reset; then the tick's end, where every
    /// object nothing holds is taken back.
    fn tick(&mut self) {
        let mut feed = self.world.feed.take().expect("the world's recorder");
        if self.tick % 50 == 49 {
            feed.want_full();
        }
        let now = self.world.tick();
        if feed.begin(&mut self.world, now) {
            for p in self.players.iter().flatten() {
                feed.player(&self.world, *p);
            }
            for i in 0..self.world.npc_count {
                feed.npc(&self.world, i, self.world.npcs[i]);
            }
            feed.end(&mut self.world);
        }
        let wire = feed.engine_wire_mut().expect("the engine's wire");
        let mut any = false;
        if wire.has_delta() {
            let mut o = Out::new();
            wire.append_delta(&mut o);
            self.out.push(format!("{} d {}", self.tick, hex(o.as_slice())));
            any = true;
        }
        if wire.has_snapshot() {
            let mut o = Out::new();
            wire.append_snapshot(&mut o);
            self.out.push(format!("{} s {}", self.tick, hex(o.as_slice())));
            any = true;
        }
        if !any {
            self.out.push(format!("{} -", self.tick));
        }
        wire.sent();
        self.world.feed = Some(feed);
        for p in self.players.iter().flatten() {
            let q = self.world.player_mut(*p);
            q.mob.has_moved = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
            q.mob.teleporting = false;
            q.mob.chat = None;
            q.mob.plugin_chat = false;
            q.mob.projectile = None;
            q.mob.damage_update = NO_DAMAGE;
            q.action_bubble = -1;
            q.hp_update = -1;
        }
        for i in 0..self.world.npc_count {
            if let Some(n) = self.world.npcs[i] {
                let m = &mut self.world.npc_mut(n).mob;
                m.has_moved = false;
                m.sprite_changed = false;
                m.teleporting = false;
                m.damage_update = NO_DAMAGE;
                m.chat = None;
                m.plugin_chat = false;
                m.projectile = None;
            }
        }
        self.world.advance_tick();
        self.world.sweep();
        self.tick += 1;
    }
}

/// Where two sections first differ, for the failure's message.
fn difference(java: &str, rust: &str) -> String {
    let at = java.bytes().zip(rust.bytes()).position(|(a, b)| a != b).unwrap_or(java.len().min(rust.len()));
    let from = at.saturating_sub(40);
    format!(
        "they differ at byte {} of {} (Java) and {} (Rust)\n  Java: ..{}\n  Rust: ..{}",
        at / 2,
        java.len() / 2,
        rust.len() / 2,
        &java[from..java.len().min(at + 80)],
        &rust[from..rust.len().min(at + 80)]
    )
}

/// The script of `dir` replayed and each tick's sections held to the Java server's, line by line as they are
/// written; the deltas and snapshots held.
fn replay(dir: &str, name: &str, least_snapshots: usize) {
    let script = read(dir, &format!("{name}.script.gz"));
    let expected = read("engine", &format!("{name}.out.gz"));
    let expected: Vec<&str> = expected.lines().collect();
    let mut run: Option<Run> = None;
    let mut held = 0;
    let (mut deltas, mut snapshots) = (0, 0);
    let mut last_steps: Vec<&str> = Vec::new();
    for line in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let Some(world) = build(&a) else { return };
            run = Some(Run {
                world,
                players: vec![None; PLAYERS],
                items: vec![None; SLOTS],
                objects: vec![None; SLOTS],
                tick: 0,
                out: Vec::new(),
            });
            continue;
        }
        let run = run.as_mut().expect("a script begins with its world");
        last_steps.push(line);
        run.exec(&a);
        for actual in run.out.drain(..) {
            let java = expected.get(held).copied().unwrap_or("<nothing>");
            if java != actual {
                let (ja, ra) = (java.rsplit(' ').next().unwrap_or(""), actual.rsplit(' ').next().unwrap_or(""));
                panic!(
                    "{name}: line {} differs\n  Java: {}\n  Rust: {}\n{}\nthe steps since the tick before, this one's last:\n{}",
                    held + 1,
                    &java[..java.len().min(60)],
                    &actual[..actual.len().min(60)],
                    difference(ja, ra),
                    last_steps.join("\n")
                );
            }
            match actual.split(' ').nth(1) {
                Some("d") => deltas += 1,
                Some("s") => snapshots += 1,
                _ => {}
            }
            held += 1;
        }
        if a[0] == "tick" {
            last_steps.clear();
        }
    }
    assert_eq!(held, expected.len(), "{name}: the Java server wrote more: {:?}", expected.get(held));
    println!("{name}: {deltas} deltas and {snapshots} snapshots held to the Java server's bytes");
    assert!(snapshots >= least_snapshots, "{name}: {snapshots} snapshots, fewer than the {least_snapshots} meant");
}

#[test]
fn a_mixed_worlds_sections_are_the_java_servers() {
    replay("engine", "engine-mixed", 10);
}

#[test]
fn the_sections_of_a_world_with_the_equipment_tab_are_the_java_servers() {
    replay("engine", "engine-tab", 10);
}

#[test]
fn the_sections_of_the_views_mixed_script_are_the_java_servers() {
    replay("view", "view-mixed", 5);
}

#[test]
fn the_sections_of_the_views_cabbage_script_are_the_java_servers() {
    replay("view", "view-cabbage", 5);
}

#[test]
fn the_sections_of_the_views_far_script_are_the_java_servers() {
    replay("view", "view-far", 4);
}

#[test]
fn the_sections_of_the_views_nocache_script_are_the_java_servers() {
    replay("view", "view-nocache", 2);
}

#[test]
fn the_sections_of_a_crowd_are_the_java_servers() {
    replay("view", "view-crowd", 1);
}
