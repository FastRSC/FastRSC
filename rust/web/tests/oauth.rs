//! `OAuth`'s logic, as the sign-in tests (`SignUpTest`, `SignInReturnTest`) reach it through the endpoints: a state
//! taken once, by its own provider and browser, within its time; the caps on sign-ins waiting; a first sign-in held
//! for its invite code and given up at the last wrong one; and the code traded for the user object at a provider in
//! the test's own process, shaped as `FakeProvider`: the client's Basic credentials, the redirect URI and the PKCE
//! verifier checked.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use fastrsc_java::uri::Uri;
use fastrsc_web::oauth::{self, Identity, OAuth};
use fastrsc_web::site_settings::{Provider, SiteSettings};

const CLIENT: &str = "client-1";
const SECRET: &str = "not-a-real-secret";

fn provider(base: &str) -> Provider {
    Provider {
        id: "discord".to_string(),
        name: "Discord".to_string(),
        client_id: CLIENT.to_string(),
        client_secret: SECRET.to_string(),
        authorize_url: Uri::parse(&format!("{base}/authorize")).unwrap(),
        token_url: Uri::parse(&format!("{base}/token")).unwrap(),
        user_url: Uri::parse(&format!("{base}/users/@me")).unwrap(),
        scope: "identify".to_string(),
        pkce: true,
        subject_field: "id".to_string(),
        username_field: "username".to_string(),
        display_field: "global_name".to_string(),
        avatar_field: "avatar".to_string(),
    }
}

fn site(p: &Provider) -> Arc<SiteSettings> {
    Arc::new(SiteSettings {
        public_url: Some(Uri::parse("http://site.test").unwrap()),
        providers: vec![p.clone()],
        ..SiteSettings::none()
    })
}

fn oauth(p: &Provider) -> (OAuth, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(1_000_000));
    let c = clock.clone();
    (OAuth::new(site(p), Box::new(move || c.load(Ordering::SeqCst))), clock)
}

/// The query of `uri` as pairs, still encoded.
fn query(uri: &Uri) -> Vec<(String, String)> {
    uri.raw_query()
        .unwrap_or("")
        .split('&')
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap();
            (k.to_string(), v.to_string())
        })
        .collect()
}

fn param(q: &[(String, String)], k: &str) -> String {
    q.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no {k}: {q:?}"))
}

#[test]
fn a_state_is_taken_once_by_its_own_provider_and_browser_within_its_time() {
    let p = provider("http://provider.test");
    let (o, clock) = oauth(&p);
    let binding = oauth::nonce();
    let go = o.begin(&p, &binding, "/account", "10.0.0.1");
    assert_eq!(Some("http"), go.scheme());
    assert_eq!(Some("/authorize"), go.raw_path());
    let q = query(&go);
    assert_eq!(
        vec!["response_type", "client_id", "scope", "state", "redirect_uri", "code_challenge", "code_challenge_method"],
        q.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()
    );
    assert_eq!("code", param(&q, "response_type"));
    assert_eq!("http%3A%2F%2Fsite.test%2Fapi%2Fauth%2Foauth%2Fdiscord%2Fcallback", param(&q, "redirect_uri"));
    assert_eq!("S256", param(&q, "code_challenge_method"));
    let state = param(&q, "state");
    assert!(oauth::is_nonce(&state));
    assert_eq!(1, o.pending());

    assert_eq!(None, o.take("discord", Some(&state), Some(&oauth::nonce())), "another browser's: taken, refused");
    assert_eq!(None, o.take("discord", Some(&state), Some(&binding)), "taken once, whatever came of it");

    let go = o.begin(&p, &binding, "/account", "10.0.0.1");
    let state = param(&query(&go), "state");
    assert_eq!(None, o.take("github", Some(&state), Some(&binding)), "another provider's");

    let go = o.begin(&p, &binding, "/account", "10.0.0.1");
    let state = param(&query(&go), "state");
    clock.fetch_add(oauth::TTL_MS, Ordering::SeqCst);
    assert_eq!(None, o.take("discord", Some(&state), Some(&binding)), "past its time");

    let go = o.begin(&p, &binding, "/back", "10.0.0.1");
    let q = query(&go);
    let state = param(&q, "state");
    let sign = o.take("discord", Some(&state), Some(&binding)).expect("its own");
    assert_eq!("/back", sign.return_to);
    assert_eq!(param(&q, "code_challenge"), oauth::challenge(&sign.verifier));
    assert_eq!(None, o.take("discord", Some("not a state"), Some(&binding)));
    assert_eq!(None, o.take("discord", None, Some(&binding)));
}

#[test]
fn an_address_holds_so_many_sign_ins_and_a_new_one_gives_up_its_oldest() {
    let p = provider("http://provider.test");
    let (o, _) = oauth(&p);
    let binding = oauth::nonce();
    let states: Vec<String> = (0..=oauth::MAX_PENDING_PER_ADDRESS)
        .map(|_| param(&query(&o.begin(&p, &binding, "/", "10.0.0.1")), "state"))
        .collect();
    o.begin(&p, &binding, "/", "10.0.0.2");
    assert_eq!(oauth::MAX_PENDING_PER_ADDRESS + 1, o.pending());
    assert_eq!(None, o.take("discord", Some(&states[0]), Some(&binding)), "the oldest given up");
    assert!(o.take("discord", Some(&states[1]), Some(&binding)).is_some());
}

fn someone() -> Identity {
    Identity {
        subject: "80351110224678912".to_string(),
        username: "nelly".to_string(),
        display_name: "Nelly".to_string(),
        avatar: String::new(),
    }
}

#[test]
fn a_held_sign_in_is_taken_by_its_browser_once_and_given_up_at_the_last_wrong_code() {
    let p = provider("http://provider.test");
    let (o, clock) = oauth(&p);
    let binding = oauth::nonce();
    o.hold("discord", someone(), &binding, "/account", "10.0.0.1");
    assert_eq!(None, o.take_held(Some(&oauth::nonce())), "another browser's");
    assert!(!o.wrong_code(Some(&oauth::nonce())), "none held for it");
    for _ in 1..oauth::MAX_WRONG {
        assert!(o.wrong_code(Some(&binding)));
    }
    assert!(o.wrong_code(Some(&binding)), "the last wrong code, told as one");
    assert!(!o.wrong_code(Some(&binding)), "and given up");
    assert_eq!(None, o.take_held(Some(&binding)));

    o.hold("discord", someone(), &binding, "/account", "10.0.0.1");
    let h = o.take_held(Some(&binding)).expect("held");
    assert_eq!(someone(), h.identity);
    assert_eq!("/account", h.return_to);
    assert_eq!(None, o.take_held(Some(&binding)), "taken once");

    o.hold("discord", someone(), &binding, "/account", "10.0.0.1");
    clock.fetch_add(oauth::TTL_MS, Ordering::SeqCst);
    assert!(!o.wrong_code(Some(&binding)), "past its time");
    assert_eq!(None, o.take_held(Some(&binding)));
    assert_eq!(None, o.take_held(None));
}

/// A provider answering `/token` and `/users/@me` once each, as `FakeProvider` does: `token_type` its token's type.
fn fake_provider(token_type: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().take(2) {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = Vec::new();
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                head.push(line.trim_end().to_string());
            }
            let length =
                head.iter().find_map(|h| h.strip_prefix("Content-Length: ")).map_or(0, |n| n.parse::<usize>().unwrap());
            let mut body = vec![0; length];
            r.read_exact(&mut body).unwrap();
            let body = String::from_utf8(body).unwrap();
            let answer = if head[0].starts_with("POST /token ") {
                let basic = STANDARD.encode(format!("{CLIENT}:{SECRET}"));
                if head.contains(&format!("Authorization: Basic {basic}")) {
                    (200, format!(r#"{{"access_token":"t-1","token_type":"{token_type}"}}"#))
                } else {
                    (401, "{}".to_string())
                }
            } else if head[0].starts_with("GET /users/@me ") && head.contains(&"Authorization: Bearer t-1".to_string())
            {
                (
                    200,
                    r#"{"id":"80351110224678912","username":"nelly","global_name":"Nelly","avatar":null}"#.to_string(),
                )
            } else {
                (404, "{}".to_string())
            };
            kept.lock().unwrap().push(format!("{} {}", head[0], body));
            let reply = format!(
                "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                answer.0,
                answer.1.len(),
                answer.1
            );
            s.write_all(reply.as_bytes()).unwrap();
        }
    });
    (base, seen)
}

#[test]
fn the_code_is_traded_for_the_providers_user_object() {
    let (base, seen) = fake_provider("Bearer");
    let p = provider(&base);
    let (o, _) = oauth(&p);
    let binding = oauth::nonce();
    let state = param(&query(&o.begin(&p, &binding, "/", "10.0.0.1")), "state");
    let sign = o.take("discord", Some(&state), Some(&binding)).unwrap();
    let id = o.identify(&p, &sign, "code-1").expect("identified");
    assert_eq!(someone(), id);
    let seen = seen.lock().unwrap();
    assert_eq!(
        format!(
            "POST /token HTTP/1.1 grant_type=authorization_code&code=code-1&redirect_uri=http%3A%2F%2Fsite.test%2Fapi%2Fauth%2Foauth%2Fdiscord%2Fcallback&code_verifier={}",
            sign.verifier
        ),
        seen[0]
    );
}

#[test]
fn a_token_answer_with_no_bearer_token_fails_the_sign_in() {
    let (base, _) = fake_provider("mac");
    let p = provider(&base);
    let (o, _) = oauth(&p);
    let binding = oauth::nonce();
    let state = param(&query(&o.begin(&p, &binding, "/", "10.0.0.1")), "state");
    let sign = o.take("discord", Some(&state), Some(&binding)).unwrap();
    assert_eq!("the token answer holds no bearer token", o.identify(&p, &sign, "c").unwrap_err().0);
}

#[test]
fn a_refused_client_fails_the_sign_in_with_the_status() {
    let (base, _) = fake_provider("Bearer");
    let mut p = provider(&base);
    p.client_secret = "wrong".to_string();
    let (o, _) = oauth(&p);
    let binding = oauth::nonce();
    let state = param(&query(&o.begin(&p, &binding, "/", "10.0.0.1")), "state");
    let sign = o.take("discord", Some(&state), Some(&binding)).unwrap();
    assert_eq!("the provider's token endpoint answered 401", o.identify(&p, &sign, "c").unwrap_err().0);
}
