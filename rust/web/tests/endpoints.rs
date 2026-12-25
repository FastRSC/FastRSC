//! The endpoints' logic that needs no database: a sign-in's return path (SignUpTest's), a body bound as Jackson 3
//! binds a record's components, a hiscores table by its name, a user's requests held to so many a minute, a game log
//! line and a staff row as the pages see them, and what the website logs of a deployment that does not open.

use fastrsc_admin::json::Value as Json;
use fastrsc_admin::operator::OpenError;
use fastrsc_admin::staff_reads::{LogLine, StaffRow, TradeItem};
use fastrsc_admin::users::HiscoreTable;
use fastrsc_backbone::deployment_config::ConfigError;
use fastrsc_map::json::Node;
use fastrsc_web::hosted_endpoints::PerUser;
use fastrsc_web::http::Failure;
use fastrsc_web::http::bind;
use fastrsc_web::oauth_endpoints;
use fastrsc_web::site_endpoints;
use fastrsc_web::staff_endpoints;

fn node(json: &str) -> Node {
    Node::parse(json).expect("JSON")
}

fn status(f: Failure) -> u16 {
    match f {
        Failure::Status { status, .. } => status,
        Failure::Thrown(s) => s,
        Failure::Entity(_) => 0,
    }
}

#[test]
fn a_sign_in_goes_back_to_a_page_of_the_site_alone() {
    assert_eq!("/", oauth_endpoints::safe(Some("//evil.example/x")));
    assert_eq!("/", oauth_endpoints::safe(Some("https://evil.example/")));
    assert_eq!("/", oauth_endpoints::safe(Some("/\\evil.example")));
    assert_eq!("/", oauth_endpoints::safe(Some("/api/me")));
    assert_eq!("/account?tab=1", oauth_endpoints::safe(Some("/account?tab=1")));
    assert_eq!("/", oauth_endpoints::safe(None));
    assert_eq!("/", oauth_endpoints::safe(Some("/a b")), "no space");
}

#[test]
fn a_records_whole_numbers_bind_as_jackson_coerces_them() {
    let b = node(
        r#"{"a": 2.9, "b": -2.9, "c": "5", "d": " 5 ", "e": "", "f": "null", "g": 2147483647.9, "h": "0x10", "i": true, "j": null, "k": "+5"}"#,
    );
    let p = bind::record(Some(&b)).expect("an object").expect("a record");
    assert_eq!(Some(2), p.int("a").unwrap(), "a fraction cut toward zero");
    assert_eq!(Some(-2), p.int("b").unwrap());
    assert_eq!(Some(5), p.int("c").unwrap(), "a string of digits");
    assert_eq!(Some(5), p.int("d").unwrap(), "trimmed");
    assert_eq!(None, p.int("e").unwrap(), "an empty string is null");
    assert_eq!(None, p.int("f").unwrap(), "\"null\" is null");
    assert_eq!(400, status(p.int("g").unwrap_err()), "past an int before the cut");
    assert_eq!(400, status(p.int("h").unwrap_err()), "no hex");
    assert_eq!(400, status(p.int("i").unwrap_err()), "no boolean");
    assert_eq!(None, p.int("j").unwrap());
    assert_eq!(Some(5), p.int("k").unwrap());
    assert_eq!(None, p.int("absent").unwrap());
    assert_eq!(Some(3_000_000_000), node_long(r#"{"n": 3e9}"#));
}

fn node_long(json: &str) -> Option<i64> {
    let b = node(json);
    bind::record(Some(&b)).unwrap().unwrap().long("n").unwrap()
}

#[test]
fn a_records_booleans_and_lists_bind_as_jackson_coerces_them() {
    let b = node(
        r#"{"a": 1, "b": 0, "c": "True", "d": "FALSE", "e": "tRuE", "f": 1.0, "g": "", "h": ["x", null, 5], "i": [["x"]], "j": "x"}"#,
    );
    let p = bind::record(Some(&b)).unwrap().unwrap();
    assert_eq!(Some(true), p.boolean("a").unwrap(), "an int is its being other than 0");
    assert_eq!(Some(false), p.boolean("b").unwrap());
    assert_eq!(Some(true), p.boolean("c").unwrap());
    assert_eq!(Some(false), p.boolean("d").unwrap());
    assert_eq!(400, status(p.boolean("e").unwrap_err()), "mixed case is refused");
    assert_eq!(400, status(p.boolean("f").unwrap_err()), "a float is refused");
    assert_eq!(None, p.boolean("g").unwrap());
    assert_eq!(Some(vec![Some("x".to_string()), None, Some("5".to_string())]), p.strings("h").unwrap());
    assert_eq!(400, status(p.strings("i").unwrap_err()), "nested");
    assert_eq!(400, status(p.strings("j").unwrap_err()), "a string is no list");
}

#[test]
fn a_body_that_is_no_object_is_refused_and_null_is_none() {
    assert!(bind::record(Some(&node("null"))).unwrap().is_none());
    assert!(bind::record(None).unwrap().is_none());
    for bad in ["[]", "\"x\"", "5"] {
        assert_eq!(400, status(bind::record(Some(&node(bad))).err().expect(bad)), "{bad}");
    }
    assert_eq!(400, status(bind::required_record(Some(&node("null"))).err().expect("required")));
}

#[test]
fn a_query_number_trims_reads_hex_and_holds_its_range() {
    assert_eq!(5, bind::number(" 5 ", i32::MIN.into(), i32::MAX.into()).unwrap());
    assert_eq!(16, bind::number("0x10", i32::MIN.into(), i32::MAX.into()).unwrap());
    assert_eq!(400, status(bind::number("5.5", i32::MIN.into(), i32::MAX.into()).unwrap_err()));
    assert_eq!(400, status(bind::number("3000000000", i32::MIN.into(), i32::MAX.into()).unwrap_err()));
}

#[test]
fn a_hiscores_table_is_named_overall_npcs_a_skill_or_an_npc() {
    assert_eq!(HiscoreTable::Overall, site_endpoints::table_of("overall").unwrap());
    assert_eq!(HiscoreTable::NpcOverall, site_endpoints::table_of("npcs").unwrap());
    assert_eq!(HiscoreTable::Skill(3), site_endpoints::table_of("skill:3").unwrap());
    assert_eq!(HiscoreTable::Npc(0), site_endpoints::table_of("npc:0").unwrap());
    for bad in ["skill:32", "skill:-1", "skill:x", "npc:-1", "npc:", "Overall", "skill: 3"] {
        assert!(site_endpoints::table_of(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_user_is_held_to_so_many_requests_a_minute() {
    let p = PerUser::new(3);
    for _ in 0..3 {
        p.take(7).expect("within the minute's");
    }
    let refused = p.take(7).expect_err("the fourth");
    assert_eq!((429, "rate_limited"), (refused.status(), refused.error()));
    p.take(8).expect("another user's own");
}

#[test]
fn a_log_line_names_its_characters_and_drops_their_ids() {
    let l = LogLine {
        at_ws: 1_700_000_000,
        world: 2,
        kind: "trade".to_string(),
        actor: Some(11),
        actor_name: Some("Wren".to_string()),
        target: Some(12),
        target_name: None,
        message: Some("traded".to_string()),
        detail: Some(Json::Map(vec![("playerID".to_string(), Json::Long(11)), ("coins".to_string(), Json::Long(5))])),
        actor_items: Some(vec![TradeItem { id: 10, amount: 5, noted: None }]),
        target_items: None,
        cursor: "c".to_string(),
    };
    assert_eq!(
        r#"{"atMs":1700000000000,"world":2,"kind":"trade","actor":"Wren","target":null,"message":"traded","detail":{"coins":5},"actorItems":[{"item":10,"amount":5}],"targetItems":null}"#,
        staff_endpoints::line(&l).to_json()
    );
}

#[test]
fn a_staff_row_carries_no_id() {
    let r = StaffRow {
        id: 99,
        at_ms: 5,
        world: 0,
        account_id: Some(98),
        account: Some("wren".to_string()),
        version: None,
        issuer: Some("Kestrel".to_string()),
        issuer_id: Some(97),
        action: Some("ban".to_string()),
        detail: None,
        cursor: "c".to_string(),
        user_id: Some(96),
        issuer_user_id: Some(95),
        user: Some("u1".to_string()),
        issuer_user: Some("u2".to_string()),
    };
    let json = staff_endpoints::row(&r).to_json();
    for id in ["99", "98", "97", "96", "95"] {
        assert!(!json.contains(id), "no id of the database's: {json}");
    }
    assert!(
        json.starts_with(r#"{"atMs":5,"world":0,"account":"wren","version":null,"issuer":"Kestrel","by":"#),
        "{json}"
    );
    assert!(json.ends_with(r#""detail":null,"user":"u1","issuerUser":"u2"}"#), "{json}");
}

#[test]
fn a_deployment_that_does_not_open_is_logged_as_java_writes_what_it_threw() {
    let io = OpenError::config(ConfigError::Io("java.nio.file.NoSuchFileException: /x/tools.properties".to_string()));
    assert_eq!("java.nio.file.NoSuchFileException: /x/tools.properties", io.java_string());
    let invalid = OpenError::config(ConfigError::Invalid("bus is postgres or memory, not x".to_string()));
    assert_eq!("java.lang.IllegalArgumentException: bus is postgres or memory, not x", invalid.java_string());
    assert_eq!("bus is postgres or memory, not x", invalid.0, "its message as before");
}
