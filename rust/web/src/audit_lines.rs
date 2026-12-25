//! `AuditLines`: how the staff pages word a staff row (docs/staff-pages.md, Audit): its action's label, who did it,
//! and what it did on one plain line. Each reads the row as the reader may see it (its detail through `StaffView`),
//! so a line holds nothing the detail does not; a field an older row lacks is left out of its line.
//!
//! A row's detail is the JSON object Jackson reads into a `Map<String, Object>`: a JSON null is a key held with no
//! value, which `get` gives as none and `containsKey` still finds.

use std::sync::LazyLock;

use fastrsc_admin::json::Value;
use fastrsc_admin::staff_reads::{self, StaffRow};
use fastrsc_importer::import_policy;
use fastrsc_java::regex::Pattern;
use fastrsc_java::{character, decimal, number, string};
use fastrsc_world::quests::QuestList;

/// The issuer of what the operator's tools on the box do.
pub const OPERATOR: &str = "Operator (box CLI)";
/// Who a player's own action is by.
pub const PLAYER: &str = "the player";
/// The issuer of what the server does of itself.
pub const SYSTEM: &str = "System";

const LABELS: [(&str, &str); 34] = [
    ("staff_read", "Viewed"),
    ("user_lookup", "User lookup"),
    ("map_session", "Website session"),
    ("operator_session", "Operator session"),
    ("view_as", "View as"),
    ("staff_edit", "Character edit"),
    ("setgroup", "Group change"),
    ("ban", "Ban"),
    ("unban", "Unban"),
    ("mute", "Mute"),
    ("kick", "Kick"),
    ("logout", "Logout"),
    ("rename", "Rename"),
    ("password", "Password set"),
    ("copy password", "Password copied"),
    ("in play", "In-game change"),
    ("ip unmute", "IP unmute"),
    ("unmute by IP", "Unmute by IP"),
    ("account", "Account change"),
    ("ipban", "IP ban"),
    ("ipmute", "IP mute"),
    ("filter_words", "Filter words"),
    ("auction_delete", "Auction removed"),
    ("staff_command", "Staff command"),
    ("user_made", "User made"),
    ("account_made", "Account made"),
    ("user_deleted", "User deleted"),
    ("user_account_moved", "Account moved"),
    ("user_sanctions_merged", "Sanctions merged"),
    ("user_login_linked", "Login linked"),
    ("user_login_unlinked", "Login unlinked"),
    ("user_login_moved", "Login moved"),
    ("user_online_limit", "Online limit"),
    ("signup_policy", "Sign-up policy"),
];

/// Upstream's staff_logs actions by number (StaffLog.java:13-35).
const STAFF_LOGS: [&str; 23] = [
    "Mute",
    "Unmute",
    "Summon",
    "Goto",
    "Take",
    "Put",
    "Kick",
    "Update",
    "Stop event",
    "Set event",
    "Blink",
    "Temporary ban",
    "Fatigue",
    "Say",
    "Invisible",
    "Teleport",
    "Send",
    "Town",
    "Check",
    "Unban",
    "Permanent ban",
    "Global drop",
    "Wipe items",
];

const LOG_PREFIX: &str = "staff_log ";

/// `Character.toUpperCase(s.charAt(0)) + s.substring(1)`, by UTF-16 unit: a first character outside the BMP stays.
fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return String::new() };
    let up = if (first as u32) < 0x10000 { char::from_u32(character::to_upper_case(first as u32)) } else { None };
    let mut out = String::with_capacity(s.len());
    out.push(up.unwrap_or(first));
    out.push_str(chars.as_str());
    out
}

/// An action as the pages name it: its label, or the action itself with its underscores as spaces, capitalised.
pub fn label(action: &str) -> String {
    if let Some((_, known)) = LABELS.iter().find(|(a, _)| *a == action) {
        return known.to_string();
    }
    if let Some(code) = action.strip_prefix(LOG_PREFIX) {
        let name = match number_of_text(code) {
            Some(n) if (0..STAFF_LOGS.len() as i64).contains(&n) => STAFF_LOGS[n as usize],
            _ => code,
        };
        return format!("Staff log: {name}");
    }
    let replaced = action.replace('_', " ");
    let words = string::strip(&replaced);
    if words.is_empty() { action.to_string() } else { capitalised(words) }
}

/// Whether the audit leaves rows of `action` out until they are asked for ([`staff_reads::ROUTINE`]).
pub fn routine(action: &str) -> bool {
    staff_reads::ROUTINE.contains(&action)
}

fn action(r: &StaffRow) -> &str {
    r.action.as_deref().expect("a staff row has an action")
}

/// Who did it: a person by name, or [`OPERATOR`], [`PLAYER`] or [`SYSTEM`]. The operator's tools write the issuer
/// `operator` with no user; a player's own account writes `self`; a logout its own user asked for elsewhere is the
/// player's, whatever its issuer says of how.
pub fn by(r: &StaffRow) -> String {
    let issuer = match r.issuer.as_deref() {
        Some(i) if !string::is_blank(i) => i,
        _ => return SYSTEM.to_string(),
    };
    if operator(r) {
        return OPERATOR.to_string();
    }
    if issuer == "self" || action(r) == "logout" {
        return PLAYER.to_string();
    }
    issuer.to_string()
}

fn operator(r: &StaffRow) -> bool {
    r.issuer.as_deref() == Some("operator") && r.issuer_user_id.is_none() && r.world == 0
}

/// A detail: a JSON object's keys and values, a JSON null held as [`Value::Null`].
#[derive(Clone, Copy)]
struct Detail<'a>(&'a [(String, Value)]);

impl<'a> Detail<'a> {
    const EMPTY: Detail<'static> = Detail(&[]);

    /// `get`: none for a key absent or held with no value.
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v).filter(|v| !v.is_null())
    }

    fn contains_key(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    fn text(&self, key: &str) -> Option<String> {
        text(self.get(key))
    }

    /// `text`, written as Java's `+` writes a null.
    fn text_or_null(&self, key: &str) -> String {
        self.text(key).unwrap_or_else(|| "null".to_string())
    }

    fn number(&self, key: &str) -> Option<i64> {
        number(self.get(key))
    }

    fn is(&self, key: &str, text: &str) -> bool {
        self.get(key).and_then(Value::as_str) == Some(text)
    }

    fn is_true(&self, key: &str) -> bool {
        matches!(self.get(key), Some(Value::Bool(true)))
    }

    fn map(&self, key: &str) -> Option<Detail<'a>> {
        self.get(key).and_then(Value::as_map).map(Detail)
    }

    fn list(&self, key: &str) -> Option<&'a [Value]> {
        self.get(key).and_then(Value::as_list)
    }
}

/// What the row did, on one line: empty where it holds nothing to say.
pub fn line(r: &StaffRow) -> String {
    let d = r.detail.as_ref().and_then(Value::as_map).map_or(Detail::EMPTY, Detail);
    let action = action(r);
    if action.starts_with(LOG_PREFIX) {
        return join(": ", d.text("affected_player"), d.text("extra"));
    }
    match action {
        "staff_edit" => edit(d),
        "setgroup" => group(d),
        "logout" => logout(r, d),
        "rename" => join(" → ", d.text("from"), d.text("to")),
        "user_account_moved" => format!(
            "{} moved from {} to {}",
            r.account.as_deref().unwrap_or("an account"),
            user(d.get("from_user")),
            user(d.get("to_user"))
        ),
        "user_sanctions_merged" => format!(
            "sanctions of {} merged{}{}",
            user(d.get("from_user")),
            d.text("account").map_or_else(String::new, |a| format!(" with {a}")),
            ban(d, r.at_ms, ", ")
        ),
        "user_login_linked" => format!("linked {}", login(d)),
        "user_login_unlinked" => format!("unlinked {}", login(d)),
        "user_login_moved" => format!("moved {} to {}", login(d), user(d.get("to_user"))),
        "user_online_limit" => {
            if d.is("online_limit", "default") {
                "online limit back to the default".to_string()
            } else {
                format!("online limit {}", d.text_or_null("online_limit"))
            }
        }
        "user_made" => {
            if d.get("provider").is_some() {
                format!("signed up with {}", login(d))
            } else {
                format!(
                    "made {}{}",
                    if d.text("test").as_deref() == Some("true") { "test login" } else { "user" },
                    d.text("label").map_or_else(String::new, |l| format!(" {l}"))
                )
            }
        }
        "account_made" => format!("made account{}", d.text("name").map_or_else(String::new, |n| format!(" {n}"))),
        "user_deleted" => format!(
            "deleted user{}{}",
            d.text("handle").map_or_else(String::new, |h| format!(" @{h}")),
            d.text("label").map_or_else(String::new, |l| format!(" ({l})"))
        ),
        "signup_policy" => policy(d),
        "user_lookup" => lookup(r, d),
        "staff_read" => read(d),
        "map_session" => session(d),
        "operator_session" => operator_session(r, d),
        "view_as" => view_as(r, d),
        "ipban" | "ipmute" => ip_sanction(action, d),
        "filter_words" => words(d),
        "auction_delete" => auction(d),
        "staff_command" => command(d),
        "password" => "set the game password".to_string(),
        "copy password" => format!("password copied from {}", d.text_or_null("password_of")),
        _ => change(action, r.at_ms, d),
    }
}

// Account changes.

/// A group's change: the group it replaced where the row stored it, then the new one.
fn group(d: Detail) -> String {
    let from = if d.contains_key("from_rank") { d.get("from_rank") } else { d.get("from") };
    let Some(to) = group_name(d.get("rank")) else { return String::new() };
    match group_name(from) {
        None => format!("set to {to}"),
        Some(was) => format!("{was} → {to}"),
    }
}

fn group_name(rank: Option<&Value>) -> Option<String> {
    let n = number(rank)?;
    Some(import_policy::groups(n as i32).map_or_else(|| format!("group {n}"), str::to_string))
}

/// An account change, a ban, a mute or a kick, the world's or the website's: the group, the ban, each mute and the
/// kick it made, in that order.
fn change(action: &str, at_ms: i64, d: Detail) -> String {
    let mut parts = Vec::new();
    if d.contains_key("rank") {
        parts.push(format!("group {}", group(d)));
    }
    let ban = ban(d, at_ms, "");
    if !ban.is_empty() {
        parts.push(ban);
    } else if action == "unban" {
        parts.push("unbanned".to_string());
    }
    if d.contains_key("minutes") && action == "mute" {
        parts.push(mute(if d.is_true("global") { "global mute" } else { "mute" }, d.number("minutes")));
    }
    flag_mute(&mut parts, d, "mute_expires", "mute", at_ms);
    flag_mute(&mut parts, d, "global_mute", "global mute", at_ms);
    if d.text("shadow_mute").as_deref() == Some("true") || d.is_true("shadow") {
        parts.push("shadow".to_string());
    }
    if d.contains_key("map_hidden") {
        parts.push(
            if d.text("map_hidden").as_deref() == Some("true") { "hidden on the map" } else { "shown on the map" }
                .to_string(),
        );
    }
    if d.contains_key("kick_world") {
        parts.push(kicked(d.get("kick_world"), "kicked from"));
    } else if action == "kick" {
        parts.push("kicked".to_string());
    }
    if let Some(related) = d.text("related_to") {
        parts.push(format!("related to {related}"));
    }
    if let Some(of) = d.text("user_of") {
        parts.push(format!("as a user of {of}"));
    }
    let line = parts.join(", ");
    match d.text("reason") {
        None => line,
        Some(reason) => format!("{line}{}\"{reason}\"", if line.is_empty() { "" } else { ": " }),
    }
}

/// A ban's end (`banned_until_ms`) as a line after `lead`: empty where the row holds none.
fn ban(d: Detail, at_ms: i64, lead: &str) -> String {
    if !d.contains_key("banned_until_ms") {
        return String::new();
    }
    let Some(until) = d.number("banned_until_ms") else { return String::new() };
    let what = match until {
        0 => "unbanned".to_string(),
        -1 => "banned for good".to_string(),
        u if u <= at_ms => "ban ended".to_string(),
        u => format!("banned for {}", span(u.wrapping_sub(at_ms))),
    };
    format!("{lead}{what}")
}

fn flag_mute(parts: &mut Vec<String>, d: Detail, key: &str, what: &str, at_ms: i64) {
    if !d.contains_key(key) {
        return;
    }
    match d.number(key) {
        None | Some(0) => parts.push(format!("{what} lifted")),
        Some(until) if until != -1 && until <= at_ms => parts.push(format!("{what} lifted")),
        Some(-1) => parts.push(format!("{what} for good")),
        Some(until) => parts.push(format!("{what} for {}", span(until.wrapping_sub(at_ms)))),
    }
}

fn mute(what: &str, minutes: Option<i64>) -> String {
    match minutes {
        None => what.to_string(),
        Some(0) => format!("{what} lifted"),
        Some(-1) => format!("{what} for good"),
        Some(m) => format!("{what} for {}", span(m.wrapping_mul(60_000))),
    }
}

fn kicked(world: Option<&Value>, lead: &str) -> String {
    match number(world) {
        None | Some(0) => "not online".to_string(),
        Some(w) => format!("{lead} world {w}"),
    }
}

/// A logout the player's own user asked for elsewhere: where it took them from, and why, as the issuer records it (a
/// website sign-out, a revoked session, a password changed).
fn logout(r: &StaffRow, d: Detail) -> String {
    let mut place = kicked(d.get("kick_world"), "logged out of");
    if place == "not online" {
        place = "logged out (not online)".to_string();
    }
    let why = if operator(r) {
        ""
    } else {
        match r.issuer.as_deref().unwrap_or("") {
            "logout" => "signed out on the website",
            "session revoked" => "session revoked",
            "" => "",
            _ => "game password changed",
        }
    };
    if why.is_empty() { place } else { format!("{place}: {why}") }
}

/// A user by handle; [`staff_reads::DELETED`] for one deleted since.
fn user(handle: Option<&Value>) -> String {
    match text(handle) {
        None => "a deleted user".to_string(),
        Some(h) if h == staff_reads::DELETED => "a deleted user".to_string(),
        Some(h) => format!("@{h}"),
    }
}

/// A provider login: the provider, capitalised, and its username where the row names it.
fn login(d: Detail) -> String {
    let p = d.text("provider").map_or_else(|| "a login".to_string(), |p| capitalised(&p));
    match d.text("login") {
        None => p,
        Some(name) => format!("{p} ({name})"),
    }
}

fn policy(d: Detail) -> String {
    let mut parts = Vec::new();
    if d.contains_key("default_online_limit") {
        parts.push(format!("default online limit {}", d.text_or_null("default_online_limit")));
    }
    if d.contains_key("accounts_need_login") {
        parts.push(
            if d.is_true("accounts_need_login") { "accounts need a login" } else { "accounts need no login" }
                .to_string(),
        );
    }
    if d.get("create_burst").is_some() {
        parts.push(format!("create burst {}", d.text_or_null("create_burst")));
    }
    if let Some(refill) = d.number("create_refill_seconds") {
        parts.push(format!("refill every {}", span(refill.wrapping_mul(1000))));
    }
    parts.join(", ")
}

// Looking.

fn lookup(r: &StaffRow, d: Detail) -> String {
    if d.is("error", "not_found") {
        let whom = d.text("by_handle").map_or_else(|| "a user".to_string(), |h| format!("@{h}"));
        return format!("looked for {whom}: not found");
    }
    if d.text("read").as_deref() == Some("users") {
        let how = match d.text("by").as_deref() {
            None => String::new(),
            Some("subject") => " by provider id".to_string(),
            Some("handle") => " by handle".to_string(),
            Some(by) => format!(" by {by}"),
        };
        let q = d.text("q").map_or_else(String::new, |q| format!(" \"{q}\""));
        let found = d.list("found").map_or(0, <[Value]>::len);
        return format!("searched users{how}{q}: {found} found");
    }
    match &r.user {
        None => "looked at a user".to_string(),
        Some(u) => format!("looked at {}", user(Some(&Value::Str(u.clone())))),
    }
}

/// What the staff read operations look at, by operation.
const READS: [(&str, &str); 25] = [
    ("account", "an account"),
    ("action_kinds", "the audit's actions"),
    ("actions", "the audit"),
    ("character", "a character"),
    ("character_live", "a character live"),
    ("character_page", "a character"),
    ("characters", "the characters"),
    ("character_sessions", "a character's sessions"),
    ("check", "a check"),
    ("filter_words", "the filter words"),
    ("handovers", "a character's hand-overs"),
    ("history", "an account's staff rows"),
    ("ip_sanctions", "the IP sanctions"),
    ("login_accounts", "the accounts of an address"),
    ("login_addresses", "an account's addresses"),
    ("login_refusals", "the refused logins"),
    ("logins", "the login history"),
    ("logins_online", "who was online"),
    ("player", "a player"),
    ("player_activity", "a player's activity"),
    ("player_sessions", "a player's sessions"),
    ("report", "a report"),
    ("reports", "the reports"),
    ("user_logins", "the logins"),
    ("logs", "the game log"),
];

/// The read arguments a line names, each by its value.
const READ_ARGS: [&str; 6] = ["q", "name", "by_handle", "realm", "issuer", "account"];

fn read(d: Detail) -> String {
    let what = match d.text("op") {
        None => "a staff page".to_string(),
        Some(op) => READS.iter().find(|(k, _)| *k == op).map_or_else(|| op.replace('_', " "), |(_, v)| v.to_string()),
    };
    let mut named = Vec::new();
    if let Some(args) = d.map("args") {
        for k in READ_ARGS {
            if let Some(v) = args.text(k) {
                named.push(match k {
                    "by_handle" => format!("@{v}"),
                    "q" => format!("\"{v}\""),
                    _ => v,
                });
            }
        }
    }
    let mut b = format!("viewed {what}");
    if !named.is_empty() {
        b.push_str(&format!(" ({})", named.join(", ")));
    }
    if d.get("refused").is_some() {
        b.push_str(": refused");
    } else if let Some(error) = d.text("error") {
        b.push_str(&format!(": {}", error.replace('_', " ")));
    } else if d.get("failed").is_some() {
        b.push_str(": failed");
    }
    b
}

/// A website session's opening or end; an address only where the reader sees addresses, in the row's detail.
fn session(d: Detail) -> String {
    match d.text("event").as_deref() {
        Some("login") => return "signed in".to_string(),
        Some("end") => {}
        _ => return String::new(),
    }
    match d.text("reason").as_deref() {
        None | Some("logout") => "signed out".to_string(),
        Some("expired") => "session expired".to_string(),
        Some(reason) => format!("session ended: {}", reason.strip_prefix("revoked: ").unwrap_or(reason)),
    }
}

fn operator_session(r: &StaffRow, d: Detail) -> String {
    let target = r.user.as_ref().map_or_else(String::new, |u| format!(" for {}", user(Some(&Value::Str(u.clone())))));
    let lasting = match d.number("until_ms") {
        Some(until) if until > r.at_ms => format!(" lasting {}", span(until.wrapping_sub(r.at_ms))),
        _ => String::new(),
    };
    let label = match d.text("label") {
        Some(l) if !l.is_empty() => format!(" \"{l}\""),
        _ => String::new(),
    };
    format!("opened a website session{label}{target}{lasting}")
}

/// A View as session's start, for how long, or its end and why.
fn view_as(r: &StaffRow, d: Detail) -> String {
    let who = match &r.user {
        None => user(d.get("as")),
        Some(u) => user(Some(&Value::Str(u.clone()))),
    };
    let as_ = format!(" {who}");
    match d.text("event").as_deref() {
        Some("start") => {
            let lasting = match d.number("until_ms") {
                Some(until) if until > r.at_ms => format!(" for {}", span(until.wrapping_sub(r.at_ms))),
                _ => String::new(),
            };
            return format!("viewing as{as_}{lasting}");
        }
        Some("end") => {}
        _ => return String::new(),
    }
    match d.text("reason").as_deref() {
        None | Some("logout") => format!("ended viewing as{as_}"),
        Some("expired") => format!("viewing as{as_} expired"),
        Some(reason) => format!("viewing as{as_} ended: {}", reason.strip_prefix("revoked: ").unwrap_or(reason)),
    }
}

// The rest.

fn ip_sanction(action: &str, d: Detail) -> String {
    let what = if action == "ipban" { "IP ban" } else { "IP mute" };
    let ip = d.text("ip");
    let on = ip.as_ref().map_or_else(String::new, |ip| format!(" on {ip}"));
    let line = match d.number("minutes") {
        Some(0) => format!("{what} lifted{on}"),
        minutes => format!(
            "{}{}{}",
            if action == "ipban" { "banned " } else { "muted " },
            ip.as_deref().unwrap_or("an address"),
            match minutes {
                None => String::new(),
                Some(-1) => " for good".to_string(),
                Some(m) => format!(" for {}", span(m.wrapping_mul(60_000))),
            }
        ),
    };
    match d.text("reason") {
        None => line,
        Some(reason) => format!("{line}: \"{reason}\""),
    }
}

fn words(d: Detail) -> String {
    let mut parts = Vec::new();
    if let Some(l) = d.list("added").filter(|l| !l.is_empty()) {
        parts.push(format!("added {}", quoted(l)));
    }
    if let Some(l) = d.list("removed").filter(|l| !l.is_empty()) {
        parts.push(format!("removed {}", quoted(l)));
    }
    let list = d.text("list").map_or_else(String::new, |l| format!("{}: ", l.replace('_', " ")));
    format!("{list}{}", if parts.is_empty() { "no change".to_string() } else { parts.join(", ") })
}

fn quoted(l: &[Value]) -> String {
    l.iter().map(|x| format!("\"{}\"", value_of(x))).collect::<Vec<_>>().join(", ")
}

fn auction(d: Detail) -> String {
    let mut b = format!("removed {} auction", d.text("seller").map_or_else(|| "an".to_string(), |s| format!("{s}'s")));
    if let Some(item) = d.number("item") {
        let amount = d.number("amount").map_or_else(String::new, |a| format!("{} × ", grouped(a)));
        b.push_str(&format!(" of {amount}item {item}"));
    }
    if let Some(price) = d.number("price") {
        b.push_str(&format!(" at {} gp", grouped(price)));
    }
    b
}

/// A staff command as typed, and how it ended where it did not run to its end.
fn command(d: Detail) -> String {
    let line = format!(
        "{}{}",
        d.text("command").unwrap_or_default(),
        d.text("arguments").map_or_else(String::new, |a| format!(" {a}"))
    );
    let line = string::strip(&line);
    match d.text("result").as_deref() {
        None | Some("ran") => line.to_string(),
        Some(result) => format!("{line} ({result})"),
    }
}

// Edits.

/// `set <name> to <current>/<max>`, the line a stat's edit answers with (LiveEdits, StoredEdits).
static STAT: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::compile(r"set (.+) to -?\d+/-?\d+").expect("the stat pattern compiles"));
/// `set <name> experience to <whole> at <current>/<max>`, the line an experience edit answers with.
static XP: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(r"set (.+) experience to [\d,]+ at -?\d+/-?\d+").expect("the experience pattern compiles")
});

/// The first group of `p` where it matches the whole of `result`.
fn matched(p: &Pattern, result: Option<&str>) -> Option<String> {
    let result = result?;
    let mut m = p.matcher(result);
    if !m.matches().expect("an edit's pattern runs") {
        return None;
    }
    m.group(1).expect("an edit's pattern runs").map(str::to_string)
}

/// A character edit made: what it set or moved, from what it read to what it left. An item's op names each place its
/// count changed; an equip or unequip its own line alone, as its counts are kept by item id.
fn edit(d: Detail) -> String {
    if let Some(batch) = d.map("op")
        && batch.text("kind").as_deref() == Some("batch")
        && let Some(ops) = batch.list("edits")
        && let Some(before) = d.list("before")
        && let Some(after) = d.list("after")
    {
        // Each edit as its own, its line the result's line of the same place, after the closed interfaces' where there
        // is one.
        let result = d.text("result");
        let lines: Vec<&str> = result.as_deref().map_or_else(Vec::new, |r| r.split('\n').collect());
        let skip = lines.len().saturating_sub(ops.len());
        let mut out: Vec<String> = lines[..skip].iter().map(|l| l.to_string()).collect();
        for (i, op) in ops.iter().enumerate() {
            let one = vec![
                ("op".to_string(), op.clone()),
                ("before".to_string(), before.get(i).cloned().unwrap_or(Value::Null)),
                ("after".to_string(), after.get(i).cloned().unwrap_or(Value::Null)),
                ("result".to_string(), lines.get(skip + i).map_or(Value::Null, |l| Value::Str(l.to_string()))),
            ];
            out.push(edit(Detail(&one)));
        }
        return out.join("; ");
    }
    let result = d.text("result");
    let op = d.map("op");
    let kind = op.and_then(|op| op.text("kind"));
    let (Some(op), Some(kind), Some(before), Some(after)) = (op, kind, d.map("before"), d.map("after")) else {
        return result.unwrap_or_default();
    };
    let skill = || format!("skill {}", op.text_or_null("skill"));
    match kind.as_str() {
        "stat" => {
            let name = matched(&STAT, result.as_deref()).unwrap_or_else(skill);
            format!("set {name} {} → {}", level(before), level(after))
        }
        "xp" => {
            let name = matched(&XP, result.as_deref()).unwrap_or_else(skill);
            let was = before.number("xp").unwrap_or(0) / 4;
            let now = after.number("xp").unwrap_or(0) / 4;
            let levels = if level(before) == level(after) {
                String::new()
            } else {
                format!(" ({} → {})", level(before), level(after))
            };
            format!("set {name} experience {} → {}{levels}", grouped(was), grouped(now))
        }
        "location" => format!("moved from {} to {}", tile(before), tile(after)),
        "quest" => {
            let quest = match op.number("quest") {
                None => "a quest".to_string(),
                Some(id) => QuestList::plugins()
                    .iter()
                    .find(|q| i64::from(q.id) == id)
                    .map_or_else(|| format!("quest {id}"), |q| q.name.clone()),
            };
            format!("set {quest} {} → {}", stage(before.get("stage")), stage(after.get("stage")))
        }
        "fatigue" => format!("set fatigue {} → {}", fatigue(before), fatigue(after)),
        "cache" => format!(
            "{} cache key {} {} → {}",
            if after.get("value").is_none() { "removed" } else { "set" },
            op.text_or_null("key"),
            cache_value(before),
            cache_value(after)
        ),
        "remove" | "spawn" | "move" | "drop" => {
            let mut moved = Vec::new();
            for place in ["inventory", "bank", "equipment", "ground"] {
                let was = before.number(place);
                let now = after.number(place);
                if was != now {
                    moved.push(format!("{place} {} → {}", grouped(was.unwrap_or(0)), grouped(now.unwrap_or(0))));
                }
            }
            let line = result.unwrap_or(kind);
            if moved.is_empty() { line } else { format!("{line} ({})", moved.join(", ")) }
        }
        _ => result.unwrap_or(kind),
    }
}

/// A level as an edit reads it: its maximum, with the current level first where they differ.
fn level(l: Detail) -> String {
    let max = l.number("max").map_or_else(|| "null".to_string(), |m| m.to_string());
    match l.number("current") {
        Some(current) if Some(current) != l.number("max") => format!("{current}/{max}"),
        _ => max,
    }
}

fn tile(t: Detail) -> String {
    format!("({}, {})", t.text_or_null("x"), t.text_or_null("y"))
}

fn stage(stage: Option<&Value>) -> String {
    match number(stage) {
        None | Some(0) => "not started".to_string(),
        Some(-1) => "complete".to_string(),
        Some(s) => format!("stage {s}"),
    }
}

/// Fatigue as the game shows it: per cent of its 150,000 (Player.java:1286-1293's units, 1,500 a per cent).
fn fatigue(f: Detail) -> String {
    f.number("fatigue").map_or_else(|| "?".to_string(), |n| format!("{}%", n / 1500))
}

fn cache_value(v: Detail) -> String {
    v.get("value").map_or_else(|| "(none)".to_string(), value_of)
}

// Values.

/// `String.valueOf` of what Jackson reads: a list as `[a, b]`, a map as `{k=v}`, a number as Java writes it.
fn value_of(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Long(l) => l.to_string(),
        Value::Double(d) => decimal::double_to_string(*d),
        Value::Str(s) => s.clone(),
        Value::List(l) => format!("[{}]", l.iter().map(value_of).collect::<Vec<_>>().join(", ")),
        Value::Map(m) => {
            format!("{{{}}}", m.iter().map(|(k, v)| format!("{k}={}", value_of(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// A value as text; none for none or an empty one.
fn text(o: Option<&Value>) -> Option<String> {
    let s = value_of(o?);
    (!string::is_blank(&s)).then_some(s)
}

/// A whole number, or one's digits as text; none for anything else.
fn number(o: Option<&Value>) -> Option<i64> {
    match o? {
        Value::Long(l) => Some(*l),
        Value::Double(d) => Some(*d as i64),
        Value::Str(s) => number_of_text(s),
        _ => None,
    }
}

fn number_of_text(s: &str) -> Option<i64> {
    number::parse_long(string::strip(s), 10).ok()
}

/// `String.format(Locale.ROOT, "%,d", n)`.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// A length of time, to the minute: in days, hours or minutes where it is whole in them; seconds below a minute.
pub fn span(ms: i64) -> String {
    let s = number::round(ms as f64 / 1000.0);
    if s < 60 {
        return format!("{s} s");
    }
    let m = number::round(s as f64 / 60.0);
    if m % 1440 == 0 {
        return format!("{} d", m / 1440);
    }
    if m % 60 == 0 {
        return format!("{} h", m / 60);
    }
    if m > 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}

fn join(between: &str, a: Option<String>, b: Option<String>) -> String {
    match (a, b) {
        (None, b) => b.unwrap_or_default(),
        (Some(a), None) => a,
        (Some(a), Some(b)) => format!("{a}{between}{b}"),
    }
}
