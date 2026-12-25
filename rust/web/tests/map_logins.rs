//! `MapLoginsTest`, translated: the map's sessions over HTTP, end to end through the service, over a stand-in for the
//! admin API's session store, each started as a provider's sign-in starts one: the cookie's flags, the session
//! outliving a restart of the map, the logout, revocation, a token offered anywhere but the cookie, and an outage of
//! the API.

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use fastrsc_java::properties::Properties;
use fastrsc_map::json::Node;
use fastrsc_web::map::map_service::Extensions;
use fastrsc_web::map::map_settings::{COOKIE, MapSettings};
use fastrsc_web::map::staff_logins::UNTIL_ITS_END;
use regex::Regex;
use support::fake_sessions::FakeSessions;
use support::{Answer, Service, TempDir};

struct Case {
    dir: TempDir,
    api: Arc<FakeSessions>,
    service: Option<Service>,
}

impl Case {
    fn new() -> Case {
        Case {
            dir: TempDir::new("map-logins"),
            api: Arc::new(FakeSessions::default().staff("Kestrel", 3, "Moderator").player("Wren", &["Wren"])),
            service: None,
        }
    }

    fn start(&mut self) {
        self.start_with(&[]);
    }

    fn start_with(&mut self, extra: &[(&str, &str)]) {
        let dir = self.dir.path();
        if !dir.join("bake").exists() {
            support::bake(&dir.join("bake"), "radium", false, &[]);
        }
        let mut p: Properties = support::properties(&[
            ("listen", "127.0.0.1:0"),
            ("link_origin", "ws://127.0.0.1:9"),
            ("bake_dir", "bake"),
            ("worlds", "1"),
        ]);
        for (k, v) in extra {
            p.put(k.to_string(), v.to_string());
        }
        let settings = MapSettings::of(&p, dir).expect("the map's settings");
        self.service =
            Some(support::start(settings, self.api.clone(), support::no_links(), Extensions::none()).expect("started"));
    }

    fn stop(&mut self) {
        self.service = None;
    }

    fn send(&self, method: &str, path: &str, json: Option<&str>, headers: &[(&str, &str)]) -> Answer {
        support::send(self.service.as_ref().expect("a service").port(), method, path, json, headers)
    }

    fn status_of(&self, headers: &[(&str, &str)]) -> Node {
        Node::parse(&self.send("GET", "/api/auth/status", None, headers).text()).expect("JSON")
    }

    /// The token of a new session of `name`'s, as a sign-in hands it out.
    fn sign_in(&self, name: &str) -> String {
        self.api.start(name, "").token
    }
}

fn set_cookie(r: &Answer) -> String {
    r.header("Set-Cookie").unwrap_or_else(|| "(none)".into())
}

fn token(r: &Answer) -> String {
    let re = Regex::new(&format!("{COOKIE}=([A-Za-z0-9_-]{{43}});")).expect("a pattern");
    let set = set_cookie(r);
    re.captures(&set).unwrap_or_else(|| panic!("{set}"))[1].to_string()
}

fn cookie(token: &str) -> String {
    format!("{COOKIE}={token}")
}

fn flag(n: &Node, name: &str) -> bool {
    n.path(name).as_boolean_or(false)
}

#[test]
fn while_the_api_cannot_be_asked_a_session_not_held_is_no_answer_until_it_can_be() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    c.stop();
    c.api.set_down(true);
    c.start();

    let status = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&token))]);
    assert_eq!(503, status.status, "no answer is not a logged-out one: {}", status.text());
    assert_eq!("(none)", set_cookie(&status), "the cookie is left as it is");

    c.api.set_down(false);
    assert!(flag(&c.status_of(&[("Cookie", &cookie(&token))]), "staff"), "the API back, the session is served again");
    assert!(!flag(&c.status_of(&[]), "authed"), "a viewer without a cookie is served as ever");
}

#[test]
fn logins_that_hold_a_session_to_its_end_serve_it_through_an_outage_of_any_length() {
    let mut c = Case::new();
    *c.api.hold.lock().unwrap() = UNTIL_ITS_END;
    c.start();
    let token = c.sign_in("Kestrel");
    assert!(flag(&c.status_of(&[("Cookie", &cookie(&token))]), "staff"));
    c.api.down.store(true, Ordering::SeqCst);
    c.service.as_ref().unwrap().0.auth().sweep();
    let held = c.status_of(&[("Cookie", &cookie(&token))]);
    assert!(flag(&held, "staff"), "resolved before the outage, still staff: {}", held.to_json());
    assert!(!flag(&held, "unchecked"));
    assert_eq!(
        503,
        c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&"C".repeat(43)))]).status,
        "a cookie never seen: no answer"
    );
}

#[test]
fn a_renamed_cookies_session_is_read_under_its_former_name_and_moved_to_its_new() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    c.stop();
    let former = format!("{COOKIE}, older_session");
    c.start_with(&[("session_cookie", "site_session"), ("session_cookie_former", &former)]);

    let mixed = c
        .send(
            "GET",
            "/api/auth/status",
            None,
            &[("Cookie", &format!("{}; older_session=someone-elses", cookie(&token)))],
        )
        .all("Set-Cookie");
    assert!(mixed.iter().any(|s| s.starts_with(&format!("{COOKIE}=;"))), "ours dropped: {mixed:?}");
    assert!(!mixed.iter().any(|s| s.starts_with("older_session=")), "another's kept: {mixed:?}");
    let beside = c
        .send("GET", "/api/auth/status", None, &[("Cookie", &format!("site_session={token}; {COOKIE}=someone-elses"))])
        .all("Set-Cookie");
    assert_eq!(1, beside.len(), "a former name holding another token beside the cookie is kept: {beside:?}");

    let status = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&token))]);
    assert!(
        flag(&Node::parse(&status.text()).expect("JSON"), "staff"),
        "the former cookie's session: {}",
        status.text()
    );
    let set = status.all("Set-Cookie");
    assert!(set[0].starts_with(&format!("site_session={token};")), "moved to the new name: {set:?}");
    assert!(
        set.iter().any(|s| s.starts_with(&format!("{COOKIE}=; Path=/; Max-Age=0;"))),
        "the former dropped: {set:?}"
    );
    assert!(flag(&c.status_of(&[("Cookie", &format!("site_session={token}"))]), "staff"), "and of the new");
    let plain = c.send("GET", "/api/auth/status", None, &[("Cookie", &format!("site_session={token}"))]);
    assert_eq!(1, plain.all("Set-Cookie").len(), "no former cookie, none dropped");
}

#[test]
fn the_cookie_is_http_only_lax_for_thirty_days_and_secure_over_https() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    let r#in = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&token))]);
    assert_eq!(200, r#in.status, "{}", r#in.text());
    let set = set_cookie(&r#in);
    let flags = Regex::new(&format!(
        "^{COOKIE}=[A-Za-z0-9_-]{{43}}; Path=/; Max-Age=259(19|20)\\d\\d; Expires=[^;]+; HttpOnly; SameSite=Lax$"
    ))
    .expect("a pattern");
    assert!(flags.is_match(&set), "{set}");
    assert_eq!(token, self::token(&r#in), "set again, with the session's renewed end");
    assert!(!r#in.text().contains(&token), "the page never sees the token");
    assert_eq!("Kestrel", Node::parse(&r#in.text()).expect("JSON").path("username").as_string_or(""));

    let https = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&token)), ("X-Forwarded-Proto", "https")]);
    assert!(set_cookie(&https).ends_with("; Secure; HttpOnly; SameSite=Lax"), "{}", set_cookie(&https));
}

#[test]
fn a_session_outlives_a_restart_of_the_map() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    c.stop();
    assert!(c.api.ends().is_empty(), "the stop ended no session");

    c.start();
    let s = c.status_of(&[("Cookie", &cookie(&token))]);
    assert!(flag(&s, "authed"), "{}", s.to_json());
    assert_eq!("Kestrel", s.path("username").as_string_or(""));
    assert!(flag(&s, "staff"));
}

#[test]
fn a_logout_ends_the_session_and_drops_the_cookie() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Wren");
    let out = c.send("POST", "/api/auth/logout", Some("{}"), &[("Cookie", &cookie(&token))]);
    assert_eq!(200, out.status);
    assert!(set_cookie(&out).starts_with(&format!("{COOKIE}=; Path=/; Max-Age=0;")), "{}", set_cookie(&out));
    assert_eq!(vec!["s1 logout"], c.api.ends());
    assert!(!flag(&c.status_of(&[("Cookie", &cookie(&token))]), "authed"));
}

#[test]
fn a_session_the_api_revoked_is_logged_out_at_once() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    assert!(flag(&c.status_of(&[("Cookie", &cookie(&token))]), "authed"));
    c.api.revoke("Kestrel");
    let after = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie(&token))]);
    assert!(!flag(&Node::parse(&after.text()).expect("JSON"), "authed"), "a status asks the API");
    assert!(set_cookie(&after).contains("Max-Age=0"), "and drops the cookie: {}", set_cookie(&after));
}

#[test]
fn a_token_anywhere_but_the_cookie_is_no_session() {
    let mut c = Case::new();
    c.start();
    let token = c.sign_in("Kestrel");
    for query in [format!("?{COOKIE}={token}"), format!("?token={token}"), format!("?session={token}")] {
        let body = c.send("GET", &format!("/api/auth/status{query}"), None, &[]).text();
        assert!(!flag(&Node::parse(&body).expect("JSON"), "authed"), "{query}");
    }
    assert!(!flag(&c.status_of(&[("Authorization", &format!("Bearer {token}"))]), "authed"));
    assert!(!flag(&c.status_of(&[("X-Session", &token)]), "authed"));

    let garbage = c.send("GET", "/api/auth/status", None, &[("Cookie", &cookie("garbage"))]);
    assert!(!flag(&Node::parse(&garbage.text()).expect("JSON"), "authed"));
    assert!(set_cookie(&garbage).contains("Max-Age=0"), "a cookie no session has is dropped: {}", set_cookie(&garbage));
    assert!(!flag(&c.status_of(&[("Cookie", &cookie(&"A".repeat(43)))]), "authed"), "a token the API never handed out");
}
