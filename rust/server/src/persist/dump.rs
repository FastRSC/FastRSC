//! A character row as text, one field a line, for holding a store to another: the Java store's rows are written in
//! the same form (rust/backbone/tests/parity/StoreParity.java) and compared line by line. A string is escaped by
//! UTF-16 unit, so a row reads back exactly.

use crate::fault::Fault;
use crate::persist::character_row::{
    Appearance, CacheMap, CharacterRow, Counts, Friend, Ignore, IronMan, JavaKey, Preset, Settings, Slot, cache_text,
    cache_type, cache_value,
};
use crate::persist::character_store::UserFlags;
use std::fmt::Write;

/// `s` with a backslash, a space, a control character and everything outside ASCII escaped; a null as `\0`.
pub fn escape(s: Option<&str>) -> String {
    let Some(s) = s else {
        return "\\0".to_string();
    };
    let mut out = String::new();
    for unit in s.encode_utf16() {
        match unit {
            0x5C => out.push_str("\\\\"),
            0x20 => out.push_str("\\s"),
            0x21..=0x7E => out.push(unit as u8 as char),
            _ => {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

/// [`escape`] undone.
pub fn unescape(s: &str) -> Result<Option<String>, Fault> {
    if s == "\\0" {
        return Ok(None);
    }
    let bad = || Fault::illegal_argument(format!("not an escaped string: {s}"));
    let mut units: Vec<u16> = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            units.push(u16::from(b[i]));
            i += 1;
            continue;
        }
        match b.get(i + 1) {
            Some(b'\\') => units.push(0x5C),
            Some(b's') => units.push(0x20),
            Some(b'u') => {
                let hex = s.get(i + 2..i + 6).ok_or_else(bad)?;
                units.push(u16::from_str_radix(hex, 16).map_err(|_| bad())?);
                i += 4;
            }
            _ => return Err(bad()),
        }
        i += 2;
    }
    String::from_utf16(&units).map(Some).map_err(|_| bad())
}

fn slots(list: &[Slot]) -> String {
    let mut out = String::new();
    for s in list {
        let _ = write!(
            out,
            "{}{}:{}:{}:{}:{}",
            if out.is_empty() { "" } else { ";" },
            s.slot,
            s.id,
            s.amount,
            s.noted,
            s.wielded
        );
    }
    if out.is_empty() { "-".to_string() } else { out }
}

fn numbers<T: ToString>(list: &[T]) -> String {
    if list.is_empty() {
        return "-".to_string();
    }
    list.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

fn pairs(list: &[(i32, i32)]) -> String {
    if list.is_empty() {
        return "-".to_string();
    }
    list.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(",")
}

fn optional<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

/// The row as text, ended by a line `end`.
pub fn dump(r: &CharacterRow) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "id {}", r.id);
    let _ = writeln!(o, "username {}", escape(Some(&r.username)));
    let _ = writeln!(o, "password {}", escape(Some(&r.password)));
    let _ = writeln!(o, "group {}", r.group_id);
    let _ = writeln!(o, "tile {} {}", r.x, r.y);
    let _ = writeln!(o, "created {}", r.created_at);
    let _ = writeln!(o, "lastLogin {}", r.last_login);
    let _ = writeln!(o, "lastIp {}", escape(Some(&r.last_ip)));
    let _ = writeln!(o, "fatigue {}", r.fatigue);
    let _ = writeln!(o, "combatStyle {}", r.combat_style);
    let _ = writeln!(o, "questPoints {}", r.quest_points);
    let _ = writeln!(o, "level {}", numbers(&r.level));
    let _ = writeln!(o, "maxLevel {}", numbers(&r.max_level));
    let _ = writeln!(o, "xp {}", numbers(&r.xp));
    let _ = writeln!(o, "inventory {}", slots(&r.inventory));
    let _ = writeln!(o, "equipment {}", slots(&r.equipment));
    let _ = writeln!(o, "bank {}", slots(&r.bank));
    for (k, v) in &r.cache {
        let _ = writeln!(o, "cache {} {} {}", cache_type(v), escape(Some(&k.0)), escape(Some(&cache_text(v))));
    }
    let _ = writeln!(o, "quests {}", pairs(&r.quests));
    let _ = writeln!(o, "kills {}", pairs(&r.kills));
    let a = &r.appearance;
    let _ = writeln!(
        o,
        "appearance {} {} {} {} {} {} {}",
        a.hair_colour, a.top_colour, a.trouser_colour, a.skin_colour, a.head_sprite, a.body_sprite, a.male
    );
    let _ = writeln!(o, "counts {} {} {}", r.counts.pk_kills, r.counts.pk_deaths, r.counts.npc_kills);
    let s = &r.settings;
    let _ = writeln!(
        o,
        "settings {} {} {} {} {} {} {}",
        s.block_chat, s.block_private, s.block_trade, s.block_duel, s.camera_auto, s.one_mouse, s.sound_off
    );
    match &r.iron_man {
        None => o.push_str("ironMan null\n"),
        Some(m) => {
            let _ = writeln!(o, "ironMan {} {} {}", m.mode, m.restriction, m.hc_death);
        }
    }
    for f in &r.friends {
        let _ = writeln!(o, "friend {} {} {}", f.hash, escape(Some(&f.name)), escape(f.former_name.as_deref()));
    }
    for g in &r.ignores {
        let _ = writeln!(o, "ignore {} {}", g.hash, g.former_hash);
    }
    match &r.presets {
        None => o.push_str("presets null\n"),
        Some(list) => {
            let _ = writeln!(o, "presets {}", list.len());
            for p in list {
                let _ = writeln!(o, "preset {} {}", slots(&p.inventory), slots(&p.equipment));
            }
        }
    }
    let _ = writeln!(o, "expCaps {}", r.exp_caps.as_ref().map_or_else(|| "null".to_string(), |c| numbers(c)));
    let _ = writeln!(o, "accountVersion {}", r.account_version);
    let _ = writeln!(o, "accountBanned {}", r.account_banned);
    let f = &r.user_flags;
    let _ = writeln!(
        o,
        "userFlags {} {} {} {}",
        optional(f.mute_expires),
        optional(f.global_mute),
        optional(f.shadow_mute),
        f.map_hidden
    );
    let _ = writeln!(o, "recoveryChangeSet {}", r.recovery_change_set);
    o.push_str("end\n");
    o
}

struct Reader<'a> {
    lines: std::iter::Peekable<std::str::Lines<'a>>,
}

fn bad(what: &str) -> Fault {
    Fault::illegal_argument(format!("not a row's dump: {what}"))
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, Fault> {
    s.parse().map_err(|_| bad(s))
}

fn boolean(s: &str) -> Result<bool, Fault> {
    match s {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(bad(s)),
    }
}

fn list<T: std::str::FromStr>(s: &str) -> Result<Vec<T>, Fault> {
    if s == "-" {
        return Ok(Vec::new());
    }
    s.split(',').map(num).collect()
}

fn read_pairs(s: &str) -> Result<Vec<(i32, i32)>, Fault> {
    if s == "-" {
        return Ok(Vec::new());
    }
    s.split(',')
        .map(|e| {
            let (k, v) = e.split_once(':').ok_or_else(|| bad(e))?;
            Ok((num(k)?, num(v)?))
        })
        .collect()
}

fn read_slots(s: &str) -> Result<Vec<Slot>, Fault> {
    if s == "-" {
        return Ok(Vec::new());
    }
    s.split(';')
        .map(|e| {
            let p: Vec<&str> = e.split(':').collect();
            if p.len() != 5 {
                return Err(bad(e));
            }
            Ok(Slot {
                slot: num(p[0])?,
                id: num(p[1])?,
                amount: num(p[2])?,
                noted: boolean(p[3])?,
                wielded: boolean(p[4])?,
            })
        })
        .collect()
}

fn nullable<T: std::str::FromStr>(s: &str) -> Result<Option<T>, Fault> {
    if s == "null" { Ok(None) } else { num(s).map(Some) }
}

impl<'a> Reader<'a> {
    /// The rest of the next line, which starts with `name`.
    fn field(&mut self, name: &str) -> Result<&'a str, Fault> {
        let line = self.lines.next().ok_or_else(|| bad(name))?;
        line.strip_prefix(name).and_then(|r| r.strip_prefix(' ')).ok_or_else(|| bad(line))
    }

    /// The rests of the next lines that start with `name`.
    fn fields(&mut self, name: &str) -> Vec<&'a str> {
        let mut out = Vec::new();
        while let Some(rest) = self.lines.peek().and_then(|l| l.strip_prefix(name)).and_then(|r| r.strip_prefix(' ')) {
            out.push(rest);
            self.lines.next();
        }
        out
    }
}

fn text(s: &str) -> Result<String, Fault> {
    unescape(s)?.ok_or_else(|| bad(s))
}

/// [`dump`] undone: the row a dump holds.
pub fn parse(dump: &str) -> Result<CharacterRow, Fault> {
    let mut r = Reader { lines: dump.lines().peekable() };
    let id = num(r.field("id")?)?;
    let username = text(r.field("username")?)?;
    let password = text(r.field("password")?)?;
    let group_id = num(r.field("group")?)?;
    let (x, y) = r.field("tile")?.split_once(' ').ok_or_else(|| bad("tile"))?;
    let created_at = num(r.field("created")?)?;
    let last_login = num(r.field("lastLogin")?)?;
    let last_ip = text(r.field("lastIp")?)?;
    let fatigue = num(r.field("fatigue")?)?;
    let combat_style = num(r.field("combatStyle")?)?;
    let quest_points = num(r.field("questPoints")?)?;
    let level = list(r.field("level")?)?;
    let max_level = list(r.field("maxLevel")?)?;
    let xp = list(r.field("xp")?)?;
    let inventory = read_slots(r.field("inventory")?)?;
    let equipment = read_slots(r.field("equipment")?)?;
    let bank = read_slots(r.field("bank")?)?;
    let mut cache = CacheMap::new();
    for line in r.fields("cache") {
        let p: Vec<&str> = line.split(' ').collect();
        if p.len() != 3 {
            return Err(bad(line));
        }
        let value = cache_value(num(p[0])?, &text(p[2])?).ok_or_else(|| bad(line))?;
        cache.insert(JavaKey(text(p[1])?), value);
    }
    let quests = read_pairs(r.field("quests")?)?;
    let kills = read_pairs(r.field("kills")?)?;
    let a: Vec<&str> = r.field("appearance")?.split(' ').collect();
    let c: Vec<i32> = r.field("counts")?.split(' ').map(num).collect::<Result<_, _>>()?;
    let s: Vec<&str> = r.field("settings")?.split(' ').collect();
    if a.len() != 7 || c.len() != 3 || s.len() != 7 {
        return Err(bad("appearance, counts or settings"));
    }
    let iron = r.field("ironMan")?;
    let iron_man = if iron == "null" {
        None
    } else {
        let m: Vec<i32> = iron.split(' ').map(num).collect::<Result<_, _>>()?;
        if m.len() != 3 {
            return Err(bad(iron));
        }
        Some(IronMan { mode: m[0], restriction: m[1], hc_death: m[2] })
    };
    let mut friends = Vec::new();
    for line in r.fields("friend") {
        let p: Vec<&str> = line.split(' ').collect();
        if p.len() != 3 {
            return Err(bad(line));
        }
        friends.push(Friend { hash: num(p[0])?, name: text(p[1])?, former_name: unescape(p[2])? });
    }
    let mut ignores = Vec::new();
    for line in r.fields("ignore") {
        let (h, f) = line.split_once(' ').ok_or_else(|| bad(line))?;
        ignores.push(Ignore { hash: num(h)?, former_hash: num(f)? });
    }
    let count = r.field("presets")?;
    let presets = if count == "null" {
        None
    } else {
        let mut out = Vec::new();
        for _ in 0..num::<usize>(count)? {
            let (inv, eq) = r.field("preset")?.split_once(' ').ok_or_else(|| bad("preset"))?;
            out.push(Preset { inventory: read_slots(inv)?, equipment: read_slots(eq)? });
        }
        Some(out)
    };
    let caps = r.field("expCaps")?;
    let exp_caps = if caps == "null" { None } else { Some(list(caps)?) };
    let account_version = num(r.field("accountVersion")?)?;
    let account_banned = num(r.field("accountBanned")?)?;
    let f: Vec<&str> = r.field("userFlags")?.split(' ').collect();
    if f.len() != 4 {
        return Err(bad("userFlags"));
    }
    let shadow_mute = if f[2] == "null" { None } else { Some(boolean(f[2])?) };
    let user_flags = UserFlags {
        mute_expires: nullable(f[0])?,
        global_mute: nullable(f[1])?,
        shadow_mute,
        map_hidden: boolean(f[3])?,
    };
    let recovery_change_set = num(r.field("recoveryChangeSet")?)?;
    Ok(CharacterRow {
        id,
        username,
        password,
        group_id,
        x: num(x)?,
        y: num(y)?,
        created_at,
        last_login,
        last_ip,
        fatigue,
        combat_style,
        quest_points,
        level,
        max_level,
        xp,
        inventory,
        equipment,
        bank,
        cache,
        quests,
        kills,
        appearance: Appearance {
            hair_colour: num(a[0])?,
            top_colour: num(a[1])?,
            trouser_colour: num(a[2])?,
            skin_colour: num(a[3])?,
            head_sprite: num(a[4])?,
            body_sprite: num(a[5])?,
            male: boolean(a[6])?,
        },
        counts: Counts { pk_kills: c[0], pk_deaths: c[1], npc_kills: c[2] },
        settings: Settings {
            block_chat: num(s[0])?,
            block_private: num(s[1])?,
            block_trade: num(s[2])?,
            block_duel: num(s[3])?,
            camera_auto: boolean(s[4])?,
            one_mouse: boolean(s[5])?,
            sound_off: boolean(s[6])?,
        },
        iron_man,
        friends,
        ignores,
        presets,
        exp_caps,
        account_version,
        account_banned,
        user_flags,
        recovery_change_set,
        socials: Default::default(),
    })
}
