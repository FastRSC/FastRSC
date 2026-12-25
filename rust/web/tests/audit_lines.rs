//! `AuditLinesTest`, translated: how the audit words its rows: each action's label, who did it and its one plain
//! line.

use fastrsc_admin::json::Value;
use fastrsc_admin::staff_reads::{DELETED, StaffRow};
use fastrsc_web::audit_lines::{self, OPERATOR, PLAYER, SYSTEM, by, label, routine};

const AT: i64 = 1_700_000_000_000;
const HOUR: i64 = 3_600_000;

fn row_of(
    action: &str,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    world: i32,
    account: Option<&str>,
    user: Option<&str>,
    detail: Value,
) -> StaffRow {
    StaffRow {
        id: 1,
        at_ms: AT,
        world,
        account_id: account.map(|_| 7),
        account: account.map(str::to_string),
        version: None,
        issuer: issuer.map(str::to_string),
        issuer_id: None,
        action: Some(action.to_string()),
        detail: Some(detail),
        cursor: String::new(),
        user_id: user.map(|_| 9),
        issuer_user_id: issuer_user,
        user: user.map(str::to_string),
        issuer_user: issuer_user.map(|_| "abcd1234".to_string()),
    }
}

fn row(action: &str, detail: Value) -> StaffRow {
    row_of(action, Some("Kestrel"), Some(3), 0, Some("Wren"), None, detail)
}

fn line(action: &str, detail: Value) -> String {
    audit_lines::line(&row(action, detail))
}

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn s(v: &str) -> Value {
    Value::Str(v.to_string())
}

fn n(v: i64) -> Value {
    Value::Long(v)
}

fn list(v: Vec<Value>) -> Value {
    Value::List(v)
}

#[test]
fn an_edit_shows_what_it_read_and_what_it_left() {
    let stat = map(vec![
        ("realm", s("kimchi")),
        ("op", map(vec![("kind", s("stat")), ("skill", n(2)), ("current", n(120)), ("max", n(120))])),
        ("before", map(vec![("current", n(99)), ("max", n(99)), ("xp", n(52_000_000))])),
        ("after", map(vec![("current", n(120)), ("max", n(120)), ("xp", n(99_000_000))])),
        ("result", s("set Strength to 120/120")),
    ]);
    assert_eq!("set Strength 99 → 120", line("staff_edit", stat));

    let spawn = map(vec![
        ("op", map(vec![("kind", s("spawn")), ("to", s("inventory")), ("item", n(10)), ("amount", n(2_000_000_000))])),
        ("before", map(vec![("inventory", n(0)), ("bank", n(0)), ("equipment", n(0))])),
        ("after", map(vec![("inventory", n(2_000_000_000)), ("bank", n(0)), ("equipment", n(0))])),
        ("result", s("made 2000000000 Coins in the inventory")),
    ]);
    assert_eq!("made 2000000000 Coins in the inventory (inventory 0 → 2,000,000,000)", line("staff_edit", spawn));

    assert_eq!(
        "moved from (120, 648) to (220, 440)",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("location")), ("x", n(220)), ("y", n(440))])),
                ("before", map(vec![("x", n(120)), ("y", n(648))])),
                ("after", map(vec![("x", n(220)), ("y", n(440))])),
                ("result", s("moved")),
            ])
        )
    );
    assert_eq!(
        "set fatigue 10% → 100%",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("fatigue")), ("percent", n(100))])),
                ("before", map(vec![("fatigue", n(15_000))])),
                ("after", map(vec![("fatigue", n(150_000))])),
                ("result", s("set fatigue to 100%")),
            ])
        )
    );
    assert_eq!(
        "set Black knight's fortress not started → complete",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("quest")), ("quest", n(0)), ("stage", n(-1))])),
                ("before", map(vec![("stage", Value::Null)])),
                ("after", map(vec![("stage", n(-1))])),
                ("result", s("set quest 0 to stage -1")),
            ])
        )
    );
    assert_eq!(
        "set cache key k (none) → 5",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("cache")), ("key", s("k"))])),
                ("before", map(vec![("value", Value::Null)])),
                ("after", map(vec![("type", s("int")), ("value", s("5"))])),
                ("result", s("set cache key k to 5")),
            ])
        )
    );
    assert_eq!(
        "equipped Bronze sword",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("equip"))])),
                ("before", map(vec![("70 inventory", n(1))])),
                ("after", map(vec![("70 inventory", n(0))])),
                ("result", s("equipped Bronze sword")),
            ])
        )
    );
    assert_eq!(
        "set Attack 5/10 → 10",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("stat"))])),
                ("before", map(vec![("current", n(5)), ("max", n(10))])),
                ("after", map(vec![("current", n(10)), ("max", n(10))])),
                ("result", s("set Attack to 10/10")),
            ])
        )
    );
    assert_eq!(
        "set Cooking experience 13,034,431 → 14,000,000 (99 → 100)",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("xp")), ("skill", n(7)), ("xp", n(14_000_000))])),
                ("before", map(vec![("current", n(99)), ("max", n(99)), ("xp", n(52_137_724))])),
                ("after", map(vec![("current", n(100)), ("max", n(100)), ("xp", n(56_000_000))])),
                ("result", s("set Cooking experience to 14,000,000 at 100/100")),
            ])
        ),
        "whole experience, the stored quarter points over 4; the levels where they moved"
    );
    assert_eq!(
        "set Attack experience 1,154 → 1,200",
        line(
            "staff_edit",
            map(vec![
                ("op", map(vec![("kind", s("xp"))])),
                ("before", map(vec![("current", n(5)), ("max", n(10)), ("xp", n(4_616))])),
                ("after", map(vec![("current", n(5)), ("max", n(10)), ("xp", n(4_800))])),
                ("result", s("set Attack experience to 1,200 at 5/10")),
            ])
        ),
        "no levels where none moved"
    );
    assert_eq!(
        "declined the trade; set Attack 5/10 → 10; moved from (120, 648) to (220, 440)",
        line(
            "staff_edit",
            map(vec![
                (
                    "op",
                    map(vec![
                        ("kind", s("batch")),
                        (
                            "edits",
                            list(vec![
                                map(vec![("kind", s("stat")), ("skill", n(0))]),
                                map(vec![("kind", s("location"))])
                            ]),
                        ),
                    ]),
                ),
                (
                    "before",
                    list(vec![map(vec![("current", n(5)), ("max", n(10))]), map(vec![("x", n(120)), ("y", n(648))])]),
                ),
                (
                    "after",
                    list(vec![map(vec![("current", n(10)), ("max", n(10))]), map(vec![("x", n(220)), ("y", n(440))])]),
                ),
                ("result", s("declined the trade\nset Attack to 10/10\nmoved to (220, 440) from (120, 648)")),
            ])
        ),
        "a batch: each edit as its own"
    );
    assert_eq!(
        "made 1 Coins in the bank",
        line("staff_edit", map(vec![("result", s("made 1 Coins in the bank"))])),
        "an edit's line alone, without what it read"
    );
}

#[test]
fn a_group_change_says_from_what_where_the_row_stored_it() {
    assert_eq!("Admin → Owner", line("setgroup", map(vec![("rank", n(0)), ("from", n(1))])));
    assert_eq!(
        "User → Moderator",
        line("setgroup", map(vec![("rank", n(3)), ("from_rank", n(10)), ("kick_world", n(0))]))
    );
    assert_eq!("set to Owner", line("setgroup", map(vec![("rank", n(0))])), "a row that stored the new group alone");
}

#[test]
fn sanctions_say_what_they_did_and_for_how_long() {
    assert_eq!(
        "banned for 1 h, kicked from world 1",
        line("ban", map(vec![("banned_until_ms", n(AT + HOUR)), ("kick_world", n(1))]))
    );
    assert_eq!(
        "banned for good: \"botting\"",
        line("ban", map(vec![("minutes", n(-1)), ("banned_until_ms", n(-1)), ("reason", s("botting"))]))
    );
    assert_eq!("unbanned", line("unban", map(vec![("minutes", n(0)), ("banned_until_ms", n(0))])));
    assert_eq!("mute for 1 d", line("mute", map(vec![("minutes", n(1440)), ("global", Value::Bool(false))])));
    assert_eq!(
        "global mute for 30 min, shadow",
        line("mute", map(vec![("minutes", n(30)), ("global", Value::Bool(true)), ("shadow", Value::Bool(true))]))
    );
    assert_eq!(
        "mute for 2 h, global mute for 2 h",
        line(
            "mute",
            map(vec![
                ("mute_expires", s(&(AT + 2 * HOUR).to_string())),
                ("global_mute", s(&(AT + 2 * HOUR).to_string()))
            ])
        )
    );
    assert_eq!("mute lifted", line("mute", map(vec![("mute_expires", s("0"))])));
    assert_eq!("kicked from world 2", line("kick", map(vec![("kick_world", n(2))])));
    assert_eq!("kicked", line("kick", map(vec![])));
    assert_eq!(
        "muted an address for 1 h: \"spam\"",
        line("ipmute", map(vec![("minutes", n(60)), ("until_ms", n(AT + HOUR)), ("reason", s("spam"))])),
        "an address the reader may not see is not named"
    );
    assert_eq!("banned 10.0.0.1 for good", line("ipban", map(vec![("ip", s("10.0.0.1")), ("minutes", n(-1))])));
    assert_eq!("IP ban lifted on 10.0.0.1", line("ipban", map(vec![("ip", s("10.0.0.1")), ("minutes", n(0))])));
}

#[test]
fn users_and_logins_are_named_by_handle_and_username() {
    let moved = row_of(
        "user_account_moved",
        Some("operator"),
        None,
        0,
        Some("test999"),
        Some("xyz"),
        map(vec![("from_user", s("abc")), ("to_user", s("xyz"))]),
    );
    assert_eq!("test999 moved from @abc to @xyz", audit_lines::line(&moved));
    assert_eq!(
        "linked Discord (b_o_f_h)",
        line("user_login_linked", map(vec![("provider", s("discord")), ("login", s("b_o_f_h"))]))
    );
    assert_eq!(
        "unlinked Discord",
        line("user_login_unlinked", map(vec![("provider", s("discord"))])),
        "a login whose name the row lacks"
    );
    assert_eq!(
        "moved Discord (b_o_f_h) to a deleted user",
        line(
            "user_login_moved",
            map(vec![("provider", s("discord")), ("login", s("b_o_f_h")), ("to_user", s(DELETED))])
        )
    );
    assert_eq!("online limit 3", line("user_online_limit", map(vec![("online_limit", s("3"))])));
    assert_eq!(
        "online limit back to the default",
        line("user_online_limit", map(vec![("online_limit", s("default"))]))
    );
    assert_eq!(
        "signed up with Discord (b_o_f_h)",
        line("user_made", map(vec![("provider", s("discord")), ("login", s("b_o_f_h"))]))
    );
    assert_eq!("made account Wren", line("account_made", map(vec![("name", s("Wren"))])));
    assert_eq!("Bob → Robert", line("rename", map(vec![("from", s("Bob")), ("to", s("Robert"))])));
}

#[test]
fn logouts_and_sessions_say_what_happened() {
    let logout = |issuer: &str, world: i64| {
        audit_lines::line(&row_of(
            "logout",
            Some(issuer),
            None,
            0,
            Some("Wren"),
            None,
            map(vec![("kick_world", n(world))]),
        ))
    };
    assert_eq!("logged out of world 1: signed out on the website", logout("logout", 1));
    assert_eq!("logged out (not online): session revoked", logout("session revoked", 0));
    assert_eq!("logged out of world 1", logout("operator", 1));
    assert_eq!("signed in", line("map_session", map(vec![("event", s("login"))])));
    assert_eq!("signed out", line("map_session", map(vec![("event", s("end")), ("reason", s("logout"))])));
    assert_eq!("session expired", line("map_session", map(vec![("event", s("end")), ("reason", s("expired"))])));
    assert_eq!(
        "session ended: login unlinked",
        line("map_session", map(vec![("event", s("end")), ("reason", s("revoked: login unlinked"))]))
    );
    assert_eq!(
        "opened a website session for @test1234 lasting 1 h",
        audit_lines::line(&row_of(
            "operator_session",
            Some("operator"),
            None,
            0,
            None,
            Some("test1234"),
            map(vec![("event", s("login")), ("until_ms", s(&(AT + HOUR).to_string()))]),
        ))
    );
    assert_eq!(
        "viewed the characters (\"Wr\", radium)",
        line(
            "staff_read",
            map(vec![
                ("op", s("characters")),
                ("args", map(vec![("realm", s("radium")), ("q", s("Wr")), ("limit", n(100))])),
                ("rows", n(1)),
            ])
        )
    );
    assert_eq!(
        "searched users by login \"wre\": 2 found",
        line(
            "user_lookup",
            map(
                vec![("read", s("users")), ("by", s("login")), ("q", s("wre")), ("found", list(vec![s("a"), s("b")])),]
            )
        )
    );
    assert_eq!(
        "::kick wren",
        line("staff_command", map(vec![("command", s("::kick")), ("arguments", s("wren")), ("result", s("ran"))]))
    );
    assert_eq!(
        "::spawn (off)",
        line("staff_command", map(vec![("command", s("::spawn")), ("arguments", s("")), ("result", s("off"))]))
    );
    let view_as = |detail: Value| {
        audit_lines::line(&row_of("view_as", Some("Heron"), Some(2), 0, None, Some("test1234"), detail))
    };
    assert_eq!(
        "viewing as @test1234 for 1 h",
        view_as(map(vec![("event", s("start")), ("as", s("test1234")), ("until_ms", n(AT + HOUR))]))
    );
    assert_eq!("ended viewing as @test1234", view_as(map(vec![("event", s("end")), ("reason", s("logout"))])));
    assert_eq!("viewing as @test1234 expired", view_as(map(vec![("event", s("end")), ("reason", s("expired"))])));
    assert_eq!(
        "viewing as @test1234 ended: View as no longer allowed",
        view_as(map(vec![("event", s("end")), ("reason", s("revoked: View as no longer allowed"))]))
    );
    assert_eq!("made test login Tester", line("user_made", map(vec![("label", s("Tester")), ("test", s("true"))])));
    assert_eq!("View as", label("view_as"));
    assert!(!routine("view_as"));
}

#[test]
fn by_is_always_a_person_or_a_labelled_system_actor() {
    let of = |action: &str, issuer: Option<&str>, issuer_user: Option<i64>, world: i32| {
        by(&row_of(action, issuer, issuer_user, world, Some("Wren"), None, map(vec![])))
    };
    assert_eq!(OPERATOR, of("setgroup", Some("operator"), None, 0));
    assert_eq!(PLAYER, of("account_made", Some("self"), Some(9), 0));
    assert_eq!(PLAYER, of("logout", Some("logout"), None, 0));
    assert_eq!(PLAYER, of("logout", Some("Wren"), None, 1));
    assert_eq!(OPERATOR, of("logout", Some("operator"), None, 0));
    assert_eq!(SYSTEM, of("in play", None, None, 1));
    assert_eq!("Kestrel", by(&row("ban", map(vec![]))));
}

#[test]
fn actions_have_readable_labels() {
    assert_eq!("Login moved", label("user_login_moved"));
    assert_eq!("Group change", label("setgroup"));
    assert_eq!("Website session", label("map_session"));
    assert_eq!("Staff log: Mute", label("staff_log 0"));
    assert_eq!("Staff log: ipmute", label("staff_log ipmute"));
    assert_eq!("Something new", label("something_new"));
    assert!(routine("staff_read") && routine("map_session") && routine("user_lookup") && routine("operator_session"));
    assert!(!(routine("staff_edit") || routine("logout")));
}
