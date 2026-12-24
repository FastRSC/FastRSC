//! `fastrsc.backbone.admin.UsersCli`: the operator's user tools (docs/2026-11-27-users-and-accounts.md), beside
//! `AccountsCli`, on the same config file:
//!
//! ```text
//! UsersCli <config.properties> show <user>
//! UsersCli <config.properties> new <label>
//! UsersCli <config.properties> link <user> <provider> <subject> [--move]
//! UsersCli <config.properties> unlink <user> <provider>
//! UsersCli <config.properties> group <user> <group id or name> [--owner]
//! UsersCli <config.properties> online-limit <user> <characters per realm, or default>
//! UsersCli <config.properties> give <account> <user> [--last]
//! UsersCli <config.properties> delete-user <user>
//! UsersCli <config.properties> policy [--default-online-limit <n>] [--accounts-need-login true|false]
//!     [--create-burst <n>] [--create-refill-seconds <n>]
//! ```
//!
//! `give --last` gives away a user's last account, which a user who signs in otherwise keeps, and `delete-user` deletes
//! a user who owns no account and is not the last Owner ([`Users::delete`]): to move an account to another user and
//! drop the one it leaves.
//!
//! A user is named `#<id>`, `handle:<handle>`, `<provider>:<subject>` (a Discord user id: `discord:<id>`),
//! `account:<name>`, `label:<label>`, or a bare name ([`Users::resolve`]). The bootstrap: `show account:<your staff
//! account>` gives its user's id (each account made before users is a user of its own), `link #<id> discord <your
//! Discord user id>` gives it your Discord login, `group discord:<id> Owner --owner` makes you the Owner if you are
//! not, and `give <account> discord:<id>` gathers another account of yours under you. A refusal prints why and exits
//! 1; a usage error exits 2. The operator acts as the Owner, and every change is a staff row by "operator".

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use fastrsc_importer::import_policy;

use crate::accounts::{self, Error, Refusal, Refused};
use crate::operator::Operator;
use crate::users::{User, Users};

/// What ends a command other than its answer: a refusal (exit 1), a usage error or a number that does not read
/// (exit 2), or any other throwable, which leaves `run` as Java's leaves `main`.
enum Stop {
    Refused(Refused),
    Usage(String),
    Thrown(String),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Stop {
        match e {
            Error::Refused(r) => Stop::Refused(r),
            other => Stop::Thrown(other.to_string()),
        }
    }
}

impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Stop {
        Stop::Thrown(e.to_string())
    }
}

/// The command's exit code: 0 done, 1 refused, 2 a usage error. A throwable Java's `run` throws is printed as the JVM
/// prints an uncaught one from `main`, and is exit 1.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match run_or_throw(args, out, err) {
        Ok(code) => code,
        Err(thrown) => {
            let _ = writeln!(err, "Exception in thread \"main\" {thrown}");
            1
        }
    }
}

fn run_or_throw(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, String> {
    let io = |e: std::io::Error| e.to_string();
    if args.len() < 2 {
        usage(err).map_err(io)?;
        return Ok(2);
    }
    let mut pos: Vec<String> = Vec::new();
    let mut opts: HashMap<String, String> = HashMap::new();
    let mut i = 2;
    while i < args.len() {
        let s = &args[i];
        match s.as_str() {
            "--move" | "--owner" | "--last" => {
                opts.insert(s.clone(), String::new());
            }
            "--default-online-limit" | "--accounts-need-login" | "--create-burst" | "--create-refill-seconds" => {
                if i + 1 >= args.len() {
                    writeln!(err, "{s} needs a value").map_err(io)?;
                    return Ok(2);
                }
                i += 1;
                opts.insert(s.clone(), args[i].clone());
            }
            _ => {
                if s.starts_with("--") {
                    writeln!(err, "no option {s}").map_err(io)?;
                    usage(err).map_err(io)?;
                    return Ok(2);
                }
                pos.push(s.clone());
            }
        }
        i += 1;
    }
    let command = args[1].as_str();
    let op = Operator::open(Path::new(&args[0]), &std::env::temp_dir()).map_err(|e| e.to_string())?;
    let done = command_of(&op, command, &pos, &opts, out, err);
    op.close();
    match done {
        Ok(None) => {}
        Ok(Some(code)) => return Ok(code),
        Err(Stop::Refused(r)) => {
            writeln!(err, "refused: {r}").map_err(io)?;
            return Ok(1);
        }
        Err(Stop::Usage(why)) => {
            writeln!(err, "{why}").map_err(io)?;
            usage(err).map_err(io)?;
            return Ok(2);
        }
        Err(Stop::Thrown(e)) => return Err(e),
    }
    Ok(0)
}

/// The command run on the open deployment: none for done, else the exit code it ends with.
fn command_of(
    op: &Operator,
    command: &str,
    pos: &[String],
    opts: &HashMap<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Option<i32>, Stop> {
    let users = op.accounts().users();
    match command {
        "show" => {
            need(pos, 1)?;
            print(out, &users.user(user(users, &pos[0])?)?)?;
        }
        "new" => {
            need(pos, 1)?;
            writeln!(out, "made user #{}", users.create(Some(&pos[0]))?)?;
        }
        "link" => {
            need(pos, 3)?;
            let u = user(users, &pos[0])?;
            users.link(None, u, Some(&pos[1]), Some(&pos[2]), opts.contains_key("--move"))?;
            writeln!(out, "linked {} {} to user #{u}: it signs in to the website as them", pos[1], pos[2])?;
        }
        "unlink" => {
            need(pos, 2)?;
            let u = user(users, &pos[0])?;
            users.unlink(None, u, Some(&pos[1]))?;
            writeln!(out, "unlinked user #{u}'s {} login, and ended the sessions it started", pos[1])?;
        }
        "group" => {
            need(pos, 2)?;
            let u = user(users, &pos[0])?;
            let before = users.set_rank(u, &pos[1], opts.contains_key("--owner"))?;
            let after = accounts::group_of(&pos[1])?;
            writeln!(
                out,
                "set user #{u} to group {after} ({}) from {before}, in every realm and every account of theirs",
                group_name(after)
            )?;
        }
        "online-limit" => {
            need(pos, 2)?;
            let u = user(users, &pos[0])?;
            let n = if pos[1] == "default" { None } else { Some(number(&pos[1])?) };
            users.set_online_limit(None, u, n)?;
            writeln!(
                out,
                "user #{u} may have {} characters logged in at once, over every realm",
                n.map_or_else(|| "the default number of".to_string(), |n| n.to_string())
            )?;
        }
        "give" => {
            need(pos, 2)?;
            let u = user(users, &pos[1])?;
            users.give(&pos[0], u, opts.contains_key("--last"))?;
            writeln!(out, "gave {} to user #{u}: it logs in with their game password from now on", pos[0])?;
        }
        "delete-user" => {
            need(pos, 1)?;
            let u = user(users, &pos[0])?;
            users.delete(u)?;
            writeln!(
                out,
                "deleted user #{u} with their logins, website sessions and session tokens; staff rows show them as deleted"
            )?;
        }
        "policy" => {
            need(pos, 0)?;
            let need_login = opts.get("--accounts-need-login");
            if need_login.is_some_and(|n| n != "true" && n != "false") {
                return Err(Stop::Usage("--accounts-need-login is true or false".to_string()));
            }
            let n = opts.get("--default-online-limit").map(|s| number(s)).transpose()?;
            let burst = opts.get("--create-burst").map(|s| number(s)).transpose()?;
            let refill = opts.get("--create-refill-seconds").map(|s| number(s)).transpose()?;
            let p = if n.is_none() && need_login.is_none() && burst.is_none() && refill.is_none() {
                users.policy()?
            } else {
                users.set_policy(n, need_login.map(|s| s == "true"), burst, refill)?
            };
            writeln!(
                out,
                "default online limit {} characters per realm; making an account on the website {} a linked login, {} at once, then one every {} s",
                p.default_online_limit,
                if p.accounts_need_login { "needs" } else { "does not need" },
                p.create_burst,
                p.create_refill_seconds
            )?;
        }
        _ => {
            usage(err)?;
            return Ok(Some(2));
        }
    }
    Ok(None)
}

/// `Integer.valueOf(s)`: a `NumberFormatException` a usage error.
fn number(s: &str) -> Result<i32, Stop> {
    fastrsc_java::number::parse_int(s, 10).map_err(|_| Stop::Usage(format!("For input string: \"{s}\"")))
}

fn user(users: &Users, reference: &str) -> Result<i64, Stop> {
    match users.resolve(Some(reference))? {
        Some(u) => Ok(u),
        None => Err(Stop::Refused(Refused::new(
            Refusal::NotFound,
            format!(
                "no user {reference} (#<id>, handle:<handle>, <provider>:<subject>, account:<name>, label:<label>)"
            ),
        ))),
    }
}

fn group_name(group: i32) -> &'static str {
    import_policy::groups(group).unwrap_or("unknown")
}

/// `Instant.ofEpochMilli(ms).toString()`.
fn instant(ms: i64) -> String {
    fastrsc_server::host::server_log::instant(ms.div_euclid(1000), (ms.rem_euclid(1000) * 1_000_000) as u32)
}

fn print(out: &mut dyn Write, u: &User) -> Result<(), Stop> {
    writeln!(out, "user #{} {}, made {}", u.id, u.label, instant(u.created_ms))?;
    writeln!(
        out,
        "  group {} ({}){}{}",
        u.rank,
        u.group_name,
        if u.banned_until != 0 { format!(", banned {}", until(u.banned_until)) } else { String::new() },
        if u.mute_expires != 0 { format!(", muted {}", until(u.mute_expires)) } else { String::new() }
    )?;
    let online = if u.online_limit.online.is_empty() {
        "0".to_string()
    } else {
        u.online_limit.online.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")
    };
    writeln!(
        out,
        "  online {online} of {} per realm{}, {} accounts, the next on the website {}",
        u.online_limit.limit,
        if u.online_limit.r#override.is_none() { " (the default)" } else { " (set for them)" },
        u.accounts.len(),
        if u.next_create_ms == 0 { "now".to_string() } else { instant(u.next_create_ms) }
    )?;
    for l in &u.logins {
        let names = if l.username.is_empty() {
            String::new()
        } else {
            format!(
                " ({}{})",
                l.username,
                if l.display_name.is_empty() { String::new() } else { format!(", {}", l.display_name) }
            )
        };
        writeln!(
            out,
            "  login {} {}{names}, linked {}, last used {}",
            l.provider,
            l.subject,
            instant(l.linked_ms),
            if l.last_used_ms == 0 { "never".to_string() } else { instant(l.last_used_ms) }
        )?;
    }
    if u.logins.is_empty() {
        writeln!(out, "  no login: signs in to the website with no provider")?;
    }
    for a in &u.accounts {
        writeln!(
            out,
            "  account {} (identity {}){}",
            a.name,
            a.id,
            if a.characters.is_empty() { ", no character yet" } else { "" }
        )?;
        for c in &a.characters {
            writeln!(
                out,
                "    {}: total level {}{}",
                c.realm,
                c.total_level,
                match &c.online {
                    None => ", offline".to_string(),
                    Some(o) => format!(", online on world {}", o.world),
                }
            )?;
        }
    }
    Ok(())
}

fn until(until: i64) -> String {
    if until == -1 { "for good".to_string() } else { format!("until {}", instant(until)) }
}

fn need(pos: &[String], n: usize) -> Result<(), Stop> {
    if pos.len() != n {
        return Err(Stop::Usage(format!(
            "expected {n} argument{}, got [{}]",
            if n == 1 { "" } else { "s" },
            pos.join(", ")
        )));
    }
    Ok(())
}

fn usage(err: &mut dyn Write) -> std::io::Result<()> {
    writeln!(err, "UsersCli <config.properties> show <user>")?;
    writeln!(err, "UsersCli <config.properties> new <label>")?;
    writeln!(err, "UsersCli <config.properties> link <user> <provider> <subject> [--move]")?;
    writeln!(err, "UsersCli <config.properties> unlink <user> <provider>")?;
    writeln!(err, "UsersCli <config.properties> group <user> <group id or name> [--owner]")?;
    writeln!(err, "UsersCli <config.properties> online-limit <user> <characters per realm, or default>")?;
    writeln!(err, "UsersCli <config.properties> give <account> <user> [--last]")?;
    writeln!(err, "UsersCli <config.properties> delete-user <user>")?;
    writeln!(
        err,
        "UsersCli <config.properties> policy [--default-online-limit <n>] [--accounts-need-login true|false] [--create-burst <n>] [--create-refill-seconds <n>]"
    )?;
    writeln!(
        err,
        "  a user: #<id>, handle:<handle>, <provider>:<subject> (discord:<Discord user id>), account:<name>, label:<label> or a bare name"
    )
}
