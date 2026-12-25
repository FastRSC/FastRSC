//! Digest v2 (record/replay §10.6): one 64-bit hash per category of game state. A category is the wrapping sum over
//! its entities of `XXH64(seed = category, canonical bytes)`, so the order the world keeps entities in never shows;
//! one with no entities hashes to 0. Scenery, the PID order and the counts are single values. Reads only: no draw,
//! no clock.

use super::{Canon, DumpJson, Fields, player_fields};
use crate::market::listing::Listing;
use crate::model::npc::HITS;
use crate::model::{GameWorld, GroundItems, ItemId, Npc, PlayerId};
use crate::rng::Row;
use fastrsc_world::map::world_area;

pub const VERSION: i32 = 2;
pub const CATEGORIES: usize = 16;
pub const PLAYERS_POS: usize = 0;
pub const PLAYERS_STATS: usize = 1;
pub const PLAYERS_VITALS: usize = 2;
pub const PLAYERS_INV: usize = 3;
pub const PLAYERS_WORN: usize = 4;
pub const PLAYERS_BANK: usize = 5;
pub const PLAYERS_PROGRESS: usize = 6;
pub const PLAYERS_CACHE: usize = 7;
pub const PLAYERS_INTERACTION: usize = 8;
pub const NPCS: usize = 9;
pub const GROUND: usize = 10;
pub const SCENERY: usize = 11;
pub const PID: usize = 12;
pub const RNG: usize = 13;
pub const COUNTS: usize = 14;
pub const MARKET: usize = 15;
pub const NAMES: [&str; CATEGORIES] = [
    "players.pos",
    "players.stats",
    "players.vitals",
    "players.inv",
    "players.worn",
    "players.bank",
    "players.progress",
    "players.cache",
    "players.interaction",
    "npcs",
    "ground",
    "scenery",
    "pid",
    "rng",
    "counts",
    "market",
];

/// A drop turns public once older than this, in game ms at the authentic tick (GroundItem.java:165).
const DROP_PRIVATE_MS: i64 = 64000;

/// A saved character's digest (record/replay §10.6, SAVED): one value per category, not a sum. Position and vitals
/// hash only the stored fields, (username, x, y) and (username, fatigue, combat style); stats, inventory, equipment
/// (tab worlds only), bank, progress and cache are the entity hashes as online.
pub fn saved(world: &GameWorld, id: PlayerId) -> [u64; CATEGORIES] {
    let mut h = [0u64; CATEGORIES];
    let mut canon = Canon::new();
    let p = world.player(id);
    canon.reset();
    canon.write_string(&p.username);
    canon.write_varint(i64::from(p.mob.x));
    canon.write_varint(i64::from(p.mob.y));
    h[PLAYERS_POS] = canon.hash(PLAYERS_POS as u64);
    canon.reset();
    canon.write_string(&p.username);
    canon.write_varint(i64::from(p.fatigue));
    canon.write_varint(i64::from(p.combat_style));
    h[PLAYERS_VITALS] = canon.hash(PLAYERS_VITALS as u64);
    for c in [PLAYERS_STATS, PLAYERS_INV, PLAYERS_WORN, PLAYERS_BANK, PLAYERS_PROGRESS, PLAYERS_CACHE] {
        if c != PLAYERS_WORN || world.config.custom.want_equipment_tab {
            player_fields::write(c, p, world, canon.reset());
            h[c] = canon.hash(c as u64);
        }
    }
    h
}

/// [`compute_of`] the world list's players.
pub fn compute(world: &GameWorld, rows: &[Row]) -> [u64; CATEGORIES] {
    compute_of(world, world.roster.players(), rows)
}

/// [`dump_of`] the world list's players.
pub fn dump(world: &GameWorld, rows: &[Row]) -> String {
    dump_of(world, world.roster.players(), rows)
}

/// Every category's hash; `rows` are the streams drawn in the digest's span.
pub fn compute_of(world: &GameWorld, players: &[PlayerId], rows: &[Row]) -> [u64; CATEGORIES] {
    let mut h = [0u64; CATEGORIES];
    let mut canon = Canon::new();
    let worn = world.config.custom.want_equipment_tab;
    for p in players {
        let p = world.player(*p);
        for (c, sum) in h.iter_mut().enumerate().take(PLAYERS_INTERACTION + 1) {
            if c != PLAYERS_WORN || worn {
                player_fields::write(c, p, world, canon.reset());
                *sum = sum.wrapping_add(canon.hash(c as u64));
            }
        }
    }
    for i in 0..world.npc_count {
        if let Some(n) = world.npcs[i] {
            npc(world, world.npc(n), canon.reset());
            h[NPCS] = h[NPCS].wrapping_add(canon.hash(NPCS as u64));
        }
    }
    let now = world.game_time();
    let private_ms = world.scaled_game_ms(DROP_PRIVATE_MS);
    let mut ground = 0u64;
    world.ground.for_each_tile(|t, items| {
        tile(&world.ground, world_area::x(t), world_area::y(t), items, now, private_ms, canon.reset());
        ground = ground.wrapping_add(canon.hash(GROUND as u64));
    });
    h[GROUND] = ground;
    h[SCENERY] = world.scenery.sum();
    pid(world.pid.order(), canon.reset());
    h[PID] = canon.hash(PID as u64);
    for row in rows {
        stream(row, canon.reset());
        h[RNG] = h[RNG].wrapping_add(canon.hash(RNG as u64));
    }
    counts(players.len() as i64, npc_count(world), world.ground.count(), world.scenery.count(), canon.reset());
    h[COUNTS] = canon.hash(COUNTS as u64);
    if let Some(market) = &world.market {
        for l in market.auction_items() {
            listing(l, canon.reset());
            h[MARKET] = h[MARKET].wrapping_add(canon.hash(MARKET as u64));
        }
    }
    h
}

/// The dump (record/replay §10.6): every category's entities as JSON, sorted by key.
pub fn dump_of(world: &GameWorld, players: &[PlayerId], rows: &[Row]) -> String {
    let mut j = DumpJson::new();
    j.item();
    j.num(Some("version"), i64::from(VERSION));
    j.num(Some("tick"), world.tick());
    j.object("categories");
    let mut sorted: Vec<PlayerId> = players.to_vec();
    // A stable sort by `String.compareTo`, as `List.sort`'s.
    sorted.sort_by(|a, b| {
        fastrsc_java::string::compare_to(&world.player(*a).username, &world.player(*b).username).cmp(&0)
    });
    let worn = world.config.custom.want_equipment_tab;
    for (c, name) in NAMES.iter().enumerate().take(PLAYERS_INTERACTION + 1) {
        j.array(name);
        if c != PLAYERS_WORN || worn {
            for p in &sorted {
                j.item();
                player_fields::write(c, world.player(*p), world, &mut j);
                j.close();
            }
        }
        j.close();
    }
    j.array(NAMES[NPCS]);
    for i in 0..world.npc_count {
        if let Some(n) = world.npcs[i] {
            j.item();
            npc(world, world.npc(n), &mut j);
            j.close();
        }
    }
    j.close();
    let mut tiles: Vec<(i32, i32, Vec<ItemId>)> = Vec::new();
    world.ground.for_each_tile(|t, items| tiles.push((world_area::x(t), world_area::y(t), items.to_vec())));
    // A stable sort, as `List.sort`'s.
    tiles.sort_by_key(|t| (t.0, t.1));
    let now = world.game_time();
    let private_ms = world.scaled_game_ms(DROP_PRIVATE_MS);
    j.array(NAMES[GROUND]);
    for (x, y, items) in &tiles {
        j.item();
        tile(&world.ground, *x, *y, items, now, private_ms, &mut j);
        j.close();
    }
    j.close();
    j.array(NAMES[SCENERY]);
    j.item();
    j.hex("sum", world.scenery.sum());
    j.close();
    j.close();
    j.array(NAMES[PID]);
    j.item();
    pid(world.pid.order(), &mut j);
    j.close();
    j.close();
    j.array(NAMES[RNG]);
    for row in rows {
        j.item();
        stream(row, &mut j);
        j.close();
    }
    j.close();
    j.array(NAMES[COUNTS]);
    j.item();
    counts(players.len() as i64, npc_count(world), world.ground.count(), world.scenery.count(), &mut j);
    j.close();
    j.close();
    j.array(NAMES[MARKET]);
    if let Some(market) = &world.market {
        let mut listings: Vec<&Listing> = market.auction_items().iter().collect();
        listings.sort_by_key(|l| l.auction_id);
        for l in listings {
            j.item();
            listing(l, &mut j);
            j.close();
        }
    }
    j.close();
    j.close();
    j.close();
    j.into_string()
}

fn npc_count(world: &GameWorld) -> i64 {
    world.npcs[..world.npc_count].iter().flatten().count() as i64
}

/// A killed NPC that respawns stays in the list, removed, until it respawns (Npc.java:836-843).
fn npc(world: &GameWorld, n: &Npc, o: &mut impl Fields) {
    o.num(Some("key"), i64::from(n.index));
    o.num(Some("id"), i64::from(n.id));
    o.num(Some("x"), i64::from(n.mob.x));
    o.num(Some("y"), i64::from(n.mob.y));
    o.num(Some("hits"), i64::from(n.level[HITS]));
    o.bool("removed", n.mob.removed);
    player_fields::mob("opponentKind", "opponentIndex", n.mob.opponent, world, o);
    o.num(Some("direction"), i64::from(n.mob.sprite));
}

fn tile(ground: &GroundItems, x: i32, y: i32, items: &[ItemId], now: i64, private_ms: i64, o: &mut impl Fields) {
    o.num(Some("x"), i64::from(x));
    o.num(Some("y"), i64::from(y));
    o.list("items", items.len() as i32);
    for id in items {
        let item = ground.get(*id);
        o.item();
        o.num(Some("id"), i64::from(item.id));
        o.num(Some("amount"), i64::from(item.amount));
        o.bool("noted", item.noted);
        o.num(Some("owner"), item.owner);
        o.bool("public", item.owner == 0 || now - item.spawned_time > private_ms);
        o.close();
    }
    o.close();
}

fn pid(order: &[i32], o: &mut impl Fields) {
    o.list("order", order.len() as i32);
    for v in order {
        o.num(None, i64::from(*v));
    }
    o.close();
}

fn stream(row: &Row, o: &mut impl Fields) {
    o.str("purpose", row.purpose);
    o.num(Some("owner"), row.owner);
    o.num(Some("counter"), row.counter);
}

/// A listing in the cache, what a client is sent of it less the hours left, the seller by name (record/replay
/// §10.6; fastrsc's Digest.java:260-271).
fn listing(l: &Listing, o: &mut impl Fields) {
    o.num(Some("key"), i64::from(l.auction_id));
    o.num(Some("id"), i64::from(l.catalog_id));
    o.num(Some("amountLeft"), i64::from(l.amount_left));
    o.num(Some("price"), i64::from(l.price));
    o.opt_str(Some("seller"), Some(&l.seller_name));
}

fn counts(players: i64, npcs: i64, ground: i64, scenery: i64, o: &mut impl Fields) {
    o.num(Some("players"), players);
    o.num(Some("npcs"), npcs);
    o.num(Some("ground"), ground);
    o.num(Some("scenery"), scenery);
}

/// `digest()`'s bytes (record/replay §10.8): u8 version, uvarint tick, svarint wall time (the recorded clock), u8
/// category count, a u64 per category, then the RNG rows grouped by purpose.
pub fn encode(tick: i64, now_ms: i64, hashes: &[u64], rows: &[Row]) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.push(VERSION as u8);
    uvarint(&mut out, tick as u64);
    svarint(&mut out, now_ms);
    out.push(hashes.len() as u8);
    for h in hashes {
        out.extend_from_slice(&h.to_be_bytes());
    }
    let groups = (0..rows.len()).filter(|&i| i == 0 || rows[i].purpose != rows[i - 1].purpose).count();
    uvarint(&mut out, groups as u64);
    let mut i = 0;
    while i < rows.len() {
        let purpose = rows[i].purpose;
        let mut end = i;
        while end < rows.len() && rows[end].purpose == purpose {
            end += 1;
        }
        uvarint(&mut out, purpose.len() as u64);
        out.extend_from_slice(purpose.as_bytes());
        uvarint(&mut out, (end - i) as u64);
        let mut owner = 0i64;
        for r in &rows[i..end] {
            svarint(&mut out, r.owner.wrapping_sub(owner));
            uvarint(&mut out, r.counter as u64);
            owner = r.owner;
        }
        i = end;
    }
    out
}

pub fn uvarint(out: &mut Vec<u8>, mut v: u64) {
    while (v & !0x7F) != 0 {
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    out.push(v as u8);
}

fn svarint(out: &mut Vec<u8>, v: i64) {
    uvarint(out, ((v << 1) ^ (v >> 63)) as u64);
}
