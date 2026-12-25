//! live-map's auth tests, translated: `PasswordAuthTest`, `AuthFilterTest`, `AuthFilterServletTest`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use fastrsc_http::{Body, Reply, Request, Response, Server, Site};
use fastrsc_live_map::auth::auth_filter::{self, requires_auth};
use fastrsc_live_map::auth::{AuthPolicy, PasswordAuth};

mod password_auth_test {
    use super::*;

    fn service(password: Option<&str>) -> PasswordAuth {
        PasswordAuth::new("map_auth", "map-auth-v1", password)
    }

    #[test]
    fn token_survives_restart() {
        let before = service(Some("hunter2"));
        let after = service(Some("hunter2"));
        assert_eq!(before.session_token(), after.session_token());
        assert!(after.authed_by_token(before.session_token()));
    }

    #[test]
    fn token_is_not_the_password() {
        let s = service(Some("hunter2"));
        assert_ne!(Some("hunter2"), s.session_token());
        assert!(!s.authed_by_token(Some("hunter2")), "the raw password must not work as a cookie value");
    }

    #[test]
    fn password_change_invalidates_old_tokens() {
        let old = service(Some("hunter2")).session_token().unwrap().to_string();
        assert!(!service(Some("hunter3")).authed_by_token(Some(&old)));
    }

    #[test]
    fn checks_password() {
        let s = service(Some("hunter2"));
        assert!(s.check_password(Some("hunter2")));
        assert!(!s.check_password(Some("wrong")));
        assert!(!s.check_password(None));
    }

    #[test]
    fn rejects_garbage_tokens() {
        let s = service(Some("hunter2"));
        assert!(!s.authed_by_token(None));
        assert!(!s.authed_by_token(Some("")));
        assert!(!s.authed_by_token(Some("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")));
    }

    #[test]
    fn disabled_auth_accepts_everything() {
        for pw in [None, Some(""), Some("  ")] {
            let s = service(pw);
            assert!(!s.auth_enabled());
            assert!(s.session_token().is_none());
            assert!(s.authed_by_token(None));
            assert!(s.authed_by_token(Some("anything")));
            assert!(!s.check_password(Some("anything")), "nothing to log into when auth is disabled");
        }
    }
}

mod auth_filter_test {
    use super::*;

    fn requires(path: &str, method: &str) -> bool {
        requires_auth(path, method, ["/api/admin", "/api/secrets"])
    }

    #[test]
    fn a_privileged_read_covers_its_sub_paths() {
        assert!(requires("/api/admin", "GET"));
        assert!(requires("/api/admin/users", "GET"));
        assert!(requires("/api/admin/users/7", "GET"));
        assert!(requires("/api/secrets.json", "GET"));
    }

    #[test]
    fn a_prefix_claims_only_its_own_path_segment() {
        assert!(!requires("/api/adminfoo", "GET"));
        assert!(!requires("/api/admins/list", "GET"));
        assert!(!requires("/api/bots/admin", "GET"));
    }

    #[test]
    fn ordinary_reads_stay_open_and_every_write_is_control() {
        assert!(!requires("/api/bots", "GET"));
        assert!(requires("/api/bots/walk", "POST"));
        assert!(requires("/api/bots/x", "DELETE"));
        assert!(requires("/api/bots/x", "PUT"));
        assert!(requires("/api/bots/x", "PATCH"));
    }

    #[test]
    fn login_stays_reachable_while_anonymous() {
        assert!(!requires("/api/auth/login", "POST"));
        assert!(!requires("/api/auth/status", "GET"));
    }

    #[test]
    fn only_get_head_and_options_are_reads() {
        assert!(!requires("/api/bots", "GET"));
        assert!(!requires("/api/bots", "HEAD"));
        assert!(!requires("/api/bots", "OPTIONS"));
        for m in ["post", "get", "PROPFIND", "TRACE", "FOO"] {
            assert!(requires("/api/bots", m), "{m}");
        }
    }
}

/// `AuthFilterServletTest`: the filter in front of real routes, over the wire. Its servlet-path-prefix case
/// (`spring.mvc.servlet.path`) is not translated: the HTTP layer serves `DispatcherServlet` at `/` alone.
mod auth_filter_servlet_test {
    use super::*;

    const PASSWORD: &str = "hunter2";
    const COOKIE: &str = "map_auth";
    const RAN: &str = "HANDLER-RAN:";

    struct App {
        addr: SocketAddr,
        token: String,
    }

    fn app() -> &'static App {
        static APP: OnceLock<App> = OnceLock::new();
        APP.get_or_init(|| {
            let auth = Arc::new(PasswordAuth::new(COOKIE, "map-auth-v1", Some(PASSWORD)));
            let mut site = Site::new();
            auth_filter::register(&mut site, Arc::clone(&auth), Some(AuthPolicy::new(&["/api/kv", "/api/playback"])));
            let ran = |what: &'static str| {
                move |req: &mut Request, _: &mut Response| {
                    let var = req.var("sessionId").or(req.var("user")).map(|v| format!(" {v}")).unwrap_or_default();
                    Ok(Reply::Body(Body::Text(format!("{RAN}{what}{var}"))))
                }
            };
            site.route(&["GET"], &["/api/kv/namespaces"], ran("kv")).unwrap();
            site.route(&["GET"], &["/api/playback/{sessionId}/trail"], ran("trail")).unwrap();
            site.route(&["POST"], &["/api/bots/{user}/walk"], ran("walk")).unwrap();
            site.route(&["GET"], &["/api/bots/{user}"], ran("bot")).unwrap();
            site.route(&["GET"], &["/api/items/defs"], ran("defs")).unwrap();
            site.route(&["POST"], &["/api/auth/login"], ran("login")).unwrap();
            site.route(&[], &["/api/any"], ran("any")).unwrap();
            let server = Server::bind("127.0.0.1:0", site).unwrap();
            let addr = server.local_addr().unwrap();
            std::thread::spawn(move || server.run());
            App { addr, token: auth.session_token().unwrap().to_string() }
        })
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Kind {
        Canonical,
        Params,
        EncodedLetter,
        DoubleSlash,
        DotSegment,
        Case,
        EncodedSlash,
        TrailingSlash,
    }

    fn variants(path: &str) -> Vec<(Kind, String)> {
        let seg: Vec<&str> = path[1..].split('/').collect();
        let with = |i: usize, r: &str| {
            let mut c: Vec<String> = seg.iter().map(|s| s.to_string()).collect();
            c[i] = r.to_string();
            format!("/{}", c.join("/"))
        };
        let before = |i: usize, insert: &str| {
            format!("/{}{}{}{}", seg[..i].join("/"), if i > 0 { "/" } else { "" }, insert, seg[i..].join("/"))
        };
        let mut out = vec![(Kind::Canonical, path.to_string())];
        for (i, s) in seg.iter().enumerate() {
            out.push((Kind::Params, with(i, &format!("{s};x"))));
            out.push((Kind::EncodedLetter, with(i, &format!("%{:02X}{}", s.as_bytes()[0], &s[1..]))));
            let upper = s.to_uppercase();
            if upper != *s {
                out.push((Kind::Case, with(i, &upper)));
            }
        }
        out.push((Kind::Case, path.to_uppercase()));
        for i in 0..seg.len() {
            out.push((Kind::DoubleSlash, before(i, "/")));
            for dot in ["./", "x/../", "%2e/", "x/%2E%2E/", "x/..;y/"] {
                out.push((Kind::DotSegment, before(i, dot)));
            }
            if i > 0 {
                out.push((Kind::EncodedSlash, format!("/{}%2F{}", seg[..i].join("/"), seg[i..].join("/"))));
            }
        }
        out.push((Kind::DotSegment, format!("{path}/.")));
        out.push((Kind::DotSegment, format!("{path}/x/..")));
        out.push((Kind::TrailingSlash, format!("{path}/")));
        out
    }

    #[derive(Debug)]
    struct Answer {
        target: String,
        status: u16,
        ran: bool,
    }

    fn send(method: &str, target: &str, authed: bool) -> Answer {
        let app = app();
        let mut s = TcpStream::connect(app.addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let cookie = if authed { format!("Cookie: {COOKIE}={}\r\n", app.token) } else { String::new() };
        let request = format!(
            "{method} {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 0\r\n{cookie}\r\n"
        );
        s.write_all(&request.bytes().collect::<Vec<u8>>()).unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let text: String = raw.iter().map(|&b| b as char).collect();
        Answer { target: target.to_string(), status: text[9..12].parse().unwrap(), ran: text.contains(RAN) }
    }

    fn anonymous(method: &str, path: &str, expect: fn(Kind, &Answer) -> Result<(), String>) {
        let failures: Vec<String> = variants(path)
            .into_iter()
            .filter_map(|(kind, target)| expect(kind, &send(method, &target, false)).err())
            .collect();
        assert!(failures.is_empty(), "{method} {path}:\n{}", failures.join("\n"));
    }

    fn check(ok: bool, kind: Kind, r: &Answer) -> Result<(), String> {
        if ok { Ok(()) } else { Err(format!("{kind:?} {r:?}")) }
    }

    fn refused(kind: Kind, r: &Answer) -> Result<(), String> {
        check(!r.ran, kind, r)?;
        match kind {
            Kind::Canonical | Kind::Params | Kind::EncodedLetter | Kind::TrailingSlash => {
                check(r.status == 401, kind, r)
            }
            Kind::DoubleSlash | Kind::DotSegment | Kind::EncodedSlash => check(r.status == 400, kind, r),
            Kind::Case => check(r.status == 401 || r.status == 404, kind, r),
        }
    }

    const VARIABLE_ONLY_CASE: &str = "/api/bots/ALICE";

    fn public(kind: Kind, r: &Answer) -> Result<(), String> {
        match kind {
            Kind::Canonical | Kind::Params | Kind::EncodedLetter => check(r.status == 200 && r.ran, kind, r),
            Kind::DoubleSlash | Kind::DotSegment | Kind::EncodedSlash => check(r.status == 400, kind, r),
            Kind::Case | Kind::TrailingSlash => check((r.target == VARIABLE_ONLY_CASE) == r.ran, kind, r),
        }
    }

    #[test]
    fn an_authed_read_is_refused_however_it_is_spelled() {
        anonymous("GET", "/api/kv/namespaces", refused);
        anonymous("GET", "/api/playback/s1/trail", refused);
    }

    #[test]
    fn a_write_is_refused_however_it_is_spelled() {
        anonymous("POST", "/api/bots/alice/walk", refused);
    }

    #[test]
    fn a_public_endpoint_stays_reachable() {
        anonymous("GET", "/api/items/defs", public);
        anonymous("GET", "/api/bots/alice", public);
        anonymous("POST", "/api/auth/login", public);
    }

    #[test]
    fn a_dot_segment_spring_binds_as_a_variable_cannot_escape_a_privileged_prefix() {
        for target in ["/api/playback/../trail", "/api/playback/%2e%2e/trail"] {
            let r = send("GET", target, false);
            assert!(!r.ran, "{r:?}");
            assert_eq!(400, r.status, "{r:?}");
        }
    }

    #[test]
    fn a_non_canonical_request_outside_api_is_not_skipped() {
        let r = send("GET", "/api/../kv", false);
        assert_eq!(400, r.status, "{r:?}");
    }

    #[test]
    fn an_authed_session_is_served_on_every_spelling_spring_routes() {
        for target in ["/api/kv/namespaces", "/api/kv;x/namespaces", "/%61pi/%6Bv/namespaces"] {
            let r = send("GET", target, true);
            assert!(r.status == 200 && r.ran, "{r:?}");
        }
        let write = send("POST", "/%61pi/bots/alice;x/walk", true);
        assert!(write.status == 200 && write.ran, "{write:?}");
    }

    #[test]
    fn only_get_head_and_options_are_reads() {
        for method in ["POST", "PUT", "post", "Get", "PROPFIND", "FOO"] {
            let r = send(method, "/api/any", false);
            assert!(!r.ran, "{method} {r:?}");
            assert_eq!(401, r.status, "{method} {r:?}");
        }
        let get = send("GET", "/api/any", false);
        assert!(get.status == 200 && get.ran, "{get:?}");
        for method in ["HEAD", "OPTIONS"] {
            assert_eq!(200, send(method, "/api/any", false).status, "{method}");
        }
        let authed = send("PROPFIND", "/api/any", true);
        assert!(authed.status == 200 && authed.ran, "{authed:?}");
    }
}
