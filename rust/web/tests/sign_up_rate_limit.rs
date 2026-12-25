//! `SignUpTest.the_sign_up_routes_are_rate_limited_by_address`, translated: the sign-up routes' rate limit
//! ([`RateLimit`]) on the test's clock, as `WebMain` registers it (`HIGHEST + 5`, over [`rate_limit::PATTERNS`]),
//! with `site.rate_limit_writes = 2`. Java's runs the whole website, whose clock is the test's only in Java's JVM;
//! here the limit runs before stand-ins of the routes it counts (a provider sign-in's start and its callback, and
//! `POST /api/accounts`), which answer as the website's do once let through.

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use fastrsc_web::http::{Entity, Failure, Reply, Request, Response, Server, Site};
use fastrsc_web::map::map_service::HIGHEST;
use fastrsc_web::map::map_settings::MapSettings;
use fastrsc_web::rate_limit::{self, RateLimit};
use support::TempDir;

#[test]
fn the_sign_up_routes_are_rate_limited_by_address() {
    // The limit's windows are the clock's whole minutes: held at a minute's start, every write below is in one.
    let now = Arc::new(AtomicI64::new(fastrsc_web::http::date::now_ms() / 60_000 * 60_000));
    let dir = TempDir::new("sign-up-rate-limit");
    let p = support::properties(&[("bake_dir", "bake"), ("worlds", "1"), ("link_origin", "ws://127.0.0.1:9")]);
    let settings = MapSettings::of(&p, dir.path()).expect("the map's settings");

    let mut site = Site::new();
    let clock = now.clone();
    site.filter(
        HIGHEST + 5,
        &rate_limit::PATTERNS,
        RateLimit::new(settings.client_address.clone(), move || clock.load(Ordering::SeqCst), rate_limit::READS, 2),
    );
    let status = |s: u16| {
        move |_: &mut Request, _: &mut Response| -> Result<Reply, Failure> { Ok(Reply::Entity(Entity::new(s))) }
    };
    site.route(&["GET"], &["/api/auth/oauth/discord/start"], status(302)).expect("the sign-in's start");
    site.route(&["GET"], &["/api/auth/oauth/discord/callback"], status(302)).expect("the sign-in's callback");
    site.route(&["POST"], &["/api/accounts"], status(201)).expect("the account's creation");
    let server = Server::bind("127.0.0.1:0", site).expect("bound");
    let port = server.local_addr().expect("an address").port();
    let stopper = server.stopper().expect("a stopper");
    std::thread::spawn(move || server.run());

    assert_eq!(302, support::get(port, "/api/auth/oauth/discord/start?return=/account", &[]).status);
    assert_eq!(302, support::get(port, "/api/auth/oauth/discord/callback?code=c&state=s", &[]).status);
    let create =
        |name: &str| support::send(port, "POST", "/api/accounts", Some(&format!("{{\"name\":\"{name}\"}}")), &[]);
    assert_eq!(201, create("Busy One").status, "the sign-in's start was the first write, this the second");
    let r = create("Busy Two");
    assert_eq!(429, r.status, "{}", r.text());
    assert_eq!(Some("60".into()), r.header("Retry-After"), "until the minute turns");
    now.fetch_add(60_000, Ordering::SeqCst);
    assert_eq!(201, create("Busy Two").status, "the next minute's first write");
    stopper.stop();
}
