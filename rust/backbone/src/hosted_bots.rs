//! What of `fastrsc.backbone.admin.HostedBots` a realm's JVM reads too: the bot API version this build's engine runs,
//! a bot as its owner sees it, and the user's bots of a realm and their running count, read on a connection of the
//! caller's. The admin crate's `hosted_bots` holds the rest and reads the bots through these.
//! A deliberate deviation (design §2, D-hosted-engine).

use std::collections::HashSet;

use crate::sql::{Conn, P, SqlError, get};
use tokio_postgres::Row;

/// The bot API version this build's engine runs: bot-lang-rs/compile/src/migrate.rs's `API_VERSION`, which the
/// compiler's every answer names.
pub const API: i32 = 10;

/// `HostedBots.Bot`: a bot as its owner sees it: its character's realm and name, its world, its script's entry and the
/// versions of the files it was compiled from, whether it is wanted running, its generation, its state as its JVM last
/// said it (`starting`, `running`, `faulted`, `stopped`), why, and since when (epoch ms), its program's bot API
/// version; and whether it is behind its owner's files: compiled from a text one of them no longer holds, or for an
/// earlier bot API than [`API`], so that an assign again would run what they hold now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bot {
    pub realm: String,
    pub character: String,
    pub world: i32,
    pub entry: String,
    pub files: Vec<(String, i64)>,
    pub program: String,
    pub running: bool,
    pub generation: i64,
    pub state: String,
    pub reason: String,
    pub state_ms: i64,
    pub api: i32,
    pub behind: bool,
    /// The status its script last set, as it stopped, its JSON (`fastrsc_server::net::bot_notes::status_with`), None
    /// for none or while it runs.
    pub last_status: Option<String>,
}

/// `HostedBots.SELECT`: a bot's row, read by [`bot`]; its `h.api < 10` is [`API`], as Java writes it into the text.
pub const SELECT: &str = "SELECT r.name, a.username, h.world, h.entry, ARRAY(SELECT f.key FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"), ARRAY(SELECT f.value::bigint FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"), h.ir_sha256, h.desired, h.generation, h.state, h.reason, (extract(epoch FROM h.state_at) * 1000)::bigint, h.api, h.api < 10 OR EXISTS (SELECT 1 FROM jsonb_each_text(h.sources) s JOIN script_files f ON f.user_id = h.user_id AND f.path = s.key WHERE f.text <> s.value), h.last_status FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = h.realm";

/// `HostedBots.list(Connection, …)`: the user's bots of realm `realm` whose characters' names, lowercased, are in
/// `names`, by name, as their realm's JVM sends them to the user's pages.
pub fn list(c: &mut Conn, user: i64, realm: i16, names: &HashSet<String>) -> Result<Vec<Bot>, SqlError> {
    let mut out = Vec::new();
    for r in c.query(
        &format!("{SELECT} WHERE h.user_id = ? AND h.realm = ? ORDER BY lower(a.username)"),
        &[P::Long(user), P::Short(realm)],
    )? {
        let b = bot(&r)?;
        if names.contains(&fastrsc_java::string::to_lower_case(&b.character)) {
            out.push(b);
        }
    }
    Ok(out)
}

/// `HostedBots.running(Connection, …)`: how many of the user's bots are wanted running, of every realm.
pub fn running(c: &mut Conn, user: i64) -> Result<i64, SqlError> {
    let rows =
        c.query("SELECT count(*) FROM hosted_bots WHERE user_id = ? AND desired = 'running'", &[P::Long(user)])?;
    let r = rows.first().ok_or_else(|| {
        SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
    })?;
    get::long(r, 1)
}

/// `HostedBots.bot`: a row of [`SELECT`] as its bot.
pub fn bot(r: &Row) -> Result<Bot, SqlError> {
    let paths = get::strings(r, 5)?;
    let versions = get::longs(r, 6)?;
    let mut files = Vec::with_capacity(paths.len());
    for (p, v) in paths.into_iter().zip(versions) {
        files.push((text(p)?, v));
    }
    Ok(Bot {
        realm: get::string(r, 1)?,
        character: get::string(r, 2)?,
        world: get::int(r, 3)?,
        entry: get::string(r, 4)?,
        files,
        program: hex(&get::bytes(r, 7)?.unwrap_or_default()),
        running: get::string(r, 8)? == "running",
        generation: get::long(r, 9)?,
        state: get::string(r, 10)?,
        reason: get::string(r, 11)?,
        state_ms: get::long(r, 12)?,
        api: get::int(r, 13)?,
        behind: get::bool(r, 14)?,
        last_status: get::opt_string(r, 15)?,
    })
}

/// An element of a text array the schema keeps from null.
pub fn text(s: Option<String>) -> Result<String, SqlError> {
    s.ok_or_else(|| SqlError::new(None, "a null in a text array"))
}

/// `HexFormat.of().formatHex`: lower case, two digits a byte.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_select_names_this_builds_api() {
        assert!(SELECT.contains(&format!(" h.api < {API} OR EXISTS ")));
    }
}
