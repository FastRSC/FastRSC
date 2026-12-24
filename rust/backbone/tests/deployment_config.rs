//! `DeployExamplesTest`'s config cases, on the Rust `DeploymentConfig`: the example deployment in `deploy/` boots each
//! realm's five worlds without a clash, and the config's refusals say what Java's say.

use fastrsc_backbone::deployment_config::{self, ConfigError, DeploymentConfig, MAX_WORLD_NUMBER};
use fastrsc_java::properties::Properties;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const PASSWORD_FILE: &str = "/etc/fastrsc/database-password";

fn deploy() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fastrsc-deployment-config-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The file as the deployment reads it, its password file one of the test's.
fn read(dir: &Path, name: &str) -> DeploymentConfig {
    let password = dir.join("database-password");
    std::fs::write(&password, "secret\n").unwrap();
    let text = std::fs::read_to_string(deploy().join(name)).unwrap();
    assert!(text.contains(&format!("database.password_file = {PASSWORD_FILE}")), "{name}");
    let copy = dir.join(name);
    std::fs::write(&copy, text.replace(PASSWORD_FILE, password.to_str().unwrap())).unwrap();
    let c = DeploymentConfig::read(&copy).unwrap();
    assert_eq!(Some("secret"), c.database.password.as_deref());
    c
}

#[test]
fn the_two_realms_boot_ten_worlds_without_a_clash() {
    let dir = scratch("realms");
    let mut numbers = HashSet::new();
    let mut ports = HashSet::new();
    for realm in ["radium", "kimchi"] {
        let c = read(&dir, &format!("{realm}.properties"));
        assert_eq!(vec!["radium", "kimchi"], c.realms);
        assert!(!c.memory_bus, "two processes share the deployment through Postgres's bus");
        assert_eq!(Some(180), c.game_log_retention_days, "{realm}");
        assert_eq!(Some(365), c.login_history_retention_days, "{realm}");
        assert_eq!(5, c.worlds.len(), "{realm}");
        let mut endpoints = HashSet::new();
        for w in &c.worlds {
            assert_eq!(realm, w.realm);
            assert_eq!(format!("/etc/fastrsc/{realm}.conf"), w.conf);
            assert_eq!(PathBuf::from("/srv/fastrsc/server"), w.data_root);
            let o = w.overrides_map();
            assert!(!o.contains_key("max_players_per_ip"), "the realm's, not world {}'s", w.number);
            assert!(numbers.insert(w.number), "world {} twice", w.number);
            assert_eq!(Some(&w.number.to_string()), o.get("world_number"), "world {}", w.number);
            assert_eq!(w.number.to_string(), w.name, "a world's name is its number");
            assert_eq!(Some(&w.name), o.get("server_name"));
            assert!(ports.insert(o.get("server_port").cloned()), "port {:?} twice", o.get("server_port"));
            assert!(!o.contains_key("ws_server_port"), "no WebSocket port of world {}'s own", w.number);
            assert_eq!(
                Some(&format!("{realm}-1")),
                o.get("fastrsc_websocket_name"),
                "the process's endpoint, every world's"
            );
            endpoints.insert(o.get("fastrsc_websocket_port").cloned());
            assert!(
                !o.contains_key("spawn_auction_npcs"),
                "the realm's house is every world's, not world {}'s",
                w.number
            );
            assert_eq!(PathBuf::from("/var/log/fastrsc"), w.log_dir);
            assert!(!w.take_over);
        }
        assert_eq!(1, endpoints.len(), "{realm}: one WebSocket port, the process's: {endpoints:?}");
        assert!(ports.insert(endpoints.into_iter().next().unwrap()), "port twice");
        assert!(ports.insert(Some(c.metrics_listen.clone())), "metrics {} twice", c.metrics_listen);
        assert!(c.metrics_listen.starts_with("127.0.0.1:"), "the metrics endpoint is on the loopback address");
    }
    assert_eq!(HashSet::from([1, 2, 3, 4, 5, 1001, 1002, 1003, 1004, 1005]), numbers);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn one_realm() -> Properties {
    let mut p = Properties::new();
    for (k, v) in [
        ("database.url", "jdbc:postgresql://localhost/fastrsc"),
        ("database.user", "fastrsc"),
        ("realms", "radium"),
        ("realm.radium.data_root", "/srv/fastrsc/server"),
        ("realm.radium.conf", "/etc/fastrsc/radium.conf"),
    ] {
        p.put(k.to_string(), v.to_string());
    }
    p
}

fn refusal(p: &Properties, dir: &Path) -> String {
    match deployment_config::of(p, dir) {
        Err(ConfigError::Invalid(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_world_number_past_its_bounds_is_refused() {
    let dir = Path::new("/srv");
    for n in [0, -1, MAX_WORLD_NUMBER + 1, 1, MAX_WORLD_NUMBER] {
        let mut p = one_realm();
        p.put(format!("world.{n}.name"), n.to_string());
        p.put(format!("world.{n}.realm"), "radium".to_string());
        if (1..=MAX_WORLD_NUMBER).contains(&n) {
            assert_eq!(n, deployment_config::of(&p, dir).unwrap().worlds[0].number);
        } else {
            let m = refusal(&p, dir);
            assert!(m.starts_with(&format!("world {n}: a world's number is 1 to 65535")), "{m}");
        }
    }
}

/// `want_experience_cap` is the realm's: a world's own override of it is refused at boot. It keeps the realm's one
/// value: a deliberate deviation (design §2, D-uncapped-experience).
#[test]
fn a_worlds_own_experience_cap_is_refused() {
    let dir = Path::new("/srv");
    let mut p = one_realm();
    p.put("realm.radium.overrides".to_string(), "want_experience_cap=false".to_string());
    p.put("world.1.name".to_string(), "One".to_string());
    p.put("world.1.realm".to_string(), "radium".to_string());
    let c = deployment_config::of(&p, dir).unwrap();
    assert_eq!(Some(&"false".to_string()), c.worlds[0].overrides_map().get("want_experience_cap"));
    p.put("world.1.overrides".to_string(), "want_experience_cap=true".to_string());
    let m = refusal(&p, dir);
    assert!(m.contains("want_experience_cap, which is the realm's"), "{m}");
}

#[test]
fn an_expiry_under_three_heartbeats_is_refused() {
    let dir = Path::new("/srv");
    let mut p = one_realm();
    p.put("world.1.name".to_string(), "One".to_string());
    p.put("world.1.realm".to_string(), "radium".to_string());
    p.put("heartbeat_seconds".to_string(), "5".to_string());
    p.put("expiry_seconds".to_string(), "15".to_string());
    assert_eq!(std::time::Duration::from_secs(15), deployment_config::of(&p, dir).unwrap().expiry);
    p.put("expiry_seconds".to_string(), "14".to_string());
    assert_eq!(
        "expiry_seconds is at least 3 times heartbeat_seconds (5), 15, not 14: a world back from an outage, or one that misses a beat, would be reaped while it still beats",
        refusal(&p, dir)
    );
    p.put("heartbeat_seconds".to_string(), "0".to_string());
    assert_eq!("heartbeat_seconds is more than 0, not 0", refusal(&p, dir));
}
