//! The launcher's files, JSON, labels, releases and HTTP API held to the Java launcher's, by the vectors it wrote.

mod common;
use common::*;
use fastrsc_cli::characters::{self, Characters};
use fastrsc_cli::client_configs::{self, Style};
use fastrsc_cli::json::{self, Map, Value};
use fastrsc_cli::props::Props;
use fastrsc_cli::release::{self, Seen};
use fastrsc_cli::tunnel::directory::Directory;
use fastrsc_cli::tunnel::http_api;
use fastrsc_cli::{folder_files, label, places, site, token};
use std::path::{Path, PathBuf};

fn pairs(v: &Value) -> Vec<(String, String)> {
    match v {
        Value::List(l) => l
            .iter()
            .map(|p| match p {
                Value::List(kv) => match (&kv[0], &kv[1]) {
                    (Value::Str(k), Value::Str(v)) => (k.clone(), v.clone()),
                    _ => panic!("a pair"),
                },
                _ => panic!("a pair"),
            })
            .collect(),
        _ => panic!("pairs"),
    }
}

#[test]
fn properties_are_written_and_read_as_java_does() {
    let v = vectors("files");
    for e in maps(&v, "propertiesStore") {
        let mut p = Props::new();
        for (k, val) in pairs(e.get("entries").expect("entries")) {
            p.set(&k, &val);
        }
        let text = p.store(&s(e, "comment"), "DATE", "\n");
        let without_date: Vec<&str> = text.split_inclusive('\n').filter(|l| *l != "#DATE\n").collect();
        assert_eq!(without_date.concat(), s(e, "text"), "{:?}", e);
    }
    for e in maps(&v, "propertiesLoad") {
        let mut got = Props::load(&s(e, "text")).expect("loads").0;
        got.sort_by(|a, b| fastrsc_cli::jstr::compare_java(&a.0, &b.0));
        assert_eq!(got, pairs(e.get("entries").expect("entries")), "{:?}", s(e, "text"));
    }
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fastrsc-cli-test-{}-{}-{}",
        name,
        std::process::id(),
        fastrsc_cli::files::random_u64()
    ));
    std::fs::create_dir_all(&d).expect("temp");
    d
}

#[test]
fn characters_files_are_javas() {
    let v = vectors("files");
    let dir = temp("characters");
    let folders = dir.join("FastRSC");
    let c = Characters::new(&folders);
    let file = folders.join("Kimchi/characters/Wren.properties");
    for e in maps(&v, "charactersWrite") {
        let _ = std::fs::remove_file(&file);
        if let Some(b) = opt_s(e, "before") {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, b).unwrap();
        }
        c.write("Wren", "kimchi", &s(e, "world")).expect("written");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), s(e, "after"), "{:?}", e);
    }
    for e in maps(&v, "charactersRead") {
        std::fs::write(&file, s(e, "text")).unwrap();
        assert_eq!(c.read("Wren", "kimchi").expect("read"), opt_s(e, "value"), "{:?}", e);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn client_config_lines_are_javas() {
    let v = vectors("files");
    for e in maps(&v, "lines") {
        let style = match s(e, "style").as_str() {
            "PROPERTIES" => Style::Properties,
            "TOML" => Style::Toml,
            _ => Style::Ini,
        };
        let got = client_configs::set_text(
            opt_s(e, "before").as_deref(),
            opt_s(e, "section").as_deref(),
            &s(e, "key"),
            &s(e, "value"),
            style,
        );
        assert_eq!(got, s(e, "after"), "{:?}", e);
    }
}

#[test]
fn the_values_file_is_javas() {
    let v = vectors("files");
    for e in maps(&v, "folderValues") {
        let realms: Vec<folder_files::Realm> = maps(e, "realms")
            .iter()
            .map(|r| folder_files::Realm {
                key: s(r, "key"),
                authentic: b(r, "authentic"),
                port: n(r, "port"),
                listening: b(r, "listening"),
            })
            .collect();
        let got = folder_files::values(
            &s(e, "version"),
            Path::new(&s(e, "folders")),
            Path::new(&s(e, "tokenFile")),
            &launcher_keys(),
            &realms,
        );
        assert_eq!(got, s(e, "text"));
    }
}

#[test]
fn json_names_labels_and_tokens_are_javas() {
    let v = vectors("files");
    for e in maps(&v, "json") {
        let parsed = json::parse(&s(e, "in"));
        assert_eq!(parsed.as_ref().ok().map(json::write), opt_s(e, "write"), "{:?}", s(e, "in"));
        assert_eq!(parsed.as_ref().ok().map(json::pretty), opt_s(e, "pretty"), "{:?}", s(e, "in"));
    }
    for e in maps(&v, "realmFolder") {
        assert_eq!(places::realm_folder(&s(e, "in")), s(e, "out"), "{:?}", e);
    }
    for e in maps(&v, "label") {
        assert_eq!(label::of(&s(e, "os"), opt_s(e, "host").as_deref(), b(e, "headless")), s(e, "label"), "{:?}", e);
    }
    for e in maps(&v, "clean") {
        assert_eq!(label::clean(Some(&s(e, "in")), n(e, "max")), opt_s(e, "out"), "{:?}", e);
    }
    for e in maps(&v, "shaped") {
        assert_eq!(token::shaped(&s(e, "in")), b(e, "is"), "{:?}", e);
    }
    for e in maps(&v, "versions") {
        assert_eq!(release::newer(opt_s(e, "a").as_deref(), opt_s(e, "b").as_deref()), b(e, "newer"), "{:?}", e);
    }
}

#[test]
fn releases_are_verified_as_java_verifies_them() {
    use base64::Engine;
    let v = vectors("files");
    let dir = temp("seen");
    let f = dir.join("release.seen");
    for e in maps(&v, "seen") {
        std::fs::write(&f, s(e, "text")).unwrap();
        let got = match Seen::read(&f) {
            Ok(x) => Map::new().with("serial", x.serial).with("sha256", x.sha256),
            Err(m) => Map::new().with("error", m.replace(&f.display().to_string(), "<file>")),
        };
        assert_eq!(&got, e.map("result").unwrap(), "{:?}", s(e, "text"));
    }
    let _ = std::fs::remove_dir_all(dir);
    for (i, e) in maps(&v, "release").into_iter().enumerate() {
        let trusted: Vec<Vec<u8>> = list(e, "trusted")
            .iter()
            .map(|k| {
                if let Value::Str(k) = k {
                    base64::engine::general_purpose::STANDARD.decode(k).unwrap()
                } else {
                    panic!()
                }
            })
            .collect();
        let seen = e.map("seen").unwrap();
        let seen = Seen { serial: n(seen, "serial"), sha256: s(seen, "sha256") };
        let got = match release::verify(s(e, "manifest").as_bytes(), &s(e, "sig"), &trusted, &seen) {
            Err(m) => Map::new().with("refused", m),
            Ok(r) => {
                let launcher = r.launcher.map(|l| {
                    let a = l.artifact.expect("the vectors' launchers each have a file of their own");
                    Value::Map(
                        Map::new()
                            .with("version", l.version)
                            .with("os", a.os)
                            .with("arch", a.arch)
                            .with("asset", a.asset)
                            .with("sha256", a.sha256)
                            .with("size", a.size)
                            .with("runtime", l.runtime),
                    )
                });
                let clients: Vec<Value> = r
                    .clients
                    .into_iter()
                    .map(|c| {
                        Value::Map(
                            Map::new()
                                .with("id", c.id)
                                .with("name", c.name)
                                .with("version", c.version)
                                .with("folder", c.folder)
                                .with("accounts", c.accounts),
                        )
                    })
                    .collect();
                Map::new()
                    .with("format", r.format)
                    .with("serial", r.serial)
                    .with("tag", r.tag)
                    .with("launcher", Value::from(launcher))
                    .with("clients", Value::List(clients))
            }
        };
        assert_eq!(&got, e.map("result").unwrap(), "release {}", i);
    }
}

struct Fixed {
    directory: std::sync::Arc<Directory>,
    characters: Characters,
    token: String,
}

impl http_api::Backend for Fixed {
    fn token_matches(&self, offered: &str) -> bool {
        token::equal(Some(&self.token), Some(offered))
    }
    fn directory(&self) -> std::sync::Arc<Directory> {
        self.directory.clone()
    }
    fn characters(&self) -> &Characters {
        &self.characters
    }
}

fn directory(v: &Map) -> Directory {
    let site = v.map("site").unwrap();
    Directory {
        realms: site::parse_realms(site.map("realms").unwrap()).unwrap(),
        worlds: site::parse_worlds(site.get("worlds").unwrap()).unwrap(),
        me: Some(site::parse_me(site.map("me").unwrap()).unwrap()),
    }
}

fn reset(folders: &Path, files: &Map) {
    let _ = std::fs::remove_dir_all(folders);
    std::fs::create_dir_all(folders).unwrap();
    for (k, v) in &files.0 {
        let p = folders.join(k);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let Value::Str(t) = v else { panic!() };
        std::fs::write(p, t).unwrap();
    }
}

fn after(folders: &Path) -> Map {
    let mut out: Vec<(String, Value)> = Vec::new();
    fn walk(root: &Path, d: &Path, out: &mut Vec<(String, Value)>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.push((rel, Value::Str(std::fs::read_to_string(&p).unwrap())));
            }
        }
    }
    walk(folders, folders, &mut out);
    out.sort_by(|a, b| fastrsc_cli::jstr::compare_java(&a.0, &b.0));
    Map(out)
}

#[test]
fn the_http_api_answers_as_javas() {
    let v = vectors("http");
    let dir = temp("http");
    let folders = dir.join("FastRSC");
    let backend = Fixed {
        directory: std::sync::Arc::new(directory(&v)),
        characters: Characters::new(&folders),
        token: s(&v, "token"),
    };
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    for (i, e) in maps(&v, "cases").into_iter().enumerate() {
        reset(&folders, e.map("files").unwrap());
        let request: Vec<u8> = s(e, "request").chars().map(|c| c as u32 as u8).collect();
        let r = rt
            .block_on(http_api::serve(&backend, &s(e, "realm"), &mut http_api::Slice(&request, 0)))
            .expect("answered");
        let response: String = http_api::bytes(&r).iter().map(|b| *b as char).collect();
        assert_eq!(response, s(e, "response"), "case {}: {}", i, s(e, "request"));
        assert_eq!(r.world, opt_s(e, "world"), "case {}", i);
        assert_eq!(&after(&folders), e.map("after").unwrap(), "case {}", i);
    }
    for (i, e) in maps(&v, "worldCommand").into_iter().enumerate() {
        reset(&folders, &v.maps("cases").unwrap()[0].map("files").unwrap().clone());
        let a = fastrsc_cli::tunnel::world_command::answer(
            &s(e, "line"),
            &s(e, "character"),
            &s(e, "realm"),
            n(e, "on") as i32,
            &s(e, "next"),
            &backend.directory,
            &backend.characters,
        );
        let (messages, written) = match a {
            Ok(a) => (a.messages, a.written),
            Err(_) => (vec!["Your world could not be set".to_string()], None),
        };
        let want: Vec<String> =
            list(e, "messages").iter().map(|m| if let Value::Str(m) = m { m.clone() } else { panic!() }).collect();
        assert_eq!(messages, want, "worldCommand {}: {:?}", i, s(e, "line"));
        assert_eq!(written, opt_s(e, "written"), "worldCommand {}", i);
        assert_eq!(&after(&folders), e.map("after").unwrap(), "worldCommand {}", i);
    }
    let _ = std::fs::remove_dir_all(dir);
    let _ = characters::DEFAULT;
}
