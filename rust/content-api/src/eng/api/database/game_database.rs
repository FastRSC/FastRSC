//! `GameDatabase` (database/GameDatabase.java) as the world answers it: what staff commands read of a character
//! that may be offline, from the world's staff index.

use crate::api::database::game_database::GameDatabase;
use crate::api::database::struct_::linked_player::LinkedPlayer;
use crate::api::database::struct_::player_data::PlayerData;
use crate::api::database::struct_::player_friend::PlayerFriend;
use crate::api::database::struct_::player_ips::PlayerIps;
use crate::api::database::struct_::player_login_data::PlayerLoginData;
use crate::api::external::item_loc::ItemLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use crate::cx::{Cx, Statics};
use crate::eng::api::database::struct_::{
    LinkedPlayerObj, PlayerDataObj, PlayerFriendObj, PlayerIpsObj, PlayerLoginDataObj,
};
use crate::eng::handles;
use crate::eng::{engine, world};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::{Arr, List, Map};
use fastrsc_addresses::client_addresses;
use fastrsc_server::model::GameWorld;
use fastrsc_server::model::player::ItemRef;
use fastrsc_server::persist::character_row::Slot;
use fastrsc_server::persist::character_store::Flag;
use fastrsc_server::persist::{CharacterStore, Completion, StoreError, staff_index};
use fastrsc_server::sql_lane;
use fastrsc_server::staff::sanction_reach;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// `SQLUtils.escapeLikeParameter` (SQLUtils.java:4-6): `_` and `%` behind a backslash, which SQLite's `LIKE` reads
/// as a character.
fn escape_like(parameter: &str) -> String {
    parameter.replace('_', "\\_").replace('%', "\\%")
}

/// `queryCheckPlayerMute` (MySqlGameDatabase.java:2663-2683): the character's user's saved `mute_expires` (type 0)
/// or `global_mute`, `Integer.MIN_VALUE` without one.
pub fn game_database_query_check_player_mute(
    cx: &Cx,
    _this: GameDatabase,
    player_id: i32,
    mute_type: i32,
) -> Result<i64> {
    Ok(world(cx, |w| w.staff_index.by_id(i64::from(player_id)).and_then(|e| e.mute(mute_type)))
        .unwrap_or(i64::from(i32::MIN)))
}

/// `checkPlayerMute` (GameDatabase.java:1104-1106).
pub fn game_database_check_player_mute(cx: &Cx, this: GameDatabase, player_id: i32, mute_type: i32) -> Result<i64> {
    game_database_query_check_player_mute(cx, this, player_id, mute_type)
}

/// `playerIdFromUsername` (MySqlGameDatabase.java:149-161): `username like ?` escaped; the first by id, -1 for
/// none.
pub fn game_database_player_id_from_username(cx: &Cx, _this: GameDatabase, username: Option<&str>) -> Result<i32> {
    let pattern = escape_like(username.ok_or_else(Fault::null)?);
    Ok(world(cx, |w| w.staff_index.like(&pattern).map_or(-1, |e| e.id as i32)))
}

/// `queryCheckPlayerMutesByUsernames` (MySqlGameDatabase.java:2724-2760): `LOWER(p.username) IN (…)`, by the name
/// lowered; a name matching none, or a character with no such mute, is left out.
pub fn game_database_query_check_player_mutes_by_usernames(
    cx: &Cx,
    _this: GameDatabase,
    usernames: Option<List<String>>,
    mute_type: i32,
) -> Result<Map<String, i64>> {
    let out = Map::hash();
    let Some(usernames) = usernames else { return Ok(out) };
    let wanted: HashSet<String> =
        usernames.to_vec().iter().map(|u| staff_index::fold(&fastrsc_java::string::to_lower_case(u))).collect();
    if wanted.is_empty() {
        return Ok(out);
    }
    let muted: Vec<(String, i64)> = world(cx, |w| {
        w.staff_index
            .scan()
            .filter(|e| wanted.contains(&staff_index::fold(&e.username)))
            .filter_map(|e| e.mute(mute_type).map(|v| (fastrsc_java::string::to_lower_case(&e.username), v)))
            .collect()
    });
    for (name, v) in muted {
        out.put(name, v);
    }
    Ok(out)
}

/// `GameDatabaseException(GameDatabase.class, reason)` (GameDatabaseException.java:6-8).
fn database_exception(reason: &str) -> Fault {
    Fault::with(Throwable::GameDatabaseException, format!("GameDatabase: {reason}"))
}

/// `WorldDatabase.failure`: a store failure as upstream's database exception, its cause's message.
fn failure(e: StoreError) -> Fault {
    if matches!(e, StoreError::Unreachable(_)) {
        return fastrsc_server::Fault::from(e).into();
    }
    database_exception(&e.message())
}

/// The mute of `mute_type` (MySqlGameDatabase.java:2667-2671).
fn mute_key(mute_type: i32) -> Flag {
    if mute_type == 0 { Flag::MuteExpires } else { Flag::GlobalMute }
}

/// GameDatabase.java:1108-1127: a duration in minutes as the time it ends, -1 and 0 as given.
fn mute_end(w: &GameWorld, duration: i64) -> i64 {
    if duration != -1 && duration != 0 { w.wall_time().wrapping_add(duration.wrapping_mul(60000)) } else { duration }
}

/// `SqlLane.write` of the store's write `f` asks.
fn write(cx: &Cx, what: &str, f: impl FnOnce(&dyn CharacterStore) -> Completion<()>) -> Result<()> {
    engine(cx, |w| {
        let store = w.sql.store()?;
        let asked = f(&*store);
        sql_lane::write(w, asked, what)
    })
}

/// MySqlGameDatabase.java:381-392: `copyPassword`, `username = ?` as given.
pub fn game_database_query_copy_password(
    cx: &Cx,
    _this: GameDatabase,
    username: &str,
    hash: Option<&str>,
    _salt: Option<&str>,
) -> Result<()> {
    let hash = hash.ok_or_else(Fault::null)?;
    write(cx, "a copied password", |s| s.copy_password(hash, username))
}

/// MySqlGameDatabase.java:394-417: `username like ?`, the first by id; null for none. The account's password stays in
/// the store: `password` names the account whose password `queryCopyPassword` copies.
pub fn game_database_get_player_login_data(
    cx: &Cx,
    _this: GameDatabase,
    username: &str,
) -> Result<Option<PlayerLoginData>> {
    let Some(name) = world(cx, |w| w.staff_index.like(username).map(|e| e.username.clone())) else {
        return Ok(None);
    };
    Ok(Some(cx.content().heap.alloc(PlayerLoginDataObj { password: Some(name), salt: None })))
}

/// MySqlGameDatabase.java:543-600: the player's saved row. Only what no save of this session changes is read here,
/// from the world's player: its id, name, former name and creation date.
pub fn game_database_query_load_player_data_player(cx: &Cx, _this: GameDatabase, player: Player) -> Result<PlayerData> {
    let p = handles::player_id(player)?;
    let d = world(cx, |w| {
        let pl = w.player(p);
        PlayerDataObj {
            player_id: pl.database_id() as i32,
            username: Some(pl.username.clone()),
            former_name: Some(pl.former_name.clone()),
            creation_date: pl.created_at,
            ..PlayerDataObj::default()
        }
    });
    Ok(cx.content().heap.alloc(d))
}

/// `players.former_name` (MySqlQueries.java:95, :141): the identity's, which the deployment's account index holds, ""
/// for one never renamed (mysql/patches/2023_02_01_former_names.sql:15).
fn former_name(w: &GameWorld, username: &str) -> String {
    w.social.backbone.account(username).map_or_else(String::new, |a| a.former_name)
}

/// MySqlGameDatabase.java:605-660, player.xml:3-8 (`username like`, quotes doubled by NamedParameterQuery.java:85):
/// the first by id; null for none. No creation date is read there. The former name is the account's, from the
/// deployment's account index.
pub fn game_database_query_load_player_data(
    cx: &Cx,
    _this: GameDatabase,
    username: &str,
) -> Result<Option<PlayerData>> {
    let d = world(cx, |w| {
        let e = w.staff_index.like(username)?;
        Some(PlayerDataObj {
            player_id: e.id as i32,
            group_id: e.group_id,
            username: Some(e.username.clone()),
            total_level: e.total_level,
            login_date: e.login_date,
            former_name: Some(former_name(w, &e.username)),
            ..PlayerDataObj::default()
        })
    });
    Ok(d.map(|d| cx.content().heap.alloc(d)))
}

/// GameDatabase.java:1108-1113, MySqlGameDatabase.java:2686-2704.
pub fn game_database_insert_player_mute(
    cx: &Cx,
    _this: GameDatabase,
    player_id: i32,
    duration: i64,
    mute_type: i32,
) -> Result<()> {
    let (ids, end) = world(cx, |w| (by_id(w, player_id), mute_end(w, duration)));
    insert_mutes(cx, ids, end, mute_type)
}

/// GameDatabase.java:1122-1127, MySqlGameDatabase.java:2706-2722: an existing mute's end.
pub fn game_database_update_player_mute(
    cx: &Cx,
    _this: GameDatabase,
    player_id: i32,
    duration: i64,
    mute_type: i32,
) -> Result<()> {
    let (ids, end) = world(cx, |w| (by_id(w, player_id), mute_end(w, duration)));
    update_mutes(cx, ids, end, mute_type)
}

/// MySqlGameDatabase.java:2762-2790: `INSERT … SELECT` for each character `LOWER(username) IN (…)`.
pub fn game_database_query_batch_insert_player_mutes(
    cx: &Cx,
    _this: GameDatabase,
    usernames: Option<List<String>>,
    mute_expire_timestamp: i64,
    mute_type: i32,
) -> Result<()> {
    let Some(usernames) = usernames.filter(|u| !u.is_empty()) else { return Ok(()) };
    let ids = world(cx, |w| named(w, &usernames.to_vec()));
    insert_mutes(cx, ids, mute_expire_timestamp, mute_type)
}

/// MySqlGameDatabase.java:2792-2822, an `UPDATE … JOIN`: each existing mute's end.
pub fn game_database_batch_update_player_mutes(
    cx: &Cx,
    _this: GameDatabase,
    usernames: Option<List<String>>,
    mute_expire_timestamp: i64,
    mute_type: i32,
) -> Result<()> {
    let Some(usernames) = usernames.filter(|u| !u.is_empty()) else { return Ok(()) };
    let ids = world(cx, |w| named(w, &usernames.to_vec()));
    update_mutes(cx, ids, mute_expire_timestamp, mute_type)
}

/// The character of the id, as a list of none or one.
fn by_id(w: &GameWorld, player_id: i32) -> Vec<i64> {
    w.staff_index.by_id(i64::from(player_id)).map(|e| e.id).into_iter().collect()
}

/// The characters `LOWER(username) IN (…)` names, by id, the names lowered as Java lowers them.
fn named(w: &GameWorld, usernames: &[String]) -> Vec<i64> {
    let wanted: HashSet<String> =
        usernames.iter().map(|u| staff_index::fold(&fastrsc_java::string::to_lower_case(u))).collect();
    w.staff_index.scan().filter(|e| wanted.contains(&staff_index::fold(&e.username))).map(|e| e.id).collect()
}

fn insert_mutes(cx: &Cx, ids: Vec<i64>, value: i64, mute_type: i32) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let first = world(cx, |w| {
        for id in &ids {
            if let Some(e) = w.staff_index.by_id_mut(*id) {
                e.set_mute(mute_type, Some(value));
            }
        }
        w.staff_index.by_id(ids[0]).map(|e| e.username.clone()).unwrap_or_default()
    });
    write(cx, "a mute", |s| s.insert_mute(&first, ids, mute_key(mute_type), value))
}

fn update_mutes(cx: &Cx, entries: Vec<i64>, value: i64, mute_type: i32) -> Result<()> {
    let (first, ids) = world(cx, |w| {
        let first = entries.first().and_then(|id| w.staff_index.by_id(*id)).map(|e| e.username.clone());
        let mut ids = Vec::new();
        for id in &entries {
            if let Some(e) = w.staff_index.by_id_mut(*id)
                && e.mute(mute_type).is_some()
            {
                e.set_mute(mute_type, Some(value));
                ids.push(*id);
            }
        }
        (first.unwrap_or_default(), ids)
    });
    if ids.is_empty() {
        return Ok(());
    }
    write(cx, "a mute", |s| s.update_mute(&first, ids, mute_key(mute_type), value))
}

/// GameDatabase.java:464-482: the player kicked if online, the staff row, then
/// every character the name matches `LIKE`: escaped for a ban for good, as given otherwise, so a wildcard bans or
/// lifts every name it matches. The reply names the account whether or not one matched, as an update of no row
/// does. The ban's `offences + 1` has no column here.
///
/// Two more deliberate deviations (design §2, U43, U112). An unban leaves an online player playing, as
/// `banPlayersByUsernames` does; and the staff row names the banned player.
pub fn game_database_ban_player(
    cx: &Cx,
    _this: GameDatabase,
    user_name_to_ban: &str,
    banned_by: Player,
    banned_for_minutes: i64,
    reply: impl Fn(&Cx, String) -> Result<()> + 'static,
) -> Result<()> {
    let reply: Reply = Rc::new(reply);
    let hash = fastrsc_server::protocol::names::username_to_hash(user_name_to_ban);
    // A target not online here is tested on its stored group, before anything is written,
    // a deliberate deviation (design §2, U165).
    if world(cx, |w| w.first_online_by_index(hash).is_none())
        && crate::eng::api::util::staff_rank::protects(cx, banned_by, Some(user_name_to_ban))?
    {
        return reply(cx, "You can not ban a staff member of equal or greater rank.".to_string());
    }
    // A ban the staff member could not give is neither lifted nor shortened by them, for any name the pattern
    // matches, each read as the store holds it off the game thread, the ban made once it is read, a deliberate deviation (design §2, D-sanction-reach).
    let (asked, matched) = world(cx, |w| {
        let asked = if banned_for_minutes == -1 || banned_for_minutes == 0 {
            banned_for_minutes
        } else {
            w.wall_time().wrapping_add(banned_for_minutes.wrapping_mul(60000))
        };
        let pattern =
            if banned_for_minutes == -1 { escape_like(user_name_to_ban) } else { user_name_to_ban.to_string() };
        (asked, w.staff_index.all_like(&pattern).into_iter().map(|e| e.username.clone()).collect::<Vec<_>>())
    });
    let name = user_name_to_ban.to_string();
    let answer = reply.clone();
    crate::eng::api::util::staff_rank::bans_out_of_reach(
        cx,
        banned_by,
        matched.clone(),
        asked,
        reply,
        Rc::new(move |cx: &Cx, held: HashSet<String>| {
            for e in &matched {
                if held.contains(&fastrsc_java::string::to_lower_case(e)) {
                    return answer(cx, sanction_reach::line(e, sanction_reach::Kind::Ban));
                }
            }
            let line = ban_in_reach(cx, &name, banned_by, banned_for_minutes)?;
            answer(cx, line)
        }),
    )
}

/// `banPlayer`'s ban once its reach is read: the kick, the staff row and the ban; its reply line.
fn ban_in_reach(cx: &Cx, user_name_to_ban: &str, banned_by: Player, banned_for_minutes: i64) -> Result<String> {
    let hash = fastrsc_server::protocol::names::username_to_hash(user_name_to_ban);
    let player = world(cx, |w| w.first_online_by_index(hash)).map(handles::player);
    let by = handles::player_id(banned_by)?;
    let by_name = world(cx, |w| w.player(by).username.clone());
    let span =
        if banned_for_minutes == -1 { "permanently".to_string() } else { format!(" for {banned_for_minutes} minutes") };
    if let Some(player) = player
        && banned_for_minutes != 0
    {
        player.unregister(cx, UnregisterForcefulness::FORCED, &format!("You have been banned by {by_name} {span}"))?;
    }
    let extra = if banned_for_minutes == 0 {
        format!("{user_name_to_ban} was unbanned by {by_name}")
    } else {
        format!("{user_name_to_ban} was banned by {by_name} {span}")
    };
    let row =
        crate::eng::api::database::impl_::mysql::queries::logging::staff_log::staff_log_new_player_i32_player_str(
            cx,
            banned_by,
            11,
            player,
            Some(&extra),
        )?;
    crate::eng::api::database::impl_::mysql::my_sql_game_logger::my_sql_game_logger_add_query(
        cx,
        crate::eng::api::server::handle().get_game_logger(cx)?,
        row.into(),
    )?;
    let (until, pattern, reply) = match banned_for_minutes {
        -1 => (-1, escape_like(user_name_to_ban), format!("{user_name_to_ban} has been banned permanently")),
        0 => (0, user_name_to_ban.to_string(), format!("{user_name_to_ban} has been unbanned.")),
        m => (
            world(cx, |w| w.wall_time().wrapping_add(m.wrapping_mul(60000))),
            user_name_to_ban.to_string(),
            format!("{user_name_to_ban} has been banned for {m} minutes"),
        ),
    };
    let ids: Vec<i64> = world(cx, |w| w.staff_index.all_like(&pattern).into_iter().map(|e| e.id).collect());
    let kick = if player.is_none() && banned_for_minutes != 0 { vec![user_name_to_ban.to_string()] } else { vec![] };
    ban(cx, ids, until, kick)?;
    Ok(reply)
}

/// `WorldDatabase.banElsewhere` (WorldDatabase.java:319-328): `banPlayer` for a player online on another world
/// (docs/account-changes.md §4.9): the account's ban made in the store, which tests its rank on its stored group
/// (Moderator.java:1240-1245, U165) and, unless it is a lift, kicks its player where its session is held; then the
/// staff row and `reply` with `banPlayer`'s line.
pub(crate) fn ban_elsewhere(
    cx: &Cx,
    user_name_to_ban: &str,
    banned_by: Player,
    banned_for_minutes: i64,
    reply: Reply,
) -> Result<()> {
    let until = if banned_for_minutes == -1 || banned_for_minutes == 0 {
        banned_for_minutes
    } else {
        world(cx, |w| w.wall_time().wrapping_add(banned_for_minutes.wrapping_mul(60000)))
    };
    let name = user_name_to_ban.to_string();
    let answer = reply.clone();
    // As banPlayer's, a deliberate deviation (design §2, D-sanction-reach).
    crate::eng::api::util::staff_rank::bans_out_of_reach(
        cx,
        banned_by,
        vec![name.clone()],
        until,
        reply,
        Rc::new(move |cx: &Cx, held: HashSet<String>| {
            if !held.is_empty() {
                return answer(cx, sanction_reach::line(&name, sanction_reach::Kind::Ban));
            }
            ban_elsewhere_in_reach(cx, &name, banned_by, banned_for_minutes, until, answer.clone())
        }),
    )
}

/// `WorldDatabase.banElsewhereInReach` (WorldDatabase.java:330-348).
fn ban_elsewhere_in_reach(
    cx: &Cx,
    user_name_to_ban: &str,
    banned_by: Player,
    banned_for_minutes: i64,
    until: i64,
    reply: Reply,
) -> Result<()> {
    let reply_message = match banned_for_minutes {
        -1 => format!("{user_name_to_ban} has been banned permanently"),
        0 => format!("{user_name_to_ban} has been unbanned."),
        m => format!("{user_name_to_ban} has been banned for {m} minutes"),
    };
    let group = banned_by.get_group_id(cx)?;
    let change = crate::eng::api::util::elsewhere::command(
        cx,
        banned_by,
        Some(user_name_to_ban),
        None,
        Some(until),
        List::new(),
        banned_for_minutes != 0,
        if banned_for_minutes == 0 { "unban" } else { "ban" },
        Some(group),
        false,
        List::new(),
    )?;
    let name = user_name_to_ban.to_string();
    crate::eng::api::util::elsewhere::change(cx, banned_by, change, move |cx, o| {
        use crate::ext::fastrsc::server::persist::character_store::CharacterStoreChanged;
        if o.changed(cx)? == CharacterStoreChanged::REFUSED {
            return reply(cx, "You can not ban a staff member of equal or greater rank.".to_string());
        }
        let by = banned_by.get_username(cx)?;
        let extra = if banned_for_minutes == 0 {
            format!("{name} was unbanned by {by}")
        } else {
            let span = if banned_for_minutes == -1 {
                "permanently".to_string()
            } else {
                format!(" for {banned_for_minutes} minutes")
            };
            format!("{name} was banned by {by} {span}")
        };
        let row = crate::eng::api::database::impl_::mysql::queries::logging::staff_log::elsewhere(
            cx,
            banned_by,
            11,
            o,
            Some(&extra),
        )?;
        crate::eng::api::database::impl_::mysql::my_sql_game_logger::my_sql_game_logger_add_query(
            cx,
            crate::eng::api::server::handle().get_game_logger(cx)?,
            row.into(),
        )?;
        reply(cx, reply_message.clone())
    })
}

/// GameDatabase.java:484-501, MySqlGameDatabase.java:254-268: those online kicked unless it is a lift, then every
/// character `LOWER(username) IN (…)` banned until the clock plus the minutes, -1 for good; a lift's 0 minutes bans
/// until now.
pub fn game_database_ban_players_by_usernames(
    cx: &Cx,
    _this: GameDatabase,
    usernames: Option<List<String>>,
    banned_by: Player,
    minutes: i32,
) -> Result<()> {
    let Some(usernames) = usernames.filter(|u| !u.is_empty()) else { return Ok(()) };
    let by = handles::player_id(banned_by)?;
    let by_name = world(cx, |w| w.player(by).username.clone());
    let mut not_here = Vec::new();
    if minutes != 0 {
        for username in usernames.to_vec() {
            let hash = fastrsc_server::protocol::names::username_to_hash(&username);
            match world(cx, |w| w.first_online_by_index(hash)) {
                Some(pl) => {
                    let span =
                        if minutes == -1 { "permanently".to_string() } else { format!(" for {minutes} minutes") };
                    handles::player(pl).unregister(
                        cx,
                        UnregisterForcefulness::FORCED,
                        &format!("You have been banned by {by_name} {span}"),
                    )?;
                }
                None => not_here.push(username),
            }
        }
    }
    let (ban_until, ids) = world(cx, |w| {
        let until = if minutes == -1 { -1 } else { w.wall_time().wrapping_add(i64::from(minutes).wrapping_mul(60000)) };
        (until, named(w, &usernames.to_vec()))
    });
    ban(cx, ids, ban_until, not_here)
}

/// The ban written for the characters `ids`, each of `kick_elsewhere` with it, the names upstream's world would
/// have kicked had they been online on it (GameDatabase.java:465-469, :490-493): kicked by whichever world holds
/// its session as the ban commits, so the login after the kick meets it.
fn ban(cx: &Cx, ids: Vec<i64>, until: i64, kick_elsewhere: Vec<String>) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let names = world(cx, |w| {
        let mut names = Vec::new();
        for id in &ids {
            if let Some(e) = w.staff_index.by_id_mut(*id) {
                e.banned = until;
                names.push(e.username.clone());
            }
        }
        names
    });
    write(cx, "a ban", |s| s.ban_all(names, until, kick_elsewhere))
}

/// GameDatabase.java:503-505, an `UPDATE … JOIN`: every mute stored for the characters last logged in from the IP set
/// to 0.
pub fn game_database_unmute_players_by_login_ip(cx: &Cx, _this: GameDatabase, ip: Option<&str>) -> Result<String> {
    let ip = ip.ok_or_else(Fault::null)?;
    // Every login IP the IP's mute held, an IPv6 one's /56, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
    let held: HashSet<String> = fastrsc_addresses::client_addresses::held(ip).into_iter().collect();
    world(cx, |w| {
        let ids: Vec<i64> = w
            .staff_index
            .scan()
            .filter(|e| e.login_ip.as_ref().is_some_and(|l| held.contains(l)))
            .map(|e| e.id)
            .collect();
        for id in ids {
            if let Some(e) = w.staff_index.by_id_mut(id) {
                for t in 0..2 {
                    if e.mute(t).is_some() {
                        e.set_mute(t, Some(0));
                    }
                }
            }
        }
    });
    write(cx, "an unmute by IP", |s| s.clear_mutes_by_login_ip(ip))?;
    Ok("Player(s) unmuted successfully".to_string())
}

/// GameDatabase.java:416-418, MySqlGameDatabase.java:130-146, MySqlQueries.java:95: `LOWER(username) = LOWER(?)`,
/// the name as the account spells it, its hash, former name and group; null for none.
pub fn game_database_get_proper_username_capitalization(
    cx: &Cx,
    _this: GameDatabase,
    username: &str,
) -> Result<Option<PlayerFriend>> {
    let f = world(cx, |w| {
        let e = w.staff_index.lower_equals(username)?;
        Some(PlayerFriendObj {
            player_name: Some(e.username.clone()),
            player_hash: fastrsc_server::protocol::names::username_to_hash(&e.username),
            group_id: e.group_id,
            former_name: Some(former_name(w, &e.username)),
        })
    });
    Ok(f.map(|f| cx.content().heap.alloc(f)))
}

/// The address as it relates characters, or 127.0.0.1, upstream's address that relates none.
fn relating(w: &GameWorld, ip: Option<&str>) -> String {
    match ip {
        Some(ip) if client_addresses::relatable(ip, w.public_clients_only) => {
            client_addresses::canonical(ip).unwrap_or_else(|| ip.to_string())
        }
        _ => "127.0.0.1".to_string(),
    }
}

/// `playerIps`: `username like ?` escaped; null for none. The SQL lane's
/// work reads the store.
///
/// Each address as the worlds write it (`ClientAddresses.canonical`); one that relates no one
/// (`ClientAddresses.relatable`: 0.0.0.0, none, one that does not read, and under `public_clients_only` any not public)
/// is answered as 127.0.0.1, so the commands' own tests (SuperModerator.java:287-309, :355-376) take the other address
/// for it, and call a character with neither webclient-only: a deliberate deviation (design §2, D-related-addresses).
pub fn game_database_player_ips(cx: &Cx, _this: GameDatabase, username: &str) -> Result<Option<PlayerIps>> {
    let (login_ip, creation_ip) = if world(cx, |w| w.sql.on_work()) {
        let got = match engine(cx, |w| fastrsc_server::sql_lane::work_read(w, |s| s.player_ips(username)))? {
            fastrsc_server::sql_lane::WorkRead::Known(got) => got,
            fastrsc_server::sql_lane::WorkRead::Join(f) => f.join(),
        };
        match got.map_err(failure)? {
            None => return Ok(None),
            Some(found) => (Some(found.login_ip), Some(found.creation_ip)),
        }
    } else {
        let pattern = escape_like(username);
        match world(cx, |w| w.staff_index.like(&pattern).map(|e| (e.login_ip.clone(), e.creation_ip.clone()))) {
            None => return Ok(None),
            Some(ips) => ips,
        }
    };
    let ips = world(cx, |w| PlayerIpsObj {
        login_ip: RefCell::new(Some(relating(w, login_ip.as_deref()))),
        creation_ip: RefCell::new(Some(relating(w, creation_ip.as_deref()))),
    });
    Ok(Some(cx.content().heap.alloc(ips)))
}

/// `linkedPlayers`: every character whose login or creation IP is one of
/// the two, by id; each mute's end where one is stored, else 0. The SQL lane's work reads the store. An address
/// matches itself alone, as the worlds write it, an IPv6 one by its /64, and an address that relates no one
/// (`ClientAddresses.relatable`) is matched against nothing: a deliberate deviation (design §2, D-related-addresses).
pub fn game_database_linked_players(
    cx: &Cx,
    _this: GameDatabase,
    login_ip: Option<&str>,
    creation_ip: Option<&str>,
) -> Result<Arr<Option<LinkedPlayer>>> {
    let public_only = world(cx, |w| w.public_clients_only);
    let mut ips: Vec<String> = Vec::new();
    for ip in [login_ip, creation_ip].into_iter().flatten() {
        if client_addresses::relatable(ip, public_only) {
            let c = client_addresses::canonical(ip).unwrap_or_else(|| ip.to_string());
            if !ips.contains(&c) {
                ips.push(c);
            }
        }
    }
    if ips.is_empty() {
        return Ok(Arr::from_vec(Vec::new()));
    }
    let found: Vec<LinkedPlayerObj> = if world(cx, |w| w.sql.on_work()) {
        let got = match engine(cx, |w| fastrsc_server::sql_lane::work_read(w, |s| s.linked_players(ips.clone())))? {
            fastrsc_server::sql_lane::WorkRead::Known(got) => got,
            fastrsc_server::sql_lane::WorkRead::Join(f) => f.join(),
        };
        got.map_err(failure)?
            .into_iter()
            .map(|f| linked(f.id as i32, f.username, f.banned, f.group_id, f.global_mute, f.mute_expires))
            .collect()
    } else {
        world(cx, |w| {
            w.staff_index
                .scan()
                .filter(|e| {
                    e.login_ip.as_ref().is_some_and(|i| ips.contains(i))
                        || e.creation_ip.as_ref().is_some_and(|i| ips.contains(i))
                })
                .map(|e| linked(e.id as i32, e.username.clone(), e.banned, e.group_id, e.global_mute, e.mute_expires))
                .collect()
        })
    };
    Ok(Arr::from_vec(found.into_iter().map(|l| Some(cx.content().heap.alloc(l))).collect()))
}

fn linked(
    id: i32,
    username: String,
    banned: i64,
    group_id: i32,
    global_mute: Option<i64>,
    mute_expires: Option<i64>,
) -> LinkedPlayerObj {
    LinkedPlayerObj {
        id,
        username: Some(username),
        banned,
        group_id,
        global_mute: global_mute.unwrap_or(0),
        mute_expires: mute_expires.unwrap_or(0),
    }
}

/// GameDatabase.java:452-454: a `grounditems` row, which nothing reads back (the boot loads its ground items from the
/// world's files, WorldPopulator.java:146-173, the database's load commented out at :150), so it is dropped.
pub fn game_database_add_item_spawn(_cx: &Cx, _this: GameDatabase, _loc: ItemLoc) -> Result<()> {
    Ok(())
}

/// GameDatabase.java:456-458: the `grounditems` row deleted, which nothing reads, so dropped as `addItemSpawn`'s.
/// Asked of a ground item that is no spawn, the statement's `loc.getId()` throws (MySqlGameDatabase.java:2505-2509).
pub fn game_database_remove_item_spawn(_cx: &Cx, _this: GameDatabase, loc: Option<ItemLoc>) -> Result<()> {
    loc.ok_or_else(Fault::null).map(|_| ())
}

/// Where an item `retrievePlayerInventory` or `retrievePlayerBank` handed out is stored, and as what.
#[derive(Clone)]
struct Stored {
    character_id: i64,
    username: String,
    container: i32,
    loaded: Slot,
}

/// The world database's own state (`WorldDatabase.stored`, `removals`): the items handed out, by the engine item's
/// identity, each held while it is remembered; and the removals each plugin has asked of the store and not yet
/// waited for, by the plugin's script and the character's id.
#[derive(Default)]
pub(crate) struct Database {
    stored: RefCell<HashMap<usize, (ItemRef, Stored)>>,
    removals: RefCell<HashMap<usize, Removals>>,
}

/// A plugin's removals asked of the store, by the character's id.
type Removals = HashMap<i64, Vec<Completion<bool>>>;

/// A staff command's answer to its staff member.
type Reply = Rc<dyn Fn(&Cx, String) -> Result<()>>;

impl Statics for Database {
    fn init(_cx: &Cx) -> Result<Database> {
        Ok(Database::default())
    }
}

fn key(item: &ItemRef) -> usize {
    Rc::as_ptr(item) as usize
}

/// The running plugin's script, by its identity; none off a plugin.
fn script(cx: &Cx) -> Option<usize> {
    cx.script_state().map(|s| Rc::as_ptr(s) as *const () as usize)
}

/// PlayerService.java:232-243, :299-310: the saved inventory (0) or bank (2) of the character `playerIdFromUsername`
/// finds, in slot order, each item remembered where it is stored; "Could not find player." for none. It is read after
/// the removals of the character the plugin has made ([`settled`]). Live, a plugin gives its ticks back until the
/// store answers; in lockstep and test mode the tick waits, as upstream's game thread waits for the plugin's query.
pub(crate) async fn retrieve(cx: &Cx, username: Option<&str>, container: i32) -> Result<List<Item>> {
    let id =
        game_database_player_id_from_username(cx, GameDatabase(handles::make(handles::Tag::Database, 0)), username)?;
    if id == -1 {
        return Err(database_exception("Could not find player."));
    }
    // Waited for so the read follows the removals; whether the store refused one is StoredWrites' to say.
    let _ = settled(cx, i64::from(id)).await?;
    let (character_id, name) = world(cx, |w| {
        let e = w.staff_index.by_id(i64::from(id)).expect("the id the index just gave");
        (e.id, e.username.clone())
    });
    let f = engine(cx, |w| Ok(w.sql.store()?.load(&name)))?;
    let row = awaited(cx, f).await?.filter(|r| r.id != 0);
    let out = List::new();
    let Some(row) = row else { return Ok(out) };
    let db = cx.statics::<Database>()?;
    let slots = if container == 0 { &row.inventory } else { &row.bank };
    for s in slots {
        let item: ItemRef = fastrsc_server::model::player::Item::new(s.id, s.amount, s.noted, s.wielded);
        let stored = Stored { character_id, username: name.clone(), container, loaded: *s };
        db.stored.borrow_mut().insert(key(&item), (item.clone(), stored));
        out.add(crate::eng::objects::item_of(cx, &item));
    }
    Ok(out)
}

/// The store's answer: the tick waits for it in lockstep and test mode, on the SQL lane's work and outside a plugin;
/// a plugin otherwise gives its ticks back until it is in.
async fn awaited<T>(cx: &Cx, f: Completion<T>) -> Result<T> {
    if !world(cx, |w| w.sql.waits() || w.sql.on_work()) && cx.script_state().is_some() {
        while !f.is_done() {
            crate::script::pause(cx, 1).await?;
        }
    }
    f.join().map_err(failure)
}

/// `write`, a removal from the stored rows of character `character_id`, asked of the store for the running plugin.
/// A refusal because a world holds the character is its answer, which [`settled`] gives, not a failure: a
/// deliberate deviation (design §2, D-stored-writes-held).
fn removal(cx: &Cx, character_id: i64, write: Completion<()>, what: &str) -> Result<()> {
    let (refused_done, refused) = Completion::pair();
    let (written_done, written) = Completion::pair();
    write.when_complete(move |r| {
        let held = matches!(r, Err(StoreError::SessionHeld(_)));
        refused_done.complete(Ok(held));
        written_done.complete(if held { Ok(()) } else { r });
    });
    engine(cx, |w| sql_lane::write(w, written, what))?;
    if let Some(s) = script(cx) {
        let db = cx.statics::<Database>()?;
        db.removals.borrow_mut().entry(s).or_default().entry(character_id).or_default().push(refused);
    }
    Ok(())
}

/// Waits for the removals from character `character_id` the running plugin has asked for, as [`retrieve`] waits for
/// its load: whether the store refused any.
pub(crate) async fn settled(cx: &Cx, character_id: i64) -> Result<bool> {
    let Some(s) = script(cx) else { return Ok(false) };
    let db = cx.statics::<Database>()?;
    let answered = {
        let mut removals = db.removals.borrow_mut();
        let Some(asked) = removals.get_mut(&s) else { return Ok(false) };
        let answered = asked.remove(&character_id);
        if asked.is_empty() {
            removals.remove(&s);
        }
        answered
    };
    let mut refused = false;
    for f in answered.unwrap_or_default() {
        refused |= awaited(cx, f).await?;
    }
    Ok(refused)
}

/// GameDatabase.java:538-540, MySqlGameDatabase.java:2064-2074: the item's stored row gone, whoever holds it.
pub fn game_database_item_purge(cx: &Cx, _this: GameDatabase, item: Item) -> Result<()> {
    let engine_item = crate::eng::objects::item(cx, item)?.item.clone();
    let db = cx.statics::<Database>()?;
    let s = db.stored.borrow_mut().remove(&key(&engine_item));
    if let Some((_, s)) = s {
        let f = engine(cx, |w| Ok(w.sql.store()?.remove_item(&s.username, s.character_id, s.container, s.loaded)))?;
        removal(cx, s.character_id, f, "a purged item")?;
    }
    Ok(())
}

/// GameDatabase.java:1092-1094, MySqlQueries.java:121, a `DELETE … JOIN`: the item, if the character's inventory
/// holds it.
pub fn game_database_inventory_remove(cx: &Cx, _this: GameDatabase, player_database_id: i32, item: Item) -> Result<()> {
    remove(cx, player_database_id, item, 0)
}

/// GameDatabase.java:1096-1098, MySqlQueries.java:112, a `DELETE … JOIN`: the item, if the character's bank holds it.
pub fn game_database_bank_remove(cx: &Cx, _this: GameDatabase, player_database_id: i32, item: Item) -> Result<()> {
    remove(cx, player_database_id, item, 2)
}

fn remove(cx: &Cx, player_database_id: i32, item: Item, container: i32) -> Result<()> {
    let engine_item = crate::eng::objects::item(cx, item)?.item.clone();
    let db = cx.statics::<Database>()?;
    let found = db.stored.borrow().get(&key(&engine_item)).map(|(_, s)| s.clone());
    if let Some(s) = found
        && s.character_id == i64::from(player_database_id)
        && s.container == container
    {
        db.stored.borrow_mut().remove(&key(&engine_item));
        let f = engine(cx, |w| Ok(w.sql.store()?.remove_item(&s.username, s.character_id, container, s.loaded)))?;
        removal(cx, s.character_id, f, "a removed item")?;
    }
    Ok(())
}

/// GameDatabase.java:1100-1102, MySqlGameDatabase.java:2198-2213, MySqlQueries.java:113, an `UPDATE … JOIN`:
/// "StackIsZero" for a removal leaving none, else the bank's stack of the character set to what is left.
pub fn game_database_bank_remove_partial_stack(
    cx: &Cx,
    _this: GameDatabase,
    player_database_id: i32,
    item: Item,
    amount_to_remove: i32,
) -> Result<()> {
    let amount = crate::eng::api::model::container::item::item_get_amount(cx, item)?;
    if amount.wrapping_sub(amount_to_remove) < 1 {
        return Err(database_exception("StackIsZero"));
    }
    let engine_item = crate::eng::objects::item(cx, item)?.item.clone();
    let db = cx.statics::<Database>()?;
    let found = db.stored.borrow().get(&key(&engine_item)).map(|(_, s)| s.clone());
    if let Some(s) = found
        && s.character_id == i64::from(player_database_id)
        && s.container == 2
    {
        let left = amount.wrapping_sub(amount_to_remove);
        let f = engine(cx, |w| Ok(w.sql.store()?.set_item_amount(&s.username, s.character_id, 2, s.loaded, left)))?;
        removal(cx, s.character_id, f, "a bank stack")?;
        // Stored as cut, so a second cut of the item sets the amount again from the item's, as upstream's does.
        let loaded = Slot { amount: left, ..s.loaded };
        db.stored.borrow_mut().insert(key(&engine_item), (engine_item, Stored { loaded, ..s }));
    }
    Ok(())
}
