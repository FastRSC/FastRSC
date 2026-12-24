//! MapSessionsTest: the world map's sessions in `website_sessions`: the token a sign-in hands out, of which only its
//! hash is kept; the sliding expiry and its cap; the logout; a ban and a game password change, which leave the
//! session; and its end at a change of group.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use fastrsc_admin::accounts::{MAP_RENEW_MS, MapPolicy, MapSession, Refusal};
use fastrsc_admin::staff_rule_rows;
use fastrsc_server::staff::staff_rules::Capability;
use sha2::{Digest, Sha256};
use users_kit::{Kit, NOW, refused, run};

const STAFF: MapPolicy = MapPolicy::of(false);
const EVERYONE: MapPolicy = MapPolicy::of(true);
const DAY: i64 = 86_400_000;

/// The test on a kit whose accounts Kestrel (a Moderator) and Plain Joe were made, on a clock at [`NOW`] it moves.
fn test(body: impl FnOnce(&mut Kit, &AtomicI64)) {
    let now = Arc::new(AtomicI64::new(NOW));
    let clock = now.clone();
    run("map sessions test", Arc::new(move || clock.load(Ordering::SeqCst)), |k| {
        let a = &k.accounts;
        a.create("Kestrel", "hunter22", "0.0.0.0").expect("made");
        a.set_group("Kestrel", "Moderator", false).expect("set");
        a.create("Plain Joe", "hunter22", "0.0.0.0").expect("made");
        body(k, &now);
    });
}

fn ends(k: &Kit) -> Vec<String> {
    k.query(
        "SELECT detail->>'session', detail->>'reason' FROM staff_actions WHERE action = 'map_session' AND detail->>'event' = 'end' ORDER BY id",
    )
}

fn sha256(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn login(k: &Kit, name: &str, policy: &MapPolicy) -> MapSession {
    users_kit::sign_in(&k.accounts, name, "10.0.0.7", "Mozilla/5.0 test", policy)
}

fn token(s: &MapSession) -> &str {
    s.token.as_deref().expect("a token at its login")
}

fn resolve(k: &Kit, token: &str, policy: &MapPolicy) -> Option<MapSession> {
    k.accounts.map_resolve(Some(token), policy).expect("resolved")
}

#[derive(Debug, PartialEq, Eq)]
enum StateOf {
    Valid,
    Invalid,
    Gone,
}

fn state(k: &Kit, s: &MapSession, policy: &MapPolicy) -> StateOf {
    match k.accounts.map_session(&s.id, policy) {
        Ok(st) if st.valid => StateOf::Valid,
        Ok(_) => StateOf::Invalid,
        r => {
            refused(Refusal::NotFound, r);
            StateOf::Gone
        }
    }
}

#[test]
fn staff_is_a_group_the_deployments_staff_rules_give_a_capability_a_player_moderator_among_them() {
    test(|k, _| {
        k.accounts.create("Kite", "hunter22", "0.0.0.0").expect("made");
        k.accounts.set_group("Kite", "8", false).expect("set");
        let pmod = login(k, "Kite", &STAFF);
        assert!(pmod.staff, "a Player Moderator holds staff capabilities: staff");
        assert!(resolve(k, token(&pmod), &STAFF).expect("live").staff);
        assert!(login(k, "Kestrel", &STAFF).staff);
        assert!(!login(k, "Plain Joe", &EVERYONE).staff, "a player is not");
        for c in Capability::VALUES {
            staff_rule_rows::set(k.deployment.db(), *c, 3).expect("set");
        }
        assert_eq!(None, resolve(k, token(&pmod), &STAFF), "no capability left to the group: its session ends");
        assert_eq!(
            vec!["revoked: group changed"],
            k.query(
                "SELECT detail->>'reason' FROM staff_actions WHERE action = 'map_session' AND detail->>'event' = 'end'"
            )
        );
    });
}

#[test]
fn a_login_hands_out_a_new_random_token_of_which_only_its_hash_is_kept() {
    test(|k, _| {
        let in_ = login(k, "Kestrel", &STAFF);
        let t = token(&in_);
        assert!(t.len() == 43 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'), "{t}");
        assert!(in_.id.len() == 32 && in_.id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        assert_ne!(in_.id, t, "the id logs name is not the credential");
        assert_eq!(NOW + 30 * DAY, in_.expires_ms);
        assert_eq!(
            vec![format!("{} true 10.0.0.7 Mozilla/5.0 test {NOW} {}", in_.id, in_.expires_ms)],
            k.query("SELECT id, staff, peer, user_agent, created_ms, expires_ms FROM website_sessions")
        );
        assert_eq!(vec![sha256(t)], k.query("SELECT encode(token_sha256, 'hex') FROM website_sessions"));
        assert!(
            k.query("SELECT t::text FROM website_sessions t").iter().all(|r| !r.contains(t)),
            "the token is not kept"
        );
        assert!(k.query("SELECT detail::text FROM staff_actions").iter().all(|r| !r.contains(t)));

        let again = login(k, "Kestrel", &STAFF);
        assert_ne!(t, token(&again), "every login a new token");
        assert_ne!(in_.id, again.id);

        let found = resolve(k, t, &STAFF).expect("found");
        assert_eq!(in_.id, found.id);
        assert_eq!("Kestrel", found.username);
        assert!(found.staff);
        assert_eq!(vec!["Kestrel"], found.characters);
        assert_eq!(None, found.token, "a token is handed out at its login alone");

        assert_eq!(None, k.accounts.map_resolve(None, &STAFF).expect("resolved"));
        assert_eq!(None, resolve(k, "", &STAFF));
        assert_eq!(None, resolve(k, "not a token", &STAFF));
        assert_eq!(None, resolve(k, &"A".repeat(43), &STAFF), "a token no login handed out");
        assert_eq!(None, resolve(k, &format!("{t}x"), &STAFF));
        assert_eq!(None, resolve(k, &sha256(t), &STAFF), "nor its hash");
        assert_eq!(2, k.query("SELECT id FROM website_sessions").len());

        users_kit::sign_in(&k.accounts, "Kestrel", "p", &"u".repeat(300), &STAFF);
        assert_eq!(
            vec!["256"],
            k.query("SELECT max(length(user_agent)) FROM website_sessions"),
            "a long User-Agent is cut, not refused"
        );
    });
}

#[test]
fn a_session_lasts_thirty_days_after_its_last_use_and_ninety_at_most() {
    test(|k, now| {
        let t0 = now.load(Ordering::SeqCst);
        let in_ = login(k, "Kestrel", &STAFF);
        let expires = |k: &Kit| resolve(k, token(&in_), &STAFF).expect("live").expires_ms;
        now.store(t0 + 29 * DAY, Ordering::SeqCst);
        assert_eq!(t0 + 59 * DAY, expires(k), "each use moves the end on");
        now.fetch_add(MAP_RENEW_MS - 1, Ordering::SeqCst);
        assert_eq!(t0 + 59 * DAY, expires(k), "at most once a minute");
        now.store(t0 + 58 * DAY, Ordering::SeqCst);
        assert_eq!(t0 + 88 * DAY, expires(k));
        now.store(t0 + 87 * DAY, Ordering::SeqCst);
        assert_eq!(t0 + 90 * DAY, expires(k), "never past ninety days from the login");
        now.store(t0 + 90 * DAY - 1, Ordering::SeqCst);
        assert!(resolve(k, token(&in_), &STAFF).is_some());
        now.store(t0 + 90 * DAY, Ordering::SeqCst);
        assert_eq!(None, resolve(k, token(&in_), &STAFF));
        assert_eq!(Vec::<String>::new(), k.query("SELECT id FROM website_sessions"));
        assert_eq!(vec![format!("{} expired", in_.id)], ends(k));

        let idle = login(k, "Kestrel", &STAFF);
        assert_eq!(StateOf::Valid, state(k, &idle, &STAFF));
        now.fetch_add(30 * DAY, Ordering::SeqCst);
        assert_eq!(StateOf::Invalid, state(k, &idle, &STAFF), "read without being ended");
        assert_eq!(None, resolve(k, token(&idle), &STAFF), "thirty days unused");
        assert_eq!(StateOf::Gone, state(k, &idle, &STAFF));

        let stale = login(k, "Kestrel", &STAFF);
        now.fetch_add(31 * DAY, Ordering::SeqCst);
        let fresh = login(k, "Kestrel", &STAFF);
        assert_eq!(
            vec![fresh.id.clone()],
            k.query("SELECT id FROM website_sessions"),
            "a login clears the expired rows"
        );
        assert_eq!(
            vec![format!("{} expired", in_.id), format!("{} expired", idle.id), format!("{} expired", stale.id)],
            ends(k),
            "each end recorded"
        );
    });
}

#[test]
fn a_logout_deletes_the_row() {
    test(|k, _| {
        let in_ = login(k, "Kestrel", &STAFF);
        let other = login(k, "Kestrel", &STAFF);
        k.accounts.map_logout(&in_.id, Some("logout")).expect("logged out");
        assert_eq!(None, resolve(k, token(&in_), &STAFF));
        assert_eq!(
            vec![other.id.clone()],
            k.query("SELECT id FROM website_sessions"),
            "the account's other session stays"
        );
        refused(Refusal::NotFound, k.accounts.map_logout(&in_.id, Some("logout")));
        assert!(
            k.accounts.map_logout_by_token(Some(token(&other)), Some("logout")).expect("ended"),
            "by its token too"
        );
        assert!(!k.accounts.map_logout_by_token(Some(token(&other)), Some("logout")).expect("read"));
        assert!(!k.accounts.map_logout_by_token(Some("garbage"), Some("logout")).expect("read"));
        assert_eq!(Vec::<String>::new(), k.query("SELECT id FROM website_sessions"));
        assert_eq!(vec![format!("{} logout", in_.id), format!("{} logout", other.id)], ends(k));
        assert_eq!(
            2,
            k.query("SELECT 1 FROM staff_actions WHERE action = 'map_session' AND detail->>'event' = 'login'").len()
        );
    });
}

#[test]
fn a_ban_leaves_the_session_and_takes_its_staff_view_until_it_is_lifted() {
    test(|k, _| {
        let in_ = login(k, "Kestrel", &STAFF);
        k.accounts.ban("Kestrel", 5, Some("test")).expect("banned");
        let banned = resolve(k, token(&in_), &STAFF).expect("a ban refuses the game's login, never the website's");
        assert!(!banned.staff, "but takes every staff capability");
        assert_eq!(vec!["Kestrel"], banned.characters, "its own characters stay its");
        assert_eq!(
            10,
            k.accounts.staff_actor(Some(token(&in_)), Some("10.0.0.7"), &STAFF).expect("an actor").group(),
            "its reads a player's"
        );
        let fresh = login(k, "Kestrel", &STAFF);
        assert!(!fresh.staff, "a banned account logs in, as a player");
        k.accounts.unban("Kestrel").expect("lifted");
        assert!(resolve(k, token(&in_), &STAFF).expect("live").staff, "lifted: staff again");
        assert!(resolve(k, token(&fresh), &STAFF).expect("live").staff, "both sessions");
        assert_eq!(Vec::<String>::new(), ends(k), "no session ended");
    });
}

#[test]
fn a_game_password_change_leaves_every_session() {
    test(|k, _| {
        let a = login(k, "Kestrel", &STAFF);
        let b = login(k, "Kestrel", &STAFF);
        k.accounts.set_password("Kestrel", "newpass1").expect("set");
        assert!(resolve(k, token(&a), &STAFF).is_some(), "the game's password signs no one in to the website");
        assert!(resolve(k, token(&b), &STAFF).is_some());
        assert_eq!(Vec::<String>::new(), ends(k));
    });
}

#[test]
fn a_change_of_group_ends_the_session_so_the_next_login_is_of_the_new_group() {
    test(|k, _| {
        let mod_ = login(k, "Kestrel", &EVERYONE);
        let joe = login(k, "Plain Joe", &EVERYONE);
        assert!(mod_.staff);
        assert!(!joe.staff);
        k.accounts.set_group("Kestrel", "10", false).expect("set");
        k.accounts.set_group("Plain Joe", "Moderator", false).expect("set");
        assert_eq!(None, resolve(k, token(&mod_), &EVERYONE), "a demoted moderator loses the staff view");
        assert_eq!(None, resolve(k, token(&joe), &EVERYONE), "a promoted player logs in again for it");
        assert!(!login(k, "Kestrel", &EVERYONE).staff);

        let player = login(k, "Kestrel", &EVERYONE);
        assert_eq!(StateOf::Invalid, state(k, &player, &STAFF));
        assert_eq!(None, resolve(k, token(&player), &STAFF), "a player's session, once the switch is off");
        assert_eq!(
            vec![
                format!("{} revoked: group changed", mod_.id),
                format!("{} revoked: group changed", joe.id),
                format!("{} revoked: staff only", player.id)
            ],
            ends(k)
        );
    });
}
