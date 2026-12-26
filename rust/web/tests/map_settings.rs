//! `MapSettingsTest`, translated.

use std::path::{Path, PathBuf};

use fastrsc_java::properties::Properties;
use fastrsc_java::uri::Uri;
use fastrsc_web::map::map_settings::{BakeInputs, CookieSecure, MapSettings};

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("map-settings").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

fn set(p: &mut Properties, key: &str, value: &str) {
    p.put(key.to_string(), value.to_string());
}

fn minimal() -> Properties {
    let mut p = Properties::new();
    set(&mut p, "data_root", "root");
    set(&mut p, "realm_conf", "radium.conf");
    set(&mut p, "client_cache", "cache");
    set(&mut p, "bake_dir", "bake");
    set(&mut p, "worlds", "1, 2 ");
    set(&mut p, "link_origin", "wss://game.example.org");
    p
}

fn refused(p: &Properties, dir: &Path) -> String {
    MapSettings::of(p, dir).expect_err("refused").0
}

fn uri(s: &str) -> Uri {
    Uri::parse(s).expect("a URI")
}

#[test]
fn the_defaults_and_the_paths_resolved() {
    let dir = dir("defaults");
    let s = MapSettings::of(&minimal(), &dir).expect("settings");
    assert_eq!("127.0.0.1", s.listen.ip().to_string());
    assert_eq!(43620, s.listen.port());
    assert_eq!(1, s.realms.len(), "one realm without realms");
    let r = &s.realms[0];
    assert_eq!("radium", r.key, "keyed by its conf");
    assert_eq!("radium", r.name);
    assert_eq!(
        BakeInputs {
            data_root: Some(dir.join("root")),
            realm_conf: Some(dir.join("root/radium.conf")),
            client_cache: Some(dir.join("cache"))
        },
        r.bake,
        "what the bake is made from: the conf relative to the data root"
    );
    assert_eq!(dir.join("bake"), r.bake_dir);
    assert_eq!(r.worlds, s.worlds());
    assert_eq!(vec![1, 2], s.worlds());
    assert_eq!(CookieSecure::Auto, s.secure_cookie, "Secure for a request over https");
    assert_eq!(None, s.play, "no game client unless one is named");
}

fn with_play(dir: &Path) -> Properties {
    std::fs::create_dir_all(dir.join("client/teavm")).expect("the client's folder");
    std::fs::write(dir.join("client/teavm/classes.js"), "").expect("written");
    let mut p = minimal();
    set(&mut p, "play_client", "client");
    p
}

#[test]
fn the_game_clients_links_are_reached_at_the_link_origin() {
    let dir = dir("links");
    let s = MapSettings::of(&with_play(&dir), &dir).expect("settings");
    assert_eq!(Some(dir.join("client")), s.play.map(|p| p.client));
    assert_eq!(uri("wss://game.example.org"), s.link_origin);
    for origin in ["ws://127.0.0.1:43490", "wss://game.example.org/"] {
        let mut p = with_play(&dir);
        set(&mut p, "link_origin", origin);
        assert_eq!(
            uri(origin.strip_suffix('/').unwrap_or(origin)),
            MapSettings::of(&p, &dir).expect("settings").link_origin,
            "{origin}"
        );
    }
    for bad in [
        "https://game.example.org",
        "wss://game.example.org/ws/radium-1",
        "game.example.org",
        "wss://game.example.org?x=1",
        "wss://u@game.example.org",
    ] {
        let mut p = with_play(&dir);
        set(&mut p, "link_origin", bad);
        assert!(refused(&p, &dir).starts_with("link_origin is"), "{bad}");
    }
    let mut none = minimal();
    none.remove("link_origin");
    assert_eq!("link_origin is required", refused(&none, &dir), "the worlds are read over their links alone");
}

/// The worlds' feed addresses and their token are gone: a settings file naming them refuses to start.
#[test]
fn the_feeds_keys_are_refused_naming_what_took_their_place() {
    let dir = dir("feeds");
    for key in ["feed_token_file", "realm.coleslaw.feed_token_file", "public_ids_file"] {
        let mut p = if key.starts_with("realm.") { two_realms() } else { minimal() };
        set(&mut p, key, "x");
        let e = refused(&p, &dir);
        assert!(e.contains("is gone") && e.contains("link_origin"), "{key}: {e}");
    }
    let mut addresses = minimal();
    set(&mut addresses, "worlds", "1=127.0.0.1:44001");
    assert_eq!("worlds lists world numbers, not 1=127.0.0.1:44001", refused(&addresses, &dir));
}

/// The file of each world's address the clients took is gone: a settings file naming it refuses to start.
#[test]
fn play_addresses_is_refused_naming_what_took_its_place() {
    let dir = dir("play-addresses");
    let mut p = with_play(&dir);
    set(&mut p, "play_addresses", "web.txt");
    let e = refused(&p, &dir);
    assert!(e.starts_with("play_addresses is gone") && e.contains("link_origin"), "{e}");
}

#[test]
fn a_wrong_play_setting_is_named() {
    let dir = dir("wrong-play");
    let mut no_client = with_play(&dir);
    set(&mut no_client, "play_client", "nowhere");
    assert!(refused(&no_client, &dir).ends_with("holds no teavm/classes.js"));
}

#[test]
fn public_clients_only_is_off_unless_set_and_read_strictly() {
    // The website's public_clients_only: a deliberate deviation (design §2, D-public-clients).
    let dir = dir("public-only");
    assert!(!MapSettings::of(&minimal(), &dir).expect("settings").client_address.public_only());
    let mut on = minimal();
    set(&mut on, "public_clients_only", "TRUE");
    assert!(MapSettings::of(&on, &dir).expect("settings").client_address.public_only());
    let mut wrong = minimal();
    set(&mut wrong, "public_clients_only", "yes");
    assert_eq!("public_clients_only is true or false, not yes", refused(&wrong, &dir));
}

#[test]
fn a_setting_missing_or_wrong_is_named() {
    let dir = dir("missing");
    for key in ["bake_dir", "worlds", "link_origin"] {
        let mut p = minimal();
        p.remove(key);
        assert_eq!(format!("{key} is required"), refused(&p, &dir));
    }
    let mut twice = minimal();
    set(&mut twice, "worlds", "1,1");
    assert_eq!("worlds lists world 1 twice", refused(&twice, &dir));
    let mut secure = minimal();
    set(&mut secure, "cookie_secure", "yes");
    assert!(MapSettings::of(&secure, &dir).is_err());
    set(&mut secure, "cookie_secure", "TRUE");
    assert_eq!(CookieSecure::Always, MapSettings::of(&secure, &dir).expect("settings").secure_cookie);
    set(&mut secure, "cookie_secure", "false");
    assert_eq!(CookieSecure::Never, MapSettings::of(&secure, &dir).expect("settings").secure_cookie);
}

#[test]
fn a_realm_needs_nothing_of_what_its_bake_is_made_from_keyed_by_the_bake() {
    let dir = dir("keyed-by-bake");
    let mut p = minimal();
    for key in ["data_root", "realm_conf", "client_cache"] {
        p.remove(key);
    }
    std::fs::create_dir_all(dir.join("bake")).expect("the bake's folder");
    std::fs::write(
        dir.join("bake/bake.json"),
        "{\"format\": \"x\", \"hash\": \"0\", \"key\": \"kimchi\", \"world\": \"rsccabbage\", \"inputs\": \"0\", \
         \"has3d\": true, \"baked\": \"now\"}",
    )
    .expect("written");
    let r = MapSettings::of(&p, &dir).expect("settings").realms.remove(0);
    assert_eq!("kimchi", r.key, "the bake's key");
    assert_eq!(BakeInputs { data_root: None, realm_conf: None, client_cache: None }, r.bake);
    assert!(r.bake.command(&r.bake_dir).contains(&format!("--out {} --data-root <", dir.join("bake").display())));
    std::fs::remove_file(dir.join("bake/bake.json")).expect("removed");
    assert_eq!("realm", MapSettings::of(&p, &dir).expect("settings").realms[0].key, "no bake yet");
}

fn two_realms() -> Properties {
    let mut p = minimal();
    for own in ["realm_conf", "bake_dir", "worlds"] {
        p.remove(own);
    }
    set(&mut p, "realms", "uranium, coleslaw");
    set(&mut p, "realm.uranium.name", "Uranium");
    set(&mut p, "realm.uranium.conf", "radium.conf");
    set(&mut p, "realm.uranium.bake_dir", "bake-uranium");
    set(&mut p, "realm.uranium.worlds", "1, 2");
    set(&mut p, "realm.coleslaw.name", "Coleslaw");
    set(&mut p, "realm.coleslaw.conf", "coleslaw.conf");
    set(&mut p, "realm.coleslaw.bake_dir", "bake-coleslaw");
    set(&mut p, "realm.coleslaw.worlds", "1001");
    set(&mut p, "realm.coleslaw.data_root", "coleslaw-root");
    p
}

#[test]
fn several_realms_each_with_their_own_and_the_shared_settings() {
    let dir = dir("several");
    let s = MapSettings::of(&two_realms(), &dir).expect("settings");
    assert_eq!(vec!["uranium", "coleslaw"], s.realms.iter().map(|r| r.key.as_str()).collect::<Vec<_>>());
    let (uranium, coleslaw) = (&s.realms[0], &s.realms[1]);
    assert_eq!("Uranium", uranium.name);
    assert_eq!("Coleslaw", coleslaw.name);
    assert_eq!(Some(dir.join("root/radium.conf")), uranium.bake.realm_conf, "the shared data root");
    assert_eq!(Some(dir.join("coleslaw-root/coleslaw.conf")), coleslaw.bake.realm_conf, "a data root of its own");
    assert_eq!(Some(dir.join("cache")), coleslaw.bake.client_cache, "the shared client cache");
    assert_eq!(dir.join("bake-coleslaw"), coleslaw.bake_dir);
    assert_eq!(vec![1, 2, 1001], s.worlds(), "realm by realm");
}

#[test]
fn a_realms_setting_missing_or_clashing_is_named() {
    let dir = dir("clashing");
    let mut missing = two_realms();
    missing.remove("realm.coleslaw.bake_dir");
    assert_eq!("realm.coleslaw.bake_dir is required", refused(&missing, &dir));
    let mut shared = two_realms();
    set(&mut shared, "worlds", "3");
    assert!(refused(&shared, &dir).starts_with("worlds is set per realm"));
    let mut same_world = two_realms();
    set(&mut same_world, "realm.coleslaw.worlds", "2");
    assert_eq!("world 2 is uranium's and coleslaw's", refused(&same_world, &dir));
    let mut same_bake = two_realms();
    set(&mut same_bake, "realm.coleslaw.bake_dir", "bake-uranium");
    assert!(refused(&same_bake, &dir).ends_with("are baked into the same bake_dir"));
    for bad in ["uranium, uranium", "Uranium", "a/b", "uranium,"] {
        let mut p = two_realms();
        set(&mut p, "realms", bad);
        assert!(MapSettings::of(&p, &dir).is_err(), "{bad}");
    }
}

#[test]
fn the_website_reads_the_game_process_at_game_origin_local_else_at_game_origin() {
    let dir = dir("game-origin-local");
    let mut p = minimal();
    let s = MapSettings::of(&p, &dir).expect("settings");
    assert_eq!("https://game.example.org", s.game_origin, "the link origin's host on HTTP");
    assert_eq!(s.game_origin, s.game_origin_local, "unset: the pages' origin");
    set(&mut p, "game_origin_local", " http://127.0.0.1:43490/ ");
    let s = MapSettings::of(&p, &dir).expect("settings");
    assert_eq!("https://game.example.org", s.game_origin, "the pages' origin is its own");
    assert_eq!("http://127.0.0.1:43490", s.game_origin_local);
    for bad in ["ws://127.0.0.1:43490", "http://127.0.0.1:43490/api", "127.0.0.1:43490"] {
        set(&mut p, "game_origin_local", bad);
        assert!(refused(&p, &dir).starts_with("game_origin_local is http://"), "{bad}");
    }
}
