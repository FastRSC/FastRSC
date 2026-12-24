//! `CommandHandler` (net/rsc/handlers/CommandHandler.java), as content reaches it.

use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result};
use fastrsc_java::string as jstr;
use fastrsc_server::content::{Datum, Trigger, TriggerKind};

/// `handleCommandString(player, s)` (CommandHandler.java:11-25), as the engine's command packet runs it
/// (`commands::handle`): the command up to its first space, the rest split at spaces, handed to the command plugins
/// lower-cased. A staff member's line is the packet's alone.
pub async fn handle_command_string(cx: &Cx, player: Player, s: Option<&str>) -> Result<()> {
    let s = s.ok_or_else(Fault::null)?;
    let p = handles::player_id(player)?;
    let (cmd, args): (&str, Vec<String>) = match s.find(' ') {
        Some(first_space) => (
            jstr::trim(&s[..first_space]),
            jstr::split(jstr::trim(&s[first_space + 1..]), ' ').into_iter().map(str::to_string).collect(),
        ),
        None => (s, Vec::new()),
    };
    let data = [Datum::Text(jstr::to_lower_case(cmd)), Datum::Texts(args)];
    engine(cx, |w| w.dispatch(&Trigger { kind: TriggerKind::Command, player: p, data: &data }).map(|_| ()))
}
