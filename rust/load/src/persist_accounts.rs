//! `PersistAccounts`: the persistence bench's accounts, one [`CharacterRow`] each, the same rows for both stores: a
//! played character's size rather than a new one's. Skills at varied levels; 20 to 28 inventory items, four of them
//! worn (a world without the equipment tab keeps worn items in the inventory, flagged), a few stacks; a bank of 50 to
//! 190 items; about twenty cache keys; a dozen quest stages; a handful of kill counts; three friends among the other
//! accounts. Each stands at a town's banker or man, logged in once already.

use crate::error::Res;
use crate::seed;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::sql::P;
use fastrsc_backbone::store::CacheKeys;
use fastrsc_backbone::store::pg_character_store;
use fastrsc_java::SplittableRandom;
use fastrsc_prelogin::usernames::username_to_hash;
use fastrsc_server::login::skill_table::{self, SkillTable};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_row::{
    Appearance, CacheMap, CharacterRow, Counts, Friend, JavaKey, Settings, Slot,
};
use fastrsc_server::persist::character_store::UserFlags;
use fastrsc_world::defs::ItemDef;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub const PREFIX: &str = "pb";

/// The ground-floor spawn tiles of the bankers (95, 268) and men (11), the bench's homes.
pub fn homes(data_root: &Path) -> Res<Vec<[i32; 2]>> {
    let json = std::fs::read_to_string(data_root.join("conf/server/defs/locs/NpcLocs.json"))?;
    let entry = fastrsc_java::regex::Pattern::compile(
        "\"id\":\\s*(\\d+),\\s*\"start\":\\s*\\{\\s*\"X\":\\s*(\\d+),\\s*\"Y\":\\s*(\\d+)",
    )?;
    let mut out = Vec::new();
    let mut m = entry.matcher(&json);
    while m.find()? {
        let id = fastrsc_java::number::parse_int(m.group(1)?.unwrap_or(""), 10)?;
        let y = fastrsc_java::number::parse_int(m.group(3)?.unwrap_or(""), 10)?;
        if (id == 95 || id == 268 || id == 11) && y < 944 {
            out.push([fastrsc_java::number::parse_int(m.group(2)?.unwrap_or(""), 10)?, y]);
        }
    }
    Ok(out)
}

/// Pools of item ids by how a row may hold them.
pub struct Pools {
    pub stackable: Vec<i32>,
    pub single: Vec<i32>,
    pub wearable: Vec<ItemDef>,
}

impl Pools {
    pub fn of(items: &[ItemDef]) -> Pools {
        let mut stackable = Vec::new();
        let mut single = Vec::new();
        let mut wearable = Vec::new();
        for d in items {
            if d.name.as_deref().is_none_or(fastrsc_java::string::is_blank) || d.is_untradable {
                continue;
            }
            if d.is_stackable {
                stackable.push(d.id);
            } else if d.is_wearable {
                wearable.push(d.clone());
            } else {
                single.push(d.id);
            }
        }
        Pools { stackable, single, wearable }
    }
}

pub fn rows(
    count: i32,
    hash: &str,
    homes: &[[i32; 2]],
    skills: &SkillTable,
    pools: &Pools,
    seed: i64,
) -> Vec<CharacterRow> {
    let mut out = Vec::with_capacity(count.max(0) as usize);
    for i in 0..count {
        let home = homes[i as usize % homes.len()];
        out.push(row(i, count, hash, home, skills, pools, SplittableRandom::new(seed * 1_000_003 + i64::from(i))));
    }
    out
}

pub fn name(i: i32) -> String {
    format!("{PREFIX}{i}")
}

/// A row as `CharacterRow`'s constructor without experience caps makes it: the caps unknown, the account's version,
/// ban, flags and recovery change at their defaults.
#[allow(clippy::too_many_arguments)]
pub fn character_row(
    id: i64,
    username: &str,
    password: &str,
    group_id: i32,
    x: i32,
    y: i32,
    quest_points: i32,
    level: Vec<i32>,
    max_level: Vec<i32>,
    xp: Vec<i64>,
    inventory: Vec<Slot>,
    bank: Vec<Slot>,
    cache: CacheMap,
    quests: Vec<(i32, i32)>,
    kills: Vec<(i32, i32)>,
    counts: Counts,
    friends: Vec<Friend>,
) -> CharacterRow {
    CharacterRow {
        id,
        username: username.to_string(),
        password: password.to_string(),
        group_id,
        x,
        y,
        created_at: 0,
        last_login: 1,
        last_ip: "127.0.0.1".to_string(),
        fatigue: 0,
        combat_style: 0,
        quest_points,
        level,
        max_level,
        xp,
        inventory,
        equipment: Vec::new(),
        bank,
        cache,
        quests,
        kills,
        appearance: APPEARANCE,
        counts,
        settings: Settings::DEFAULT,
        iron_man: None,
        friends,
        ignores: Vec::new(),
        presets: None,
        exp_caps: None,
        account_version: 0,
        account_banned: 0,
        user_flags: UserFlags::NONE,
        recovery_change_set: 0,
        socials: Default::default(),
    }
}

pub const APPEARANCE: Appearance = Appearance {
    hair_colour: 2,
    top_colour: 8,
    trouser_colour: 14,
    skin_colour: 0,
    head_sprite: 1,
    body_sprite: 2,
    male: true,
};

fn slot(slot: usize, id: i32, amount: i32, wielded: bool) -> Slot {
    Slot { slot: slot as i32, id, amount, noted: false, wielded }
}

fn row(
    i: i32,
    count: i32,
    hash: &str,
    home: [i32; 2],
    skills: &SkillTable,
    pools: &Pools,
    mut r: SplittableRandom,
) -> CharacterRow {
    let n = skills.count();
    let mut level = vec![0i32; n];
    let mut xp = vec![0i64; n];
    for s in 0..n {
        let l = if s == skill_table::HITS { r.next_int_range(10, 90) } else { r.next_int_range(1, 80) };
        level[s] = l;
        xp[s] = i64::from(skill_table::experience_for_level(l).max(if s == skill_table::HITS {
            skill_table::NEW_HITS_XP
        } else {
            0
        }));
    }
    let mut inventory: Vec<Slot> = Vec::new();
    let mut used_masks: i64 = 0;
    let mut used_slots: HashSet<i32> = HashSet::new();
    let mut tries = 0;
    while tries < 400 && inventory.len() < 4 {
        tries += 1;
        let d = &pools.wearable[r.next_int_bound(pools.wearable.len() as i32) as usize];
        let req = if d.required_skill_index >= 0 && (d.required_skill_index as usize) < n {
            level[d.required_skill_index as usize]
        } else {
            99
        };
        if d.required_level > req
            || used_slots.contains(&d.worn_item_index)
            || (used_masks & i64::from(d.wearable_id)) != 0
            || d.is_female_only
        {
            continue;
        }
        used_slots.insert(d.worn_item_index);
        used_masks |= i64::from(d.wearable_id);
        inventory.push(slot(inventory.len(), d.id, 1, true));
    }
    let stacks = r.next_int_range(2, 5);
    for k in 0..stacks {
        let id = if k == 0 { 10 } else { pools.stackable[r.next_int_bound(pools.stackable.len() as i32) as usize] };
        if inventory.iter().any(|s| s.id == id) {
            continue;
        }
        let amount = r.next_int_range(1, 50_000);
        inventory.push(slot(inventory.len(), id, amount, false));
    }
    let target = r.next_int_range(20, 29) as usize;
    while inventory.len() < target {
        let id = pools.single[r.next_int_bound(pools.single.len() as i32) as usize];
        inventory.push(slot(inventory.len(), id, 1, false));
    }
    let mut bank: Vec<Slot> = Vec::new();
    let banked = r.next_int_range(50, 191) as usize;
    let mut in_bank: HashSet<i32> = HashSet::new();
    while bank.len() < banked {
        let id = match r.next_int_bound(3) {
            0 => pools.stackable[r.next_int_bound(pools.stackable.len() as i32) as usize],
            1 => pools.wearable[r.next_int_bound(pools.wearable.len() as i32) as usize].id,
            _ => pools.single[r.next_int_bound(pools.single.len() as i32) as usize],
        };
        if in_bank.insert(id) {
            let amount = r.next_int_range(1, 5000);
            bank.push(slot(bank.len(), id, amount, false));
        }
    }
    let mut cache = CacheMap::new();
    let keys = r.next_int_range(16, 25);
    for k in 0..keys {
        let key = format!("pb_key_{k}");
        let v = match k % 4 {
            0 => CacheValue::Int(r.next_int_range(0, 1000)),
            1 => CacheValue::Str(format!("value {}", r.next_int_bound(1000))),
            2 => CacheValue::Bool(r.next_boolean()),
            _ => CacheValue::Long(r.next_long_range(0, 1 << 40)),
        };
        cache.insert(JavaKey(key), v);
    }
    let mut quests: Vec<(i32, i32)> = Vec::new();
    let mut done = 0;
    while quests.len() < 12 {
        let q = r.next_int_range(0, 50);
        if quests.iter().any(|e| e.0 == q) {
            continue;
        }
        let stage = if r.next_int_bound(4) == 0 { -1 } else { r.next_int_range(1, 7) };
        quests.push((q, stage));
        if stage == -1 {
            done += 1;
        }
    }
    let mut kills: BTreeMap<i32, i32> = BTreeMap::new();
    for _ in 0..5 {
        let npc = r.next_int_range(0, 300);
        let n = r.next_int_range(1, 2000);
        kills.insert(npc, n);
    }
    let mut friends: Vec<Friend> = Vec::new();
    let mut k = 0;
    while k < 3 && count > 4 {
        k += 1;
        let j = r.next_int_bound(count);
        let f = name(j);
        if j == i || friends.iter().any(|x| x.name == f) {
            continue;
        }
        friends.push(Friend { hash: username_to_hash(&f), name: f, former_name: Some(String::new()) });
    }
    let npc_kills = kills.values().sum();
    character_row(
        0,
        &name(i),
        hash,
        10,
        home[0],
        home[1],
        done * 2,
        level.clone(),
        level,
        xp,
        inventory,
        bank,
        cache,
        quests,
        kills.into_iter().collect(),
        Counts { pk_kills: 0, pk_deaths: 0, npc_kills },
        friends,
    )
}

/// One more row: an administrator who can issue upstream's `::shutdown` (Admins.java:87, :877-889).
pub fn admin(hash: &str, home: [i32; 2], skills: &SkillTable) -> CharacterRow {
    let level = skills.min_levels.clone();
    character_row(
        0,
        &format!("{PREFIX}admin"),
        hash,
        1,
        home[0],
        home[1],
        0,
        level.clone(),
        level,
        CharacterRow::xp(&skills.new_xp()),
        Vec::new(),
        Vec::new(),
        CacheMap::new(),
        Vec::new(),
        Vec::new(),
        Counts { pk_kills: 0, pk_deaths: 0, npc_kills: 0 },
        Vec::new(),
    )
}

/// Into a deployment's Postgres, its schema migrated: the realm, then each account with its free session and its
/// character in the realm, as `PgCharacterStore`'s inserts write them.
pub fn postgres(url: &str, user: &str, realm: &str, rows: &[CharacterRow]) -> Res<()> {
    let db = Database::open(Config::of_url(url, user, Some(""), "bench seed")?)?;
    let done = (|| -> Res<()> {
        let mut c = seed::connect(url, user)?;
        let keys = CacheKeys::new(db.clone());
        c.set_auto_commit(false)?;
        c.update("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING", &[P::str(realm)])?;
        let realm_id = pg_character_store::realm_id(&mut c, realm)?;
        let mut n = 0;
        for row in rows {
            let account = pg_character_store::insert_account(
                &mut c,
                &row.username,
                username_to_hash(&row.username),
                &row.password,
                row.group_id,
                0,
                "127.0.0.1",
            )?;
            pg_character_store::insert_character(&mut c, account, realm_id, row, true, &keys)?;
            n += 1;
            if n % 200 == 0 {
                c.commit()?;
            }
        }
        c.commit()?;
        Ok(())
    })();
    db.close();
    done
}

/// `r` with the id `id`.
pub fn with_id(r: &CharacterRow, id: i64) -> CharacterRow {
    CharacterRow {
        id,
        exp_caps: None,
        account_version: 0,
        account_banned: 0,
        user_flags: UserFlags::NONE,
        recovery_change_set: 0,
        socials: Default::default(),
        ..r.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: i32, name: &str) -> ItemDef {
        ItemDef { id, name: Some(name.into()), ..ItemDef::default() }
    }

    fn pools() -> Pools {
        let mut items = Vec::new();
        for id in 0..400 {
            let mut d = item(id, &format!("item {id}"));
            match id % 4 {
                0 => d.is_stackable = true,
                1 => {
                    d.is_wearable = true;
                    d.worn_item_index = id % 9;
                    d.wearable_id = 1 << (id % 9);
                    d.required_skill_index = -1;
                }
                _ => {}
            }
            items.push(d);
        }
        items.push(item(400, " "));
        items.push(ItemDef { is_untradable: true, ..item(401, "untradable") });
        items.push(ItemDef { name: None, ..item(402, "") });
        Pools::of(&items)
    }

    fn skills() -> SkillTable {
        let names: Vec<&'static str> = vec!["Attack", "Defense", "Strength", "Hits", "Ranged"];
        SkillTable { names: names.clone(), short_names: names, min_levels: vec![1, 1, 1, 10, 1] }
    }

    #[test]
    fn pools_hold_the_tradable_named_items_by_kind() {
        let p = pools();
        assert_eq!(p.stackable, (0..400).step_by(4).collect::<Vec<_>>());
        assert_eq!(p.wearable.iter().map(|d| d.id).collect::<Vec<_>>(), (1..400).step_by(4).collect::<Vec<_>>());
        assert_eq!(p.single.len(), 200);
        assert!(!p.single.contains(&400) && !p.single.contains(&401) && !p.single.contains(&402));
    }

    #[test]
    fn rows_are_played_characters_the_same_for_the_same_seed() {
        let (p, s) = (pools(), skills());
        let homes = [[120, 650], [220, 450]];
        let a = rows(30, "hash", &homes, &s, &p, 1);
        assert_eq!(a, rows(30, "hash", &homes, &s, &p, 1));
        assert_ne!(a, rows(30, "hash", &homes, &s, &p, 2));
        for (i, r) in a.iter().enumerate() {
            assert_eq!(r.username, name(i as i32));
            assert_eq!([r.x, r.y], homes[i % 2]);
            assert!((20..=28).contains(&r.inventory.len()), "{}", r.inventory.len());
            assert!(r.inventory.iter().filter(|s| s.wielded).count() <= 4);
            assert!(r.inventory.iter().enumerate().all(|(k, s)| s.slot == k as i32));
            assert!((50..=190).contains(&r.bank.len()));
            let ids: HashSet<i32> = r.bank.iter().map(|s| s.id).collect();
            assert_eq!(ids.len(), r.bank.len());
            assert!((16..=24).contains(&r.cache.len()));
            assert_eq!(r.quests.len(), 12);
            assert_eq!(r.quest_points, 2 * r.quests.iter().filter(|q| q.1 == -1).count() as i32);
            assert!(r.kills.windows(2).all(|k| k[0].0 < k[1].0));
            assert_eq!(r.counts.npc_kills, r.kills.iter().map(|k| k.1).sum::<i32>());
            assert!(r.friends.len() <= 3 && r.friends.iter().all(|f| f.name != r.username));
            assert_eq!(r.xp[3], i64::from(skill_table::experience_for_level(r.level[3]).max(skill_table::NEW_HITS_XP)));
            assert_eq!(r.level, r.max_level);
            assert!(r.level[3] >= 10);
        }
        assert!(matches!(a[0].cache[&JavaKey("pb_key_1".into())], CacheValue::Str(ref v) if v.starts_with("value ")));
        assert!(matches!(a[0].cache[&JavaKey("pb_key_3".into())], CacheValue::Long(v) if (0..1 << 40).contains(&v)));
    }

    #[test]
    fn the_admin_and_a_copy_with_an_id() {
        let r = admin("hash", [1, 2], &skills());
        assert_eq!((r.username.as_str(), r.group_id, r.x, r.y), ("pbadmin", 1, 1, 2));
        assert_eq!(r.xp, vec![0, 0, 0, 4000, 0]);
        let mut odd = r.clone();
        odd.exp_caps = Some(vec![1]);
        odd.account_version = 3;
        let c = with_id(&odd, 77);
        assert_eq!((c.id, c.exp_caps, c.account_version), (77, None, 0));
    }

    #[test]
    fn homes_are_the_ground_floor_bankers_and_men() {
        let d = std::env::temp_dir().join(format!("fastrsc-persist-homes-{}", std::process::id()));
        std::fs::create_dir_all(d.join("conf/server/defs/locs")).expect("a test directory");
        std::fs::write(
            d.join("conf/server/defs/locs/NpcLocs.json"),
            r#"[{"id": 95, "start": {"X": 120, "Y": 650}}, {"id":11,"start":{"X":3,"Y":944}}, {"id": 268, "start": {"X": 7, "Y": 8}}, {"id": 12, "start": {"X": 1, "Y": 1}}]"#,
        )
        .expect("a test file");
        let h = homes(&d);
        std::fs::remove_dir_all(&d).expect("the test directory removed");
        assert_eq!(h.expect("homes"), vec![[120, 650], [7, 8]]);
    }
}
