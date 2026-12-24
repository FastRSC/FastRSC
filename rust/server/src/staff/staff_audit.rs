//! `fastrsc.server.staff.StaffAudit`: every use of a staff power, a deliberate deviation (design §2, D-staff-audit):
//! one `staff_commands` row for the staff rows, queued for the game log's writer, and from the same use the staff
//! line where the world posts one.
//!
//! A row holds the staff member (character, name, group), what was used and its arguments as typed, the character
//! the first argument names where it names one of the realm (a number names none), where the staff member stood,
//! the result, and the text the use answered the staff member with while it ran. No staff command takes a password
//! or a hash as an argument, so none is held.

use crate::model::{GameWorld, PlayerId};
use crate::ops::ops_event::OpsEvent;
use crate::persist::game_log_row::{GameLogRow, Table, Value};
use crate::persist::staff_index::Entry;
use crate::protocol::outbound::Outbound;
use fastrsc_java::string as jstr;

/// The most of a use's answer a row keeps, in UTF-16 units.
pub const ANSWER: usize = 2000;

/// A use that ran to its end.
pub const RAN: &str = "ran";
/// A command the deployment turns off.
pub const OFF: &str = "off";
/// A command this server does not support.
pub const UNSUPPORTED: &str = "unsupported";

/// `-?\d+` of the whole word, `\d` the ASCII digits.
fn number(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// The use of `what` by `staff`, its row queued and its staff line handed to the world's sink.
///
/// `what` is the command as `::name`, or a staff item's use; `args` its arguments as typed; `result` [`RAN`],
/// [`OFF`], [`UNSUPPORTED`], or what it ended on; `answer` the text it answered the staff member with, empty for
/// none.
pub fn used(world: &mut GameWorld, staff: PlayerId, what: &str, args: &[String], result: &str, answer: &str) {
    let target = match args.first() {
        Some(first) if !number(first) => named(world, first).map(|e| (e.id, e.username.clone())),
        _ => None,
    };
    let (id, name) = target.map_or((0, None), |(id, name)| (id, Some(name)));
    row(world, staff, what, args, id, name, result, answer);
}

/// A staff item's use by `staff` on `target`, a player's name or none for none.
///
/// `what` is the item, as `item <name>`; `args` what was done and to what, each a word.
pub fn used_on(world: &mut GameWorld, staff: PlayerId, what: &str, target: Option<&str>, args: &[String]) {
    let e = target.and_then(|t| named(world, t)).map(|e| (e.id, e.username.clone()));
    let (id, name) = match e {
        Some((id, name)) => (id, Some(name)),
        None => (0, target.map(str::to_string)),
    };
    row(world, staff, what, args, id, name, RAN, "");
}

#[allow(clippy::too_many_arguments)]
fn row(
    world: &mut GameWorld,
    staff: PlayerId,
    what: &str,
    args: &[String],
    target_id: i64,
    target_name: Option<String>,
    result: &str,
    answer: &str,
) {
    let arguments = args.join(" ");
    let (wall, server) = (world.wall_time(), world.config.game.server_name.clone());
    let p = world.player(staff);
    let (id, username, group, x, y) = (p.database_id(), p.username.clone(), p.group_id, p.mob.x, p.mob.y);
    let kept: Vec<u16> = answer.encode_utf16().take(ANSWER).collect();
    let values = vec![
        Value::Text(username.clone()),
        Value::Int(group),
        Value::Text(what.to_string()),
        Value::Text(arguments.clone()),
        target_name.map_or(Value::Null, Value::Text),
        Value::Int(x),
        Value::Int(y),
        Value::Text(result.to_string()),
        Value::Text(String::from_utf16_lossy(&kept)),
    ];
    let row = GameLogRow::of(Table::StaffCommands, wall.wrapping_div(1000), id, target_id, values)
        .expect("a staff row has its table's columns");
    if let Some(logs) = world.social.game_logs.as_mut() {
        logs.add(row);
    }
    let mut command = what.to_string();
    if !arguments.is_empty() {
        command.push(' ');
        command.push_str(&arguments);
    }
    if result != RAN {
        command.push_str(&format!(" ({result})"));
    }
    world.ops_events.accept(OpsEvent::StaffCommand { at: wall, world: server, group, player: username, x, y, command });
}

/// The realm's character a typed name names: as typed, else with its dots and underscores as spaces.
fn named<'a>(world: &'a GameWorld, typed: &str) -> Option<&'a Entry> {
    world.staff_index.lower_equals(typed).or_else(|| world.staff_index.lower_equals(&typed.replace(['.', '_'], " ")))
}

/// `out`'s text, when it is a server line or a box, added to the answer being kept; a line with a sender (chat, a
/// private message) is no command's answer. Kept from the script's start to its end, so a line the world sends the
/// staff member while the script waits is kept too.
pub fn answered(answer: &mut String, out: &Outbound) {
    let text = match out {
        Outbound::ServerMessage(m) => Some(&m.message),
        Outbound::ServerMessageColoured(m) if m.sender.is_none() => Some(&m.message),
        Outbound::Box(b) => Some(&b.message),
        _ => None,
    };
    if let Some(text) = text
        && jstr::length(answer) < ANSWER
    {
        if !answer.is_empty() {
            answer.push('\n');
        }
        answer.push_str(text);
    }
}
