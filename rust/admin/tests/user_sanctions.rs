//! `UserSanctionsTest`: a user banned or muted on the website (`Users::ban`, `Users::mute`): `::ban`'s and `::mute`'s
//! rules, values and lines, the user's every character online kicked or told where it plays, each change's staff rows
//! by the staff member's user.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fastrsc_admin::accounts::Refusal;
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::users::{self, FOR_GOOD_PAST, MAX_CONFIRMED, Related, STEP_UP_MS, Sanctioned, Users};
use fastrsc_server::persist::CharacterStore;
use fastrsc_server::social::staff_order::StaffOrder;
use fastrsc_server::staff::staff_rules::{ADMIN, EVENT, MOD, OWNER, PLAYER_MOD, SUPER_MOD, USER};
use users_kit::{Kit, NOW, refused};

fn run(test: impl FnOnce(&mut Kit)) {
    users_kit::run("user sanctions test", Arc::new(|| NOW), |k| {
        k.accounts.create("Bob", "hunter22", "0.0.0.0").expect("Bob");
        test(k);
    });
}

fn staff(k: &Kit, name: &str, group: i32) -> StaffActor {
    k.accounts.create(name, "hunter22", "0.0.0.0").expect("the account");
    k.accounts.set_group(name, &group.to_string(), group == OWNER).expect("the group");
    test_actors::signed_in(k.user_of(name), name, group, NOW)
}

fn create(k: &Kit, name: &str) {
    k.accounts.create(name, "hunter22", "0.0.0.0").expect(name);
}

fn s(user: i64, label: &str, until: i64, online: i32) -> Sanctioned {
    Sanctioned { user, label: label.to_string(), until, online }
}

/// The labels changed, passed over as already so, as staff, and as held longer.
fn lists(r: &Related) -> Vec<Vec<String>> {
    vec![r.affected.clone(), r.skipped.clone(), r.staff.clone(), r.longer.clone()]
}

fn texts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn none() -> Vec<String> {
    Vec::new()
}

/// A key's value without its type.
fn first(key: String) -> String {
    key.split(' ').next().expect("a value").to_string()
}

/// A related ban previewed, then confirmed with the handles the preview answered.
fn ban_related(users: &Users, staff: &StaffActor, user: i64, minutes: i64, reason: &str) -> Related {
    let preview = users.ban_related(staff, user, minutes, Some(reason), true, None).expect("the preview");
    users.ban_related(staff, user, minutes, Some(reason), false, Some(&preview.users)).expect("the confirmation")
}

/// A related mute previewed, then confirmed with the handles the preview answered.
fn mute_related(users: &Users, staff: &StaffActor, user: i64, minutes: i64, reason: &str) -> Related {
    let preview =
        users.mute_related(staff, user, minutes, false, Some(reason), false, true, None).expect("the preview");
    users
        .mute_related(staff, user, minutes, false, Some(reason), false, false, Some(&preview.users))
        .expect("the confirmation")
}

/// A mute's lines reach the user's other characters online, the account named aside, wherever they play: the mute is
/// the user's, a deliberate deviation (design §2, D-user-state).
#[test]
fn a_mutes_lines_reach_the_users_other_characters_online() {
    run(|k| {
        let bob = k.user_of("Bob");
        for alt in ["Bobby", "Bobbie"] {
            create(k, alt);
            k.users().give(alt, bob, false).expect("the give");
        }
        create(k, "Carl");
        k.online(1, "Bob");
        k.online(2, "Bobby");
        k.online(3, "Carl");
        k.tell("Bob", "muted");
        assert_eq!(texts(&["Bobby [muted]"]), k.told(), "Bobbie is offline, and Carl another user's");
        k.tell("Bobbie", "lifted");
        assert_eq!(texts(&["Bobby [muted]", "Bob [lifted]", "Bobby [lifted]"]), k.told());
        k.tell("Carl", "alone");
        assert_eq!(3, k.told().len(), "a user of one account has no other character");
    });
}

/// An account given to a user brings its sanctions: the user keeps the stricter of each,
/// a deliberate deviation (design §2, D-user-state),
/// every account of theirs changed and one online kicked by a ban that holds anew; a sanction past or milder changes
/// nothing.
#[test]
fn an_account_given_to_a_user_brings_the_stricter_sanctions() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let bob = k.user_of("Bob");
        k.accounts.mute("Bob", 30, false).expect("the mute");
        create(k, "Rex");
        let e2 = k.online(2, "Rex");
        k.users().mute(&m, k.user_of("Rex"), 10, true, true, Some(""), false).expect("Rex's mute");
        k.accounts.ban("Rex", -1, Some("test")).expect("Rex's ban");
        let e1 = k.online(1, "Bob");
        let before = k.changes().len();

        k.users().give("Rex", bob, false).expect("the give");
        assert_eq!(
            vec!["-1"],
            k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")),
            "for good outlasts any end"
        );
        let thirty = (NOW + 30 * 60_000).to_string();
        assert_eq!(thirty, first(k.key("Bob", "mute_expires")), "Bob's longer mute kept");
        assert_eq!(thirty, first(k.key("Bob", "global_mute")));
        assert_eq!("true", first(k.key("Bob", "shadow_mute")));
        assert_eq!(
            vec![format!("Bob ban -1 kick 1@{e1} to 1 []"), format!("Rex ban -1 kick 2@{e2} to 2 []")],
            k.changes()[before..before + 2].to_vec(),
            "Bob's online character kicked by the ban Rex brought"
        );
        assert_eq!(vec!["1"], k.query("SELECT count(*) FROM staff_actions WHERE action = 'user_sanctions_merged'"));

        create(k, "Wolf");
        k.accounts.mute("Wolf", 5, false).expect("Wolf's mute");
        k.users().give("Wolf", bob, false).expect("the give");
        assert_eq!(
            vec!["1"],
            k.query("SELECT count(*) FROM staff_actions WHERE action = 'user_sanctions_merged'"),
            "a milder mute changes nothing"
        );
        assert_eq!(thirty, first(k.key("Bob", "mute_expires")));

        create(k, "Ann");
        create(k, "Fox");
        k.online(3, "Fox");
        k.users().mute(&m, k.user_of("Fox"), 10, false, true, Some(""), false).expect("Fox's mute");
        k.accounts.mute("Fox", 0, false).expect("the lift");
        assert_eq!("true", first(k.key("Fox", "shadow_mute")), "the shadow key outlives the mute's lift");
        k.users().give("Fox", k.user_of("Ann"), false).expect("the give");
        assert_eq!("none", k.key("Ann", "shadow_mute"), "a shadow mute with no mute in force stays behind");
    });
}

/// A related lift below Moderator passes over a user whose mute they could not give, as `::unmute` is refused it,
/// a deliberate deviation (design §2, D-sanction-reach); a confirmation acts only on the users its preview
/// named, reporting those related no longer and those related since, neither changed.
#[test]
fn a_related_lift_passes_over_a_longer_mute_and_a_confirmation_keeps_to_its_preview() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let pmod = staff(k, "Wren", PLAYER_MOD);
        for n in ["Rex", "Owl", "Fox"] {
            create(k, n);
        }
        k.online(1, "Rex");
        k.ips("Bob", "10.0.0.5", "10.0.0.5");
        k.ips("Rex", "10.0.0.5", "10.0.0.5");
        k.ips("Owl", "10.0.0.5", "10.0.0.5");
        k.ips("Fox", "10.8.8.8", "10.8.8.8");
        let bob = k.user_of("Bob");
        let users = k.users();
        users.mute(&m, k.user_of("Rex"), -1, false, false, Some(""), false).expect("Rex's mute");
        users.mute(&m, k.user_of("Owl"), 30, false, false, Some(""), false).expect("Owl's mute");
        let lift = mute_related(users, &pmod, bob, 0, "");
        assert_eq!(
            vec![texts(&["Owl"]), texts(&["Bob"]), none(), texts(&["Rex"])],
            lists(&lift),
            "the mute for good passed over, the one of 30 minutes lifted"
        );
        assert_eq!("-1", first(k.key("Rex", "mute_expires")));

        let preview = users.mute_related(&m, bob, 60, false, Some(""), true, true, None).expect("the preview");
        assert_eq!(texts(&["Bob", "Owl"]), preview.affected);
        k.ips("Owl", "10.7.7.7", "10.7.7.7");
        k.ips("Fox", "10.0.0.5", "10.0.0.5");
        let confirmed = users
            .mute_related(&m, bob, 60, false, Some(""), true, false, Some(&preview.users))
            .expect("the confirmation");
        assert_eq!(texts(&["Bob"]), confirmed.affected);
        assert_eq!(vec![k.handle(k.user_of("Owl"))], confirmed.gone, "named by handle alone, not by label");
        assert_eq!(texts(&["Fox"]), confirmed.unpreviewed);
        assert_eq!("none", k.key("Fox", "mute_expires"), "a user the preview did not name is left alone");
        assert_eq!((NOW + 60 * 60_000).to_string(), first(k.key("Bob", "mute_expires")));

        let stranger = k.user_of("Fox");
        k.ips("Fox", "10.9.9.9", "10.9.9.9");
        let named = vec![k.handle(bob), k.handle(stranger), "nobody00".to_string()];
        let crafted =
            users.mute_related(&m, bob, 60, false, Some(""), true, false, Some(&named)).expect("the confirmation");
        let mut expected = vec![k.handle(stranger), "nobody00".to_string()];
        expected.sort();
        assert_eq!(
            expected, crafted.gone,
            "a handle never related, or of no user, is answered as it was sent, its label unread"
        );

        let many: Vec<String> = (0..=MAX_CONFIRMED).map(|i| format!("h{i}")).collect();
        assert_eq!(
            "users is at most 1000 handles",
            refused(Refusal::Rules, users.mute_related(&m, bob, 60, false, Some(""), true, false, Some(&many)))
        );
    });
}

/// A ban of an account that has no session row yet makes one before it reads the sessions: a first login's claim,
/// which makes the row too, waits on the ban's and reads the account after the ban, instead of reading it before and
/// being held where the ban saw nothing to kick.
#[test]
fn a_first_login_waits_on_a_ban_being_written() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let bob = k.user_of("Bob");
        let account = k.one("SELECT id FROM accounts WHERE username = 'Bob'");
        // A login's read on a realm's world makes Bob his character there, which a session is of.
        let store = k.world(1, "One");
        store.load("Bob").join().expect("the load").expect("Bob");
        assert_eq!(1, k.one(&format!("SELECT count(*) FROM characters WHERE account_id = {account}")));
        k.exec(&format!("DELETE FROM game_sessions WHERE account_id = {account}"));
        let mut hold = k.connect();
        let mut claim = k.connect();
        hold.set_auto_commit(false).expect("a transaction");
        hold.query(&format!("SELECT 1 FROM users WHERE id = {bob} FOR UPDATE"), &[]).expect("the lock");
        let insert = format!(
            "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = {account} ON CONFLICT DO NOTHING"
        );
        let kit: &Kit = k;
        let users = kit.users();
        std::thread::scope(|s| {
            let ban = s.spawn(|| users.ban(&m, bob, 60, Some("")));
            let deadline = Instant::now() + Duration::from_secs(15);
            while kit.one("SELECT count(*) FROM pg_locks WHERE NOT granted") == 0 {
                assert!(!ban.is_finished(), "the ban waits on the user's row");
                assert!(Instant::now() < deadline, "the ban waits on the user's row");
                std::thread::sleep(Duration::from_millis(20));
            }
            claim.update("SET statement_timeout = 500", &[]).expect("the timeout");
            let waited = claim.update(&insert, &[]).expect_err("the claim's insert waits");
            assert_eq!(Some("57014"), waited.state.as_deref(), "the claim's insert waits on the ban's row");
            hold.commit().expect("the commit");
            assert_eq!(NOW + 3_600_000, ban.join().expect("the ban's thread").expect("the ban").until);
        });
        assert_eq!(0, claim.update(&insert, &[]).expect("the claim's insert"));
    });
}

/// A ban by a Moderator: the user's end, every character of theirs online kicked where it plays (a user of two accounts
/// here, a deliberate deviation (design §2, D-user-state)), a staff row each by the Moderator's user about the user; a
/// lift kicks no one.
#[test]
fn a_ban_kicks_every_character_online_and_a_lift_none() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        create(k, "Bobby");
        let bob = k.user_of("Bob");
        k.users().give("Bobby", bob, false).expect("the give");
        let e1 = k.online(1, "Bob");
        let e2 = k.online(2, "Bobby");
        let before = k.changes().len();
        let users = k.users();
        let end = NOW + 3_600_000;

        assert_eq!(s(bob, "Bob", end, 2), users.ban(&m, bob, 60, Some("spam")).expect("the ban"));
        assert_eq!(vec![end.to_string()], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")));
        assert_eq!(
            vec![format!("Bob ban {end} kick 1@{e1} to 1 []"), format!("Bobby ban {end} kick 2@{e2} to 2 []")],
            k.changes()[before..before + 2].to_vec()
        );
        let row = format!("ban Kestrel {} {bob} 60 spam s-Kestrel", m.user_id());
        assert_eq!(
            vec![row.clone(), row],
            k.query(
                "SELECT action, issuer, issuer_user_id, user_id, detail ->> 'minutes', detail ->> 'reason', detail ->> 'session' FROM staff_actions WHERE action = 'ban' ORDER BY id"
            )
        );

        assert_eq!(s(bob, "Bob", 0, 2), users.ban(&m, bob, 0, Some("")).expect("the lift"));
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")));
        assert_eq!(
            texts(&["Bob ban 0 kick 0@0 to 0 []", "Bobby ban 0 kick 0@0 to 0 []"]),
            k.changes()[before + 2..before + 4].to_vec()
        );
        assert_eq!(
            vec!["2"],
            k.query(&format!(
                "SELECT count(*) FROM staff_actions WHERE action = 'unban' AND issuer_user_id = {}",
                m.user_id()
            ))
        );

        assert_eq!("a permanent ban needs a reason", refused(Refusal::Rules, users.ban(&m, bob, -1, Some(" "))));
        assert_eq!(s(bob, "Bob", -1, 2), users.ban(&m, bob, -1, Some("botting")).expect("the ban"));
    });
}

/// A kick by a Moderator: every character of the user's online kicked where it plays, each unregistered again a second
/// later as `::kick`'s is (Moderator.java:1057-1068); no rank test, as `::kick` has none; a staff row each. Below
/// Moderator, refused.
#[test]
fn a_kick_kicks_every_character_of_the_user_online() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let pmod = staff(k, "Wren", PLAYER_MOD);
        create(k, "Bobby");
        let bob = k.user_of("Bob");
        k.users().give("Bobby", bob, false).expect("the give");
        k.accounts.set_group("Bob", &ADMIN.to_string(), false).expect("the group");
        let e1 = k.online(1, "Bob");
        let before = k.changes().len();
        let users = k.users();
        refused(Refusal::Forbidden, users.kick(&pmod, bob));

        assert_eq!(s(bob, "Bob", 0, 1), users.kick(&m, bob).expect("the kick"));
        assert_eq!(
            vec![format!("Bob ban 0 kick 1@{e1} to 1 []"), "Bobby ban 0 kick 0@0 to 0 []".to_string()],
            k.changes()[before..before + 2].to_vec()
        );
        let later: Vec<bool> = k
            .orders()
            .into_iter()
            .filter_map(|o| match o {
                StaffOrder::AccountChanged(ch) if ch.kick => Some(ch.unregister_later),
                _ => None,
            })
            .collect();
        assert_eq!(Some(&true), later.last(), "unregistered again a second later");
        assert_eq!(
            vec!["2"],
            k.query(&format!(
                "SELECT count(*) FROM staff_actions WHERE action = 'kick' AND issuer_user_id = {}",
                m.user_id()
            ))
        );
    });
}

/// `::banall`'s and `::muteall`'s on the website: the users one of whose characters shares an address with one of the
/// user's, exactly (D-related-addresses: never Rex's 10.0.0.55; Rex is related by its creation IP), the user named
/// among them, a local creation IP standing for the login's; staff above the staff member passed over, as is a ban or
/// mute already as long; a lift; a user online kicked or told; a webclient-only user banned with no one, and muted
/// alone.
#[test]
fn related_users_are_banned_and_muted_as_banall_and_muteall() {
    run(|k| {
        let smod = staff(k, "Kestrel", SUPER_MOD);
        let m = staff(k, "Heron", MOD);
        for n in ["Rex", "Wolf", "Owl", "Boss", "Far"] {
            create(k, n);
        }
        k.accounts.set_group("Boss", &ADMIN.to_string(), false).expect("the group");
        let e = k.online(1, "Rex");
        k.ips("Bob", "10.0.0.5", "127.0.0.1");
        k.ips("Rex", "10.0.0.55", "10.0.0.5");
        k.ips("Wolf", "10.8.8.8", "10.0.0.5");
        k.ips("Owl", "10.7.7.7", "10.7.7.7");
        k.ips("Boss", "10.0.0.5", "10.0.0.5");
        k.ips("Far", "0.0.0.0", "127.0.0.1");
        k.accounts.ban("Wolf", -1, Some("test")).expect("Wolf's ban");
        let bob = k.user_of("Bob");
        let users = k.users();

        assert_eq!(
            "Heron's group (3) may not ban_related",
            refused(Refusal::Forbidden, users.ban_related(&m, bob, 60, Some(""), true, None))
        );
        let before = k.changes().len();
        assert_eq!(
            vec![texts(&["Bob", "Rex"]), texts(&["Wolf"]), texts(&["Boss"]), none()],
            lists(&ban_related(users, &smod, bob, 60, "spam"))
        );
        let end = NOW + 3_600_000;
        assert_eq!(
            vec![end.to_string()],
            k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {}", k.user_of("Rex")))
        );
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {}", k.user_of("Owl"))));
        let rex = |k: &Kit, from: usize| {
            k.changes()[from..].iter().filter(|x| x.starts_with("Rex")).cloned().collect::<Vec<_>>()
        };
        assert_eq!(vec![format!("Rex ban {end} kick 1@{e} to 1 []")], rex(k, before));
        assert_eq!(
            texts(&["Bob", "Rex"]),
            k.query(
                "SELECT a.username FROM staff_actions s JOIN accounts a ON a.id = s.account_id WHERE s.action = 'ban' AND s.detail ->> 'related_to' = 'Bob' ORDER BY s.id"
            )
        );
        assert_eq!(
            vec![texts(&["Bob", "Rex", "Wolf"]), none(), texts(&["Boss"]), none()],
            lists(&ban_related(users, &smod, bob, 0, "")),
            "a lift lifts a ban for good too"
        );
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {}", k.user_of("Wolf"))));

        k.accounts.mute("Wolf", 120, false).expect("Wolf's mute");
        let before = k.changes().len();
        assert_eq!(
            vec![texts(&["Bob", "Rex"]), texts(&["Wolf"]), texts(&["Boss"]), none()],
            lists(&mute_related(users, &m, bob, 30, "caps"))
        );
        let thirty = (NOW + 30 * 60_000).to_string();
        assert_eq!(thirty, first(k.key("Rex", "mute_expires")));
        assert_eq!(thirty, first(k.key("Bob", "mute_expires")));
        assert_eq!(
            texts(&["Rex ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 30 minute mute.]"]),
            rex(k, before)
        );

        let far = k.user_of("Far");
        let far_banned = ban_related(users, &smod, far, 60, "");
        assert!(far_banned.webclient_only);
        assert_eq!(vec![none(), none(), none(), none()], lists(&far_banned));
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {far}")), "no one banned");
        assert_eq!(vec![texts(&["Far"]), none(), none(), none()], lists(&mute_related(users, &m, far, 30, "")));
        assert_eq!(thirty, first(k.key("Far", "mute_expires")), "muted alone");
    });
}

/// A ban for good needs a provider's sign-in within `STEP_UP_MS`: an older one is refused; a ban for a time needs
/// none.
#[test]
fn a_ban_for_good_needs_a_fresh_sign_in() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let bob = k.user_of("Bob");
        let stale = test_actors::signed_in(m.user_id(), "Kestrel", MOD, NOW - STEP_UP_MS - 1);
        let fresh = test_actors::signed_in(m.user_id(), "Kestrel", MOD, NOW - STEP_UP_MS);
        let users = k.users();
        refused(Refusal::StepUp, users.ban(&stale, bob, -1, Some("botting")));
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")));
        assert_eq!(NOW + 3_600_000, users.ban(&stale, bob, 60, Some("")).expect("the ban").until);
        assert_eq!(-1, users.ban(&fresh, bob, -1, Some("botting")).expect("the ban").until);
    });
}

/// The user's page shows the reason of the ban in force; none once it is lifted, and none for one given without.
#[test]
fn the_user_sees_the_reason_of_the_ban_in_force() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let bob = k.user_of("Bob");
        let users = k.users();
        let reason = || users.user(bob).expect("the user").ban_reason;
        assert_eq!(None, reason());
        users.ban(&m, bob, 60, Some("spam")).expect("the ban");
        assert_eq!(NOW + 3_600_000, users.user(bob).expect("the user").banned_until);
        assert_eq!(Some("spam".to_string()), reason());
        users.ban(&m, bob, -1, Some("botting")).expect("the ban");
        assert_eq!(Some("botting".to_string()), reason());
        users.ban(&m, bob, 0, Some("")).expect("the lift");
        assert_eq!(None, reason());
        users.ban(&m, bob, 30, Some("")).expect("the ban");
        assert_eq!(None, reason());
    });
}

/// `::ban`'s rules: the capability (Moderator's by default), never one's own user, a staff rank at or above one's own
/// refused on its stored rank, a deliberate deviation (design §2, U165); below Moderator, where the rules give it the
/// capability, no lift, none for good and none past a week.
#[test]
fn a_ban_follows_the_commands_rules() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let pmod = staff(k, "Wren", PLAYER_MOD);
        let super_mod = staff(k, "Heron", SUPER_MOD);
        let bob = k.user_of("Bob");
        let users = k.users();
        refused(Refusal::Forbidden, users.ban(&pmod, bob, 60, Some("")));
        assert_eq!(
            "You can't ban or unban yourself",
            refused(Refusal::Forbidden, users.ban(&m, m.user_id(), 60, Some("")))
        );
        assert_eq!(
            "You can not ban a staff member of equal or greater rank.",
            refused(Refusal::Forbidden, users.ban(&m, super_mod.user_id(), 60, Some("")))
        );
        let other_mod = staff(k, "Finch", MOD);
        refused(Refusal::Forbidden, users.ban(&m, other_mod.user_id(), 60, Some("")));
        refused(Refusal::Rules, users.ban(&m, bob, -2, Some("")));
        refused(Refusal::NotFound, users.ban(&m, 999_999, 60, Some("")));
        assert_eq!(
            vec!["0"],
            k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")),
            "no refusal wrote it"
        );
        assert_eq!(vec!["0"], k.query("SELECT count(*) FROM staff_actions WHERE action IN ('ban', 'unban')"));

        users.ban(&super_mod, pmod.user_id(), 60, Some("")).expect("the ban");
        users.ban(&m, pmod.user_id(), 0, Some("")).expect("the lift");

        k.exec("INSERT INTO staff_rules (capability, min_group) VALUES ('ban', 8)");
        assert_eq!(
            "You are not allowed to unban users.",
            refused(Refusal::Forbidden, users.ban(&pmod, bob, 0, Some("")))
        );
        assert_eq!(
            "You are not allowed to permanently ban users.",
            refused(Refusal::Forbidden, users.ban(&pmod, bob, -1, Some("")))
        );
        assert_eq!(
            "You are not allowed to ban for more than a week (10,080 minutes).",
            refused(Refusal::Forbidden, users.ban(&pmod, bob, 10_081, Some("")))
        );
        assert_eq!(NOW + 10_080 * 60_000, users.ban(&pmod, bob, 10_080, Some("")).expect("the ban").until);
    });
}

/// A mute of a user online takes `::mute`'s online path (PlayerModerator.java:317-343): the keys set, the shadow key,
/// and the player told upstream's line where it plays; a lift ends it now and says so; a global mute sets the global
/// key alone; a shadow mute tells no one.
#[test]
fn a_mute_of_a_user_online_is_told_where_it_plays() {
    run(|k| {
        let pmod = staff(k, "Wren", PLAYER_MOD);
        let bob = k.user_of("Bob");
        k.online(1, "Bob");
        let before = k.changes().len();
        let end = NOW + 3_600_000;
        let users = k.users();

        assert_eq!(s(bob, "Bob", end, 1), users.mute(&pmod, bob, 60, false, false, Some(""), false).expect("the mute"));
        assert_eq!(format!("{end} 3"), k.key("Bob", "mute_expires"));
        assert_eq!(format!("{end} 3"), k.key("Bob", "global_mute"));
        assert_eq!("false 2", k.key("Bob", "shadow_mute"));
        assert_eq!(
            "Bob ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 60 minute mute.]",
            k.changes()[before]
        );
        assert_eq!(
            vec![format!("mute Wren {} {bob} false", pmod.user_id())],
            k.query(
                "SELECT action, issuer, issuer_user_id, user_id, detail ->> 'global' FROM staff_actions WHERE action = 'mute'"
            )
        );

        assert_eq!(s(bob, "Bob", NOW, 1), users.mute(&pmod, bob, 0, false, false, Some(""), false).expect("the lift"));
        assert_eq!(format!("{NOW} 3"), k.key("Bob", "mute_expires"));
        assert_eq!(
            "Bob ban 0 kick 0@0 to 1 [Your  mute has been lifted. Happy Classic Scaping!]",
            k.changes()[before + 1]
        );

        users.mute(&pmod, bob, 30, true, false, Some(""), false).expect("the global mute");
        assert_eq!(format!("{NOW} 3"), k.key("Bob", "mute_expires"));
        assert_eq!(format!("{} 3", NOW + 1_800_000), k.key("Bob", "global_mute"));
        assert_eq!(
            "Bob ban 0 kick 0@0 to 1 [@gre@System message:@whi@ You have received a 30 minute global chat mute.]",
            k.changes()[before + 2]
        );

        users.mute(&pmod, bob, 60, false, true, Some(""), false).expect("the shadow mute");
        assert_eq!("true 2", k.key("Bob", "shadow_mute"));
        assert_eq!("Bob ban 0 kick 0@0 to 0 []", k.changes()[before + 3], "a shadow mute is told to no one");
    });
}

/// A mute of a user offline takes the offline path (PlayerModerator.java:299-316): the keys upserted as Longs, a
/// regular mute's into the global key too, no shadow key, a lift's 0; no one told.
#[test]
fn a_mute_of_a_user_offline_is_stored() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let bob = k.user_of("Bob");
        let users = k.users();
        assert_eq!(s(bob, "Bob", -1, 0), users.mute(&m, bob, -1, false, false, Some(""), false).expect("the mute"));
        assert_eq!("-1 3", k.key("Bob", "mute_expires"));
        assert_eq!("-1 3", k.key("Bob", "global_mute"));
        assert_eq!("none", k.key("Bob", "shadow_mute"));
        users.mute(&m, bob, 0, false, false, Some(""), false).expect("the lift");
        assert_eq!("0 3", k.key("Bob", "mute_expires"));
        assert_eq!("0 3", k.key("Bob", "global_mute"));
        users.mute(&m, bob, 0, false, false, Some(""), false).expect("the lift again");
        assert_eq!(Some("Bob ban 0 kick 0@0 to 0 []"), k.changes().last().map(String::as_str));
    });
}

/// `::mute`'s rules: never one's own user, a staff rank at or above one's own refused,
/// a deliberate deviation (design §2, U165);
/// below Moderator none for good and none past a week; a shorter mute than the stored global mute refused with
/// `::mute`'s line unless forced.
#[test]
fn a_mute_follows_the_commands_rules() {
    run(|k| {
        let pmod = staff(k, "Wren", PLAYER_MOD);
        let event = staff(k, "Lark", EVENT);
        let bob = k.user_of("Bob");
        let users = k.users();
        assert_eq!(
            "You can't mute or unmute yourself",
            refused(Refusal::Forbidden, users.mute(&pmod, pmod.user_id(), 60, false, false, Some(""), false))
        );
        assert_eq!(
            "You can not mute a staff member of equal or greater rank.",
            refused(Refusal::Forbidden, users.mute(&pmod, event.user_id(), 60, false, false, Some(""), false))
        );
        refused(Refusal::Forbidden, users.mute(&event, bob, 60, false, false, Some(""), false));
        assert_eq!(
            "You are not allowed to mute indefinitely.",
            refused(Refusal::Forbidden, users.mute(&pmod, bob, -1, false, false, Some(""), false))
        );
        assert_eq!(
            "You are not allowed to mute that user for more than a week (10,080 minutes).",
            refused(Refusal::Forbidden, users.mute(&pmod, bob, 10_081, false, false, Some(""), false))
        );

        users.mute(&pmod, bob, 60, false, false, Some(""), false).expect("the mute");
        assert_eq!(
            "Bob has already been muted and has 60 minutes remaining",
            refused(Refusal::InForce, users.mute(&pmod, bob, 30, false, false, Some(""), false))
        );
        assert_eq!(format!("{} 3", NOW + 3_600_000), k.key("Bob", "mute_expires"), "a refusal wrote nothing");
        users.mute(&pmod, bob, 30, false, false, Some(""), true).expect("the forced mute");
        assert_eq!(format!("{} 3", NOW + 1_800_000), k.key("Bob", "mute_expires"));
        users.mute(&pmod, bob, 90, false, false, Some(""), false).expect("a longer mute");

        let m = staff(k, "Kestrel", MOD);
        users.mute(&m, bob, -1, true, false, Some(""), false).expect("the mute for good");
        assert_eq!(
            "Bob has already been permanently muted",
            refused(Refusal::InForce, users.mute(&pmod, bob, 60, false, false, Some(""), false))
        );
        assert_eq!(
            "Bob has a longer mute in force.",
            refused(Refusal::InForce, users.mute(&pmod, bob, 60, false, false, Some(""), true)),
            "a mute for good, which a Player Moderator never gives, is not shortened by one"
        );
        refused(Refusal::InForce, users.mute(&pmod, bob, 0, false, false, Some(""), false));
        assert_eq!("-1 3", k.key("Bob", "global_mute"));
        users.mute(&m, bob, 20_000, false, false, Some(""), true).expect("a long mute");
        refused(Refusal::InForce, users.mute(&pmod, bob, 0, false, false, Some(""), false));
        users.mute(&m, bob, 0, false, false, Some(""), false).expect("the lift");
        users.mute(&pmod, bob, 0, false, false, Some(""), false).expect("the lift again");
    });
}

/// Below Moderator a ban they could not give is never shortened (lifts being refused already):
/// a Player Moderator given the capability does not turn a Moderator's ban for good, or one past a week, into one of a
/// minute, a deliberate deviation (design §2, D-sanction-reach); one within a week they shorten as `::ban` lets them.
#[test]
fn a_ban_out_of_reach_is_never_shortened() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let pmod = staff(k, "Wren", PLAYER_MOD);
        k.exec("INSERT INTO staff_rules (capability, min_group) VALUES ('ban', 8)");
        let bob = k.user_of("Bob");
        let users = k.users();
        users.ban(&m, bob, -1, Some("botting")).expect("the ban");
        assert_eq!("Bob has a longer ban in force.", refused(Refusal::InForce, users.ban(&pmod, bob, 1, Some(""))));
        assert_eq!(vec!["-1"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")));
        users.ban(&m, bob, 20_000, Some("")).expect("the ban");
        refused(Refusal::InForce, users.ban(&pmod, bob, 60, Some("")));
        assert_eq!(NOW + 60_000, users.ban(&m, bob, 1, Some("")).expect("the ban").until, "a Moderator shortens it");
        users.ban(&m, bob, 120, Some("")).expect("the ban");
        assert_eq!(
            NOW + 60 * 60_000,
            users.ban(&pmod, bob, 60, Some("")).expect("the ban").until,
            "one they could give, shortened as ::ban lets it"
        );
    });
}

/// A length past ten years is for good, needing a reason and a fresh sign-in as one for good does; one whose end
/// overflows is refused; the capability is tested before the user named and the length.
#[test]
fn a_length_past_ten_years_is_for_good() {
    run(|k| {
        let m = staff(k, "Kestrel", MOD);
        let stale = test_actors::signed_in(m.user_id(), "Kestrel", MOD, NOW - STEP_UP_MS - 1);
        let player = test_actors::signed_in(k.user_of("Bob"), "Bob", USER, NOW);
        let bob = k.user_of("Bob");
        let users = k.users();
        assert_eq!(
            "a permanent ban needs a reason",
            refused(Refusal::Rules, users.ban(&m, bob, FOR_GOOD_PAST + 1, Some("")))
        );
        refused(Refusal::StepUp, users.ban(&stale, bob, i64::MAX, Some("botting")));
        assert_eq!(vec!["0"], k.query(&format!("SELECT banned_until_ms FROM users WHERE id = {bob}")));
        assert_eq!(
            NOW + FOR_GOOD_PAST * 60_000,
            users.ban(&stale, bob, FOR_GOOD_PAST, Some("")).expect("the ban").until
        );
        assert_eq!(-1, users.ban(&m, bob, i64::MAX, Some("botting")).expect("the ban").until);
        assert_eq!(-1, users.mute(&m, bob, i64::MAX, false, false, Some(""), true).expect("the mute").until);
        assert_eq!("a length too long", refused(Refusal::Rules, users::plus(NOW, FOR_GOOD_PAST * 1_000_000_000)));

        assert_eq!(
            "Bob's group (10) may not ban",
            refused(Refusal::Forbidden, users.ban(&player, bob, -2, Some(""))),
            "the capability first, before the user (one's own) and the length"
        );
        refused(Refusal::Forbidden, users.mute(&player, bob, -2, false, false, Some(""), false));
        refused(Refusal::Forbidden, users.ban_related(&player, bob, -2, Some(""), true, None));
        refused(Refusal::Forbidden, users.mute_related(&player, bob, -2, false, Some(""), false, true, None));
    });
}

/// Related bans and mutes on the website pass over the staff member's own user and staff of their rank or above, where
/// `::banall` and `::muteall` pass over only a rank above; a preview names who would change and writes nothing.
#[test]
fn related_sanctions_pass_over_the_issuer_and_equal_staff_and_a_preview_writes_nothing() {
    run(|k| {
        let smod = staff(k, "Kestrel", SUPER_MOD);
        let peer = staff(k, "Kite", SUPER_MOD);
        let m = staff(k, "Heron", MOD);
        create(k, "Rex");
        k.online(1, "Rex");
        k.ips("Bob", "10.0.0.5", "10.0.0.5");
        k.ips("Rex", "10.0.0.5", "10.9.9.9");
        k.ips("Kestrel", "10.0.0.5", "10.0.0.5");
        k.ips("Kite", "10.0.0.5", "10.0.0.5");
        k.ips("Heron", "10.0.0.5", "10.0.0.5");
        let bob = k.user_of("Bob");
        let users = k.users();
        let before = k.changes().len();
        let preview = users.ban_related(&smod, bob, 60, Some("spam"), true, None).expect("the preview");
        assert_eq!(vec![texts(&["Bob", "Heron", "Rex"]), none(), texts(&["Kestrel", "Kite"]), none()], lists(&preview));
        assert_eq!(
            [bob, smod.user_id(), peer.user_id(), m.user_id(), k.user_of("Rex")].map(|u| k.handle(u)).to_vec(),
            preview.users,
            "every user related, in the preview"
        );
        assert_eq!(
            vec!["0"],
            k.query("SELECT count(*) FROM users WHERE banned_until_ms <> 0"),
            "a preview bans no one"
        );
        assert_eq!(before, k.changes().len());
        assert_eq!(vec!["0"], k.query("SELECT count(*) FROM staff_actions WHERE action = 'ban'"));
        assert_eq!(
            preview,
            users.ban_related(&smod, bob, 60, Some("spam"), false, Some(&preview.users)).expect("the confirmation")
        );
        assert_eq!(
            vec!["0 0"],
            k.query(&format!(
                "SELECT banned_until_ms, (SELECT banned_until_ms FROM users WHERE id = {}) FROM users WHERE id = {}",
                peer.user_id(),
                smod.user_id()
            ))
        );

        let muted = users.mute_related(&m, bob, 30, false, Some(""), false, true, None).expect("the preview");
        assert_eq!(vec![texts(&["Bob", "Rex"]), none(), texts(&["Kestrel", "Kite", "Heron"]), none()], lists(&muted));
        assert_eq!("none", k.key("Bob", "mute_expires"), "a preview mutes no one");
        assert_eq!(
            muted,
            users
                .mute_related(&m, bob, 30, false, Some(""), false, false, Some(&muted.users))
                .expect("the confirmation")
        );
        assert_eq!("none", k.key("Heron", "mute_expires"), "the issuer is never muted");
    });
}

/// An address that names no host (0.0.0.0, the tools' creation IP, and a login's before the first) relates no one, on
/// the website and for `::banall` and `::muteall` alike; and an address relates the characters with that address
/// alone, 10.1.1.1 never 110.1.1.10: a deliberate deviation (design §2, D-related-addresses).
#[test]
fn a_placeholder_address_relates_no_one() {
    run(|k| {
        let smod = staff(k, "Kestrel", SUPER_MOD);
        for n in ["Rex", "Ten", "Owl", "Kim", "Six"] {
            create(k, n);
        }
        k.online(1, "Bob");
        k.ips("Bob", "10.1.1.1", "0.0.0.0");
        k.ips("Rex", "0.0.0.0", "0.0.0.0");
        k.ips("Ten", "10.0.0.0", "0.0.0.0");
        k.ips("Owl", "10.1.1.1", "0.0.0.0");
        k.ips("Kim", "110.1.1.10", "0.0.0.0");
        k.ips("Six", "2a01:4f8:1:2:0:0:0:0", "10.1.1.1");
        let users = k.users();
        let preview =
            |name: &str| users.ban_related(&smod, k.user_of(name), 60, Some(""), true, None).expect("the preview");
        assert_eq!(texts(&["Bob", "Owl", "Six"]), preview("Bob").affected);
        assert!(preview("Rex").webclient_only, "never logged in and made at 0.0.0.0: no address");
        let store = k.store();
        assert_eq!(
            texts(&["Bob", "Owl", "Six"]),
            store
                .linked_players(vec!["10.1.1.1".to_string()])
                .join()
                .expect("the linked players")
                .into_iter()
                .map(|p| p.username)
                .collect::<Vec<_>>(),
            "exactly; not Kim at 110.1.1.10"
        );
        assert!(store.linked_players(Vec::new()).join().expect("the linked players").is_empty());
        k.accounts.public_clients_only();
        assert!(
            preview("Owl").webclient_only,
            "under public_clients_only a LAN address relates no one, as on the worlds"
        );
        assert_eq!(texts(&["Six"]), preview("Six").affected, "a public one does");
    });
}
