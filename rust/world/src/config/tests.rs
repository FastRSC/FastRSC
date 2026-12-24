#![cfg(test)]

use std::collections::BTreeMap;

use super::conf_settings::read_line;
use super::{ConfSettings, ConfigException, ConfigParser, DatabaseType, ServerConfig};
use crate::testing::TempDir;

fn lines(lines: &[&str]) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for l in lines {
        read_line(&mut m, l);
    }
    m
}

#[test]
fn yaml_lines_follow_yml_reader() {
    let m = lines(&[
        "world:",
        "\tgame_tick: 640 # ms per tick",
        "\tgame_tick: 430",
        "\t# walking_tick: 1",
        "\tidle_timer: 5 #",
        "\tdb_host: localhost:3306",
        "\tdiscord_url: https://example.invalid:443/hook",
        "\tdb_table_prefix: # leave blank",
        "\trestart_hour: 7 # at 7:00AM",
        "\tserver_name: null",
        "\tserver_name: Second",
        "\twelcome_text: First",
        "\twelcome_text: NULL",
    ]);
    let get = |key: &str| m.get(key).map(String::as_str);
    assert_eq!(Some("640"), get("game_tick"), "the first value of a key stays");
    assert!(!m.contains_key("walking_tick"), "a comment before the colon hides the line");
    assert!(!m.contains_key("idle_timer"), "a trailing # with nothing after it hides the whole line");
    assert_eq!(Some("localhost:3306"), get("db_host"));
    assert!(!m.contains_key("discord_url"), "four parts set nothing");
    assert_eq!(Some(""), get("db_table_prefix"));
    assert_eq!(Some("7"), get("restart_hour"));
    assert_eq!(Some("null"), get("server_name"), "a non-null value never replaces");
    assert_eq!(Some("NULL"), get("welcome_text"), "a null value always replaces");
    assert!(!m.contains_key("world"));
}

fn try_parse(dir: &TempDir, conf_lines: &[&str]) -> Result<ServerConfig, ConfigException> {
    ConfigParser::parse(&ConfSettings::new(lines(conf_lines)), dir.path(), "test.conf")
}

fn parse(dir: &TempDir, conf_lines: &[&str]) -> ServerConfig {
    try_parse(dir, conf_lines).expect("a config")
}

#[test]
fn defaults_are_upstreams() {
    let dir = TempDir::new();
    let c = parse(&dir, &[]);
    assert_eq!(DatabaseType::Sqlite, c.database.db_type);
    assert_eq!(640, c.game.game_tick);
    assert_eq!(640 * 3 - 20, c.game.milliseconds_between_casts);
    assert_eq!(100, c.game.based_map_data, "the key's default, not the field initialiser's 64");
    assert_eq!(2000, c.game.max_players);
    assert_eq!(vec!["Half of a key", "Half Dragon Square Shield"], c.kills.valuable_drops);
    assert_eq!(30000, c.custom.timed_event_interval);
    assert!(c.game.want_feature_websockets);
}

#[test]
fn misnamed_keys_are_never_read() {
    let dir = TempDir::new();
    let c = parse(&dir, &["game_tick: 430", "milliseconds_between_spells: 1", "timed_events_interval: 5"]);
    assert_eq!(430 * 3 - 20, c.game.milliseconds_between_casts);
    assert_eq!(30000, c.custom.timed_event_interval);
}

#[test]
fn derived_settings() {
    let dir = TempDir::new();
    let c = parse(
        &dir,
        &[
            "server_port: 5000",
            "ws_server_port: 5000",
            "want_feature_websockets: true",
            "want_bank_pins: true",
            "tolerate_bank_pins: true",
            "want_discord_auction_updates: true",
            "discord_auction_webhook_url: null",
            "want_discord_bot: true",
            "cross_chat_channel: 0",
            "valuable_drop_items: a,,b,,",
        ],
    );
    assert!(!c.game.want_feature_websockets);
    assert!(c.bank.want_bank_pins);
    assert!(!c.bank.tolerate_bank_pins);
    assert!(!c.discord.want_discord_auction_updates);
    assert!(!c.discord.want_discord_bot);
    assert_eq!(vec!["a", "", "b"], c.kills.valuable_drops, "String.split drops trailing empties");
}

#[test]
fn malformed_values_stop_the_server() {
    let dir = TempDir::new();
    assert_eq!(
        "Error reading value for key \"game_tick\" For input string: \"640.0\". Should be an integer. Terminating server.",
        try_parse(&dir, &["game_tick: 640.0"]).unwrap_err().message
    );
    assert!(try_parse(&dir, &["idle_timer: 0x10"]).is_err());
    assert!(try_parse(&dir, &["idle_timer:  "]).is_err());
    assert!(try_parse(&dir, &["member_world: yes"]).is_err());
    assert!(try_parse(&dir, &["cross_chat_channel: 3000000000"]).is_err(), "a long field read as an int");
    assert_eq!(5, parse(&dir, &["idle_timer: +5"]).game.idle_timer);
    assert!(parse(&dir, &["member_world: TRUE"]).game.member_world);
    assert_eq!(1000.0, parse(&dir, &["combat_exp_rate: 1e3"]).game.combat_exp_rate);
    assert_eq!(2.0, parse(&dir, &["combat_exp_rate: 2f"]).game.combat_exp_rate);
}

#[test]
fn the_first_malformed_key_in_upstream_order_is_reported() {
    let dir = TempDir::new();
    let e = try_parse(&dir, &["view_distance: x", "game_tick: y"]).unwrap_err();
    assert!(e.message.contains("\"game_tick\""), "{}", e.message);
}

#[test]
fn database_types() {
    assert_eq!(DatabaseType::Mysql, DatabaseType::resolve(Some("mysql")));
    assert_eq!(DatabaseType::Sqlite, DatabaseType::resolve(Some("SQLite")));
    assert_eq!(DatabaseType::Sqlite, DatabaseType::resolve(Some("1")));
    assert_eq!(DatabaseType::Mysql, DatabaseType::resolve(Some("0")));
    assert_eq!(DatabaseType::Mysql, DatabaseType::resolve(Some("7")), "an unknown number is MySQL");
    assert_eq!(DatabaseType::Sqlite, DatabaseType::resolve(Some("postgres")));
    assert_eq!(DatabaseType::Sqlite, DatabaseType::resolve(None));
}

#[test]
fn global_rules_are_read_only_when_wanted() {
    let dir = TempDir::new();
    assert_eq!(Vec::<String>::new(), parse(&dir, &[]).custom.global_rules);
    assert!(
        !parse(&dir, &["want_global_rules_agreement: true"]).custom.want_global_rules_agreement,
        "no file turns it off"
    );
    dir.write("globalrules.txt", "one\r\ntwo\n");
    let c = parse(&dir, &["want_global_rules_agreement: true"]);
    assert!(c.custom.want_global_rules_agreement);
    assert_eq!(vec!["one", "two"], c.custom.global_rules);
}

#[test]
fn local_conf_wins_over_the_worlds_conf() {
    let dir = TempDir::new();
    dir.write("connections.conf", "db_name: fromConnections\ngame_tick: 1\n");
    dir.write("world.conf", "game_tick: 2\nworld_number: 3\n");
    let l = ConfSettings::for_server(dir.path(), "world.conf").expect("settings");
    assert_eq!("world.conf", l.config_file);
    assert_eq!(Some("1"), l.settings.get("game_tick"), "connections.conf is read first");
    assert_eq!(Some("3"), l.settings.get("world_number"));
    dir.write("local.conf", "world_number: 9\n");
    let l = ConfSettings::for_server(dir.path(), "world.conf").expect("settings");
    assert_eq!("local.conf", l.config_file);
    assert_eq!(Some("9"), l.settings.get("world_number"));
    dir.delete("local.conf");
    assert_eq!("Default values", ConfSettings::for_server(dir.path(), "missing.conf").expect("settings").config_file);
    dir.delete("connections.conf");
    assert!(ConfSettings::for_server(dir.path(), "world.conf").is_err());
}
