//! WebSessionsReadsTest: a map session's staff view as its group's capabilities give it (`WebSessions`): the staff's
//! view needs `worlds`, others' private lines `see_private`, a player's inventory and bank `character`. Under
//! upstream's split a Player Moderator holds capabilities, so it is staff's, but neither of the last two.

use fastrsc_admin::accounts::MapSession;
use fastrsc_map::chat_line::ChatLine;
use fastrsc_map::row::{self, Cell, Row};
use fastrsc_map::view_scope::{StaffScope, ViewScope};
use fastrsc_server::staff::staff_rules::{self, Capability, StaffRules};
use fastrsc_web::map::staff_logins::{Login, Reads};
use fastrsc_web::web_sessions;

fn login(group: i32, rules: &StaffRules, staff: bool) -> Login {
    let s = MapSession::new(
        "s1".to_string(),
        None,
        i64::MAX,
        "Kestrel".to_string(),
        group,
        "g".to_string(),
        staff,
        vec!["Kestrel".to_string()],
        rules.held(group),
        1,
        "password".to_string(),
        false,
    );
    web_sessions::live(&s).login
}

fn pm() -> ChatLine {
    ChatLine::new(1, 1, 0, "private", "Bravo", 2, Some("Carol"), "psst", ["carol".to_string()], -1)
}

fn someone() -> Row {
    let mut r = vec![Cell::Null; row::COLUMNS.len()];
    r[0] = Cell::Long(2);
    r[row::X] = Cell::Long(200);
    r[row::Z] = Cell::Long(650);
    r[row::NAME] = Cell::str("Bravo");
    Row::of(&r)
}

/// What a session of `l` is sent: the token the website mints for it, as the world scopes it.
fn scope(l: &Login) -> ViewScope {
    StaffScope::of(i64::from(l.group), l.reads.chat, l.reads.pms, l.reads.details)
}

#[test]
fn a_player_moderator_is_sent_neither_others_private_lines_nor_inventories() {
    let pmod = login(staff_rules::PLAYER_MOD, &StaffRules::default(), true);
    assert!(pmod.staff, "the staff's view");
    let v = scope(&pmod);
    assert!(!v.hears(&pm(), None), "private messages are an Admin's");
    assert!(!v.details(&someone()), "inventories and banks are a Moderator's");
}

#[test]
fn a_moderator_is_sent_inventories_but_not_others_private_lines() {
    let v = scope(&login(staff_rules::MOD, &StaffRules::default(), true));
    assert!(!v.hears(&pm(), None));
    assert!(v.details(&someone()));
}

#[test]
fn an_admin_is_sent_both() {
    let v = scope(&login(staff_rules::ADMIN, &StaffRules::default(), true));
    assert!(v.hears(&pm(), None));
    assert!(v.details(&someone()));
}

#[test]
fn a_deployments_rules_move_what_each_group_is_sent() {
    let rules = StaffRules::with(&[(Capability::SeePrivate, staff_rules::MOD), (Capability::Worlds, staff_rules::MOD)])
        .expect("rules");
    assert!(scope(&login(staff_rules::MOD, &rules, true)).hears(&pm(), None), "private lines to a Moderator");
    let pmod = login(staff_rules::PLAYER_MOD, &rules, true);
    assert!(!pmod.staff, "no worlds' state: a player's view");
    assert_eq!(Reads::NONE, pmod.reads);
}

#[test]
fn a_session_that_is_not_staffs_reads_nothing() {
    let banned = login(staff_rules::ADMIN, &StaffRules::default(), false);
    assert!(!banned.staff);
    assert_eq!(Reads::NONE, banned.reads);
}
