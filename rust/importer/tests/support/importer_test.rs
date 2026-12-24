//! `ImporterTest`'s statics, which the other test classes share: the realms' stand-in shapes, the accounts every
//! importer test reads, the policies, and the queries over the deployment's rows.

use super::pg::{KIMCHI, RADIUM};
use super::upstream::{UpstreamDb, account};
use fastrsc_importer::{ImportPolicy, MarketDecision, Realm, import_policy};
use fastrsc_prelogin::usernames::username_to_hash;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const AUTHENTIC_SKILLS: [&str; 18] = [
    "attack",
    "defense",
    "strength",
    "hits",
    "ranged",
    "prayer",
    "magic",
    "cooking",
    "woodcut",
    "fletching",
    "fishing",
    "firemaking",
    "crafting",
    "smithing",
    "mining",
    "herblaw",
    "agility",
    "thieving",
];

/// A stand-in for the item definitions' wield positions: a bronze helmet on the head, a dagger in the weapon hand.
pub fn wield(id: i32) -> i32 {
    match id {
        104 => 0,
        62 => 4,
        _ => -1,
    }
}

/// A stand-in for the item definitions: ids below 1,500 defined, coins (10) and air runes (33) stacking.
pub fn defined(id: i32) -> bool {
    (0..1500).contains(&id)
}

pub fn stacks(id: i32) -> bool {
    id == 10 || id == 33
}

pub const EXPORTED: i64 = 1_700_000_000_000;
/// A members world's bank without custom banks (World.java:147).
pub const BANK_SIZE: i32 = 192;

/// Every character's items, a row each, for a FROM clause: username, character_id, container (0 inventory, 1
/// equipment, 2 bank), slot, item_id, amount, noted.
pub const ITEMS: &str = "(SELECT a.username, c.id AS character_id, 0 AS container, s.ord - 1 AS slot, s.item_id, s.amount, s.noted \
     FROM characters c JOIN accounts a ON a.id = c.account_id, \
     unnest(c.inv_item, c.inv_amount, c.inv_noted) WITH ORDINALITY s(item_id, amount, noted, ord) \
     UNION ALL SELECT a.username, c.id, 1, s.slot, s.item_id, s.amount, s.noted FROM characters c JOIN accounts a ON a.id = c.account_id, \
     unnest(c.eq_slot, c.eq_item, c.eq_amount, c.eq_noted) s(slot, item_id, amount, noted) \
     UNION ALL SELECT a.username, c.id, 2, s.ord - 1, s.item_id, s.amount, s.noted FROM characters c JOIN accounts a ON a.id = c.account_id \
     JOIN character_banks b ON b.character_id = c.id, unnest(b.item, b.amount, b.noted) WITH ORDINALITY s(item_id, amount, noted, ord))";

/// Every preset's filled slots, a row each, for a FROM clause: character_id, preset, container, slot, item_id,
/// amount, noted.
pub const PRESETS: &str = "(SELECT p.character_id, p.preset, 0 AS container, s.slot, s.item_id, s.amount, s.noted FROM character_presets p, \
     unnest(p.inv_slot, p.inv_item, p.inv_amount, p.inv_noted) s(slot, item_id, amount, noted) \
     UNION ALL SELECT p.character_id, p.preset, 1, s.slot, s.item_id, s.amount, s.noted FROM character_presets p, \
     unnest(p.eq_slot, p.eq_item, p.eq_amount, p.eq_noted) s(slot, item_id, amount, noted))";

/// How many accounts hold a ban or a mute: a ban's end and the mutes are on its user's row.
pub const SANCTIONED: &str = "SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id \
     WHERE u.banned_until_ms <> 0 OR u.mute_until_ms IS NOT NULL OR u.global_mute_until_ms IS NOT NULL OR u.shadow_mute IS NOT NULL \
     OR u.map_hidden";

pub fn realms() -> HashMap<String, Realm> {
    realms_recovering(true)
}

/// `realms(accountRecovery)`: both realms' `account_recovery`.
pub fn realms_recovering(account_recovery: bool) -> HashMap<String, Realm> {
    let mut cabbage: Vec<String> = AUTHENTIC_SKILLS.iter().map(|s| s.to_string()).collect();
    cabbage.push("runecraft".to_string());
    cabbage.push("harvesting".to_string());
    let authentic: Vec<String> = AUTHENTIC_SKILLS.iter().map(|s| s.to_string()).collect();
    HashMap::from([
        (RADIUM.to_string(), realm(authentic, false, false, account_recovery)),
        (KIMCHI.to_string(), realm(cabbage, true, true, account_recovery)),
    ])
}

/// `presets`: whether the realm keeps bank presets, as Cabbage's conf does and Uranium's does not; `auction_house`:
/// whether it has one, as Cabbage's conf does and the Radium realm's does not; `account_recovery`: whether its worlds
/// keep recovery questions and contact details, upstream's unless set.
pub fn realm(skills: Vec<String>, presets: bool, auction_house: bool, account_recovery: bool) -> Realm {
    let level = (0..skills.len()).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..skills.len()).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    Realm {
        skills,
        start_level: level,
        start_xp: xp,
        wield_position: Arc::new(wield),
        name_can_contain_mod: false,
        name_can_equal_global: false,
        max_bank_size: BANK_SIZE,
        bank_presets: presets,
        item_defined: Arc::new(defined),
        stackable: Arc::new(stacks),
        auction_house,
        account_recovery,
    }
}

pub fn authentic() -> Vec<String> {
    AUTHENTIC_SKILLS.iter().map(|s| s.to_string()).collect()
}

/// Zezima, a well-played account touching every table the importer reads.
pub fn zezima(db: &dyn UpstreamDb, id: i64) {
    let lynx = username_to_hash("Lynx Titan");
    let spammer = username_to_hash("spammer");
    account(
        db,
        id,
        "Zezima",
        ", former_name, group_id, x, y, fatigue, combatstyle, block_private, cameraauto, haircolour, male, login_date, \
         login_ip, kills, deaths, npc_kills, quest_points",
        ", 'Zez', 10, 120, 640, 7500, 2, 1, 0, 5, 0, 1700000000, '1.2.3.4', 3, 4, 55, 12",
        &[
            format!("UPDATE curstats SET attack = 40, hits = 33, harvesting = 9 WHERE playerID = {id}"),
            format!("UPDATE maxstats SET attack = 41, hits = 35, harvesting = 9 WHERE playerID = {id}"),
            format!("UPDATE experience SET attack = 150000, hits = 90000, harvesting = 1200 WHERE playerID = {id}"),
            "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9001, 10, 25000, 0, 0), (9002, 546, 7, 1, 0), \
             (9003, 104, 1, 0, 1), (9004, 62, 1, 0, 1), (9005, 20, 1, 0, 0), (9006, 33, 400, 0, 0)"
                .to_string(),
            format!("INSERT INTO invitems (playerID, itemID, slot) VALUES ({id}, 9002, 1), ({id}, 9001, 0)"),
            format!("INSERT INTO equipped (playerID, itemID) VALUES ({id}, 9003), ({id}, 9004)"),
            format!("INSERT INTO bank (playerID, itemID, slot) VALUES ({id}, 9006, 1), ({id}, 9005, 0)"),
            format!(
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES ({id}, 0, 'tutorial', '1'), ({id}, 3, \
                 'last_spell_cast', '123456789'), ({id}, 2, 'setting_block_global_friend', 'false'), ({id}, 1, \
                 'death_location', 'lumbridge')"
            ),
            format!("INSERT INTO quests (playerID, id, stage) VALUES ({id}, 7, 3), ({id}, 2, -1), ({id}, 15, 1)"),
            format!("INSERT INTO npckills (npcID, playerID, killCount) VALUES (11, {id}, 4), (3, {id}, 20)"),
            format!(
                "INSERT INTO friends (playerID, friend, friendName, friendFormerName) VALUES ({id}, {lynx}, 'Lynx Titan', '')"
            ),
            format!("INSERT INTO ignores (playerID, `ignore`, ignoreFormer) VALUES ({id}, {spammer}, 0)"),
            format!(
                "INSERT INTO ironman (playerID, iron_man, iron_man_restriction, hc_ironman_death) VALUES ({id}, 1, 0, 0)"
            ),
            format!(
                "INSERT INTO former_names (dbid, playerId, formerName, changeType, time, whoChanged, reason) VALUES (1, {id}, \
                 'Zez', 1, 1650000000, 'Zezima', 'wanted a new one')"
            ),
            format!("INSERT INTO capped_experience (playerID, attack) VALUES ({id}, 1650000001)"),
            format!(
                "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, \
                 question4, answer4, question5, answer5, date_set, ip_set, previous_pass) VALUES ({id}, 'Zezima', 'q1', 'a1', \
                 'q2', 'a2', 'q3', 'a3', 'q4', 'a4', 'q5', 'a5', 1690000000, '1.2.3.4', '$2y$10$prev')"
            ),
            format!(
                "INSERT INTO player_change_recovery (playerID, username, question1, answer1, question2, answer2, question3, \
                 answer3, question4, answer4, question5, answer5, date_set, ip_set) VALUES ({id}, 'Zezima', 'n1', 'b1', 'n2', \
                 'b2', 'n3', 'b3', 'n4', 'b4', 'n5', 'b5', 1699000000, '1.2.3.5')"
            ),
            format!(
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
                 VALUES ({id}, 'Zezima', 'Zez Ima', 'AB1', 'Land', 'z@example.com', 1691000000, '1.2.3.6')"
            ),
            format!(
                "INSERT INTO recovery_attempts (playerID, username, time, ip, dbid) VALUES ({id}, 'Zezima', 1692000000, \
                 '/1.2.3.7:5', 40), ({id}, 'Zezima', 1693000000, '/1.2.3.7:6', 41)"
            ),
            format!("UPDATE players SET lastRecoveryTryId = 41 WHERE id = {id}"),
            format!(
                "INSERT INTO player_security_changes (playerID, eventAlias, date, ip, message) VALUES ({id}, 'pass_change', \
                 1689000000, '1.2.3.4', 'From: $2y$10$earlier, To: $2y$10$prev'), ({id}, 'recovery_change', 1689500000, \
                 '1.2.3.4', 'Added questions/answers {{(q1,$2y$10$h1), (q2,$2y$10$h2), (q3,$2y$10$h3), (q4,$2y$10$h4), \
                 (q5,$2y$10$h5), }}'), ({id}, 'recovery_change', 1690000000, '1.2.3.4', 'Added questions/answers {{Zezima}}'), \
                 ({id}, 'recovery_change', 1690500000, '1.2.3.4', 'Player canceled pending request'), ({id}, \
                 'contact_change', 1691000000, '1.2.3.6', ''), ({id}, 'pass_change', 1693000000, '/1.2.3.7:6', \
                 '(@Recovery) From: $2y$10$prev, To: $2y$10$recovered')"
            ),
        ],
    );
}

/// The accounts every importer test reads: Zezima; a ban, a staff group, auction rows and a mute, each refused or
/// ignored by its rule; and one whose name a registration holds (`taken_name`).
pub fn accounts(db: &dyn UpstreamDb) {
    zezima(db, 1);
    account(db, 2, "Banned Guy", ", banned", ", '-1'", &[]);
    account(db, 3, "Old Admin", ", group_id", ", 1", &[]);
    account(
        db,
        4,
        "Seller",
        "",
        "",
        &[
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, time) \
             VALUES (546, 10, 10, 500, 4, 'Seller', '', '1690000000')"
                .to_string(),
            "INSERT INTO expired_auctions (playerID, item_id, item_amount, time, explanation) VALUES (4, 10, 99, '1690000001', 'expired')"
                .to_string(),
        ],
    );
    account(db, 5, "Taken Name", "", "", &[]);
    account(
        db,
        6,
        "Was Muted",
        ", muted, offences",
        ", '1800000000000', 3",
        &["INSERT INTO player_cache (playerID, type, `key`, value) VALUES (6, 3, 'mute_expires', '1800000000000'), \
           (6, 3, 'global_mute', '-1'), (6, 2, 'shadow_mute', 'true'), (6, 0, 'tutorial', '1')"
            .to_string()],
    );
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// A policy mapping each source of `pairs` to its realm, the rest of it the default.
pub fn mapping(pairs: &[(&str, &str)]) -> Arc<dyn ImportPolicy> {
    import_policy::builder().realms(&map(pairs)).build()
}

pub fn uranium() -> Arc<dyn ImportPolicy> {
    mapping(&[("uranium", RADIUM)])
}

/// [`uranium`] with the auction house returned to the bank.
pub fn banked() -> Arc<dyn ImportPolicy> {
    import_policy::builder().realms(&map(&[("uranium", RADIUM)])).market(MarketDecision::Bank).build()
}

/// `ImportPolicy.configured` over `pairs` and the properties `props`.
pub fn configured(pairs: &[(&str, &str)], props: &[(&str, &str)]) -> Result<Arc<dyn ImportPolicy>, String> {
    let text: String = props.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    import_policy::configured(&map(pairs), &fastrsc_java::properties::Properties::load(&text).expect("the properties"))
}

/// Presets written as upstream's save writes them (GameDatabase.java:895-948), with the realm's stand-in definitions:
/// the inventory's hex, '/', the equipment's. Each item is slot, id, amount, noted.
pub fn preset_hex(inventory: &[[i32; 4]], equipment: &[[i32; 4]]) -> String {
    format!("{}/{}", hex(&preset_bytes(inventory, 30, true)), hex(&preset_bytes(equipment, 14, false)))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Per slot -1, or the id in two bytes, the noted byte (the inventory's alone) and the amount of a stack or a note.
fn preset_bytes(items: &[[i32; 4]], slots: i32, inventory: bool) -> Vec<u8> {
    let mut d = Vec::new();
    for i in 0..slots {
        let Some(it) = items.iter().find(|x| x[0] == i) else {
            d.push(0xff);
            continue;
        };
        d.extend_from_slice(&(it[1] as u16).to_be_bytes());
        let noted = inventory && it[3] == 1;
        if inventory {
            d.push(u8::from(noted));
        }
        if stacks(it[1]) || noted {
            d.extend_from_slice(&it[2].to_be_bytes());
        }
    }
    d
}

/// An account with bank presets as upstream's servers leave them: slot 0's as a SQLite server writes it, hex text in
/// apostrophes, by upstream's own statement (bank_presets.xml:7-8, NamedParameterQuery.java:84-85), unless `blobs`;
/// slot 1's as a MySQL server does, a BLOB; and a row of a slot past the two presets, which no load can read. Slot 0
/// loads coins, three noted swordfish and a dagger, and wears a helmet and the dagger; slot 1 loads air runes.
pub fn presetter(db: &dyn UpstreamDb, id: i64, username: &str, blobs: bool) {
    let zero = preset_hex(&[[0, 10, 5000, 0], [2, 546, 3, 1], [5, 62, 1, 0]], &[[0, 104, 1, 0], [4, 62, 1, 0]]);
    let zero: Vec<&str> = zero.split('/').collect();
    let one = preset_hex(&[[29, 33, 250, 0]], &[]);
    let one: Vec<&str> = one.split('/').collect();
    let past = preset_hex(&[], &[]);
    let past: Vec<&str> = past.split('/').collect();
    let first =
        if blobs { format!("X'{}', X'{}'", zero[0], zero[1]) } else { format!("\"'{}'\", \"'{}'\"", zero[0], zero[1]) };
    account(
        db,
        id,
        username,
        "",
        "",
        &[format!(
            "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES ({id}, 0, {first}), ({id}, 1, X'{}', \
             X'{}'), ({id}, 5, X'{}', X'{}')",
            one[0], one[1], past[0], past[1]
        )],
    );
}

/// The presets [`presetter`] carries, as character_presets rows: preset, container, slot, item, amount, noted.
pub const PRESETTER_ROWS: [&str; 6] = [
    "0 0 0 10 5000 false",
    "0 0 2 546 3 true",
    "0 0 5 62 1 false",
    "0 1 0 104 1 false",
    "0 1 4 62 1 false",
    "1 0 29 33 250 false",
];

pub fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}
