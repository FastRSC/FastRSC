//! `MapTokens`, the part of `MapTokenTest` that needs no endpoint: a session's token names it by its key and lapses
//! with it, a token of no session names none and controls nothing, and the deployment's key is read again only past
//! `KEY_HELD_MS`, its failure the mint's.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use fastrsc_backbone::deployment::MapTokenKey;
use fastrsc_map::map_token::{self, Audience, MapToken};
use fastrsc_server::social::map_session;
use fastrsc_web::backend::{CallError, Unavailable};
use fastrsc_web::map::map_settings;
use fastrsc_web::map::map_tokens::{self, MapTokens};
use fastrsc_web::map::staff_auth::{Session, StaffAuth};
use fastrsc_web::map::staff_logins::{Live, Login, Reads, StaffLogins, Started, Unreachable};

const SECRET: [u8; 32] = [7; 32];

fn tokens(reads: Arc<AtomicUsize>, clock: Arc<AtomicI64>, failing: bool) -> MapTokens {
    MapTokens::new(
        Box::new(move || {
            reads.fetch_add(1, Ordering::SeqCst);
            if failing {
                return Err(CallError::Unavailable(Unavailable::new("the database is out of reach", None)));
            }
            Ok(MapTokenKey { id: 4, secret: SECRET.to_vec(), created_ms: 0 })
        }),
        Box::new(move || clock.load(Ordering::SeqCst)),
    )
}

struct NoLogins;

impl StaffLogins for NoLogins {
    fn resolve(&self, _: &str) -> Result<Option<Live>, Unreachable> {
        Ok(None)
    }

    fn logout(&self, _: &str) -> Result<(), Unreachable> {
        Ok(())
    }
}

/// Session `session`, ending at `expires_ms`, as a sign-in at `checked_ms` starts it.
fn session(session: &str, expires_ms: i64, checked_ms: i64) -> Arc<Session> {
    let auth = StaffAuth::new(Arc::new(NoLogins), Arc::new(move || checked_ms), |_| {}, map_settings::COOKIE, &[], {
        Arc::new(|_, _| {})
    });
    let login = Login::signed_in(session.into(), "kestrel".into(), 1, "Admin".into(), true, Vec::new(), Reads::ALL);
    auth.adopt(Started { token: "t".repeat(43), live: Live { login, expires_ms } }).expect("adopted")
}

fn read(token: &str, now_s: i64) -> MapToken {
    MapToken::verify(token, "radium", now_s, &|id| (id == 4).then(|| SECRET.to_vec())).expect("a token of the key")
}

#[test]
fn a_sessions_token_names_it_and_lapses_with_it() {
    let reads = Arc::new(AtomicUsize::new(0));
    let clock = Arc::new(AtomicI64::new(1_000_000_000));
    let t = tokens(reads.clone(), clock.clone(), false);
    let session = session("s1", 1_000_030_000, 999_999_000);
    let chars = vec!["Kestrel".to_string()];
    let m = t
        .mint("radium", Audience::Owner, Some("Kestrel"), &chars, Some(Reads::ALL), 1, &[], &chars, Some(&session))
        .expect("minted");
    assert_eq!(1_000_030, m.expires, "the session's end, sooner than the token's lifetime");
    let r = read(&m.token, 1_000_000);
    assert_eq!(Some(map_session::key("s1")), r.session);
    assert_eq!(999_999_000, r.checked_ms);
    assert_eq!(chars, r.control);

    let site = read(&t.site("radium").expect("minted"), 1_000_000);
    assert_eq!(Audience::Site, site.audience);
    assert_eq!(None, site.session);
    assert!(site.control.is_empty());
    assert_eq!(1_000_000 + map_token::LIFETIME_S, site.expires);

    let lapsed = self::session("s1", 1, 0);
    let m = t.mint("radium", Audience::Owner, None, &[], None, 1, &[], &[], Some(&lapsed)).expect("minted");
    assert_eq!(1_000_000, m.expires, "never before now");
    assert_eq!(1, reads.load(Ordering::SeqCst), "the key read once");

    clock.fetch_add(map_tokens::KEY_HELD_MS, Ordering::SeqCst);
    t.site("radium").expect("minted");
    assert_eq!(1, reads.load(Ordering::SeqCst), "held for its hour");
    clock.fetch_add(1, Ordering::SeqCst);
    t.site("radium").expect("minted");
    assert_eq!(2, reads.load(Ordering::SeqCst), "read again past it");
}

#[test]
fn a_key_that_cannot_be_read_fails_the_mint() {
    let t = tokens(Arc::new(AtomicUsize::new(0)), Arc::new(AtomicI64::new(0)), true);
    assert!(matches!(t.site("radium"), Err(CallError::Unavailable(_))));
}
