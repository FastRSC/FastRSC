//! `PersistMicro`: fastrsc's store writes one at a time on an embedded Postgres configured as the bench's, autovacuum
//! off and the tables vacuumed after the first save so that each measure is the save's own: what one save costs in
//! statements, rows, WAL bytes and time, by what changed, for a bank of `--bank` slots. Each save is one transaction
//! as a lane's transaction of one character is (`PgCharacterStore.saveOne`): the character's row where its holder and
//! save sequence are the image's, the bank's row where the bank differs from the image as last written, then the
//! commit.

use crate::client::nano_time;
use crate::dirs;
use crate::embedded_pg::EmbeddedPostgres;
use crate::error::{Error, Res, fail};
use crate::jformat;
use crate::persist_accounts::{self, character_row};
use crate::persist_report::substring;
use crate::seed;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_backbone::store::CacheKeys;
use fastrsc_backbone::store::pg_character_store;
use fastrsc_java::format::Arg;
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_row::{CacheMap, CharacterRow, Counts, JavaKey, Slot};
use std::collections::{BTreeMap, HashMap};

const TABLE_HEAD: &str =
    "| Save | Statements | Rows | WAL bytes | ms (mean) | What it wrote |\n|---|---|---|---|---|---|\n";
const FIRST: &str = "the first save (everything new)";
const BANK: &str = "one bank slot's amount";
const INVENTORY: &str = "one inventory slot's amount";
const DEPOSIT: &str = "a deposit (10 inventory slots out, 10 bank amounts up)";
const REFILL: &str = "a refill (10 inventory slots in)";

fn get_opt<'a>(opts: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    opts.get(k).map_or(d, String::as_str)
}

pub fn run(opts: &HashMap<String, String>) -> Res<()> {
    let out = std::path::absolute(opts.get("out").ok_or_else(|| Error("--out is required".into()))?)?;
    std::fs::create_dir_all(&out)?;
    let bank = fastrsc_java::number::parse_int(get_opt(opts, "bank", "1200"), 10)?;
    let reps = fastrsc_java::number::parse_int(get_opt(opts, "reps", "200"), 10)?;
    let scratch = dirs::of(opts, "scratch", "FASTRSC_DATA", "scratch/load-persist/db")?
        .join(out.file_name().ok_or_else(|| Error(format!("no name in {}", out.display())))?);
    std::fs::create_dir_all(&scratch)?;
    let mut b = format!("# One save on fastrsc's store, bank of {bank} slots, {reps} saves each\n\n");
    let db_port = fastrsc_java::number::parse_int(get_opt(opts, "db-port", "43346"), 10)?;
    let mut pg = EmbeddedPostgres::start_on(
        &scratch.join("pg"),
        Some(u16::try_from(db_port).map_err(|_| Error(format!("no port {db_port}")))?),
        &[
            ("shared_buffers", "256MB".into()),
            ("synchronous_commit", "on".into()),
            ("fsync", "on".into()),
            ("full_page_writes", "on".into()),
            ("shared_preload_libraries", "pg_stat_statements".into()),
            ("pg_stat_statements.track", "all".into()),
            ("pg_stat_statements.track_utility", "on".into()),
            ("autovacuum", "off".into()),
        ],
    )?;
    let url = pg.jdbc_url("postgres", "postgres");
    // The store's own connection settings (Database.properties): batches as multi-row inserts, statements prepared
    // on the server.
    let db = Database::open(Config::of_url(&url, "postgres", Some(""), "micro")?)?;
    let done = seed::connect(&url, "postgres").and_then(|mut c| saves(&mut b, &mut c, &db, bank, reps));
    db.close();
    pg.close();
    done?;
    std::fs::write(out.join("report.md"), &b)?;
    println!("{b}");
    Ok(())
}

fn saves(b: &mut String, c: &mut Conn, db: &Database, bank: i32, reps: i32) -> Res<()> {
    let keys = CacheKeys::new(db.clone());
    // Every key the rows hold, in the dictionary before any save, so no measure holds a key's first write.
    keys.add(row("micro", 0).cache.keys().map(|k| k.0.as_str()))?;
    c.script("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")?;
    c.update("INSERT INTO realms (name) VALUES ('radium') ON CONFLICT DO NOTHING", &[])?;
    let realm = pg_character_store::realm_id(c, "radium")?;
    c.set_auto_commit(false)?;
    b.push_str(TABLE_HEAD);
    let mut ids: Vec<[i64; 3]> = Vec::new();
    for i in 0..reps {
        ids.push(insert(c, realm, &format!("micro{i}"), &keys)?);
    }
    c.commit()?;
    let mut rows: Vec<CharacterRow> = Vec::new();
    for i in 0..reps {
        rows.push(persist_accounts::with_id(&row(&format!("micro{i}"), bank), ids[i as usize][1]));
    }
    let mut stored: Vec<CharacterRow> = rows.iter().map(blank).collect();
    measure(b, c, &keys, FIRST, &mut ids, &stored, &rows)?;
    stored = rows.clone();
    c.set_auto_commit(true)?;
    c.script("VACUUM ANALYZE")?;
    c.set_auto_commit(false)?;
    measure(b, c, &keys, "nothing changed", &mut ids, &stored, &stored)?;
    measure(b, c, &keys, "the tile only", &mut ids, &stored, &map(&stored, |r| with_tile(r, r.x + 1)))?;
    stored = map(&stored, |r| with_tile(r, r.x + 1));
    measure(b, c, &keys, BANK, &mut ids, &stored, &try_map(&stored, |r| with_bank(r, bank / 2))?)?;
    stored = try_map(&stored, |r| with_bank(r, bank / 2))?;
    measure(b, c, &keys, INVENTORY, &mut ids, &stored, &map(&stored, with_inventory))?;
    stored = map(&stored, with_inventory);
    measure(b, c, &keys, "one skill's experience", &mut ids, &stored, &map(&stored, with_xp))?;
    stored = map(&stored, with_xp);
    measure(b, c, &keys, "one cache key", &mut ids, &stored, &map(&stored, with_cache))?;
    stored = map(&stored, with_cache);
    measure(b, c, &keys, DEPOSIT, &mut ids, &stored, &map(&stored, with_deposit))?;
    stored = map(&stored, with_deposit);
    measure(b, c, &keys, REFILL, &mut ids, &stored, &map(&stored, with_refill))?;
    read(b, c, &keys, "the login's read (one statement)", reps)?;

    b.push_str("\n## The same saves without the bank's and presets' foreign keys\n\n");
    b.push_str(TABLE_HEAD);
    for t in ["character_banks", "character_presets"] {
        c.script(&format!("ALTER TABLE {t} DROP CONSTRAINT {t}_character_id_fkey"))?;
    }
    let mut ids2: Vec<[i64; 3]> = Vec::new();
    for i in 0..reps {
        ids2.push(insert(c, realm, &format!("nofk{i}"), &keys)?);
    }
    c.commit()?;
    let mut rows2: Vec<CharacterRow> = Vec::new();
    for i in 0..reps {
        rows2.push(persist_accounts::with_id(&row(&format!("nofk{i}"), bank), ids2[i as usize][1]));
    }
    let mut stored2 = map(&rows2, blank);
    measure(b, c, &keys, FIRST, &mut ids2, &stored2, &rows2)?;
    stored2 = rows2;
    vacuum(c)?;
    measure(b, c, &keys, BANK, &mut ids2, &stored2, &try_map(&stored2, |r| with_bank(r, bank / 2))?)?;
    stored2 = try_map(&stored2, |r| with_bank(r, bank / 2))?;
    measure(b, c, &keys, DEPOSIT, &mut ids2, &stored2, &map(&stored2, with_deposit))?;
    stored2 = map(&stored2, with_deposit);
    measure(b, c, &keys, REFILL, &mut ids2, &stored2, &map(&stored2, with_refill))?;

    b.push_str("\n## Containers as one row each (a bytea of 13 bytes a slot), the containers' writes alone\n\n");
    b.push_str(TABLE_HEAD);
    c.script(
        "CREATE TABLE micro_containers (character_id bigint NOT NULL REFERENCES characters ON DELETE CASCADE,\
         \x20container smallint NOT NULL, slots bytea NOT NULL, PRIMARY KEY (character_id, container))",
    )?;
    c.commit()?;
    let none = map(&rows, blank);
    containers(b, c, "the first save (every container new)", &rows, &none, &rows)?;
    vacuum(c)?;
    let mut base = rows.clone();
    containers(b, c, BANK, &rows, &base, &try_map(&base, |r| with_bank(r, bank / 2))?)?;
    base = try_map(&base, |r| with_bank(r, bank / 2))?;
    containers(b, c, INVENTORY, &rows, &base, &map(&base, with_inventory))?;
    base = map(&base, with_inventory);
    containers(b, c, DEPOSIT, &rows, &base, &map(&base, with_deposit))?;
    base = map(&base, with_deposit);
    containers(b, c, REFILL, &rows, &base, &map(&base, with_refill))?;
    containers_read(b, c, "the containers' read (one statement)", &rows)
}

fn map(l: &[CharacterRow], f: impl Fn(&CharacterRow) -> CharacterRow) -> Vec<CharacterRow> {
    l.iter().map(f).collect()
}

fn try_map(l: &[CharacterRow], f: impl Fn(&CharacterRow) -> Res<CharacterRow>) -> Res<Vec<CharacterRow>> {
    l.iter().map(f).collect()
}

/// {account, character, save sequence}: the account, its free session, and a character with nothing in it but its
/// head ([`blank`]), held by no world.
fn insert(c: &mut Conn, realm: i16, name: &str, keys: &CacheKeys) -> Res<[i64; 3]> {
    let account = pg_character_store::insert_account(c, name, username_to_hash(name), "x", 10, 0, "127.0.0.1")?;
    let id = pg_character_store::insert_character(c, account, realm, &blank(&row(name, 0)), false, keys)?;
    Ok([account, id, 0])
}

fn f(v: f64) -> Arg<'static> {
    Arg::Double(v)
}

fn measure(
    b: &mut String,
    c: &mut Conn,
    keys: &CacheKeys,
    what: &str,
    ids: &mut [[i64; 3]],
    before: &[CharacterRow],
    next: &[CharacterRow],
) -> Res<()> {
    c.query("SELECT pg_stat_statements_reset()", &[])?;
    c.commit()?;
    let lsn0 = lsn(c)?;
    let t0 = nano_time();
    for (i, id) in ids.iter_mut().enumerate() {
        if !pg_character_store::save_one(c, id[0], 0, id[2], &before[i], &next[i], keys)? {
            return fail(format!("character {} not at save sequence {}", id[1], id[2]));
        }
        c.commit()?;
        id[2] += 1;
    }
    let nanos = nano_time() - t0;
    let wal_bytes =
        get::long(&c.query(&format!("SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '{lsn0}')"), &[])?[0], 1)?;
    let mut calls = 0;
    let mut rows = 0;
    let mut by: BTreeMap<JavaKey, [i64; 2]> = BTreeMap::new();
    for r in &c.query(
        "SELECT calls, rows, wal_bytes, regexp_replace(query, '\\s+', ' ', 'g') FROM pg_stat_statements WHERE query NOT LIKE \
         '%pg_stat%' AND query NOT LIKE 'SELECT pg_%'",
        &[],
    )? {
        let q = get::string(r, 4)?;
        if q == "COMMIT" || q.starts_with("BEGIN") {
            continue;
        }
        calls += get::long(r, 1)?;
        rows += get::long(r, 2)?;
        let key = if fastrsc_java::string::length(&q) > 60 { substring(&q, 60) } else { q };
        let e = by.entry(JavaKey(key)).or_insert([0, 0]);
        e[0] += get::long(r, 1)?;
        e[1] += get::long(r, 3)?;
    }
    c.commit()?;
    let n = ids.len() as f64;
    let mut detail = String::new();
    for (k, v) in &by {
        detail.push_str(&jformat::format(
            "%s ×%.1f (%.0f B WAL); ",
            &[Arg::Str(&k.0.replace('|', "\\|")), f(v[0] as f64 / n), f(v[1] as f64 / n)],
        ));
    }
    b.push_str(&jformat::format(
        "| %s | %.1f | %.1f | %.0f | %.2f | %s |%n",
        &[
            Arg::Str(what),
            f(calls as f64 / n),
            f(rows as f64 / n),
            f(wal_bytes as f64 / n),
            f(nanos as f64 / 1e6 / n),
            Arg::Str(&detail),
        ],
    ));
    Ok(())
}

fn vacuum(c: &mut Conn) -> Res<()> {
    c.commit()?;
    c.set_auto_commit(true)?;
    c.script("VACUUM ANALYZE")?;
    c.set_auto_commit(false)?;
    Ok(())
}

/// The store's login read of every character, one statement each: time, rows and buffers a read.
fn read(b: &mut String, c: &mut Conn, keys: &CacheKeys, what: &str, reps: i32) -> Res<()> {
    c.query("SELECT pg_stat_statements_reset()", &[])?;
    c.commit()?;
    c.set_auto_commit(true)?;
    let mut slots: i64 = 0;
    let t0 = nano_time();
    for i in 0..reps {
        let name = format!("micro{i}");
        let realm = pg_character_store::realm_id(c, "radium")?;
        let r = pg_character_store::read_character(c, realm, &name, keys)?
            .ok_or_else(|| Error(format!("no character {name}")))?;
        slots += (r.inventory.len() + r.bank.len()) as i64;
    }
    let nanos = nano_time() - t0;
    c.set_auto_commit(false)?;
    let hits = get::long(
        &c.query(
            "SELECT sum(shared_blks_hit + shared_blks_read) FROM pg_stat_statements WHERE query LIKE 'SELECT a.id, a.username%'",
            &[],
        )?[0],
        1,
    )?;
    c.commit()?;
    let reps = f64::from(reps);
    b.push_str(&jformat::format(
        "| %s | 1.0 | %.0f item slots | 0 | %.2f | %.1f buffers a read |%n",
        &[Arg::Str(what), f(slots as f64 / reps), f(nanos as f64 / 1e6 / reps), f(hits as f64 / reps)],
    ));
    Ok(())
}

/// A container as one value: 13 bytes a slot, its index, item, amount and flags.
fn packed(slots: &[Slot]) -> Vec<u8> {
    let mut out = Vec::with_capacity(slots.len() * 13);
    for s in slots {
        out.extend_from_slice(&s.slot.to_be_bytes());
        out.extend_from_slice(&s.id.to_be_bytes());
        out.extend_from_slice(&s.amount.to_be_bytes());
        out.push(u8::from(s.noted) | (u8::from(s.wielded) << 1));
    }
    out
}

fn containers_of(r: &CharacterRow) -> [&Vec<Slot>; 3] {
    [&r.inventory, &r.equipment, &r.bank]
}

/// Each container that differs written whole as one row, one save a character, as a store of one row a container
/// would.
fn containers(
    b: &mut String,
    c: &mut Conn,
    what: &str,
    ids: &[CharacterRow],
    before: &[CharacterRow],
    next: &[CharacterRow],
) -> Res<()> {
    c.query("SELECT pg_stat_statements_reset()", &[])?;
    c.commit()?;
    let lsn0 = lsn(c)?;
    let t0 = nano_time();
    let mut statements: i64 = 0;
    for i in 0..ids.len() {
        let mut batch: Vec<Vec<P>> = Vec::new();
        for k in 0..3 {
            let a = containers_of(&before[i])[k];
            let z = containers_of(&next[i])[k];
            if a == z {
                continue;
            }
            batch.push(vec![P::Long(ids[i].id), P::Int(k as i32), P::Bytes(Some(packed(z)))]);
        }
        if !batch.is_empty() {
            c.insert_batch(
                "INSERT INTO micro_containers (character_id, container, slots) VALUES (?, ?, ?) ON CONFLICT (character_id, \
                 container) DO UPDATE SET slots = EXCLUDED.slots",
                &batch,
            )?;
            statements += 1;
        }
        c.commit()?;
    }
    let nanos = nano_time() - t0;
    let wal_bytes =
        get::long(&c.query(&format!("SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '{lsn0}')"), &[])?[0], 1)?;
    let rows_written = get::long(
        &c.query(
            "SELECT coalesce(sum(rows), 0) FROM pg_stat_statements WHERE query LIKE 'INSERT INTO micro_containers%'",
            &[],
        )?[0],
        1,
    )?;
    c.commit()?;
    let n = ids.len() as f64;
    b.push_str(&jformat::format(
        "| %s | %.1f | %.1f | %.0f | %.2f | the changed containers rewritten whole, commits included |%n",
        &[
            Arg::Str(what),
            f(statements as f64 / n),
            f(rows_written as f64 / n),
            f(wal_bytes as f64 / n),
            f(nanos as f64 / 1e6 / n),
        ],
    ));
    Ok(())
}

fn containers_read(b: &mut String, c: &mut Conn, what: &str, ids: &[CharacterRow]) -> Res<()> {
    c.commit()?;
    c.set_auto_commit(true)?;
    let t0 = nano_time();
    let mut slots: i64 = 0;
    for r in ids {
        for row in &c.query("SELECT container, slots FROM micro_containers WHERE character_id = ?", &[P::Long(r.id)])? {
            slots +=
                (get::bytes(row, 2)?.ok_or_else(|| Error("a container without its slots".into()))?.len() / 13) as i64;
        }
    }
    let nanos = nano_time() - t0;
    c.set_auto_commit(false)?;
    let n = ids.len() as f64;
    b.push_str(&jformat::format(
        "| %s | 1.0 | %.0f item slots | 0 | %.2f | the containers alone, not the rest of the character |%n",
        &[Arg::Str(what), f(slots as f64 / n), f(nanos as f64 / 1e6 / n)],
    ));
    Ok(())
}

/// The WAL's insert position: with autovacuum off and this the only connection, what lies between two is ours. Read
/// as text, which is what `getString` gives of a `pg_lsn`.
fn lsn(c: &mut Conn) -> Res<String> {
    Ok(get::string(&c.query("SELECT pg_current_wal_insert_lsn()::text", &[])?[0], 1)?)
}

/// A played character: 18 skills, 30 inventory items, `bank` bank slots, 20 cache keys, 12 quests.
pub fn row(name: &str, bank: i32) -> CharacterRow {
    let mut level = vec![0i32; 18];
    let mut xp = vec![0i64; 18];
    for i in 0..18 {
        level[i] = 40 + i as i32;
        xp[i] = 40_000 + i as i64 * 1000;
    }
    let mut inv: Vec<Slot> = Vec::new();
    for i in 0..30 {
        inv.push(Slot { slot: i, id: 100 + i, amount: if i == 0 { 5000 } else { 1 }, noted: false, wielded: i < 4 });
    }
    let mut slots: Vec<Slot> = Vec::new();
    for i in 0..bank {
        slots.push(Slot { slot: i, id: i, amount: 1 + i * 7 % 5000, noted: false, wielded: false });
    }
    let mut cache = CacheMap::new();
    for i in 0..20 {
        cache.insert(JavaKey(format!("micro_key_{i}")), CacheValue::Int(i));
    }
    let mut quests: Vec<(i32, i32)> = Vec::new();
    for i in 0..12 {
        quests.push((i * 3, if i % 4 == 0 { 2 } else { -1 }));
    }
    let mut kills: Vec<(i32, i32)> = Vec::new();
    for i in 0..6 {
        kills.push((i * 11, 100 + i));
    }
    character_row(
        0,
        name,
        "x",
        10,
        200,
        500,
        12,
        level.clone(),
        level,
        xp,
        inv,
        slots,
        cache,
        quests,
        kills,
        Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
        Vec::new(),
    )
}

/// `r` with nothing in it but its head: what [`insert`] writes, and the first save's image before it.
fn blank(r: &CharacterRow) -> CharacterRow {
    let n = r.level.len();
    CharacterRow {
        level: vec![0; n],
        max_level: vec![0; n],
        xp: vec![0; n],
        inventory: Vec::new(),
        equipment: Vec::new(),
        bank: Vec::new(),
        cache: CacheMap::new(),
        quests: Vec::new(),
        kills: Vec::new(),
        settings: fastrsc_server::persist::character_row::Settings::DEFAULT,
        iron_man: None,
        friends: Vec::new(),
        ignores: Vec::new(),
        presets: None,
        ..persist_accounts::with_id(r, r.id)
    }
}

fn with(r: &CharacterRow, x: i32, inv: Vec<Slot>, bank: Vec<Slot>, xp: Vec<i64>, cache: CacheMap) -> CharacterRow {
    CharacterRow { x, inventory: inv, bank, xp, cache, ..persist_accounts::with_id(r, r.id) }
}

fn with_tile(r: &CharacterRow, x: i32) -> CharacterRow {
    with(r, x, r.inventory.clone(), r.bank.clone(), r.xp.clone(), r.cache.clone())
}

fn with_bank(r: &CharacterRow, slot: i32) -> Res<CharacterRow> {
    let mut bank = r.bank.clone();
    let length = bank.len();
    let s = usize::try_from(slot)
        .ok()
        .and_then(|i| bank.get_mut(i))
        .ok_or_else(|| Error(format!("Index {slot} out of bounds for length {length}")))?;
    s.amount += 1;
    Ok(with(r, r.x, r.inventory.clone(), bank, r.xp.clone(), r.cache.clone()))
}

fn with_inventory(r: &CharacterRow) -> CharacterRow {
    let mut inv = r.inventory.clone();
    inv.first_mut().expect("a micro row's inventory").amount += 1;
    with(r, r.x, inv, r.bank.clone(), r.xp.clone(), r.cache.clone())
}

/// Ten inventory slots, the last, gone into the bank: its first ten slots' amounts up by one each.
fn with_deposit(r: &CharacterRow) -> CharacterRow {
    let inv = r.inventory[..r.inventory.len().saturating_sub(10)].to_vec();
    let mut bank = r.bank.clone();
    for s in bank.iter_mut().take(10) {
        s.amount += 1;
    }
    with(r, r.x, inv, bank, r.xp.clone(), r.cache.clone())
}

/// Ten new inventory slots at its end, as a trip's gathering fills it again.
fn with_refill(r: &CharacterRow) -> CharacterRow {
    let mut inv = r.inventory.clone();
    for i in 0..10 {
        inv.push(Slot { slot: inv.len() as i32, id: 400 + i, amount: 1, noted: false, wielded: false });
    }
    with(r, r.x, inv, r.bank.clone(), r.xp.clone(), r.cache.clone())
}

fn with_xp(r: &CharacterRow) -> CharacterRow {
    let mut xp = r.xp.clone();
    xp[14] += 70;
    with(r, r.x, r.inventory.clone(), r.bank.clone(), xp, r.cache.clone())
}

fn with_cache(r: &CharacterRow) -> CharacterRow {
    let mut cache = r.cache.clone();
    let key = JavaKey("micro_key_3".into());
    let CacheValue::Int(v) = cache.get(&key).expect("a micro row's cache key") else {
        panic!("micro_key_3 is an Integer");
    };
    let v = *v;
    cache.insert(key, CacheValue::Int(v + 1));
    with(r, r.x, r.inventory.clone(), r.bank.clone(), r.xp.clone(), cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(slot: i32, id: i32, amount: i32, noted: bool, wielded: bool) -> Slot {
        Slot { slot, id, amount, noted, wielded }
    }

    #[test]
    fn packed_is_thirteen_big_endian_bytes_a_slot() {
        let p = packed(&[slot(1, 0x0102, 3, true, true), slot(2, 7, 70_000, false, true)]);
        assert_eq!(p, vec![0, 0, 0, 1, 0, 0, 1, 2, 0, 0, 0, 3, 3, 0, 0, 0, 2, 0, 0, 0, 7, 0, 1, 0x11, 0x70, 2]);
    }

    #[test]
    fn a_micro_row_and_its_changes() {
        let r = row("micro0", 1200);
        assert_eq!(r.inventory.len(), 30);
        assert_eq!(r.inventory[0].amount, 5000);
        assert!(r.inventory[3].wielded && !r.inventory[4].wielded);
        assert_eq!(r.bank.len(), 1200);
        assert_eq!(r.bank[715].amount, 1 + 715 * 7 % 5000);
        assert_eq!(r.quests[..3], [(0, 2), (3, -1), (6, -1)]);
        assert_eq!(r.kills.last(), Some(&(55, 105)));
        let d = with_deposit(&r);
        assert_eq!(d.inventory.len(), 20);
        assert_eq!(d.bank[9].amount, r.bank[9].amount + 1);
        assert_eq!(d.bank[10].amount, r.bank[10].amount);
        let f = with_refill(&d);
        assert_eq!(f.inventory[20], slot(20, 400, 1, false, false));
        assert_eq!(with_bank(&r, 600).expect("slot 600").bank[600].amount, r.bank[600].amount + 1);
        assert!(with_bank(&row("micro0", 0), 0).is_err());
        assert_eq!(with_xp(&r).xp[14], r.xp[14] + 70);
        assert_eq!(with_cache(&r).cache[&JavaKey("micro_key_3".into())], CacheValue::Int(4));
        let b = blank(&persist_accounts::with_id(&r, 9));
        assert_eq!((b.id, b.x, b.level, b.bank.len(), b.quests.len()), (9, 200, vec![0; 18], 0, 0));
    }
}
