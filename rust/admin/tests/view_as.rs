//! ViewAsTest: View as (docs/staff-pages.md): a website session of a user an admin starts, a row of its own the
//! admin's for an hour at most, audited at its start and its end; refused below the capability, for a user not below
//! the admin, for the admin themselves and from another View as session; never a step-up for the user's account
//! security; and a test login, which no login may be linked to and which View as alone opens.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use fastrsc_admin::accounts::{Error, MapPolicy, MapSession, Refusal, VIEW_AS_VIA};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::users;
use users_kit::{Kit, NOW, run};

const EVERYONE: MapPolicy = MapPolicy::of(true);
const HOUR: i64 = 3_600_000;

/// The test on a kit with the admins Kestrel and Wren, the Moderator Kite and the player Plain Joe, on a clock at
/// [`NOW`] it moves.
fn test(body: impl FnOnce(&mut Kit, &AtomicI64)) {
    let now = Arc::new(AtomicI64::new(NOW));
    let clock = now.clone();
    run("view as test", Arc::new(move || clock.load(Ordering::SeqCst)), |k| {
        let a = &k.accounts;
        a.create("Kestrel", "hunter22", "0.0.0.0").expect("made");
        a.set_group("Kestrel", "1", false).expect("set");
        a.create("Wren", "hunter22", "0.0.0.0").expect("made");
        a.set_group("Wren", "1", false).expect("set");
        a.create("Kite", "hunter22", "0.0.0.0").expect("made");
        a.set_group("Kite", "3", false).expect("set");
        a.create("Plain Joe", "hunter22", "0.0.0.0").expect("made");
        body(k, &now);
    });
}

fn user(k: &Kit, account: &str) -> i64 {
    k.users().resolve(Some(&format!("account:{account}"))).expect("resolved").unwrap_or_else(|| panic!("{account}"))
}

fn token(s: &MapSession) -> &str {
    s.token.as_deref().expect("a token at its start")
}

fn under(k: &Kit, s: &MapSession) -> StaffActor {
    k.accounts.staff_actor(Some(token(s)), Some("10.0.0.9"), &EVERYONE).expect("an actor")
}

fn actor(k: &Kit, account: &str) -> StaffActor {
    under(k, &users_kit::sign_in(&k.accounts, account, "10.0.0.9", "Mozilla/5.0 test", &EVERYONE))
}

fn refusal<T: std::fmt::Debug>(r: Result<T, Error>) -> Refusal {
    match r {
        Err(Error::Refused(r)) => r.kind(),
        other => panic!("not refused: {other:?}"),
    }
}

fn view_refusal(k: &Kit, a: &StaffActor, user: i64) -> Refusal {
    refusal(k.accounts.view_as(a, user, Some(""), &EVERYONE))
}

#[test]
fn an_admin_starts_a_session_of_the_user_for_an_hour_its_start_audited_with_who_as_whom_and_where() {
    test(|k, _| {
        let admin = actor(k, "Kestrel");
        let joe = user(k, "Plain Joe");
        let s = k.accounts.view_as(&admin, joe, Some("Mozilla/5.0 tab"), &EVERYONE).expect("started");
        assert_eq!(VIEW_AS_VIA, s.via);
        assert_eq!(joe, s.user_id);
        assert_eq!(NOW + HOUR, s.expires_ms);
        let t = token(&s);
        assert!(t.len() == 43 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'), "{t}");
        let resolved = k.accounts.map_resolve(Some(t), &EVERYONE).expect("resolved").expect("live");
        assert_eq!(joe, resolved.user_id);
        assert_eq!(vec!["Plain Joe"], resolved.characters, "the user's characters, as their own sign-in has them");
        assert_eq!(
            vec![format!("null {} 10.0.0.9 {}", admin.user_id(), NOW + HOUR)],
            k.query(&format!(
                "SELECT login_id, viewed_by, peer, operator_until_ms FROM website_sessions WHERE id = '{}'",
                s.id
            ))
        );
        let handle = k.users().user(joe).expect("the user").handle;
        assert_eq!(
            vec![format!("Kestrel {} {joe} start {handle} {} 10.0.0.9 {}", admin.user_id(), s.id, NOW + HOUR)],
            k.query(
                "SELECT issuer, issuer_user_id, user_id, detail->>'event', detail->>'as', detail->>'session', detail->>'peer', detail->>'until_ms' FROM staff_actions WHERE action = 'view_as'"
            )
        );
        assert!(
            k.query("SELECT detail::text FROM staff_actions").iter().all(|r| !r.contains(t)),
            "the token is not kept"
        );
        assert!(
            k.accounts.sessions_of(joe, &EVERYONE).expect("read").is_empty(),
            "the session is staff's, not among the user's"
        );
        assert!(
            !k.accounts.end_session_of(joe, &s.id, Some("revoked by its user")).expect("read"),
            "nor the user's to end"
        );
        assert!(k.accounts.map_resolve(Some(t), &EVERYONE).expect("resolved").is_some());
    });
}

#[test]
fn it_lapses_after_its_hour_whatever_its_use_and_its_end_is_the_admins() {
    test(|k, now| {
        let admin = actor(k, "Kestrel");
        let joe = user(k, "Plain Joe");
        let s = k.accounts.view_as(&admin, joe, Some(""), &EVERYONE).expect("started");
        now.fetch_add(HOUR - 1, Ordering::SeqCst);
        assert!(
            k.accounts.map_resolve(Some(token(&s)), &EVERYONE).expect("resolved").is_some(),
            "used to its last moment"
        );
        now.fetch_add(1, Ordering::SeqCst);
        assert_eq!(None, k.accounts.map_resolve(Some(token(&s)), &EVERYONE).expect("resolved"));
        assert_eq!(
            vec![format!("Kestrel {} {joe} {} expired", admin.user_id(), s.id)],
            k.query(
                "SELECT issuer, issuer_user_id, user_id, detail->>'session', detail->>'reason' FROM staff_actions WHERE action = 'view_as' AND detail->>'event' = 'end'"
            )
        );
        assert_eq!(vec!["0"], k.query("SELECT count(*) FROM website_sessions WHERE viewed_by IS NOT NULL"));
    });
}

#[test]
fn its_logout_ends_it_alone_audited() {
    test(|k, _| {
        let admin = actor(k, "Kestrel");
        let own = users_kit::sign_in(&k.accounts, "Plain Joe", "10.0.0.5", "", &EVERYONE);
        let s = k.accounts.view_as(&admin, user(k, "Plain Joe"), Some(""), &EVERYONE).expect("started");
        assert!(k.accounts.map_logout_by_token(Some(token(&s)), Some("logout")).expect("ended"));
        assert_eq!(None, k.accounts.map_resolve(Some(token(&s)), &EVERYONE).expect("resolved"));
        assert!(
            k.accounts.map_resolve(Some(token(&own)), &EVERYONE).expect("resolved").is_some(),
            "the user's own session holds"
        );
        assert_eq!(
            vec!["Kestrel logout"],
            k.query(
                "SELECT issuer, detail->>'reason' FROM staff_actions WHERE action = 'view_as' AND detail->>'event' = 'end'"
            )
        );
        assert_eq!(
            vec!["0"],
            k.query(&format!(
                "SELECT count(*) FROM staff_actions WHERE action = 'map_session' AND detail->>'session' = '{}'",
                s.id
            ))
        );
    });
}

#[test]
fn refused_below_admin_for_a_user_not_below_the_admin_for_themselves_and_under_view_as() {
    test(|k, _| {
        let admin = actor(k, "Kestrel");
        assert_eq!(Refusal::Forbidden, view_refusal(k, &actor(k, "Kite"), user(k, "Plain Joe")), "a Moderator may not");
        assert_eq!(Refusal::Forbidden, view_refusal(k, &admin, user(k, "Wren")), "an admin is not below an admin");
        assert_eq!(Refusal::Forbidden, view_refusal(k, &admin, user(k, "Kestrel")), "nor oneself");
        k.accounts.create("Boss", "hunter22", "0.0.0.0").expect("made");
        k.accounts.set_group("Boss", "0", true).expect("set");
        assert_eq!(Refusal::Forbidden, view_refusal(k, &admin, user(k, "Boss")));
        let as_mod = k.accounts.view_as(&admin, user(k, "Kite"), Some(""), &EVERYONE).expect("started");
        let under_view_as = under(k, &as_mod);
        assert_eq!(3, under_view_as.group(), "the Moderator's staff pages, as theirs");
        assert_eq!(VIEW_AS_VIA, under_view_as.provider());
        let as_admin = k.accounts.view_as(&actor(k, "Boss"), user(k, "Wren"), Some(""), &EVERYONE).expect("started");
        let admin2 = under(k, &as_admin);
        assert_eq!(Refusal::Forbidden, view_refusal(k, &admin2, user(k, "Plain Joe")), "never from a View as session");
        assert_eq!(
            vec!["2"],
            k.query("SELECT count(*) FROM staff_actions WHERE action = 'view_as'"),
            "a refusal starts nothing"
        );
    });
}

#[test]
fn the_admin_no_longer_holding_the_capability_ends_it() {
    test(|k, _| {
        let s = k.accounts.view_as(&actor(k, "Kestrel"), user(k, "Plain Joe"), Some(""), &EVERYONE).expect("started");
        k.accounts.set_group("Kestrel", "3", false).expect("set");
        assert_eq!(None, k.accounts.map_resolve(Some(token(&s)), &EVERYONE).expect("resolved"));
        assert_eq!(
            vec!["revoked: View as no longer allowed"],
            k.query(
                "SELECT detail->>'reason' FROM staff_actions WHERE action = 'view_as' AND detail->>'event' = 'end'"
            )
        );
    });
}

#[test]
fn under_view_as_no_change_wanting_a_fresh_sign_in_is_made() {
    test(|k, _| {
        let admin = actor(k, "Kestrel");
        let s = k.accounts.view_as(&admin, user(k, "Kite"), Some(""), &EVERYONE).expect("started");
        let under = under(k, &s);
        assert_eq!(Refusal::StepUp, refusal(users::stepped_up(&under, NOW)));
    });
}

#[test]
fn a_test_login_has_no_sign_in_method_takes_none_makes_accounts_and_is_deleted_while_it_owns_none() {
    test(|k, _| {
        let users = k.users();
        users.set_policy(None, Some(true), None, None).expect("set");
        let admin = test_actors::stepped_up(&actor(k, "Kestrel"));
        let handle = users.create_test(&admin, Some(" Tester ")).expect("made");
        let t = users.resolve(Some(&format!("handle:{handle}"))).expect("resolved").expect("the user");
        let u = users.user(t).expect("the user");
        assert!(u.test);
        assert_eq!("Tester", u.label);
        assert!(u.logins.is_empty());
        assert_eq!(10, u.rank, "a player's group");
        assert_eq!(
            vec!["user_made Tester true"],
            k.query(&format!(
                "SELECT action, detail->>'label', detail->>'test' FROM staff_actions WHERE user_id = {t}"
            ))
        );
        assert_eq!(
            Refusal::Forbidden,
            refusal(users.link(Some(&admin), t, Some("discord"), Some("4242"), false)),
            "no sign-in method is ever linked"
        );
        assert_eq!(
            Refusal::Forbidden,
            refusal(users.delete_test(&admin, user(k, "Plain Joe"))),
            "an ordinary user is not deleted here"
        );
        let s = k.accounts.view_as(&admin, t, Some(""), &EVERYONE).expect("started");
        assert_eq!("Tester", s.username);
        users.create_account(t, Some("Test Char"), Some("10.0.0.9")).expect("made");
        assert_eq!(
            vec!["Test Char"],
            k.accounts.map_resolve(Some(token(&s)), &EVERYONE).expect("resolved").expect("live").characters
        );
        assert_eq!(Refusal::Rules, refusal(users.delete_test(&admin, t)), "not while it owns an account");
        let other = users.create_test(&admin, Some("Spare")).expect("made");
        let spare = users.resolve(Some(&format!("handle:{other}"))).expect("resolved").expect("the user");
        users.delete_test(&admin, spare).expect("deleted");
        assert_eq!(None, users.resolve(Some(&format!("handle:{other}"))).expect("resolved"));
        assert_eq!(
            vec![format!("user_deleted {other}")],
            k.query("SELECT action, detail->>'handle' FROM staff_actions WHERE action = 'user_deleted'")
        );
        assert_eq!(
            Refusal::Forbidden,
            refusal(users.create_test(&actor(k, "Kite"), Some("Nope"))),
            "below the users capability"
        );
    });
}
