//! `LoginHistoryApiTest`: the admin API's login history over HTTP (/v1/logins, /v1/login-refusals): read for a staff
//! member's live map session alone through the staff reads, each read recorded as theirs, addresses for the groups the
//! staff rules give them to, by character, account, address and prefix, who was online at a time, a page at a time
//! newest first.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::MapPolicy;
use fastrsc_admin::admin_api::{AdminApi, Settings};
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::login_history_reads::ADMIN_FIELDS;
use users_kit::{Kit, run, sign_in, wall};

const SECRET: &str = "0123456789abcdef0123456789abcdef-test";

struct Got {
    status: u16,
    body: String,
}

struct Fx<'k> {
    k: &'k Kit,
    api: AdminApi,
    admin: String,
    m: String,
    pat: i64,
    zed: i64,
}

impl<'k> Fx<'k> {
    fn up(k: &'k Kit) -> Fx<'k> {
        let scratch = std::env::temp_dir().join(format!("login-history-api-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).expect("the scratch folder");
        let settings =
            Settings::new(SocketAddr::from(([127, 0, 0, 1], 0)), SECRET.as_bytes().to_vec(), 1 << 20, scratch);
        let api = AdminApi::start(k.accounts.clone(), &settings, Arc::new(|_: &str| {})).expect("the API starts");
        let mut f = Fx { k, api, admin: String::new(), m: String::new(), pat: 0, zed: 0 };
        for name in ["Ada", "Mo", "Pat", "Zed"] {
            let body = format!("{{\"name\":\"{name}\",\"password\":\"hunter22\"}}");
            assert_eq!(201, f.call("POST", "/v1/accounts", Some(&body), None).status);
        }
        assert_eq!(200, f.call("PUT", "/v1/accounts/Ada/group", Some("{\"group\":1}"), None).status);
        assert_eq!(200, f.call("PUT", "/v1/accounts/Mo/group", Some("{\"group\":3}"), None).status);
        f.admin = f.session("Ada");
        f.m = f.session("Mo");
        f.pat = obj(&f.call("GET", "/v1/accounts/Pat", None, None)).get("id").and_then(Value::as_long).expect("an id");
        f.zed = obj(&f.call("GET", "/v1/accounts/Zed", None, None)).get("id").and_then(Value::as_long).expect("an id");
        // Pat: 10.0.0.5 (1 to 5 s), 10.0.0.77 (from 6 s, open), 2001:db8:1:3::1 (from 7 s, open). Zed: 10.0.0.200 (2 to
        // 9 s), 2001:db8:1:2::5 (3 to 4 s).
        let (pat, zed) = (f.pat, f.zed);
        f.login(1, 1_000, Some(5_000), 1, pat, 11, "Pat", "10.0.0.5");
        f.login(2, 6_000, None, 1, pat, 11, "Pat", "10.0.0.77");
        f.login(3, 7_000, None, 2, pat, 11, "Pat", "2001:db8:1:3::1");
        f.login(4, 2_000, Some(9_000), 2, zed, 12, "Zed", "10.0.0.200");
        f.login(5, 3_000, Some(4_000), 1, zed, 12, "Zed", "2001:db8:1:2::5");
        k.exec(&format!(
            "INSERT INTO login_refusals (at_ms, world, realm, name, account_id, refusal, response, reconnect, ip, net, port, \
             websocket, client_version, android) VALUES (8000, 1, 1, 'PAT', {pat}, 'invalid_credentials', 3, false, '10.9.9.9', \
             '10.9.9.9', 1, false, 10010, false), (8500, 1, 1, 'nobody', null, 'attempts_exceeded', 7, false, '10.9.9.10', \
             '10.9.9.10', 1, false, 10010, false)"
        ));
        f
    }

    fn down(mut self) {
        self.api.close();
    }

    #[allow(clippy::too_many_arguments)]
    fn login(
        &self,
        seq: i32,
        login: i64,
        logout: Option<i64>,
        world: i32,
        account: i64,
        character: i64,
        name: &str,
        ip: &str,
    ) {
        let logout_ms = logout.map_or("null".to_string(), |l| l.to_string());
        let reason = if logout.is_none() { "null" } else { "'logout'" };
        self.k.exec(&format!(
            "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port, \
             websocket, client_family, client_version, android, client_uid, reconnect, response, login_x, logout_ms, logout_reason) \
             VALUES ({login}, 7, {seq}, {world}, 1, {account}, {character}, '{name}', '{ip}', '{ip}', 5000{seq}, false, 'custom', \
             10010, false, 99, false, 64, 120, {logout_ms}, {reason})"
        ));
    }

    /// The id of a website session of `name`'s, as a provider's sign-in starts one.
    fn session(&self, name: &str) -> String {
        sign_in(&self.k.accounts, name, "10.0.0.1", "", &MapPolicy::of(false)).id
    }

    fn call(&self, method: &str, path: &str, json: Option<&str>, acting: Option<&str>) -> Got {
        self.send(method, path, json, acting, true)
    }

    fn get(&self, path: &str, acting: &str) -> Got {
        self.call("GET", path, None, Some(acting))
    }

    /// One request on a connection of its own, its reply read to the connection's end.
    fn send(&self, method: &str, path: &str, json: Option<&str>, acting: Option<&str>, secret: bool) -> Got {
        let port = self.api.address().port();
        let body = json.unwrap_or("");
        let mut h = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n");
        if secret {
            h.push_str(&format!("Authorization: Bearer {SECRET}\r\n"));
        }
        if let Some(a) = acting {
            h.push_str(&format!("X-Map-Session: {a}\r\n"));
        }
        h.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("the API answers");
        s.set_read_timeout(Some(Duration::from_secs(20))).expect("a timeout");
        s.write_all(h.as_bytes()).expect("the request");
        let mut got = Vec::new();
        s.read_to_end(&mut got).expect("the reply");
        let _ = s.shutdown(Shutdown::Both);
        let text = String::from_utf8(got).expect("a UTF-8 reply");
        let (head, rest) = text.split_once("\r\n\r\n").expect("a reply's head");
        let status = head.split(' ').nth(1).expect("a status").parse().expect("a number");
        let chunked = head.lines().any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding: chunked"));
        let body = if chunked { dechunk(rest) } else { rest.to_string() };
        Got { status, body }
    }
}

fn dechunk(mut s: &str) -> String {
    let mut out = String::new();
    loop {
        let (size, rest) = s.split_once("\r\n").expect("a chunk's size");
        let n = usize::from_str_radix(size.trim(), 16).expect("a hexadecimal size");
        if n == 0 {
            return out;
        }
        out.push_str(&rest[..n]);
        s = &rest[n + 2..];
    }
}

fn obj(g: &Got) -> Value {
    json::read(&g.body).unwrap_or_else(|e| panic!("{e:?}: {}", g.body))
}

fn items(g: &Got) -> Vec<Value> {
    assert_eq!(200, g.status, "{}", g.body);
    obj(g).get("items").and_then(Value::as_list).expect("items").to_vec()
}

fn ids(g: &Got) -> Vec<String> {
    items(g).iter().map(|i| i.get("id").and_then(Value::as_str).expect("an id").to_string()).collect()
}

fn strs(items: &[Value], key: &str) -> Vec<String> {
    items.iter().map(|m| m.get(key).and_then(Value::as_str).unwrap_or("null").to_string()).collect()
}

/// `URLEncoder.encode`, for the few characters these tests' values hold.
fn q(v: &str) -> String {
    v.replace('/', "%2F").replace(':', "%3A")
}

fn test(name: &str, body: impl FnOnce(&Fx)) {
    run(name, wall(), |k| {
        let f = Fx::up(k);
        body(&f);
        f.down();
    });
}

#[test]
fn only_a_staff_members_live_session_reads_and_only_the_admin_rank_reads_addresses() {
    test("login history api test", |f| {
        for acting in [None, Some(""), Some("no-such-session")] {
            let g = f.call("GET", "/v1/logins?account=Pat", None, acting);
            assert_eq!(403, g.status, "{acting:?}: {}", g.body);
            assert_eq!(Some("denied"), obj(&g).get("error").and_then(Value::as_str));
        }
        assert_eq!(
            401,
            f.send("GET", "/v1/logins?account=Pat", None, Some(&f.admin), false).status,
            "the secret first"
        );

        let as_mod = items(&f.get("/v1/logins?account=pat", &f.m));
        assert_eq!(3, as_mod.len());
        for s in &as_mod {
            for field in ADMIN_FIELDS {
                assert!(!s.contains_key(field), "{field} shown below the admin rank: {}", json::write(s));
                let client = s.get("client").expect("a client");
                assert!(!client.contains_key(field), "{field} shown below the admin rank: {}", json::write(client));
            }
        }
        for path in [
            "/v1/logins?ip=10.0.0.5",
            "/v1/logins/ips?account=Pat",
            "/v1/logins/accounts?ip=10.0.0.0/24",
            "/v1/login-refusals?ip=10.9.9.9",
            "/v1/logins/online?at=3500&ip=10.0.0.5",
        ] {
            let g = f.get(&path.replace("/24", "%2F24"), &f.m);
            assert_eq!(403, g.status, "{path}: {}", g.body);
        }
        let as_admin = items(&f.get("/v1/logins?account=Pat", &f.admin)).remove(0);
        assert_eq!(Some("7-3"), as_admin.get("id").and_then(Value::as_str));
        assert_eq!(Some("2001:db8:1:3::1"), as_admin.get("ip").and_then(Value::as_str));
        assert_eq!(Some(50003), as_admin.get("port").and_then(Value::as_long));
        let client = as_admin.get("client").expect("a client");
        assert_eq!(Some(99), client.get("clientUid").and_then(Value::as_long));
        assert_eq!(Some("custom"), client.get("family").and_then(Value::as_str));
        assert!(as_admin.get("logoutAt").is_none_or(Value::is_null), "open");
        assert!(as_admin.get("atLogout").is_none_or(Value::is_null));

        assert_eq!(
            1,
            f.k.one(&format!(
                "SELECT count(*) FROM staff_actions s JOIN accounts a ON a.user_id = s.issuer_user_id WHERE s.action = 'staff_read' \
                 AND a.username = 'Mo' AND s.account_id = {} AND s.detail ->> 'op' = 'logins' AND s.detail ->> 'rows' = '3'",
                f.pat
            )),
            "the moderator's read of Pat's sessions is recorded as theirs"
        );
        assert_eq!(
            Some("forbidden"),
            obj(&f.get("/v1/logins/ips?account=Pat", &f.m)).get("error").and_then(Value::as_str)
        );

        // A moderator demoted: the session stops reading at once.
        assert_eq!(200, f.call("PUT", "/v1/accounts/Mo/group", Some("{\"group\":10}"), None).status);
        assert_eq!(403, f.get("/v1/logins?account=Pat", &f.m).status);
    });
}

#[test]
fn sessions_by_character_account_address_and_prefix_newest_first() {
    test("login history api test", |f| {
        let a = &f.admin;
        assert_eq!(vec!["7-3", "7-2", "7-1"], ids(&f.get("/v1/logins?account=PAT", a)));
        assert_eq!(vec!["7-5", "7-4"], ids(&f.get("/v1/logins?character=12", a)));
        assert_eq!(vec!["7-1"], ids(&f.get("/v1/logins?ip=10.0.0.5", a)), "exact");
        assert_eq!(Vec::<String>::new(), ids(&f.get("/v1/logins?ip=10.0.0.50", a)));
        assert_eq!(vec!["7-2", "7-4", "7-1"], ids(&f.get(&format!("/v1/logins?ip={}", q("10.0.0.0/24")), a)), "a /24");
        assert_eq!(
            vec!["7-2", "7-4", "7-1"],
            ids(&f.get(&format!("/v1/logins?ip={}", q("10.0.0.99/24")), a)),
            "host bits ignored"
        );
        assert_eq!(vec!["7-5"], ids(&f.get(&format!("/v1/logins?ip={}", q("2001:db8:1:2::/64")), a)), "a /64");
        assert_eq!(vec!["7-3", "7-5"], ids(&f.get(&format!("/v1/logins?ip={}", q("2001:db8:1::/48")), a)));
        assert_eq!(vec!["7-3"], ids(&f.get("/v1/logins?account=Pat&world=2", a)));
        assert_eq!(vec!["7-2"], ids(&f.get("/v1/logins?account=Pat&from=2000&to=7000", a)), "from included, to not");

        let first = f.get("/v1/logins?account=Pat&limit=2", a);
        assert_eq!(vec!["7-3", "7-2"], ids(&first));
        let next = obj(&first).get("next").and_then(Value::as_str).expect("a next").to_string();
        assert_eq!("6000:7:2", next);
        let second = f.get(&format!("/v1/logins?account=Pat&limit=2&before={}", q(&next)), a);
        assert_eq!(vec!["7-1"], ids(&second));
        assert!(obj(&second).get("next").is_none_or(Value::is_null), "the last page");

        let closed = items(&f.get("/v1/logins?ip=10.0.0.5", a)).remove(0);
        assert_eq!(Some(4_000), closed.get("durationMs").and_then(Value::as_long));
        assert_eq!(Some("logout"), closed.get("end").and_then(Value::as_str));
        assert_eq!(Some("Pat"), closed.get("account").and_then(Value::as_str));

        for bad in [
            "/v1/logins".to_string(),
            "/v1/logins?ip=nonsense".to_string(),
            format!("/v1/logins?ip={}", q("10.0.0.0/4")),
            format!("/v1/logins?ip={}", q("2001:db8::/8")),
            "/v1/logins?account=Pat&before=x".to_string(),
            "/v1/logins?character=x".to_string(),
            "/v1/logins/online".to_string(),
            "/v1/logins?account=Pat&limit=0".to_string(),
            "/v1/logins/ips".to_string(),
            "/v1/logins/accounts".to_string(),
            "/v1/logins/online?at=3500&ip=10.0.0.5".to_string(),
        ] {
            let g = f.get(&bad, a);
            assert_eq!(400, g.status, "{bad}: {}", g.body);
        }
        assert_eq!(404, f.get("/v1/logins/nope", a).status);
        assert_eq!(405, f.call("POST", "/v1/logins", Some("{}"), Some(a)).status);
    });
}

#[test]
fn who_was_online_at_a_time_and_an_addresses_accounts() {
    test("login history api test", |f| {
        let m = &f.m;
        assert_eq!(vec!["7-5", "7-4", "7-1"], ids(&f.get("/v1/logins/online?at=3500", m)));
        assert_eq!(vec!["7-5", "7-1"], ids(&f.get("/v1/logins/online?at=3500&world=1", m)));
        assert_eq!(
            vec!["7-3", "7-2", "7-4"],
            ids(&f.get("/v1/logins/online?at=7000", m)),
            "open sessions, the login's ms included"
        );
        assert_eq!(
            vec!["7-3", "7-2"],
            ids(&f.get("/v1/logins/online?at=9000", m)),
            "a logout's ms is past the session"
        );

        let ips = items(&f.get("/v1/logins/ips?account=Pat", &f.admin));
        assert_eq!(vec!["2001:db8:1:3::1", "10.0.0.77", "10.0.0.5"], strs(&ips, "ip"));
        let accounts = items(&f.get(&format!("/v1/logins/accounts?ip={}", q("10.0.0.0/24")), &f.admin));
        assert_eq!(vec!["Pat", "Zed"], strs(&accounts, "account"));
        let first_ips: Vec<String> = accounts[0]
            .get("ips")
            .and_then(Value::as_list)
            .expect("its addresses")
            .iter()
            .map(|v| v.as_str().expect("an address").to_string())
            .collect();
        assert_eq!(vec!["10.0.0.5", "10.0.0.77"], first_ips);
        assert_eq!(
            vec![f.pat, f.zed],
            accounts.iter().map(|m| m.get("accountId").and_then(Value::as_long).expect("an id")).collect::<Vec<_>>()
        );
    });
}

#[test]
fn refused_logins_by_name_address_or_neither() {
    test("login history api test", |f| {
        let all = items(&f.get("/v1/login-refusals", &f.m));
        assert_eq!(vec!["nobody", "PAT"], strs(&all, "name"));
        assert!(!all[0].contains_key("ip"));
        let by_name = items(&f.get("/v1/login-refusals?name=pat", &f.admin));
        assert_eq!(1, by_name.len());
        assert_eq!(Some("invalid_credentials"), by_name[0].get("refusal").and_then(Value::as_str));
        assert_eq!(Some("10.9.9.9"), by_name[0].get("ip").and_then(Value::as_str));
        assert_eq!(Some(f.pat), by_name[0].get("accountId").and_then(Value::as_long));
        assert_eq!(
            vec!["nobody"],
            strs(&items(&f.get(&format!("/v1/login-refusals?ip={}", q("10.9.9.10")), &f.admin)), "name")
        );
        let paged = f.get("/v1/login-refusals?limit=1", &f.m);
        let next = obj(&paged).get("next").and_then(Value::as_str).map(str::to_string);
        assert!(next.is_some(), "{}", paged.body);
        assert_eq!(
            vec!["PAT"],
            strs(
                &items(&f.get(&format!("/v1/login-refusals?limit=1&before={}", q(&next.expect("a next"))), &f.m)),
                "name"
            )
        );
    });
}
