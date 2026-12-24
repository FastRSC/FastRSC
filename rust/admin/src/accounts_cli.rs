//! `fastrsc.backbone.admin.AccountsCli`: the operator's account tools, beside `ImportCli`, on the same config file
//! ([`Operator`]):
//!
//! ```text
//! AccountsCli <config.properties> lookup <name>
//! AccountsCli <config.properties> name <name>
//! AccountsCli <config.properties> create <name> [--ip <address>] [--password-file <file>] [--admin-only] [--user <user>]
//! AccountsCli <config.properties> password <name> [--password-file <file>]
//! AccountsCli <config.properties> group <name> <group id or name> [--owner]
//! AccountsCli <config.properties> ban <name> <minutes, -1 for good> [--by <who>]
//! AccountsCli <config.properties> unban <name>
//! AccountsCli <config.properties> mute <name> <minutes, -1 for good, 0 lifts> [--global-chat]
//! AccountsCli <config.properties> rename <name> <new name> [--inappropriate] [--reason <text>] [--by <who>] [--admin-only]
//! AccountsCli <config.properties> tokens <names file> --out <file> [--days <n>]
//! ```
//!
//! `tokens` mints a login token for each account named in the file, one a line, for bots that open their channels of
//! the bot transport with one (docs/bot-transport.md §4), valid `--days` (30 unless set) and as long again after each
//! use, and writes them to `--out`, made readable by its owner alone, as `name<TAB>token` lines; a token is never
//! printed.
//!
//! A password is read from `--password-file`'s first line, else asked twice on the console without echo, else read
//! from standard input's first line; it is never an argument, which other users of the box could read. The password,
//! the group, a ban and a mute are the account's user's, so every account of that user's, in every realm
//! (docs/2026-11-27-users-and-accounts.md): `create` alone makes the account a user of its own with the password, as a
//! registration does, and `create --user` gives it to a user (`UsersCli`'s reference: `#<id>`,
//! `<provider>:<subject>` or an account's name), whose password it takes, asking none; a rename of a player online is
//! made at their logout. A refusal (a rename of an account held by a world that is down, a name taken or against the
//! rules, a group above the operator's) prints why and exits 1; a usage error exits 2. `--admin-only` gives a name
//! only an Admin or the operator gives (`fastrsc_server::login::admin_only_names`), which is refused without it.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::Path;

use fastrsc_importer::import_policy;

use crate::accounts::{Account, Error, Refusal, Refused};
use crate::operator::Operator;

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

const WITH_VALUE: [&str; 7] = ["--ip", "--password-file", "--by", "--reason", "--user", "--out", "--days"];
const FLAGS: [&str; 4] = ["--owner", "--global-chat", "--inappropriate", "--admin-only"];

/// `AccountsCli.Args`: the arguments after the config and the command: options with a value, flags, and the rest in
/// order.
struct Args {
    positional: Vec<String>,
    options: HashMap<String, String>,
}

impl Args {
    fn of(args: &[String]) -> Result<Args, String> {
        let mut positional = Vec::new();
        let mut options = HashMap::new();
        let mut i = 2;
        while i < args.len() {
            let s = &args[i];
            if WITH_VALUE.contains(&s.as_str()) {
                if i + 1 >= args.len() {
                    return Err(format!("{s} needs a value"));
                }
                i += 1;
                options.insert(s.clone(), args[i].clone());
            } else if FLAGS.contains(&s.as_str()) {
                options.insert(s.clone(), String::new());
            } else if s.starts_with("--") {
                return Err(format!("no option {s}"));
            } else {
                positional.push(s.clone());
            }
            i += 1;
        }
        Ok(Args { positional, options })
    }

    fn option<'a>(&'a self, name: &str, otherwise: Option<&'a str>) -> Option<&'a str> {
        self.options.get(name).map(String::as_str).or(otherwise)
    }

    fn flag(&self, name: &str) -> bool {
        self.options.contains_key(name)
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
    if args.len() < 3 {
        usage(err).map_err(io)?;
        return Ok(2);
    }
    let a = match Args::of(args) {
        Ok(a) => a,
        Err(why) => {
            writeln!(err, "{why}").map_err(io)?;
            usage(err).map_err(io)?;
            return Ok(2);
        }
    };
    let op = Operator::open(Path::new(&args[0]), &std::env::temp_dir()).map_err(|e| e.to_string())?;
    let done = command(&op, &args[1], &a, out, err);
    op.close();
    match done {
        Ok(code) => Ok(code),
        Err(Stop::Refused(r)) => {
            writeln!(err, "refused: {}", r.message()).map_err(io)?;
            Ok(1)
        }
        Err(Stop::Usage(why)) => {
            writeln!(err, "{why}").map_err(io)?;
            usage(err).map_err(io)?;
            Ok(2)
        }
        Err(Stop::Thrown(t)) => Err(t),
    }
}

fn command(op: &Operator, command: &str, a: &Args, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Stop> {
    let accounts = op.accounts();
    let pos = &a.positional;
    match command {
        "lookup" => {
            need(pos, 1)?;
            print(out, &accounts.lookup(&pos[0])?)?;
        }
        "name" => {
            need(pos, 1)?;
            let n = accounts.name_check(&pos[0])?;
            if n.available {
                writeln!(out, "{} is free", n.name)?;
            } else {
                writeln!(out, "{} cannot be taken: {}", n.name, n.reason.as_deref().unwrap_or("null"))?;
            }
            return Ok(if n.available { 0 } else { 1 });
        }
        "create" => {
            need(pos, 1)?;
            let ip = a.option("--ip", Some("0.0.0.0")).unwrap_or_default();
            let made = match a.option("--user", None) {
                Some(reference) => {
                    let Some(user) = accounts.users().resolve(Some(reference))? else {
                        return Err(Stop::Refused(Refused::new(Refusal::NotFound, format!("no user {reference}"))));
                    };
                    accounts.create_for(user, &pos[0], ip, a.flag("--admin-only"))?
                }
                None => {
                    let password = password(a.option("--password-file", None))?;
                    accounts.create_given(&pos[0], &password, ip, a.flag("--admin-only"))?
                }
            };
            writeln!(
                out,
                "made {} (identity {}, user #{}); each realm makes its character at the first login there",
                made.username, made.id, made.user_id
            )?;
        }
        "password" => {
            need(pos, 1)?;
            let password = password(a.option("--password-file", None))?;
            accounts.set_password(&pos[0], &password)?;
            writeln!(out, "set the game password of {}'s user, which every account of theirs logs in with", pos[0])?;
        }
        "group" => {
            need(pos, 2)?;
            let g = accounts.set_group(&pos[0], &pos[1], a.flag("--owner"))?;
            writeln!(out, "set {} to group {} ({}) from {}", g.username, g.after, group_name(g.after), g.before)?;
        }
        "ban" => {
            need(pos, 2)?;
            let b = accounts.ban(&pos[0], long(&pos[1])?, a.option("--by", Some("operator")))?;
            writeln!(out, "banned {} in every realm {}", pos[0], until(b.until))?;
        }
        "unban" => {
            need(pos, 1)?;
            let n = accounts.unban(&pos[0])?;
            writeln!(out, "lifted {n} ban{} of {}", if n == 1 { "" } else { "s" }, pos[0])?;
        }
        "mute" => {
            need(pos, 2)?;
            let m = accounts.mute(&pos[0], long(&pos[1])?, a.flag("--global-chat"))?;
            let what = format!("{}{} in every realm", pos[0], if m.global_only { "'s global chat" } else { "" });
            if m.until == 0 {
                writeln!(out, "lifted the mute of {what}")?;
            } else {
                writeln!(out, "muted {what} {}", until(m.until))?;
            }
        }
        "rename" => {
            need(pos, 2)?;
            let r = accounts.rename_given(
                &pos[0],
                &pos[1],
                a.flag("--inappropriate"),
                a.option("--reason", Some("")),
                a.option("--by", Some("operator")).unwrap_or_default(),
                a.flag("--admin-only"),
            )?;
            let done = if r.at_logout {
                format!("{} is online: renamed to {} at their logout", r.from, r.to)
            } else {
                format!("renamed {} to {}", r.from, r.to)
            };
            writeln!(out, "{done} (change type {}, former name \"{}\")", r.change_type, r.former_name)?;
        }
        "tokens" => {
            need(pos, 1)?;
            let Some(to) = a.option("--out", None) else {
                return Err(Stop::Usage("tokens needs --out <file>".to_string()));
            };
            let days = long(a.option("--days", Some("30")).unwrap_or_default())?;
            if !(1..=3650).contains(&days) {
                return Err(Stop::Usage(format!("--days is 1 to 3650, not {days}")));
            }
            let names: Vec<String> = read_all_lines(Path::new(&pos[0]))?
                .iter()
                .map(|s| fastrsc_java::string::trim(s).to_string())
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
                .collect();
            let minted = accounts.mint_login_tokens(&names, days * 86_400_000)?;
            let file = Path::new(to);
            match std::fs::remove_file(file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            let mut text = String::new();
            for (name, token) in &minted {
                text.push_str(name);
                text.push('\t');
                text.push_str(token);
                text.push('\n');
            }
            {
                use std::os::unix::fs::OpenOptionsExt;
                let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?;
                f.write_all(text.as_bytes())?;
            }
            writeln!(
                out,
                "minted {} login token{} valid {days} days into {}",
                minted.len(),
                if minted.len() == 1 { "" } else { "s" },
                unix_path(to)
            )?;
        }
        _ => {
            usage(err)?;
            return Ok(2);
        }
    }
    Ok(0)
}

/// `Path.of(s).toString()`: a Unix path without its repeated and trailing slashes.
fn unix_path(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

fn group_name(group: i32) -> &'static str {
    import_policy::groups(group).unwrap_or("unknown")
}

/// `Long.parseLong`: a `NumberFormatException` a usage error, by its message.
fn long(s: &str) -> Result<i64, Stop> {
    fastrsc_java::number::parse_long(s, 10).map_err(|_| Stop::Usage(format!("For input string: \"{s}\"")))
}

/// `Instant.ofEpochMilli(ms).toString()`.
fn instant(ms: i64) -> String {
    fastrsc_server::host::server_log::instant(ms.div_euclid(1000), (ms.rem_euclid(1000) * 1_000_000) as u32)
}

fn until(until: i64) -> String {
    if until == -1 { "for good".to_string() } else { format!("until {}", instant(until)) }
}

fn print(out: &mut dyn Write, a: &Account) -> Result<(), Stop> {
    let formerly = if a.former_name.is_empty() { String::new() } else { format!(", formerly {}", a.former_name) };
    writeln!(out, "{} (identity {}, user #{}){formerly}", a.username, a.id, a.user_id)?;
    writeln!(out, "  made {} from {}", instant(a.created_at * 1000), a.creation_ip)?;
    if a.sessions.is_empty() {
        writeln!(out, "  offline")?;
    }
    for s in &a.sessions {
        writeln!(
            out,
            "  online on world {} ({}){}",
            s.world,
            s.world_name,
            if s.live { "" } else { ", its heartbeat stale" }
        )?;
    }
    writeln!(
        out,
        "  group {} ({}){}{}{}",
        a.group,
        a.group_name,
        if a.banned_until != 0 { format!(", banned {}", until(a.banned_until)) } else { String::new() },
        if a.mute_expires != 0 { format!(", muted {}", until(a.mute_expires)) } else { String::new() },
        if a.global_mute != 0 && a.global_mute != a.mute_expires {
            format!(", global chat muted {}", until(a.global_mute))
        } else {
            String::new()
        }
    )?;
    for c in &a.characters {
        let last = if c.last_login == 0 {
            "never".to_string()
        } else {
            format!("{} from {}", instant(c.last_login * 1000), c.last_ip)
        };
        writeln!(out, "  {}: character {}, last login {last}", c.realm, c.id)?;
    }
    if a.characters.is_empty() {
        writeln!(out, "  no character yet")?;
    }
    for f in &a.former_names {
        let reason = if fastrsc_java::string::is_blank(&f.reason) { String::new() } else { format!(": {}", f.reason) };
        writeln!(
            out,
            "  was {} until {} (change type {}, by {}{reason})",
            f.name,
            instant(f.changed_at * 1000),
            f.change_type,
            f.changed_by
        )?;
    }
    for i in &a.imports {
        writeln!(
            out,
            "  imported from {} #{} {} into {}",
            i.source_server,
            i.source_account,
            i.source_username,
            i.realm.as_deref().unwrap_or("null")
        )?;
    }
    Ok(())
}

/// `Files.readAllLines`: UTF-8, split at `\n`, `\r` and `\r\n`.
fn read_all_lines(path: &Path) -> Result<Vec<String>, Stop> {
    let bytes = std::fs::read(path).map_err(|e| no_file(path, e))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Stop::Thrown("java.nio.charset.MalformedInputException: Input length = 1".to_string()))?;
    Ok(java_lines(&text))
}

/// `String.lines`: the text split at `\n`, `\r` and `\r\n`, no empty last line.
fn java_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find(['\n', '\r']) {
            Some(at) => {
                out.push(rest[..at].to_string());
                let skip = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
                rest = &rest[at + skip..];
            }
            None => {
                out.push(rest.to_string());
                rest = "";
            }
        }
    }
    out
}

/// A file that does not open as Java's `Files` throws for it: `NoSuchFileException` by its path.
fn no_file(path: &Path, e: std::io::Error) -> Stop {
    if e.kind() == std::io::ErrorKind::NotFound {
        Stop::Thrown(format!("java.nio.file.NoSuchFileException: {}", path.display()))
    } else {
        Stop::Thrown(format!("java.nio.file.FileSystemException: {}: {e}", path.display()))
    }
}

/// `AccountsCli.password`: `file`'s first line when named, else the console twice, else standard input's first
/// line.
fn password(file: Option<&str>) -> Result<String, Stop> {
    if let Some(file) = file {
        let path = Path::new(file);
        let bytes = std::fs::read(path).map_err(|e| no_file(path, e))?;
        let text = String::from_utf8(bytes)
            .map_err(|_| Stop::Thrown("java.nio.charset.MalformedInputException: Input length = 1".to_string()))?;
        return Ok(java_lines(&text).into_iter().next().unwrap_or_default());
    }
    if let Some(typed) = console_password()? {
        return Ok(typed);
    }
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line)?;
    if read == 0 {
        return Err(Stop::Usage("no password on standard input".to_string()));
    }
    // `BufferedReader.readLine`: the line without its end, `\n`, `\r` or `\r\n`.
    Ok(java_lines(&line).into_iter().next().unwrap_or_default())
}

/// `System.console().readPassword` twice, with the prompts `Password: ` and `Again: `, when standard input and
/// output are a terminal (`System.console()` is one then alone); none otherwise. The two differing is a usage error.
fn console_password() -> Result<Option<String>, Stop> {
    use rustix::termios::{self, LocalModes, OptionalActions};
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    if !termios::isatty(&stdin) || !termios::isatty(&stdout) {
        return Ok(None);
    }
    let read = |prompt: &str| -> Result<Option<String>, Stop> {
        let mut o = stdout.lock();
        write!(o, "{prompt}")?;
        o.flush()?;
        let before = termios::tcgetattr(&stdin).map_err(|e| Stop::Thrown(e.to_string()))?;
        let mut quiet = before.clone();
        quiet.local_modes.remove(LocalModes::ECHO);
        termios::tcsetattr(&stdin, OptionalActions::Flush, &quiet).map_err(|e| Stop::Thrown(e.to_string()))?;
        let mut line = String::new();
        let got = stdin.lock().read_line(&mut line);
        termios::tcsetattr(&stdin, OptionalActions::Flush, &before).map_err(|e| Stop::Thrown(e.to_string()))?;
        writeln!(o)?;
        if got? == 0 {
            return Ok(None);
        }
        Ok(java_lines(&line).into_iter().next().or(Some(String::new())))
    };
    let first = read("Password: ")?;
    let again = read("Again: ")?;
    match (first, again) {
        (Some(f), Some(a)) if f == a => Ok(Some(f)),
        _ => Err(Stop::Usage("the two passwords differ".to_string())),
    }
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
    writeln!(err, "AccountsCli <config.properties> tokens <names file> --out <file> [--days <n>]")?;
    writeln!(err, "AccountsCli <config.properties> lookup <name>")?;
    writeln!(err, "AccountsCli <config.properties> name <name>")?;
    writeln!(
        err,
        "AccountsCli <config.properties> create <name> [--ip <address>] [--password-file <file>] [--admin-only] [--user <user>]"
    )?;
    writeln!(err, "AccountsCli <config.properties> password <name> [--password-file <file>]")?;
    writeln!(err, "AccountsCli <config.properties> group <name> <group id or name> [--owner]")?;
    writeln!(err, "AccountsCli <config.properties> ban <name> <minutes, -1 for good> [--by <who>]")?;
    writeln!(err, "AccountsCli <config.properties> unban <name>")?;
    writeln!(err, "AccountsCli <config.properties> mute <name> <minutes, -1 for good, 0 lifts> [--global-chat]")?;
    writeln!(
        err,
        "AccountsCli <config.properties> rename <name> <new name> [--inappropriate] [--reason <text>] [--by <who>] [--admin-only]"
    )
}
