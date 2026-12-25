//! `DeployWebExampleTest`, translated: `deploy/web.properties`, the website's example: its map part reads as a hosted
//! map's settings of both realms; its deployment part is `deploy/import.properties`' (the operator's tools' view) but
//! for the admin API's own keys, which it leaves off; and it reads as the deployment.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fastrsc_admin::admin_api;
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_importer::import_cli;
use fastrsc_java::properties::Properties;
use fastrsc_java::string;
use fastrsc_java::uri::Uri;
use fastrsc_web::map::map_settings::{MapSettings, Play};
use fastrsc_web::site_settings;
use fastrsc_web::web_settings::MAP;

fn deploy() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../deploy")
}

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("deploy-web-example").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

fn read(name: &str) -> BTreeMap<String, String> {
    let p = import_cli::properties(&deploy().join(name)).expect("the example reads");
    p.string_property_names()
        .into_iter()
        .map(|k| {
            let v = string::trim(p.get(&k).expect("a key named has a value")).to_string();
            (k, v)
        })
        .collect()
}

#[test]
fn the_map_part_is_both_realms_map() {
    let dir = dir("map");
    let client = dir.join("client");
    std::fs::create_dir_all(client.join("teavm")).expect("the client's folder");
    std::fs::write(client.join("teavm/classes.js"), "").expect("written");
    let mut map = Properties::new();
    for (k, v) in read("web.properties") {
        if let Some(own) = k.strip_prefix(MAP) {
            map.put(own.to_string(), v.replace("/opt/fastrsc-map/client", &client.display().to_string()));
        }
    }
    let s = MapSettings::of(&map, &dir).expect("the map's settings");
    assert_eq!(vec!["radium", "kimchi"], s.realms.iter().map(|r| r.key.as_str()).collect::<Vec<_>>());
    assert_eq!(10, s.worlds().len());
    assert!(s.client_address.public_only(), "the website signs up only a public client, as the worlds log one in");
    assert_eq!(Some(Play { client }), s.play);
    assert_eq!(Uri::parse("wss://fastrsc.example.org").expect("a URI"), s.link_origin);
}

#[test]
fn the_deployment_part_is_the_tools_but_the_admin_apis_keys() {
    let mut web = read("web.properties");
    let mut tools = read("import.properties");
    web.retain(|k, _| !k.starts_with(MAP) && !k.starts_with(site_settings::PREFIX));
    for own in ["admin.secret_file", "admin.bind", "admin.port"] {
        assert!(!web.contains_key(own), "{own} is off by default: no admin API over HTTP");
        tools.remove(own);
    }
    web.remove("database.pool");
    tools.remove("database.pool");
    assert_eq!(tools, web);

    let dir = dir("deployment");
    let password = dir.join("database-password");
    std::fs::write(&password, "secret\n").expect("written");
    let copy = dir.join("web.properties");
    let text = std::fs::read_to_string(deploy().join("web.properties")).expect("the example reads");
    std::fs::write(&copy, text.replace("/etc/fastrsc/database-password", &password.display().to_string()))
        .expect("written");
    let c = DeploymentConfig::read(&copy).expect("the deployment reads");
    assert_eq!(vec!["radium", "kimchi"], c.realms);
    let p = import_cli::properties(&copy).expect("the copy reads");
    assert!(admin_api::Settings::map_policy(&p).expect("the policy reads").players, "every account logs in by default");
}
