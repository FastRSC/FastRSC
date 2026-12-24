//! Accounts and Launchers against Java's own (`fastrsc.backbone.admin.Accounts`, `Launchers`), on one Postgres the
//! test starts: the Java classes run a script of their calls on a scratch database (tests/parity/AccountsParity.java),
//! the Rust ones the same script on a scratch database of their own, each on a deployment of both realms over
//! Postgres's bus and a clock the script moves; each call answers the same (a record as Java's `toString` spells it),
//! every table's rows end the same, and the two runs sent the database the same statements with the same parameters,
//! in the same order, on connections of the same names: the values each run draws at random and the database's clock
//! masked alike (tests/parity_kit).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use common::Postgres;
use fastrsc_admin::accounts::{
    self, Account, Accounts, Ban, Character, Error, FormerName, GroupChange, Import, MapPolicy, MapSession,
    MapSessionState, Mute, NameCheck, RealmRules, Rename, Session, UserSession,
};
use fastrsc_admin::launchers::{self, Device, Pending, Poll, Resolved, SignedIn};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::get;
use fastrsc_server::fault::Fault;
use parity_kit::{Masks, Statement};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

const NOW: i64 = 2_000_000_000_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

// ---- Java's toString of each answer ----

fn opt(s: Option<&str>) -> String {
    s.unwrap_or("null").to_string()
}

fn list<T>(items: &[T], each: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(each).collect::<Vec<_>>().join(", "))
}

fn name_check(n: &NameCheck) -> String {
    format!("NameCheck[name={}, available={}, reason={}]", n.name, n.available, opt(n.reason.as_deref()))
}

fn session(s: &Session) -> String {
    format!("Session[world={}, worldName={}, live={}]", s.world, s.world_name, s.live)
}

fn character(c: &Character) -> String {
    format!("Character[realm={}, id={}, lastLogin={}, lastIp={}]", c.realm, c.id, c.last_login, c.last_ip)
}

fn former_name(f: &FormerName) -> String {
    format!(
        "FormerName[name={}, changeType={}, changedAt={}, changedBy={}, reason={}]",
        f.name, f.change_type, f.changed_at, f.changed_by, f.reason
    )
}

fn import(i: &Import) -> String {
    format!(
        "Import[id={}, sourceServer={}, sourceAccount={}, sourceUsername={}, realm={}]",
        i.id,
        i.source_server,
        i.source_account,
        i.source_username,
        opt(i.realm.as_deref())
    )
}

fn account(a: &Account) -> String {
    format!(
        "Account[id={}, username={}, formerName={}, createdAt={}, creationIp={}, sessions={}, group={}, groupName={}, bannedUntil={}, muteExpires={}, globalMute={}, characters={}, formerNames={}, imports={}, userId={}]",
        a.id,
        a.username,
        a.former_name,
        a.created_at,
        a.creation_ip,
        list(&a.sessions, session),
        a.group,
        a.group_name,
        a.banned_until,
        a.mute_expires,
        a.global_mute,
        list(&a.characters, character),
        list(&a.former_names, former_name),
        list(&a.imports, import),
        a.user_id
    )
}

fn ban(b: &Ban) -> String {
    format!("Ban[until={}]", b.until)
}

fn group_change(g: &GroupChange) -> String {
    format!("GroupChange[username={}, before={}, after={}]", g.username, g.before, g.after)
}

fn mute(m: &Mute) -> String {
    format!("Mute[until={}, globalOnly={}]", m.until, m.global_only)
}

fn rename(r: &Rename) -> String {
    format!(
        "Rename[from={}, to={}, changeType={}, formerName={}, atLogout={}]",
        r.from, r.to, r.change_type, r.former_name, r.at_logout
    )
}

fn map_session(s: &MapSession) -> String {
    let mut caps: Vec<&str> = s.capabilities.iter().map(|c| c.key()).collect();
    caps.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
    format!(
        "MapSession[id={}, token={}, expiresMs={}, username={}, group={}, groupName={}, staff={}, characters={}, capabilities={}, userId={}, via={}, banned={}]",
        s.id,
        opt(s.token.as_deref()),
        s.expires_ms,
        s.username,
        s.group,
        s.group_name,
        s.staff,
        list(&s.characters, |c| c.clone()),
        list(&caps, |c| c.to_string()),
        s.user_id,
        s.via,
        s.banned
    )
}

fn map_resolved(s: &Option<MapSession>) -> String {
    s.as_ref().map_or("null".to_string(), map_session)
}

fn map_session_state(s: &MapSessionState) -> String {
    format!(
        "MapSessionState[id={}, username={}, group={}, groupName={}, staff={}, valid={}]",
        s.id, s.username, s.group, s.group_name, s.staff, s.valid
    )
}

fn staff_actor(a: &StaffActor) -> String {
    format!(
        "StaffActor[userId={}, name={}, group={}, session={}, peer={}, provider={}, signedInMs={}]",
        a.user_id(),
        a.name(),
        a.group(),
        a.session(),
        a.peer(),
        a.provider(),
        a.signed_in_ms()
    )
}

fn user_session(s: &UserSession) -> String {
    format!(
        "UserSession[id={}, createdMs={}, lastSeenMs={}, expiresMs={}, peer={}, userAgent={}, via={}, label={}]",
        s.id,
        s.created_ms,
        s.last_seen_ms,
        s.expires_ms,
        s.peer,
        s.user_agent,
        s.via,
        opt(s.label.as_deref())
    )
}

fn device(d: &Device) -> String {
    format!("Device[deviceCode={}, userCode={}]", d.device_code, d.user_code)
}

fn pending(p: &Pending) -> String {
    format!("Pending[label={}, ip={}, ageMs={}]", p.label, p.ip, p.age_ms)
}

fn signed_in(s: &SignedIn) -> String {
    format!("SignedIn[handle={}, label={}, token={}]", s.handle, s.label, s.token)
}

fn poll(p: &Poll) -> String {
    match p {
        Poll::Pending => "Pending[]".to_string(),
        Poll::SlowDown => "SlowDown[]".to_string(),
        Poll::Expired => "Expired[]".to_string(),
        Poll::Denied => "Denied[]".to_string(),
        Poll::Approved(s) => format!("Approved[session={}]", signed_in(s)),
    }
}

fn resolved(r: &Option<Resolved>) -> String {
    r.as_ref().map_or("null".to_string(), |r| {
        format!("Resolved[handle={}, user={}, kind={}, label={}]", r.handle, r.user, r.kind, r.label)
    })
}

fn launcher_session(s: &launchers::Session) -> String {
    format!(
        "Session[id={}, kind={}, label={}, createdMs={}, lastUsedMs={}, lastIp={}]",
        s.id, s.kind, s.label, s.created_ms, s.last_used_ms, s.last_ip
    )
}

/// Java's `LinkedHashMap.toString`.
fn tokens(t: &[(String, String)]) -> String {
    format!("{{{}}}", t.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "))
}

/// An error as AccountsParity.java's `say` writes one.
fn failed(e: &Error) -> String {
    match e {
        Error::Refused(r) => format!("refused {} {}", r.kind().name(), r.message()),
        Error::Thrown(Fault { exception, message, .. }) => {
            format!("thrown {} {}", exception.rsplit(['.', '$']).next().unwrap_or(exception), opt(message.as_deref()))
        }
        other => format!("thrown {other}"),
    }
}

struct Script {
    accounts: Arc<Accounts>,
    now: Arc<AtomicI64>,
    answers: Vec<String>,
}

impl Script {
    fn say<T>(&mut self, what: &str, r: Result<T, Error>, show: impl Fn(&T) -> String) {
        let answer = match r {
            Ok(v) => show(&v),
            Err(e) => failed(&e),
        };
        self.answers.push(format!("{what}: {answer}"));
    }

    fn ok(&mut self, what: &str, r: Result<(), Error>) {
        self.say(what, r, |_| "ok".to_string());
    }

    fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    fn run(&mut self) {
        let a = self.accounts.clone();
        let l = a.launchers();
        let staff_only = MapPolicy::of(false).with_operator_sessions(true);
        let everyone = MapPolicy::of(true).with_operator_sessions(true);
        let operator_off = MapPolicy::of(true);
        let check = Some("check");
        let o = |v: &Option<String>| opt(v.as_deref());
        let n = |v: &i32| v.to_string();
        let b = |v: &bool| v.to_string();

        // Names and their rules.
        for name in ["Zezima", "Mod Steve", "a", "", "abcdefghijklm", "ab_cd", "Admin", "  Pad ", "x y", "Kestrel"] {
            self.answers.push(format!("nameRule {name}: {}", opt(a.name_rule(name).as_deref())));
            self.answers.push(format!(
                "nameRuleCode {name}: {} {}",
                opt(a.name_rule_code(name, false)),
                opt(a.name_rule_code(name, true))
            ));
            self.say(&format!("nameCheck {name}"), a.name_check(name), name_check);
            self.say(&format!("nameCheck admin {name}"), a.name_check_given(name, true), name_check);
        }
        let rule = |p: Option<&str>| opt(accounts::password_rule(p).as_deref());
        self.answers.push(format!(
            "passwordRule: {} | {} | {} | {} | {}",
            rule(None),
            rule(Some("short")),
            rule(Some("hunter22")),
            rule(Some(&"x".repeat(21))),
            rule(Some("pass word"))
        ));
        self.answers.push(format!(
            "bannedAt: {} {} {} {}",
            accounts::banned_at(0, NOW),
            accounts::banned_at(-1, NOW),
            accounts::banned_at(NOW, NOW),
            accounts::banned_at(NOW + 1, NOW)
        ));

        // Accounts made.
        self.say("create Kestrel", a.create("Kestrel", "hunter22", "10.0.0.1"), account);
        self.say("create kestrel again", a.create("kestrel", "hunter22", "10.0.0.1"), account);
        self.say("create short password", a.create("Shorty", "abc", "10.0.0.1"), account);
        self.say("create bad name", a.create("x!", "hunter22", "10.0.0.1"), account);
        self.say("create Plain Joe", a.create("Plain Joe", "hunter22", "0.0.0.0"), account);
        self.say("create Mod Bob", a.create("Mod Bob", "hunter22", "10.0.0.2"), account);
        self.say("create Mod Bob admin", a.create_given("Mod Bob", "hunter22", "10.0.0.2", true), account);
        self.say("nameCheck Kestrel", a.name_check("Kestrel"), name_check);
        let kestrel = a.lookup("Kestrel").expect("Kestrel").user_id;
        let joe = a.lookup("Plain Joe").expect("Plain Joe").user_id;
        self.say("createFor Kestrel Two", a.create_for(kestrel, "Kestrel Two", "10.0.0.3", false), account);
        self.say("createFor taken", a.create_for(kestrel, "Plain Joe", "10.0.0.3", false), account);
        self.say("createFor no user", a.create_for(9999, "Nobody Here", "10.0.0.3", false), account);
        self.say("lookup Kestrel", a.lookup("Kestrel"), account);
        self.say("lookup nobody", a.lookup("Nobody"), account);

        // Passwords, groups, bans and mutes.
        self.ok("setPassword", a.set_password("Kestrel", "newpass1"));
        self.ok("setPassword short", a.set_password("Kestrel", "ab"));
        self.ok("setPassword nobody", a.set_password("Nobody", "newpass1"));
        self.say("setGroup Moderator", a.set_group("Kestrel", "Moderator", false), group_change);
        self.say("setGroup 8", a.set_group("Plain Joe", "8", false), group_change);
        self.say("setGroup Admin", a.set_group("Plain Joe", "Admin", false), group_change);
        self.say("setGroup Admin owner", a.set_group("Plain Joe", "admin", true), group_change);
        self.say("setGroup Wizard", a.set_group("Plain Joe", "Wizard", false), group_change);
        self.say("setGroup 10", a.set_group("Plain Joe", "10", false), group_change);
        self.say("setGroup nobody", a.set_group("Nobody", "10", false), group_change);
        self.say("ban 5", a.ban("Plain Joe", 5, Some("op")), ban);
        self.say("lookup banned", a.lookup("Plain Joe"), account);
        self.say("ban for good", a.ban("Plain Joe", -1, None), ban);
        self.say("ban 0", a.ban("Plain Joe", 0, Some("op")), ban);
        self.say("unban", a.unban("Plain Joe"), n);
        self.say("unban again", a.unban("Plain Joe"), n);
        self.say("unban nobody", a.unban("Nobody"), n);
        self.say("mute 10", a.mute("Plain Joe", 10, false), mute);
        self.say("mute global for good", a.mute("Plain Joe", -1, true), mute);
        self.say("mute lift", a.mute("Plain Joe", 0, false), mute);
        self.say("mute -5", a.mute("Plain Joe", -5, false), mute);
        self.say("lookup muted", a.lookup("Plain Joe"), account);

        // Renames.
        self.say("rename voluntary", a.rename("Kestrel Two", "Kestrel Three", false, None, "op"), rename);
        self.say("rename inappropriate", a.rename("Kestrel Three", "Kes Four", true, Some("offensive"), "op"), rename);
        self.say("rename taken", a.rename("Kes Four", "Plain Joe", false, None, "op"), rename);
        self.say("rename case", a.rename("Kes Four", "kes four", false, None, "op"), rename);
        self.say("rename admin-only", a.rename("kes four", "Mod Kes", false, None, "op"), rename);
        self.say("rename admin-only given", a.rename_given("kes four", "Mod Kes", false, None, "op", true), rename);
        self.say("rename nobody", a.rename("Nobody", "Someone", false, None, "op"), rename);
        self.say("rename bad", a.rename("Mod Kes", "x!", false, None, "op"), rename);
        self.say("lookup renamed", a.lookup("Mod Kes"), account);

        // The world map's sessions.
        let hour = 60 * MINUTE;
        self.say(
            "operatorSession too long",
            a.operator_session(kestrel, 30 * DAY + hour, check, &everyone),
            map_session,
        );
        self.say("operatorSession zero", a.operator_session(kestrel, 0, check, &everyone), map_session);
        self.say("operatorSession nobody", a.operator_session(9999, hour, check, &everyone), map_session);
        self.say("operatorSession off", a.operator_session(kestrel, hour, check, &operator_off), map_session);
        self.say(
            "operatorSession part of an hour",
            a.operator_session(kestrel, 90 * MINUTE, check, &everyone),
            map_session,
        );
        self.say("operatorSession no label", a.operator_session(kestrel, hour, None, &everyone), map_session);
        self.say(
            "operatorSession blank label",
            a.operator_session(kestrel, hour, Some(" \t "), &everyone),
            map_session,
        );
        let long = "x".repeat(41);
        self.say("operatorSession long label", a.operator_session(kestrel, hour, Some(&long), &everyone), map_session);
        self.say(
            "operatorSession control label",
            a.operator_session(kestrel, hour, Some("a\u{85}b"), &everyone),
            map_session,
        );
        let moderator = a.operator_session(kestrel, 120 * MINUTE, check, &everyone).expect("an operator session");
        self.answers.push(format!("operatorSession Kestrel: {}", map_session(&moderator)));
        let player = a.operator_session(joe, hour, check, &everyone).expect("an operator session");
        self.answers.push(format!("operatorSession Joe: {}", map_session(&player)));
        let (mt, pt) = (moderator.token.clone(), player.token.clone());
        self.say("mapResolve", a.map_resolve(mt.as_deref(), &staff_only), map_resolved);
        self.say("mapResolve player staff", a.map_resolve(pt.as_deref(), &staff_only), map_resolved);
        self.say("mapResolve player everyone", a.map_resolve(pt.as_deref(), &everyone), map_resolved);
        self.say("mapResolve null", a.map_resolve(None, &staff_only), map_resolved);
        self.say("mapResolve garbage", a.map_resolve(Some("not a token"), &staff_only), map_resolved);
        self.say("mapResolve unknown", a.map_resolve(Some(&"A".repeat(43)), &staff_only), map_resolved);
        self.say("mapSession", a.map_session(&moderator.id, &staff_only), map_session_state);
        self.say("mapSession unknown", a.map_session(&"0".repeat(32), &staff_only), map_session_state);
        self.say("staffActor", a.staff_actor(mt.as_deref(), Some("10.0.0.7"), &staff_only), staff_actor);
        self.say("staffActor player", a.staff_actor(pt.as_deref(), Some("10.0.0.7"), &everyone), staff_actor);
        self.say("staffActor garbage", a.staff_actor(Some("garbage"), Some("10.0.0.7"), &staff_only), staff_actor);
        self.say("sessionsOf", a.sessions_of(kestrel, &staff_only), |v| list(v, user_session));
        self.advance(30 * MINUTE);
        self.say("mapResolve later", a.map_resolve(mt.as_deref(), &staff_only), map_resolved);
        let staff = a.staff_actor(mt.as_deref(), Some("10.0.0.7"), &staff_only).expect("the staff member");
        let ua = Some("Mozilla/5.0 test");
        self.say("viewAs Joe staff only", a.view_as(&staff, joe, ua, &staff_only), map_session);
        self.say("viewAs Joe", a.view_as(&staff, joe, ua, &everyone), map_session);
        self.say("viewAs self", a.view_as(&staff, kestrel, ua, &everyone), map_session);
        self.say("viewAs nobody", a.view_as(&staff, 9999, ua, &everyone), map_session);
        self.say("sessionsOf Joe", a.sessions_of(joe, &everyone), |v| list(v, user_session));
        let at = self.now.load(Ordering::SeqCst);
        self.ok("mapSessionRescoped", a.map_session_rescoped(&moderator.id, at));
        self.say("endSessionOf other", a.end_session_of(joe, &moderator.id, Some("logout")), b);
        self.say("endSessionOf", a.end_session_of(joe, &player.id, Some("logout")), b);
        self.ok("mapLogout gone", a.map_logout(&player.id, Some("logout")));
        let second = a.operator_session(kestrel, hour, check, &everyone).expect("an operator session");
        self.say("mapLogoutByToken", a.map_logout_by_token(second.token.as_deref(), Some("logout")), b);
        self.say("mapLogoutByToken again", a.map_logout_by_token(second.token.as_deref(), Some("logout")), b);
        self.say("mapLogoutByToken garbage", a.map_logout_by_token(Some("garbage"), Some("logout")), b);
        self.say("logoutUser Joe", a.logout_user(joe, Some("revoked")), n);
        self.say("ban Kestrel", a.ban("Kestrel", 5, Some("op")), ban);
        self.say("mapResolve banned", a.map_resolve(mt.as_deref(), &staff_only), map_resolved);
        self.say("unban Kestrel", a.unban("Kestrel"), n);
        self.say("setGroup demoted", a.set_group("Kestrel", "10", false), group_change);
        self.say("mapResolve demoted", a.map_resolve(mt.as_deref(), &everyone), map_resolved);
        self.say("setGroup promoted", a.set_group("Kestrel", "Moderator", false), group_change);
        self.advance(3 * 60 * MINUTE);
        let third = a.operator_session(kestrel, hour, check, &everyone).expect("an operator session");
        self.answers.push(format!("operatorSession third: {}", map_session(&third)));
        self.say("logoutUser Kestrel", a.logout_user(kestrel, Some("revoked")), n);

        // Operator sessions: a label, the operator's end, and the policy turned off.
        let labelled = a
            .operator_session(joe, 30 * DAY, Some("  Claude test \u{e9}\u{1f600}  "), &everyone)
            .expect("an operator session");
        self.answers.push(format!("operatorSession labelled: {}", map_session(&labelled)));
        self.say("sessionsOf labelled", a.sessions_of(joe, &everyone), |v| list(v, user_session));
        self.say("endOperatorSession other user's", a.end_operator_session(kestrel, &labelled.id), b);
        self.say("endOperatorSession unknown", a.end_operator_session(joe, &"0".repeat(32)), b);
        self.say("endOperatorSession", a.end_operator_session(joe, &labelled.id), b);
        self.say("endOperatorSession again", a.end_operator_session(joe, &labelled.id), b);
        let lapsing = a.operator_session(joe, hour, Some("off soon"), &everyone).expect("an operator session");
        let lt = lapsing.token.clone();
        self.say("sessionsOf operator sessions off", a.sessions_of(joe, &operator_off), |v| list(v, user_session));
        self.say("mapSession operator sessions off", a.map_session(&lapsing.id, &operator_off), map_session_state);
        self.say("mapResolve operator sessions off", a.map_resolve(lt.as_deref(), &operator_off), map_resolved);
        self.say("mapResolve operator sessions on again", a.map_resolve(lt.as_deref(), &everyone), map_resolved);
        self.say("sessionsOf after", a.sessions_of(joe, &everyone), |v| list(v, user_session));

        // Login tokens, kicks and logouts.
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        self.say("mintLoginTokens", a.mint_login_tokens(&names(&["Kestrel", "Mod Kes"]), 30 * DAY), |t| tokens(t));
        self.say("mintLoginTokens nobody", a.mint_login_tokens(&names(&["Kestrel", "Nobody"]), 30 * DAY), |t| {
            tokens(t)
        });
        self.say("kick", a.kick("Kestrel", Some("op")), n);
        self.say("kick nobody", a.kick("Nobody", Some("op")), n);
        self.say("logOut", a.log_out("Kestrel", Some("op")), n);
        self.say("logOut nobody", a.log_out("Nobody", Some("op")), n);

        // Launchers.
        let ip = Some("10.0.0.9");
        self.say("device bad label", l.device("launcher", Some("a\u{202e}b"), ip, 10 * MINUTE), device);
        let dev = l.device("launcher", Some("  Home PC "), ip, 10 * MINUTE).expect("a device code");
        self.answers.push(format!("device: {}", device(&dev)));
        let code = Some(dev.device_code.as_str());
        self.say("poll pending", l.poll(code, ip, 5_000, 60_000), poll);
        self.say("poll slow", l.poll(code, ip, 5_000, 60_000), poll);
        self.say("poll unknown", l.poll(Some(&"B".repeat(43)), ip, 5_000, 60_000), poll);
        self.say("poll garbage", l.poll(Some("garbage"), ip, 5_000, 60_000), poll);
        self.say("link wrong", l.link(kestrel, Some("BBBB-BBBB"), true), pending);
        self.say("link look", l.link(kestrel, Some(&dev.user_code.to_lowercase()), false), pending);
        self.advance(10_000);
        let typed = format!("{}-{}", &dev.user_code[..4], &dev.user_code[4..]);
        self.say("link approve", l.link(kestrel, Some(&typed), true), pending);
        self.advance(10_000);
        let polled = l.poll(code, ip, 5_000, 60_000).expect("a poll");
        self.answers.push(format!("poll approved: {}", poll(&polled)));
        self.say("poll after", l.poll(code, ip, 5_000, 60_000), poll);
        if let Poll::Approved(signed) = polled {
            let token = Some(signed.token.as_str());
            let there = Some("10.0.0.10");
            self.say("resolve", l.resolve(token, there), resolved);
            self.say("resolve garbage", l.resolve(Some("garbage"), there), resolved);
            self.say("relabel", l.relabel(kestrel, &signed.handle, Some("Laptop")), o);
            self.say("relabel other", l.relabel(joe, &signed.handle, Some("Laptop")), o);
            self.say("relabel bad", l.relabel(kestrel, &signed.handle, Some("  ")), o);
            self.say("sessions", l.sessions(kestrel), |v| list(v, launcher_session));
            self.say("sessions Joe", l.sessions(joe), |v| list(v, launcher_session));
            self.say("revoke other", l.revoke(joe, &signed.handle), b);
            self.say("revoke", l.revoke(kestrel, &signed.handle), b);
            self.say("revoke again", l.revoke(kestrel, &signed.handle), b);
            self.say("resolve revoked", l.resolve(token, there), resolved);
        }
        let box_ip = Some("10.0.0.11");
        let denied = l.device("runner", Some("Box"), box_ip, 10 * MINUTE).expect("a device code");
        self.ok("deny wrong", l.deny(joe, Some("CCCC-CCCC")));
        self.ok("deny", l.deny(joe, Some(&denied.user_code)));
        self.say("poll denied", l.poll(Some(&denied.device_code), box_ip, 5_000, 60_000), poll);
        let lapsed = l.device("runner", Some("Box"), box_ip, MINUTE).expect("a device code");
        self.advance(2 * MINUTE);
        self.say("link lapsed", l.link(joe, Some(&lapsed.user_code), true), pending);
        self.say("poll lapsed", l.poll(Some(&lapsed.device_code), box_ip, 5_000, 60_000), poll);
        for i in 0..11u8 {
            let typed = format!("DDDD-DDD{}", (b'B' + i) as char);
            self.say(&format!("link miss {i}"), l.link(joe, Some(&typed), true), pending);
        }
        self.advance(11 * MINUTE);
        self.say("link after the window", l.link(joe, Some("DDDD-DDDB"), true), pending);

        // An export that is not one.
        self.say("importExport garbage", a.import_export(b"not a zip", None), |i| i.username.clone());
        self.say("importExport empty", a.import_export(b"", Some("Someone")), |i| i.username.clone());
    }
}

/// A pending link's age, `ageMs=<n>`, as `ageMs=<elapsed>`: the database's clock less the code's start, so the time
/// the script took, a few milliseconds that are not the same twice.
fn elapsed(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|l| match l.find("ageMs=") {
            Some(at) => {
                let digits: String = l[at + 6..].chars().take_while(char::is_ascii_digit).collect();
                let ms: i64 = digits.parse().unwrap_or_else(|_| panic!("an age: {l}"));
                assert!(ms < 60_000, "the script's time, not a clock's: {l}");
                format!("{}ageMs=<elapsed>{}", &l[..at], &l[at + 6 + digits.len()..])
            }
            None => l,
        })
        .collect()
}

/// The handles the database drew, in the order of their rows: users', then launchers' and runners' sessions'.
fn handles(db: &Database) -> Vec<String> {
    db.tx(|c| {
        let mut out = Vec::new();
        for sql in ["SELECT handle FROM users ORDER BY id", "SELECT handle FROM session_tokens ORDER BY id"] {
            for r in c.query(sql, &[])? {
                out.push(get::string(&r, 1)?);
            }
        }
        Ok(out)
    })
    .expect("the handles read")
}

#[test]
fn accounts_and_launchers_are_javas() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let jar = parity_kit::deployment_jar(&jar);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-accounts-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the script's directory");

    let seeded = parity_kit::java_side(
        &common::java(),
        &jar,
        "AccountsParity.java",
        &["seed", &host, "postgres", dir.to_str().expect("a path")],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{seeded}"))
        .to_string();
    let java_answers: Vec<String> = elapsed(
        std::fs::read_to_string(dir.join("java.answers"))
            .expect("the Java answers")
            .lines()
            .map(str::to_string)
            .collect(),
    );

    let scratch =
        database::scratch(&config(&pg, "postgres", "fastrsc accounts parity"), "racct").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let deployment = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    deployment.define_realm("radium").expect("radium");
    deployment.define_realm("kimchi").expect("kimchi");
    let now = Arc::new(AtomicI64::new(NOW));
    let clock = now.clone();
    let accounts = Accounts::new(
        deployment.clone(),
        vec![("radium".to_string(), RealmRules::DEFAULT), ("kimchi".to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(Error::Thrown(Fault::illegal_state("no importer in this proof")))),
        Arc::new(|_| None),
        dir.clone(),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    );
    let mut script = Script { accounts, now, answers: Vec::new() };
    script.run();
    deployment.close();
    println!("script: {} answers by the Java classes, {} by the Rust ones", java_answers.len(), script.answers.len());

    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    script.answers = elapsed(std::mem::take(&mut script.answers));
    let log = pg.statements();
    let sent = |database: &str| -> Vec<Statement> {
        parity_kit::statements(&log, database).into_iter().filter(parity_kit::ours).collect()
    };
    let (java_sent, rust_sent) = (sent(&java_database), sent(&rust_database));
    let more = |db: &Database, sent: &[Statement]| [handles(db), parity_kit::harvest(sent)].concat();
    let java_masks = Masks::of(&java_answers, &more(&java_db, &java_sent));
    let rust_masks = Masks::of(&script.answers, &more(&rust_db, &rust_sent));
    let keep = std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok();
    if keep {
        std::fs::write(dir.join("rust.answers"), script.answers.join("\n")).expect("written");
    }
    failures.extend(parity_kit::first_difference(
        "the answers",
        &java_masks.lines(&java_answers, false),
        &rust_masks.lines(&script.answers, false),
    ));

    // Every table's rows as text. Left out: when a row was written, the database's clock.
    let clock = [("bus_messages", "posted_at"), ("staff_actions", "at")];
    let java_rows = java_masks.lines(&parity_kit::rows_of(&java_db, &clock), true);
    let rust_rows = rust_masks.lines(&parity_kit::rows_of(&rust_db, &clock), true);
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(parity_kit::first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();

    let java_statements = java_masks.statements(&java_sent);
    let rust_statements = rust_masks.statements(&rust_sent);
    println!("statements: {} by the Java classes, {} by the Rust ones", java_statements.len(), rust_statements.len());
    if keep {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
    }
    if let Some(i) = (0..java_statements.len().max(rust_statements.len()))
        .find(|&i| java_statements.get(i) != rust_statements.get(i))
    {
        failures.push(format!(
            "statement {} differs:\n  java: {:?}\n  rust: {:?}",
            i + 1,
            java_statements.get(i),
            rust_statements.get(i)
        ));
    }

    if failures.is_empty() && !keep {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        failures.is_empty(),
        "{} differences (the script's files are in {}):\n{}",
        failures.len(),
        dir.display(),
        failures.join("\n")
    );
}
