//! `MysqlImporterTest`'s accounts, seeded alike into either upstream database, for its port and the parity test.

use super::importer_test::accounts;
use super::upstream::{UpstreamDb, account, sql};
use fastrsc_prelogin::usernames::username_to_hash;

/// The round trip's accounts, seeded alike into either database: `ImporterTest`'s, then the edges below.
pub fn round_trip_accounts(db: &dyn UpstreamDb) {
    accounts(db);
    null_fields(db, 7);
    account(db, 8, "Null Group", ", group_id", ", NULL", &[]);
    big_bank(db, 9);
    unicode(db, 10);
    account(
        db,
        11,
        "Too Many",
        "",
        "",
        &sql(&[
            "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (9101, 10, 3000000000, 0, 0)",
            "INSERT INTO invitems (playerID, itemID, slot) VALUES (11, 9101, 0)",
        ]),
    );
}

/// NULL in every column of upstream's that allows one and the reader reads (core.sql:250-298 and the rest).
pub fn null_fields(db: &dyn UpstreamDb, id: i64) {
    let columns = ", x, y, fatigue, combatstyle, block_chat, block_private, block_trade, block_duel, cameraauto, onemouse, \
                   soundoff, haircolour, topcolour, trousercolour, skincolour, headsprite, bodysprite, male, login_date, \
                   login_ip, deaths, quest_points";
    account(
        db,
        id,
        "Null Fields",
        columns,
        &", NULL".repeat(22),
        &[
            format!("INSERT INTO quests (playerID, id, stage) VALUES ({id}, 3, NULL), ({id}, NULL, 2)"),
            format!("INSERT INTO npckills (npcID, playerID, killCount) VALUES (NULL, {id}, 5), (4, {id}, NULL)"),
            format!(
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
                 VALUES ({id}, 'Null Fields', NULL, NULL, NULL, NULL, 1691000000, NULL)"
            ),
            format!(
                "INSERT INTO player_recovery (playerID, username, question1, answer1, date_set, ip_set, previous_pass, \
                 earlier_pass) VALUES ({id}, 'Null Fields', 'q1', 'a1', 1690000000, NULL, NULL, NULL)"
            ),
            format!(
                "INSERT INTO player_change_recovery (playerID, username, question1, answer1, date_set, ip_set) VALUES ({id}, \
                 'Null Fields', 'n1', 'b1', 1699000000, NULL)"
            ),
            format!("INSERT INTO capped_experience (playerID) VALUES ({id})"),
            format!("INSERT INTO ironman (playerID) VALUES ({id})"),
        ],
    );
}

pub const BANK_SLOTS: i64 = 1_200;

/// A bank of 1,200 slots (add_bank_presets.sql sets bank_size to 2,000), the first stack at the most an int holds,
/// item ids past an int (2023_12_23_change_itemid_to_bigint.sql), written in reverse slot order; equipment ids past a
/// signed int, which equipped's `int(10) UNSIGNED` still holds (add_equipment_tab.sql).
pub fn big_bank(db: &dyn UpstreamDb, id: i64) {
    let mut statuses = String::from("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES ");
    let mut bank = String::from("INSERT INTO bank (playerID, itemID, slot) VALUES ");
    for i in (0..BANK_SLOTS).rev() {
        let item = 5_000_000_000_i64 + i;
        let amount: i64 = if i == 0 { i64::from(i32::MAX) } else { 1 + i * 1_000_003 };
        let sep = if i == BANK_SLOTS - 1 { "" } else { ", " };
        statuses.push_str(&format!(
            "{sep}({item}, {}, {amount}, {}, 0)",
            1 + i * 7 % 1290,
            if i % 5 == 0 { 1 } else { 0 }
        ));
        bank.push_str(&format!("{sep}({id}, {item}, {i})"));
    }
    let mut inv = String::from("INSERT INTO invitems (playerID, itemID, slot) VALUES ");
    let mut inv_statuses = String::from("INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES ");
    for i in 0..30_i64 {
        let item = 5_000_100_000_i64 + i;
        let sep = if i == 0 { "" } else { ", " };
        inv.push_str(&format!("{sep}({id}, {item}, {i})"));
        inv_statuses.push_str(&format!(
            "{sep}({item}, {}, {}, 0, 0)",
            if i == 0 { 10 } else { 20 + i },
            if i == 0 { 1_000_000 } else { 1 }
        ));
    }
    account(
        db,
        id,
        "Big Bank",
        "",
        "",
        &[
            statuses,
            bank,
            inv_statuses,
            inv,
            "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded) VALUES (4000000000, 104, 1, 0, 1), \
             (4000000001, 62, 1, 0, 1)"
                .to_string(),
            format!("INSERT INTO equipped (playerID, itemID) VALUES ({id}, 4000000001), ({id}, 4000000000)"),
        ],
    );
}

/// Text past ASCII: two- and three-byte UTF-8, which a utf8 (utf8mb3) column holds, in every text column it can
/// reach.
pub fn unicode(db: &dyn UpstreamDb, id: i64) {
    account(
        db,
        id,
        "Unicode",
        ", former_name",
        ", 'Unicode Old'",
        &[
            format!(
                "INSERT INTO player_contact_details (playerID, username, fullname, zipCode, country, email, date_modified, ip) \
                 VALUES ({id}, 'Unicode', 'Zoë Ångström', 'AT-1010', 'Österreich', 'zoë@example.com', 1691000000, '1.2.3.6')"
            ),
            format!(
                "INSERT INTO player_recovery (playerID, username, question1, answer1, question2, answer2, question3, answer3, \
                 date_set, ip_set) VALUES ({id}, 'Unicode', '¿Dónde naciste?', 'a1', '你在哪里出生', 'a2', 'Grüße ☕', 'a3', \
                 1690000000, '1.2.3.4')"
            ),
            format!(
                "INSERT INTO former_names (dbid, playerId, formerName, changeType, time, whoChanged, reason) VALUES (2, {id}, \
                 'Unicode Old', 0, 1650000000, 'Unicode', 'renamed: café ☕')"
            ),
            format!(
                "INSERT INTO player_cache (playerID, type, `key`, value) VALUES ({id}, 1, 'note', 'Grüße ☕ 你好')"
            ),
            format!(
                "INSERT INTO friends (playerID, friend, friendName, friendFormerName) VALUES ({id}, {}, 'Zoe', 'Zoë')",
                username_to_hash("Zoe")
            ),
        ],
    );
}
