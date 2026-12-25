//! `StaffAuthTest`, translated, with `FakeSessions`: the map's sessions over a stand-in for the admin API's store:
//! sign-ins, a session outliving the service, expiry, revocation, the logout, and tokens it never handed out.

mod support;

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

use fastrsc_server::staff::staff_rules;
use fastrsc_web::map::map_settings::COOKIE;
use fastrsc_web::map::staff_auth::{CHECKED_MS, Session, StaffAuth};
use fastrsc_web::map::staff_logins::{Live, StaffLogins, UNTIL_ITS_END, Unreachable};
use support::fake_sessions::{DAY_MS, FakeSessions, IDLE};

/// Logins that run `meanwhile` between asking `api` and answering.
struct Racing {
    api: Arc<FakeSessions>,
    meanwhile: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl StaffLogins for Racing {
    fn resolve(&self, token: &str) -> Result<Option<Live>, Unreachable> {
        let live = self.api.resolve(token)?;
        let m = self.meanwhile.lock().unwrap().clone();
        if let Some(m) = m {
            m();
        }
        Ok(live)
    }

    fn logout(&self, token: &str) -> Result<(), Unreachable> {
        self.api.logout(token)
    }
}

/// Logins whose every ask waits at `release` before asking `api`.
struct Waiting {
    api: Arc<FakeSessions>,
    release: Arc<Barrier>,
    released: AtomicBool,
    calls: AtomicUsize,
}

impl StaffLogins for Waiting {
    fn resolve(&self, token: &str) -> Result<Option<Live>, Unreachable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !self.released.swap(true, Ordering::SeqCst) {
            self.release.wait();
        }
        self.api.resolve(token)
    }

    fn logout(&self, _: &str) -> Result<(), Unreachable> {
        Ok(())
    }
}

struct Case {
    now: Arc<AtomicI64>,
    api: Arc<FakeSessions>,
    ended: Arc<Mutex<Vec<String>>>,
    rescoped: Arc<Mutex<Vec<String>>>,
    auth: StaffAuth,
}

impl Case {
    fn new() -> Case {
        let now = Arc::new(AtomicI64::new(1_000_000));
        let clock = now.clone();
        let api = Arc::new(FakeSessions::new(move || clock.load(Ordering::SeqCst)).staff("Kestrel", 3, "Moderator"));
        let ended: Arc<Mutex<Vec<String>>> = Arc::default();
        let rescoped: Arc<Mutex<Vec<String>>> = Arc::default();
        let auth = auth_over(api.clone(), &now, &ended);
        let r = rescoped.clone();
        auth.on_rescope(move |t| r.lock().unwrap().push(t.to_string()));
        Case { now, api, ended, rescoped, auth }
    }

    fn now(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    fn login(&self, a: &StaffAuth) -> Arc<Session> {
        a.adopt(self.api.start("Kestrel", "Mozilla/5.0")).expect("adopted")
    }

    fn ended(&self) -> Vec<String> {
        self.ended.lock().unwrap().clone()
    }
}

fn auth_over(logins: Arc<dyn StaffLogins>, now: &Arc<AtomicI64>, ended: &Arc<Mutex<Vec<String>>>) -> StaffAuth {
    let (clock, ended) = (now.clone(), ended.clone());
    StaffAuth::new(
        logins,
        Arc::new(move || clock.load(Ordering::SeqCst)),
        move |t| ended.lock().unwrap().push(t.to_string()),
        COOKIE,
        &[],
        Arc::new(|_, _| {}),
    )
}

fn quiet(logins: Arc<dyn StaffLogins>, now: &Arc<AtomicI64>) -> StaffAuth {
    auth_over(logins, now, &Arc::default())
}

#[test]
fn a_sign_in_starts_a_session_of_a_new_token_and_the_logout_ends_it() {
    let c = Case::new();
    let s = c.login(&c.auth);
    assert!(s.token().len() == 43 && s.token().bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
    assert_ne!(s.login().session, s.token(), "the cookie names nothing the audit log does");
    assert_eq!(vec!["Mozilla/5.0"], c.api.held.lock().unwrap().user_agents);
    assert_ne!(s.token(), c.login(&c.auth).token(), "every sign-in a new token");
    assert!(Arc::ptr_eq(&s, &c.auth.session(Some(s.token())).unwrap()));
    c.auth.logout(Some(s.token()));
    assert!(c.auth.session(Some(s.token())).is_none());
    assert_eq!(vec!["s1 logout"], c.api.ends());
    assert_eq!(vec![s.token().to_string()], c.ended());
    c.auth.logout(Some(s.token()));
    assert_eq!(1, c.api.ends().len(), "a session ends once");
    assert_eq!(1, c.api.live_count(), "the other login's session stays");
}

#[test]
fn a_session_outlives_the_service_that_started_it() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.auth.stop();
    assert!(c.api.ends().is_empty(), "a stop ends no session");
    let next = quiet(c.api.clone(), &c.now);
    let again = next.session(Some(s.token())).expect("the next service takes the cookie");
    assert_eq!("Kestrel", again.login().username);
    assert!(again.login().staff);
    assert_eq!(s.login().session, again.login().session);
}

#[test]
fn each_asking_renews_the_session_until_it_is_unused_too_long() {
    let c = Case::new();
    let t0 = c.now();
    let s = c.login(&c.auth);
    assert_eq!(t0 + IDLE, s.expires_ms());
    c.advance(CHECKED_MS - 1);
    assert_eq!(t0 + IDLE, c.auth.session(Some(s.token())).unwrap().expires_ms(), "the last answer, for a while");
    c.advance(20 * DAY_MS);
    assert_eq!(c.now() + IDLE, c.auth.session(Some(s.token())).unwrap().expires_ms(), "asked again, and renewed");
    c.auth.mapped(&s, i64::MAX);
    c.advance(IDLE);
    c.auth.revalidate();
    assert!(c.auth.session(Some(s.token())).is_none(), "unused past its end");
    assert_eq!(vec![s.token().to_string()], c.ended(), "its map links are ended");
}

#[test]
fn a_session_the_api_revoked_ends_at_the_next_token_and_at_the_next_check_of_a_live_one() {
    let c = Case::new();
    let watching = c.login(&c.auth);
    c.auth.mapped(&watching, i64::MAX);
    c.api.revoke("Kestrel");
    assert!(Arc::ptr_eq(&watching, &c.auth.session(Some(watching.token())).unwrap()), "believed for a while");
    assert!(c.auth.checked(Some(watching.token())).is_none(), "a new map token asks the API");
    assert_eq!(vec![watching.token().to_string()], c.ended());

    let open = c.login(&c.auth);
    c.auth.mapped(&open, i64::MAX);
    c.api.revoke("Kestrel");
    c.auth.revalidate();
    assert_eq!(
        vec![watching.token().to_string(), open.token().to_string()],
        c.ended(),
        "a demoted moderator's map links end"
    );
    assert!(c.auth.session(Some(open.token())).is_none());
}

#[test]
fn a_session_answered_for_in_another_scope_stays_and_has_its_links_rescoped() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.auth.mapped(&s, i64::MAX);
    c.api.demote("Kestrel");
    c.auth.revalidate();
    assert_eq!(vec![s.token().to_string()], *c.rescoped.lock().unwrap(), "its map links open again in the new scope");
    assert!(c.ended().is_empty(), "the session did not end");
    let after = c.auth.session(Some(s.token())).unwrap();
    assert!(Arc::ptr_eq(&s, &after), "the session stays");
    assert!(!after.login().staff, "a player's now");
    c.auth.revalidate();
    assert_eq!(1, c.rescoped.lock().unwrap().len(), "the same scope again rescopes nothing");
}

#[test]
fn a_staff_member_moved_to_another_staff_group_has_its_links_rescoped() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.auth.mapped(&s, i64::MAX);
    c.api.regroup("Kestrel", staff_rules::PLAYER_MOD, "Player Moderator");
    c.auth.revalidate();
    assert_eq!(
        vec![s.token().to_string()],
        *c.rescoped.lock().unwrap(),
        "an Admin's view no more: its private lines and inventories"
    );
    let after = c.auth.session(Some(s.token())).unwrap();
    assert!(Arc::ptr_eq(&s, &after), "the session stays");
    assert!(after.login().staff, "still staff's");
    assert!(!after.login().reads.pms);
    assert!(!after.login().reads.details);
    c.auth.revalidate();
    assert_eq!(1, c.rescoped.lock().unwrap().len(), "the same scope again rescopes nothing");
}

#[test]
fn a_token_it_never_handed_out_is_no_session_and_is_asked_of_the_api_once() {
    let c = Case::new();
    assert!(c.auth.session(Some("garbage")).is_none());
    assert!(c.auth.session(Some("")).is_none());
    assert!(c.auth.checked(Some("not;a;token")).is_none());
    assert_eq!(0, c.api.held.lock().unwrap().resolves, "a token that cannot be one is asked of no one");
    assert!(c.auth.refused(Some("garbage")));
    let made_up = "A".repeat(43);
    assert!(c.auth.session(Some(&made_up)).is_none());
    assert!(c.auth.session(Some(&made_up)).is_none());
    assert!(c.auth.checked(Some(&made_up)).is_none());
    assert_eq!(1, c.api.held.lock().unwrap().resolves, "remembered as no session's");
    assert!(c.auth.refused(Some(&made_up)));
    assert!(!c.auth.refused(None));
}

#[test]
fn while_the_api_is_away_a_session_is_kept_for_a_while_and_no_cookie_is_refused() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.auth.mapped(&s, i64::MAX);
    c.api.down.store(true, Ordering::SeqCst);
    c.advance(CHECKED_MS);
    assert!(Arc::ptr_eq(&s, &c.auth.session(Some(s.token())).unwrap()), "the last answer stands");
    assert!(Arc::ptr_eq(&s, &c.auth.checked(Some(s.token())).unwrap()));
    c.advance(c.api.held_while_unreachable().as_millis() as i64 - CHECKED_MS);
    c.auth.revalidate();
    assert!(c.auth.session(Some(s.token())).is_none(), "for a while only");
    assert_eq!(vec![s.token().to_string()], c.ended(), "its map links are ended");
    let other = "B".repeat(43);
    assert!(c.auth.session(Some(&other)).is_none());
    assert!(!c.auth.refused(Some(&other)), "the cookie is kept for when the API is back");
}

#[test]
fn an_idle_session_answered_for_just_before_the_api_went_away_is_kept_while_it_is_held() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.api.down.store(true, Ordering::SeqCst);
    c.advance(CHECKED_MS);
    assert!(
        Arc::ptr_eq(&s, &c.auth.session(Some(s.token())).unwrap()),
        "answered for as the API went away, no map token live: held"
    );
    c.auth.sweep();
    assert!(Arc::ptr_eq(&s, &c.auth.session(Some(s.token())).unwrap()), "and kept by the sweep while it is");
    c.advance(c.api.held_while_unreachable().as_millis() as i64);
    c.auth.sweep();
    assert!(c.auth.session(Some(s.token())).is_none(), "forgotten once it is held no more");
}

#[test]
fn logins_that_hold_a_session_to_its_end_keep_it_while_they_cannot_be_asked() {
    let c = Case::new();
    *c.api.hold.lock().unwrap() = UNTIL_ITS_END;
    let held = auth_over(c.api.clone(), &c.now, &c.ended);
    let s = c.login(&held);
    held.mapped(&s, c.now() + 15_001);
    c.api.down.store(true, Ordering::SeqCst);
    c.advance(15_000);
    held.revalidate();
    c.advance(20 * DAY_MS);
    held.sweep();
    held.revalidate();
    assert!(Arc::ptr_eq(&s, &held.session(Some(s.token())).unwrap()), "days into the outage");
    assert!(Arc::ptr_eq(&s, &held.checked(Some(s.token())).unwrap()), "and at a new map token");
    assert!(c.ended().is_empty());
    held.sweep();
    assert!(Arc::ptr_eq(&s, &held.session(Some(s.token())).unwrap()), "with no map token live too");
    c.now.store(s.expires_ms(), Ordering::SeqCst);
    assert!(held.session(Some(s.token())).is_none(), "until its end");
    assert_eq!(vec![s.token().to_string()], c.ended());
}

#[test]
fn a_session_not_answered_for_lately_when_the_logins_went_away_is_not_held_whatever_their_hold() {
    let c = Case::new();
    *c.api.hold.lock().unwrap() = UNTIL_ITS_END;
    let held = auth_over(c.api.clone(), &c.now, &c.ended);
    let s = c.login(&held);
    c.advance(10 * 60_000);
    c.api.revoke("Kestrel");
    c.api.down.store(true, Ordering::SeqCst);
    assert!(held.session(Some(s.token())).is_none(), "it may have been revoked while no one asked: not served");
    assert!(held.check(Some(s.token())).unknown(), "nor logged out: it cannot be told");
    assert!(!held.refused(Some(s.token())), "its cookie kept");
}

#[test]
fn a_logout_the_api_could_not_take_is_offered_again() {
    let c = Case::new();
    let s = c.login(&c.auth);
    c.api.ends_down.store(true, Ordering::SeqCst);
    c.auth.logout(Some(s.token()));
    assert!(c.auth.session(Some(s.token())).is_none(), "ended here at once, though the API holds it still");
    assert!(c.api.ends().is_empty());
    c.auth.sweep();
    assert!(c.api.ends().is_empty());
    c.api.ends_down.store(false, Ordering::SeqCst);
    c.auth.sweep();
    assert_eq!(vec!["s1 logout"], c.api.ends());
    c.auth.sweep();
    assert_eq!(1, c.api.ends().len(), "once");
}

#[test]
fn a_logout_needs_no_answer_for_the_token_first() {
    let c = Case::new();
    let s = c.login(&c.auth);
    let next = quiet(c.api.clone(), &c.now);
    c.api.ends_down.store(true, Ordering::SeqCst);
    next.logout(Some(s.token()));
    assert!(next.refused(Some(s.token())), "no session here while the API has not taken it");
    assert!(next.checked(Some(s.token())).is_none());
    c.api.ends_down.store(false, Ordering::SeqCst);
    next.sweep();
    assert_eq!(vec!["s1 logout"], c.api.ends());
    assert_eq!(0, c.api.live_count());
}

/// A logout while the API's answer for the token is on its way: the answer does not bring the session back.
#[test]
fn a_session_ended_while_its_answer_was_on_its_way_stays_ended() {
    let c = Case::new();
    let s = c.login(&c.auth);
    let logins = Arc::new(Racing { api: c.api.clone(), meanwhile: Mutex::new(None) });
    let racing = Arc::new(auth_over(logins.clone(), &c.now, &c.ended));
    let (r, token) = (Arc::downgrade(&racing), s.token().to_string());
    *logins.meanwhile.lock().unwrap() = Some(Arc::new(move || {
        if let Some(r) = r.upgrade() {
            r.logout(Some(&token));
        }
    }));
    assert!(racing.checked(Some(s.token())).is_none());
    assert!(racing.sessions().is_empty());
    *logins.meanwhile.lock().unwrap() = None;
    assert!(racing.checked(Some(s.token())).is_none());
    assert_eq!(vec!["s1 logout"], c.api.ends());
}

/// Many askers of one token at once: one call to the API.
#[test]
fn askers_of_one_token_share_one_call() {
    let c = Case::new();
    let s = c.login(&c.auth);
    let release = Arc::new(Barrier::new(2));
    let logins = Arc::new(Waiting {
        api: c.api.clone(),
        release: release.clone(),
        released: AtomicBool::new(false),
        calls: AtomicUsize::new(0),
    });
    let shared = Arc::new(quiet(logins.clone(), &c.now));
    let askers: Vec<_> = (0..8)
        .map(|_| {
            let (shared, token) = (shared.clone(), s.token().to_string());
            std::thread::spawn(move || shared.checked(Some(&token)))
        })
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    release.wait();
    for a in askers {
        assert!(a.join().unwrap().is_some());
    }
    let calls = logins.calls.load(Ordering::SeqCst);
    assert!(calls < 8, "asked {calls} times");
}

#[test]
fn no_sign_in_is_kept_once_the_service_stops() {
    let c = Case::new();
    c.auth.stop();
    assert!(c.auth.adopt(c.api.start("Kestrel", "")).is_none());
    assert!(c.auth.sessions().is_empty());
}
