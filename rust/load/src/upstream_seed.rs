//! `UpstreamSeed`: the bench's rows into upstream's MySQL schema, as upstream's server would hold them after the
//! characters played: `players`, the three stat tables and `capped_experience` (GameDatabase.java:350-362's
//! registration), every item as an `itemstatuses` row under its own id with its `invitems`, `bank` or `equipped` row
//! (MySqlQueries.java:108-121), `quests`, `player_cache` with upstream's type codes (PlayerService.java:142-160),
//! `npckills` and `friends`. Skill columns are the short names lowercased, as MySqlQueries.java:54-62 names them.

use crate::error::{Error, Res};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::persist::character_row::{CharacterRow, Slot, cache_text, cache_type};
use mysql::Value;
use mysql::prelude::Queryable;

fn my(e: mysql::Error) -> Error {
    Error(e.to_string())
}

/// One statement's rows, sent together (`addBatch`, `executeBatch`).
struct Batch {
    sql: String,
    rows: Vec<Vec<Value>>,
}

impl Batch {
    fn new(sql: String) -> Batch {
        Batch { sql, rows: Vec::new() }
    }

    fn add(&mut self, row: Vec<Value>) {
        self.rows.push(row);
    }

    fn flush(&mut self, c: &mut mysql::Conn) -> Res<()> {
        if !self.rows.is_empty() {
            c.exec_batch(&self.sql, self.rows.drain(..)).map_err(my)?;
        }
        Ok(())
    }
}

pub fn seed(c: &mut mysql::Conn, rows: &[CharacterRow], skills: &SkillTable) -> Res<()> {
    c.query_drop("SET autocommit = 0").map_err(my)?;
    let mut cols = String::new();
    let mut marks = String::new();
    for s in &skills.short_names {
        cols.push_str(&format!(", `{}`", fastrsc_java::string::to_lower_case(s)));
        marks.push_str(", ?");
    }
    let max: Option<i64> = c.query_first("SELECT COALESCE(MAX(itemID), 0) FROM itemstatuses").map_err(my)?;
    let mut item_id = max.unwrap_or(0) + 1;
    let player = "INSERT INTO players (username, email, pass, salt, group_id, combat, skill_total, x, y, fatigue, combatstyle, \
                  block_chat, block_private, block_trade, block_duel, cameraauto, onemouse, soundoff, haircolour, topcolour, \
                  trousercolour, skincolour, headsprite, bodysprite, male, creation_date, creation_ip, login_date, login_ip, kills, \
                  npc_kills, deaths, quest_points) VALUES (?, '', ?, '', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                  ?, 0, '127.0.0.1', ?, ?, ?, ?, ?, ?)";
    let mut cur = Batch::new(format!("INSERT INTO curstats (playerID{cols}) VALUES (?{marks})"));
    let mut maxs = Batch::new(format!("INSERT INTO maxstats (playerID{cols}) VALUES (?{marks})"));
    let mut exp = Batch::new(format!("INSERT INTO experience (playerID{cols}) VALUES (?{marks})"));
    let mut capped = Batch::new("INSERT INTO capped_experience (playerID) VALUES (?)".into());
    let mut status = Batch::new(
        "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded, durability) VALUES (?, ?, ?, ?, ?, 0)"
            .into(),
    );
    let mut inv = Batch::new("INSERT INTO invitems (playerID, itemID, slot) VALUES (?, ?, ?)".into());
    let mut bank = Batch::new("INSERT INTO bank (playerID, itemID, slot) VALUES (?, ?, ?)".into());
    let mut worn = Batch::new("INSERT INTO equipped (playerID, itemID) VALUES (?, ?)".into());
    let mut quest = Batch::new("INSERT INTO quests (playerID, id, stage) VALUES (?, ?, ?)".into());
    let mut cache =
        Batch::new("INSERT INTO player_cache (playerID, `type`, `key`, `value`) VALUES (?, ?, ?, ?)".into());
    let mut kills = Batch::new("INSERT INTO npckills (npcID, playerID, killCount) VALUES (?, ?, ?)".into());
    let mut friend =
        Batch::new("INSERT INTO friends (playerID, friend, friendName, friendFormerName) VALUES (?, ?, ?, ?)".into());
    let mut n = 0;
    for r in rows {
        let total: i32 = r.max_level.iter().sum();
        let a = &r.appearance;
        let s = &r.settings;
        let b = |v: bool| Value::from(i32::from(v));
        let params: Vec<Value> = vec![
            r.username.clone().into(),
            r.password.clone().into(),
            r.group_id.into(),
            3.into(),
            total.into(),
            r.x.into(),
            r.y.into(),
            r.fatigue.into(),
            r.combat_style.into(),
            s.block_chat.into(),
            s.block_private.into(),
            s.block_trade.into(),
            s.block_duel.into(),
            b(s.camera_auto),
            b(s.one_mouse),
            b(s.sound_off),
            a.hair_colour.into(),
            a.top_colour.into(),
            a.trouser_colour.into(),
            a.skin_colour.into(),
            a.head_sprite.into(),
            a.body_sprite.into(),
            b(a.male),
            r.last_login.into(),
            r.last_ip.clone().into(),
            r.counts.pk_kills.into(),
            r.counts.npc_kills.into(),
            r.counts.pk_deaths.into(),
            r.quest_points.into(),
        ];
        c.exec_drop(player, params).map_err(my)?;
        let pid = c.last_insert_id() as i64;
        stats(&mut cur, pid, &r.level);
        stats(&mut maxs, pid, &r.max_level);
        // Experience as upstream's int columns hold it: the count's low 32 bits, read back signed.
        let xp: Vec<i32> = r.xp.iter().map(|&v| v as i32).collect();
        stats(&mut exp, pid, &xp);
        capped.add(vec![pid.into()]);
        for slot in &r.inventory {
            item(&mut status, item_id, slot);
            inv.add(vec![pid.into(), item_id.into(), slot.slot.into()]);
            item_id += 1;
        }
        for slot in &r.bank {
            item(&mut status, item_id, slot);
            bank.add(vec![pid.into(), item_id.into(), slot.slot.into()]);
            item_id += 1;
        }
        for slot in &r.equipment {
            item(&mut status, item_id, &Slot { wielded: true, ..*slot });
            worn.add(vec![pid.into(), item_id.into()]);
            item_id += 1;
        }
        for &(id, stage) in &r.quests {
            quest.add(vec![pid.into(), id.into(), stage.into()]);
        }
        for (k, v) in &r.cache {
            cache.add(vec![pid.into(), cache_type(v).into(), k.0.clone().into(), cache_text(v).into()]);
        }
        for &(npc, count) in &r.kills {
            kills.add(vec![npc.into(), pid.into(), count.into()]);
        }
        for f in &r.friends {
            friend.add(vec![pid.into(), f.hash.into(), f.name.clone().into(), f.former_name.clone().into()]);
        }
        n += 1;
        if n % 100 == 0 {
            for b in [
                &mut cur,
                &mut maxs,
                &mut exp,
                &mut capped,
                &mut status,
                &mut inv,
                &mut bank,
                &mut worn,
                &mut quest,
                &mut cache,
                &mut kills,
                &mut friend,
            ] {
                b.flush(c)?;
            }
            c.query_drop("COMMIT").map_err(my)?;
        }
    }
    for b in [
        &mut cur,
        &mut maxs,
        &mut exp,
        &mut capped,
        &mut status,
        &mut inv,
        &mut bank,
        &mut worn,
        &mut quest,
        &mut cache,
        &mut kills,
        &mut friend,
    ] {
        b.flush(c)?;
    }
    c.query_drop("COMMIT").map_err(my)?;
    Ok(())
}

fn stats(p: &mut Batch, pid: i64, values: &[i32]) {
    let mut row: Vec<Value> = vec![pid.into()];
    row.extend(values.iter().map(|&v| Value::from(v)));
    p.add(row);
}

fn item(status: &mut Batch, item_id: i64, slot: &Slot) {
    status.add(vec![
        item_id.into(),
        slot.id.into(),
        slot.amount.into(),
        i32::from(slot.noted).into(),
        i32::from(slot.wielded).into(),
    ]);
}
