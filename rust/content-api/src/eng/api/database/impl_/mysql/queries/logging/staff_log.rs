//! `StaffLog` (database/impl/mysql/queries/logging/StaffLog.java): a `staff_logs` row, made as the query is.

use crate::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::objects::LogQuery;
use crate::eng::{engine, handles};
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
use crate::fault::Result;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};

/// A player's address as a row records it: its current one, and 0.0.0.0, which names no host, for an
/// operator-local session's, as every other row of its address has it, a deliberate deviation (design §2,
/// D-public-clients).
fn recorded_ip(w: &GameWorld, p: PlayerId) -> std::result::Result<String, fastrsc_server::fault::Fault> {
    let player = w.player(p);
    if player.operator_local {
        return Ok("0.0.0.0".to_string());
    }
    player.login_ip.clone().ok_or_else(|| {
        fastrsc_server::not_built::unreachable(
            "content reaches only players that have joined, whose address is set as they do (Player.java:440)",
        )
    })
}

fn text(s: Option<String>) -> Value {
    s.map_or(Value::Null, Value::Text)
}

/// The affected player as a row names it: its name, character, tile and IP.
struct Named {
    name: Option<String>,
    id: i64,
    x: i32,
    y: i32,
    ip: Option<String>,
}

/// The row: `affected` is none for a constructor without an affected player, which leaves its name and IP `NULL`
/// and its tile at the columns' defaults, and holds none for a null one, named "" (StaffLog.java:103-118).
fn made(
    cx: &Cx,
    staff: Player,
    action: i32,
    affected: Option<Option<Player>>,
    extra: Option<String>,
) -> Result<StaffLog> {
    let staff = handles::player_id(staff)?;
    let affected = match affected {
        Some(Some(a)) => Some(Some(handles::player_id(a)?)),
        Some(None) => Some(None),
        None => None,
    };
    let named = engine(cx, |w| {
        Ok(match affected {
            None => Named { name: None, id: 0, x: 0, y: 0, ip: None },
            Some(None) => Named { name: Some(String::new()), id: 0, x: 0, y: 0, ip: Some(String::new()) },
            Some(Some(a)) => {
                let t = w.player(a);
                Named {
                    name: Some(t.username.clone()),
                    id: t.database_id(),
                    x: t.mob.x,
                    y: t.mob.y,
                    ip: Some(recorded_ip(w, a)?),
                }
            }
        })
    })?;
    row_of(cx, staff, action, named, extra)
}

/// The row of `named`, by `staff` (StaffLog.java:100-119).
fn row_of(cx: &Cx, staff: PlayerId, action: i32, named: Named, extra: Option<String>) -> Result<StaffLog> {
    let Named { name, id, x, y, ip } = named;
    let row = engine(cx, |w| {
        let s = w.player(staff);
        let (staff_name, staff_id, staff_x, staff_y) = (s.username.clone(), s.database_id(), s.mob.x, s.mob.y);
        let staff_ip = recorded_ip(w, staff)?;
        GameLogRow::of(
            Table::StaffLogs,
            w.wall_time().wrapping_div(1000),
            staff_id,
            id,
            vec![
                Value::Text(staff_name),
                Value::Int(action),
                text(name),
                Value::Int(staff_x),
                Value::Int(staff_y),
                Value::Int(x),
                Value::Int(y),
                Value::Text(staff_ip),
                text(ip),
                text(extra),
            ],
        )
    })?;
    Ok(cx.content().heap.alloc(LogQuery { row }))
}

/// StaffLog.java:56-65.
pub fn staff_log_new(cx: &Cx, staff_member: Player, action: i32, extra: Option<&str>) -> Result<StaffLog> {
    made(cx, staff_member, action, None, Some(extra.unwrap_or("").to_string()))
}

/// StaffLog.java:42-54.
pub fn staff_log_new_player_i32_player(
    cx: &Cx,
    staff_member: Player,
    action: i32,
    affected_player: Option<Player>,
) -> Result<StaffLog> {
    made(cx, staff_member, action, Some(affected_player), None)
}

/// StaffLog.java:77-91.
pub fn staff_log_new_player_i32_player_str(
    cx: &Cx,
    staff_member: Player,
    action: i32,
    affected_player: Option<Player>,
    extra: Option<&str>,
) -> Result<StaffLog> {
    made(cx, staff_member, action, Some(affected_player), Some(extra.unwrap_or("").to_string()))
}

/// `StaffLog.elsewhere` (StaffLog.java:54-58): StaffLog.java:77-91 of a player online on another world, as the
/// account change `o` found it: named, with the character that world held at the commit; its tile and IP are that
/// world's, so they stay at the columns' defaults, as for no player. Nobody is named when no world held it by then,
/// as for a player offline. A deliberate deviation (design §2, D-account-target-elsewhere).
pub fn elsewhere(
    cx: &Cx,
    staff_member: Player,
    action: i32,
    o: CharacterStoreChangeOutcome,
    extra: Option<&str>,
) -> Result<StaffLog> {
    let o = crate::eng::ext::fastrsc::server::persist::character_store::outcome_of(cx, o)?;
    let held = o.held_character != 0 && o.state.is_some();
    let name = if held { o.state.as_ref().map_or_else(String::new, |s| s.username.clone()) } else { String::new() };
    let named =
        Named { name: Some(name), id: if held { o.held_character } else { 0 }, x: 0, y: 0, ip: Some(String::new()) };
    row_of(cx, handles::player_id(staff_member)?, action, named, Some(extra.unwrap_or("").to_string()))
}
