//! Users against Java's own (`fastrsc.backbone.admin.Users`), on one Postgres the test starts: the Java class runs a
//! script of its calls on a scratch database (tests/parity/UsersParity.java), the Rust one the same script on a scratch
//! database of its own, each on a deployment of both realms over Postgres's bus and a clock the script moves, both
//! given the characters of tests/parity/users_setup.sql; each call answers the same (a record as Java's `toString`
//! spells it), every table's rows end the same, and the two runs sent the database the same statements with the same
//! parameters, in the same order, on connections of the same names: the values each run draws at random and the
//! database's clock masked alike (tests/parity_kit), as is a bus note's wall clock, and a JSON object's entries in one order, as Java's `Map.of` iterates
//! its keys in an order of each JVM's own.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use common::Postgres;
use fastrsc_admin::accounts::{Accounts, Error, MapPolicy, RealmRules};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::users::{
    self, By, Character, CharacterDetail, Found, GameSession, HiscoreCharacter, HiscorePage, HiscoreStanding,
    HiscoreTable, Login, NameAnswer, OnlineLimit, OwnedAccount, PlayToken, Policy, Proved, RankChange, RealmStats,
    Related, Sanctioned, SignedIn, Stack, User,
};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, Target, get};
use fastrsc_java::decimal::double_to_string;
use fastrsc_server::fault::Fault;
use parity_kit::{Masks, Statement};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

const NOW: i64 = 2_000_000_000_000;
const MINUTE: i64 = 60_000;
const SETUP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/users_setup.sql");

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

// ---- Java's toString of each answer ----

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

fn list<T>(items: &[T], each: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(each).collect::<Vec<_>>().join(", "))
}

fn strings(items: &[String]) -> String {
    list(items, String::clone)
}

fn signed_in(s: &SignedIn) -> String {
    format!("SignedIn[user={}, login={}, made={}]", s.user, s.login, s.made)
}

fn login(l: &Login) -> String {
    format!(
        "Login[id={}, provider={}, subject={}, username={}, displayName={}, avatar={}, linkedMs={}, lastUsedMs={}]",
        l.id, l.provider, l.subject, l.username, l.display_name, l.avatar, l.linked_ms, l.last_used_ms
    )
}

fn character(c: &Character) -> String {
    format!(
        "Character[realm={}, id={}, totalLevel={}, combatLevel={}, questPoints={}, online={}, lastSeenMs={}, lastWorld={}]",
        c.realm,
        c.id,
        c.total_level,
        c.combat_level,
        c.quest_points,
        c.online
            .as_ref()
            .map_or("null".to_string(), |o| format!("Online[world={}, worldName={}]", o.world, o.world_name)),
        c.last_seen_ms,
        opt(c.last_world)
    )
}

fn owned(a: &OwnedAccount) -> String {
    format!(
        "OwnedAccount[id={}, name={}, createdMs={}, characters={}]",
        a.id,
        a.name,
        a.created_ms,
        list(&a.characters, character)
    )
}

fn online_limit(l: &OnlineLimit) -> String {
    format!(
        "OnlineLimit[online={{{}}}, limit={}, override={}]",
        l.online.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "),
        l.limit,
        opt(l.r#override)
    )
}

fn user(u: &User) -> String {
    format!(
        "User[id={}, handle={}, label={}, rank={}, groupName={}, bannedUntil={}, muteExpires={}, globalMute={}, createdMs={}, onlineLimit={}, nextCreateMs={}, logins={}, accounts={}, banReason={}, test={}]",
        u.id,
        u.handle,
        u.label,
        u.rank,
        u.group_name,
        u.banned_until,
        u.mute_expires,
        u.global_mute,
        u.created_ms,
        online_limit(&u.online_limit),
        u.next_create_ms,
        list(&u.logins, login),
        list(&u.accounts, owned),
        opt(u.ban_reason.as_deref()),
        u.test
    )
}

fn found(f: &Found) -> String {
    format!(
        "Found[id={}, handle={}, label={}, rank={}, groupName={}, logins={}, accounts={}, test={}]",
        f.id,
        f.handle,
        f.label,
        f.rank,
        f.group_name,
        list(&f.logins, login),
        strings(&f.accounts),
        f.test
    )
}

fn policy(p: &Policy) -> String {
    format!(
        "Policy[defaultOnlineLimit={}, accountsNeedLogin={}, createBurst={}, createRefillSeconds={}]",
        p.default_online_limit, p.accounts_need_login, p.create_burst, p.create_refill_seconds
    )
}

fn name_answer(n: &NameAnswer) -> String {
    format!(
        "NameAnswer[name={}, available={}, code={}, reason={}]",
        n.name,
        n.available,
        opt(n.code.as_deref()),
        opt(n.reason.as_deref())
    )
}

fn game_session(s: &GameSession) -> String {
    format!(
        "GameSession[loginMs={}, logoutMs={}, ended={}, account={}, realm={}, world={}, ip={}, client={}]",
        s.login_ms, s.logout_ms, s.ended, s.account, s.realm, s.world, s.ip, s.client
    )
}

fn stack(s: &Stack) -> String {
    format!("Stack[id={}, amount={}, noted={}, worn={}]", s.id, s.amount, s.noted, s.worn)
}

fn detail(d: &Option<CharacterDetail>) -> String {
    let Some(d) = d else {
        return "null".to_string();
    };
    format!(
        "CharacterDetail[account={}, realm={}, skillCur={}, skillMax={}, skillXp={}, combatLevel={}, questPoints={}, fatigue={}, inventory={}, bank={}, worn={}, x={}, y={}]",
        d.account,
        d.realm,
        list(&d.skill_cur, i32::to_string),
        list(&d.skill_max, i32::to_string),
        list(&d.skill_xp, i64::to_string),
        d.combat_level,
        d.quest_points,
        d.fatigue,
        list(&d.inventory, stack),
        list(&d.bank, stack),
        list(&d.worn, stack),
        d.x,
        d.y
    )
}

fn hiscore_page(p: &HiscorePage) -> String {
    format!(
        "HiscorePage[rows={}, total={}, page={}, pages={}, perPage={}, found={}]",
        list(&p.rows, |r| format!(
            "HiscoreRow[rank={}, account={}, level={}, value={}, ironMode={}]",
            r.rank, r.account, r.level, r.value, r.iron_mode
        )),
        p.total,
        p.page,
        p.pages,
        p.per_page,
        opt(p.found)
    )
}

fn standing(s: &HiscoreStanding) -> String {
    format!("HiscoreStanding[rank={}, level={}, value={}]", opt(s.rank), s.level, s.value)
}

fn hiscore_character(c: &Option<HiscoreCharacter>) -> String {
    let Some(c) = c else {
        return "null".to_string();
    };
    format!(
        "HiscoreCharacter[account={}, ironMode={}, overall={}, skills={}, npcs={}, kills={}]",
        c.account,
        c.iron_mode,
        standing(&c.overall),
        list(&c.skills, standing),
        standing(&c.npcs),
        list(&c.kills, |k| format!("NpcStanding[npc={}, rank={}, kills={}]", k.npc, k.rank, k.kills))
    )
}

fn realm_stats(stats: &[(String, RealmStats)]) -> String {
    format!(
        "{{{}}}",
        stats
            .iter()
            .map(|(realm, s)| format!(
                "{realm}=RealmStats[recent={}, characters={}, upSinceMs={}, combatXpRate={}, skillingXpRate={}]",
                s.recent,
                s.characters,
                opt(s.up_since_ms),
                double_to_string(s.combat_xp_rate),
                double_to_string(s.skilling_xp_rate)
            ))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn play_token(t: &PlayToken) -> String {
    format!("PlayToken[account={}, token={}]", t.account, t.token)
}

fn rank_change(r: &RankChange) -> String {
    format!("RankChange[user={}, label={}, before={}, after={}]", r.user, r.label, r.before, r.after)
}

fn sanctioned(s: &Sanctioned) -> String {
    format!("Sanctioned[user={}, label={}, until={}, online={}]", s.user, s.label, s.until, s.online)
}

fn related(r: &Related) -> String {
    format!(
        "Related[user={}, label={}, webclientOnly={}, users={}, affected={}, skipped={}, staff={}, longer={}, gone={}, unpreviewed={}]",
        r.user,
        r.label,
        r.webclient_only,
        strings(&r.users),
        strings(&r.affected),
        strings(&r.skipped),
        strings(&r.staff),
        strings(&r.longer),
        strings(&r.gone),
        strings(&r.unpreviewed)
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

/// An error as UsersParity.java's `say` writes one.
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
    test: Target,
    answers: Vec<String>,
    session: Option<String>,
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

    /// `sql` on a connection of the test's own, whose statements are not compared.
    fn exec(&self, sql: &str) {
        let mut c = Conn::connect(&self.test).expect("the test's connection");
        c.set_auto_commit(true).expect("auto-commit");
        c.script(sql).expect("the test's statements run");
    }

    /// A map session of the user's login, and its staff actor, which the answers show; the session before it logged
    /// out, so that no two are rescoped at once (in the order of their random ids).
    fn actor(&mut self, what: &str, signed: &SignedIn) -> StaffActor {
        let staff_only = MapPolicy::of(false);
        if let Some(before) = self.session.take() {
            self.accounts.map_logout(&before, Some("logout")).expect("the logout");
        }
        let ms = self
            .accounts
            .user_login(signed.user, signed.login, Some("10.0.0.7"), Some("Mozilla/5.0 test"), &staff_only)
            .expect("the map session");
        let staff =
            self.accounts.staff_actor(ms.token.as_deref(), Some("10.0.0.7"), &staff_only).expect("the staff actor");
        self.answers.push(format!("{what}: {} {}", opt(ms.token.as_deref()), staff_actor(&staff)));
        self.session = Some(ms.id.clone());
        staff
    }

    fn user_of(&self, account: &str) -> i64 {
        self.accounts.lookup(account).expect("the account").user_id
    }

    fn run(&mut self) {
        let a = self.accounts.clone();
        let u = a.users();
        let s = |v: &String| v.clone();
        let users = |v: &Vec<Found>| list(v, found);

        // Accounts, and a user who signs in with a provider.
        for (name, ip) in [
            ("Kestrel", "10.0.0.5"),
            ("Plain Joe", "10.0.0.5"),
            ("Rex", "10.0.0.6"),
            ("Owl", "0.0.0.0"),
            ("Boss", "10.0.0.7"),
        ] {
            a.create(name, "hunter22", ip).expect("the account");
        }
        self.exec(&std::fs::read_to_string(SETUP).expect("the setup"));
        let kes = self.user_of("Kestrel");
        let joe = self.user_of("Plain Joe");
        let rex = self.user_of("Rex");
        let owl = self.user_of("Owl");
        self.say(
            "signIn made",
            u.sign_in(&Proved::of("discord", "999", "boss", "The Boss", "https://cdn.test/a.png")),
            signed_in,
        );
        let no_avatar = |subject: &str, username: &str, display: &str| Proved {
            avatar: None,
            ..Proved::of("discord", subject, username, display, "")
        };
        self.say("signIn again", u.sign_in(&no_avatar("999", "boss2", "Boss Two")), signed_in);
        self.say("signIn not made", u.sign_in_making(&no_avatar("222", "nobody", "Nobody"), false), |v| {
            v.as_ref().map_or("null".to_string(), signed_in)
        });
        self.say("signIn no subject", u.sign_in(&no_avatar("", "x", "X")), signed_in);
        self.say("signIn long name", u.sign_in(&no_avatar("223", &"x".repeat(200), "X")), signed_in);
        let boss = u.sign_in(&no_avatar("999", "boss", "The Boss")).expect("the boss");
        self.ok("give Boss", u.give("Boss", boss.user, false));
        self.say("setRank Moderator", u.set_rank(boss.user, "Moderator", false), i32::to_string);
        self.say("setRank Wizard", u.set_rank(boss.user, "Wizard", false), i32::to_string);
        let staff = self.actor("staff", &boss);

        // A user's page, and staff finding users.
        self.say("user boss", u.user(boss.user), user);
        self.say("user Kestrel", u.user(kes), user);
        self.say("user nobody", u.user(9999), user);
        self.say("find login bo", u.find(&staff, By::Login, Some("bo")), users);
        self.say("find login empty", u.find(&staff, By::Login, Some(" ")), users);
        self.say("find account", u.find(&staff, By::Account, Some("plain joe")), users);
        self.say("find subject", u.find(&staff, By::Subject, Some("999")), users);
        let handle = u.user(kes).expect("Kestrel's user").handle;
        self.say("find handle", u.find(&staff, By::Handle, Some(&handle)), users);
        self.say("look Joe", u.look(&staff, joe), user);
        self.say("look nobody", u.look(&staff, 9999), user);

        // Limits and the sign-up policy.
        self.say("setOnlineLimit 3", u.set_online_limit(Some(&staff), joe, Some(3)).and_then(|()| u.user(joe)), |v| {
            online_limit(&v.online_limit)
        });
        self.say("setOnlineLimit null", u.set_online_limit(Some(&staff), joe, None).and_then(|()| u.user(joe)), |v| {
            online_limit(&v.online_limit)
        });
        self.ok("setOnlineLimit -1", u.set_online_limit(Some(&staff), joe, Some(-1)));
        self.say("policy", u.policy(), policy);
        self.say("setPolicy", u.set_policy(Some(4), Some(true), Some(2), Some(60)), policy);
        self.say("setPolicy partly", u.set_policy(None, Some(false), None, None), policy);
        self.say("setPolicy bad", u.set_policy(Some(-1), None, None, None), policy);

        // Names and accounts made on the website.
        for n in ["Zezima", "Kestrel", "kestrel", "Mod Steve", "", "x!"] {
            self.say(&format!("nameCheck {n}"), u.name_check(Some(n)), name_answer);
        }
        self.say("nameCheck null", u.name_check(None), name_answer);
        self.say("createAccount", u.create_account(boss.user, Some("Boss Two"), Some("10.0.0.7")), owned);
        self.say("createAccount again", u.create_account(boss.user, Some("Boss Three"), Some("10.0.0.7")), owned);
        self.say("createAccount too soon", u.create_account(boss.user, Some("Boss Four"), Some("10.0.0.7")), owned);
        self.now.fetch_add(2 * MINUTE, Ordering::SeqCst);
        self.say("createAccount taken", u.create_account(boss.user, Some("Kestrel"), Some("10.0.0.7")), owned);
        self.say("createAccount null", u.create_account(boss.user, None, Some("10.0.0.7")), owned);
        self.say("createAccount later", u.create_account(boss.user, Some("Boss Four"), Some("10.0.0.7")), owned);
        self.say("user boss after", u.user(boss.user), user);

        // Characters, the hiscores and the realms' figures.
        self.say("history", u.history(kes, i64::MAX, 10), |v| list(v, game_session));
        self.say("character", u.character(kes, "radium", "Kestrel"), detail);
        self.say("character other realm", u.character(kes, "kimchi", "Kestrel"), detail);
        self.say("character not theirs", u.character(kes, "radium", "Plain Joe"), detail);
        for (name, table) in [
            ("overall", HiscoreTable::Overall),
            ("skill 3", HiscoreTable::Skill(3)),
            ("skill 2", HiscoreTable::Skill(2)),
            ("npc 3", HiscoreTable::Npc(3)),
            ("npcs", HiscoreTable::NpcOverall),
        ] {
            self.say(&format!("hiscores {name}"), u.hiscores("radium", table, 0, 1, 21, None), hiscore_page);
            self.say(
                &format!("hiscores {name} Plain Joe"),
                u.hiscores("radium", table, 0, 1, 1, Some("Plain Joe")),
                hiscore_page,
            );
        }
        self.say("hiscores page 9", u.hiscores("radium", HiscoreTable::Overall, 0, 9, 21, None), hiscore_page);
        self.say("hiscores mode 1", u.hiscores("radium", HiscoreTable::Overall, 1, 1, 21, None), hiscore_page);
        self.say("hiscores nowhere", u.hiscores("nowhere", HiscoreTable::Overall, 0, 1, 21, None), hiscore_page);
        self.say("hiscoreCharacter", u.hiscore_character("radium", "Kestrel"), hiscore_character);
        self.say("hiscoreCharacter kimchi", u.hiscore_character("kimchi", "Rex"), hiscore_character);
        self.say("hiscoreCharacter nobody", u.hiscore_character("radium", "Nobody"), hiscore_character);
        self.say("realmStats", u.realm_stats(3_600_000), |v| realm_stats(v));
        self.say("playToken no world", u.play_token(boss.user, staff.session(), "Boss", 1, MINUTE, MINUTE), play_token);
        self.say(
            "playToken not theirs",
            u.play_token(boss.user, staff.session(), "Kestrel", 1, MINUTE, MINUTE),
            play_token,
        );

        // Logins linked and unlinked by staff.
        let pat = u.sign_in(&no_avatar("333", "pat", "Pat")).expect("Pat");
        let logins = |v: &User| list(&v.logins, login);
        self.say(
            "link",
            u.link(Some(&staff), joe, Some("discord"), Some("555"), false).and_then(|()| u.user(joe)),
            logins,
        );
        self.ok("link taken", u.link(Some(&staff), joe, Some("discord"), Some("333"), false));
        self.say(
            "link moved",
            u.link(Some(&staff), kes, Some("discord"), Some("333"), true).and_then(|()| u.user(kes)),
            logins,
        );
        self.say("user Pat after", u.user(pat.user), user);
        self.say("unlink", u.unlink(Some(&staff), joe, Some("discord")).and_then(|()| u.user(joe)), logins);
        self.ok("unlink none", u.unlink(Some(&staff), joe, Some("discord")));

        // Ranks, bans, mutes and kicks.
        self.say("setRank by staff above", u.set_rank_by_staff(&staff, joe, 2), rank_change);
        self.say("setRank by staff", u.set_rank_by_staff(&staff, joe, 8), rank_change);
        self.say("setRank by staff back", u.set_rank_by_staff(&staff, joe, 10), rank_change);
        self.say("ban", u.ban(&staff, joe, 60, Some("spam")), sanctioned);
        self.say("ban for good", u.ban(&staff, joe, -1, Some("botting")), sanctioned);
        self.say("ban for good no reason", u.ban(&staff, joe, -1, Some(" ")), sanctioned);
        self.say("ban lift", u.ban(&staff, joe, 0, Some("")), sanctioned);
        self.say("ban self", u.ban(&staff, boss.user, 60, Some("")), sanctioned);
        self.say("ban nobody", u.ban(&staff, 9999, 60, Some("")), sanctioned);
        self.say("ban -2", u.ban(&staff, joe, -2, Some("")), sanctioned);
        self.say("mute", u.mute(&staff, joe, 30, false, false, Some("caps"), false), sanctioned);
        self.say("mute shorter", u.mute(&staff, joe, 10, false, false, Some(""), false), sanctioned);
        self.say("mute forced", u.mute(&staff, joe, 10, false, false, Some(""), true), sanctioned);
        self.say("mute global shadow", u.mute(&staff, joe, 20, true, true, Some(""), true), sanctioned);
        self.say("mute lift", u.mute(&staff, joe, 0, false, false, Some(""), false), sanctioned);
        self.say("kick", u.kick(&staff, joe), sanctioned);
        self.say("user Joe sanctioned", u.user(joe), user);

        // Bans and mutes of the users related by address.
        self.say("banRelated by a Moderator", u.ban_related(&staff, kes, 60, Some(""), true, None), related);
        self.say(
            "muteRelated preview",
            u.mute_related(&staff, kes, 30, false, Some("spam"), false, true, None),
            related,
        );
        let muted = u.mute_related(&staff, kes, 30, false, Some("spam"), false, true, None).expect("the preview");
        self.say(
            "muteRelated",
            u.mute_related(&staff, kes, 30, false, Some("spam"), false, false, Some(&muted.users)),
            related,
        );
        self.say(
            "muteRelated lift",
            u.mute_related(&staff, kes, 0, false, Some(""), false, false, Some(&muted.users)),
            related,
        );
        self.say(
            "muteRelated webclient only",
            u.mute_related(&staff, owl, 30, false, Some(""), false, true, None),
            related,
        );
        self.say("setRank Super Moderator", u.set_rank(boss.user, "Super Moderator", false), i32::to_string);
        let smod = self.actor("smod", &boss);
        self.say("banRelated preview", u.ban_related(&smod, joe, 60, Some("spam"), true, None), related);
        let banned = u.ban_related(&smod, joe, 60, Some("spam"), true, None).expect("the preview");
        self.say("banRelated", u.ban_related(&smod, joe, 60, Some("spam"), false, Some(&banned.users)), related);
        self.say(
            "banRelated a handle unknown",
            u.ban_related(&smod, joe, 0, Some(""), false, Some(&["nobody00".to_string()])),
            related,
        );
        self.say("banRelated lift", u.ban_related(&smod, joe, 0, Some(""), false, Some(&banned.users)), related);

        // Test logins, users made and deleted, and references.
        self.say("createTest by a Super Moderator", u.create_test(&smod, Some("Tester")), s);
        self.say("setRank Admin", u.set_rank(boss.user, "Admin", false), i32::to_string);
        let admin = self.actor("admin", &boss);
        let tester = u.create_test(&admin, Some("Tester")).expect("the test login");
        self.answers.push(format!("createTest: {tester}"));
        self.say("createTest no label", u.create_test(&admin, Some(" ")), s);
        self.say("find test", u.find(&admin, By::Login, Some("Test")), users);
        self.ok("deleteTest not a test", u.delete_test(&admin, joe));
        let by_handle = format!("handle:{tester}");
        let tester_id = u.resolve(Some(&by_handle)).expect("the reference").expect("the test login");
        self.say("deleteTest", u.delete_test(&admin, tester_id).and_then(|()| u.resolve(Some(&by_handle))), |v| {
            opt(*v)
        });
        self.say("create", u.create(Some("  Someone  ")), i64::to_string);
        self.say("create blank", u.create(Some(" ")), i64::to_string);
        let someone = u.resolve(Some("label:Someone")).expect("the reference").expect("Someone");
        let someone_handle = u.user(someone).expect("Someone").handle;
        self.answers.push(format!("handle: {someone_handle}"));
        self.say("hasAccount", u.has_account(someone).and_then(|x| u.has_account(joe).map(|y| format!("{x} {y}"))), s);
        let rex_handle = u.user(rex).expect("Rex's user").handle;
        for reference in [
            format!("#{joe}"),
            "#9999".to_string(),
            "#x".to_string(),
            "account:Rex".to_string(),
            "account:Nobody".to_string(),
            "label:Someone".to_string(),
            "label:Nobody".to_string(),
            "discord:999".to_string(),
            "discord:000".to_string(),
            "Rex".to_string(),
            "Someone".to_string(),
            "Nobody".to_string(),
            String::new(),
            format!("handle:{rex_handle}"),
            "handle:nobody00".to_string(),
        ] {
            self.say(&format!("resolve {reference}"), u.resolve(Some(&reference)), |v| opt(*v));
        }
        self.say("resolve null", u.resolve(None), |v| opt(*v));
        self.say("give Rex", u.give("Rex", someone, false).and_then(|()| u.has_account(someone)), bool::to_string);
        self.ok("give nobody", u.give("Nobody", someone, false));
        self.ok("delete with an account", u.delete(someone));
        self.say("give Rex last", u.give("Rex", owl, true).and_then(|()| u.has_account(someone)), bool::to_string);
        let by_id = format!("#{someone}");
        self.say("delete", u.delete(someone).and_then(|()| u.resolve(Some(&by_id))), |v| opt(*v));
        self.ok("delete nobody", u.delete(9999));
        self.say("user Owl", u.user(owl), user);
        self.say("realmStats after", u.realm_stats(60_000), |v| realm_stats(v));
        self.say("create test", u.create_given(Some("  Probe  "), true).and_then(|id| u.user(id)), user);
        self.say(
            "create not test",
            u.create_given(Some("Plain"), false).and_then(|id| u.user(id)).map(|x| x.test),
            bool::to_string,
        );

        // The pure figures: combat levels, lengths and ends, the addresses a character relates by.
        let levels: [&[i32]; 6] = [
            &[1, 1, 1, 10, 1, 1, 1],
            &[99, 99, 99, 99, 99, 99, 99],
            &[40, 40, 45, 3, 40, 1, 1],
            &[1, 1, 1],
            &[60, 1, 1, 50, 1, 70, 1, 1],
            &[1, 99, 1, 99, 99, 1, 1],
        ];
        for max in levels {
            for mask in [-1, 0, 1, 2, 3, 7] {
                self.answers.push(format!(
                    "combatLevel {} {mask}: {}",
                    list(max, i32::to_string),
                    users::combat_level(max, mask)
                ));
            }
        }
        for asked in [-3, -2, -1, 0, 1, 10_080, 5_256_000, 5_256_001, i64::MAX] {
            self.say(&format!("length {asked}"), users::length(asked, "ban"), i64::to_string);
        }
        for minutes in [-1, 0, 1, 153_722_867_280_912, 153_722_867_280_913, i64::MAX, i64::MIN] {
            self.say(&format!("plus {minutes}"), users::plus(NOW, minutes), i64::to_string);
        }
        for login in
            ["10.0.0.5", "0.0.0.0", "127.0.0.1", "8.8.8.8", "::1", "2a01:4f8:1:2:0:0:0:0", "::ffff:8.8.4.4", "", "x"]
        {
            for creation in ["10.0.0.5", "0.0.0.0", "8.8.8.8"] {
                for public_only in [false, true] {
                    self.answers.push(format!(
                        "addresses {login} {creation} {public_only}: {}",
                        strings(&users::addresses(login, creation, public_only))
                    ));
                }
            }
        }
    }
}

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

/// The handles the answers name that the database no longer holds (a test login and a user deleted), then the
/// database's.
fn masks(answers: &[String], db: &Database) -> Masks {
    let mut more: Vec<String> = answers
        .iter()
        .filter_map(|l| l.strip_prefix("createTest: ").or_else(|| l.strip_prefix("handle: ")))
        .map(str::to_string)
        .collect();
    more.extend(handles(db));
    Masks::of(answers, &more)
}

/// `text` with each kind-10 bus message's body (`\x0010`, a 16-character random id as hexadecimal UTF-8, which the
/// kit masks, then a byte and the wall clock's epoch milliseconds as 8 bytes) read with its last 9 bytes as `<wall>`.
fn wall_notes(text: &str) -> String {
    const HEAD: &str = "\\x0010";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(HEAD) {
        let tail = &rest[at + HEAD.len()..];
        let body = tail.get(..50).filter(|b| b.bytes().all(|c| c.is_ascii_hexdigit()));
        let ended = tail.as_bytes().get(50).is_none_or(|c| !c.is_ascii_hexdigit());
        out.push_str(&rest[..at + HEAD.len()]);
        match body {
            Some(body) if ended => {
                out.push_str(&body[..32]);
                out.push_str("<wall>");
                rest = &tail[50..];
            }
            _ => rest = tail,
        }
    }
    out.push_str(rest);
    out
}

/// A parameter that is a JSON object, as the kit reads it (`{key:value,…}`, the quotes taken off), its entries sorted.
fn canonical_json(p: &str) -> String {
    match p.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
        Some(inner) if inner.contains(':') => {
            let mut entries: Vec<&str> = inner.split(',').collect();
            entries.sort_unstable();
            format!("{{{}}}", entries.join(","))
        }
        _ => p.to_string(),
    }
}

#[test]
fn users_are_javas() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let jar = parity_kit::deployment_jar(&jar);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-users-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the script's directory");

    let seeded = parity_kit::java_side(
        &common::java(),
        &jar,
        "UsersParity.java",
        &["seed", &host, "postgres", SETUP, dir.to_str().expect("a path")],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{seeded}"))
        .to_string();
    let java_answers: Vec<String> = std::fs::read_to_string(dir.join("java.answers"))
        .expect("the Java answers")
        .lines()
        .map(str::to_string)
        .collect();

    let scratch =
        database::scratch(&config(&pg, "postgres", "fastrsc users parity"), "rusers").expect("a scratch database");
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
    let mut script =
        Script { accounts, now, test: pg.target(&rust_database, "fastrsc test"), answers: Vec::new(), session: None };
    script.run();
    deployment.close();
    println!("script: {} answers by the Java class, {} by the Rust one", java_answers.len(), script.answers.len());

    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    let java_masks = masks(&java_answers, &java_db);
    let rust_masks = masks(&script.answers, &rust_db);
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
    let log = pg.statements();
    let sent = |database: &str, masks: &Masks| -> Vec<Statement> {
        let all: Vec<Statement> = parity_kit::statements(&log, database)
            .into_iter()
            .filter(parity_kit::ours)
            .map(|s| Statement {
                parameters: s.parameters.iter().map(|p| wall_notes(&canonical_json(p))).collect(),
                ..s
            })
            .collect();
        masks.statements(&all)
    };
    let java_statements = sent(&java_database, &java_masks);
    let rust_statements = sent(&rust_database, &rust_masks);

    let rows =
        |db: &Database| -> Vec<String> { parity_kit::rows_of(db, &clock).iter().map(|l| wall_notes(l)).collect() };
    let java_rows = java_masks.lines(&rows(&java_db), true);
    let rust_rows = rust_masks.lines(&rows(&rust_db), true);
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(parity_kit::first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();
    println!("statements: {} by the Java class, {} by the Rust one", java_statements.len(), rust_statements.len());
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
