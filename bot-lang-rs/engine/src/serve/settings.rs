//! A deployment's `hosted.*` keys as the engine's settings: the same [`Settings`] fastrsc-hosted's flags make.
//!
//! - `hosted.defs`: the lab's defs.ts, every realm's (`--defs`).
//! - `hosted.sleepwords`: the sleep words' dictionary (`--sleepwords`).
//! - `hosted.tables`: where the realms' table planner's files are kept, baked there first where missing (`--tables`).
//! - `hosted.threads`: the workers, the machine's cores where none (`--threads`).
//! - `hosted.burst`: a user's bots' ticks' earnings taken at most in a tick (`--burst`).
//! - `hosted.nice`: the engine's threads' nice, 7 where none (`--nice`): below the worlds' ticks.
//! - `hosted.realm.<realm>.nav`, `.placement`: each realm's walker files and placement (`--realm`'s `nav=`,
//!   `placement=`).
//! - `hosted.realm.<realm>.definitions`: `stock`, or `kimchi` for Kimchi's items and NPCs over the stock ones
//!   (`--realm`'s `kimchi`).

use super::{RealmSettings, Settings, nice};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The engine's threads' nice in a deployment's process where `hosted.nice` gives none.
pub const NICE: i32 = 7;

impl Settings {
    /// The engine's settings of `keys`, a deployment's properties, for `realms`, each realm whose worlds the process
    /// runs, in order; none where no `hosted.*` key is given. Each realm is served by its worlds' own links in the
    /// process, connected again 10 s after a run on one failed.
    pub fn of_properties(keys: &BTreeMap<String, String>, realms: &[&str]) -> Result<Option<Settings>, String> {
        let hosted: BTreeMap<&str, &str> =
            keys.iter().filter_map(|(k, v)| Some((k.strip_prefix("hosted.")?, v.trim()))).collect();
        if hosted.is_empty() {
            return Ok(None);
        }
        let want = |k: &str| hosted.get(k).map(|v| PathBuf::from(*v)).ok_or(format!("hosted.{k} is wanted"));
        let number = |k: &str| -> Result<Option<u64>, String> {
            hosted.get(k).map(|v| v.parse().map_err(|_| format!("hosted.{k}: {v} is no number"))).transpose()
        };
        let mut s = Settings {
            command: "run".into(),
            defs: Some(want("defs")?),
            sleepwords: Some(want("sleepwords")?),
            tables: Some(want("tables")?),
            threads: number("threads")?.map(|n| n as usize),
            burst: number("burst")?,
            nice: hosted.get("nice").map_or(Ok(NICE), |v| nice(v).map_err(|e| format!("hosted.nice: {e}")))?,
            reconnect: 10,
            ..Settings::default()
        };
        for name in realms {
            let key = |part: &str| format!("realm.{name}.{part}");
            let path = |part: &str| want(&key(part));
            let kimchi = match hosted.get(key("definitions").as_str()) {
                Some(&"stock") => false,
                Some(&"kimchi") => true,
                Some(v) => return Err(format!("hosted.{}: {v}, where stock or kimchi is wanted", key("definitions"))),
                None => return Err(format!("hosted.{} is wanted", key("definitions"))),
            };
            s.realms.push(RealmSettings {
                name: (*name).into(),
                socket: None,
                nav: path("nav")?,
                placement: path("placement")?,
                kimchi,
            });
        }
        let known = |k: &str| {
            ["defs", "sleepwords", "tables", "threads", "burst", "nice"].contains(&k)
                || k.strip_prefix("realm.").and_then(|r| r.split_once('.')).is_some_and(|(realm, part)| {
                    realms.contains(&realm) && ["nav", "placement", "definitions"].contains(&part)
                })
        };
        if let Some(k) = hosted.keys().find(|k| !known(k)) {
            return Err(format!("hosted.{k}: no such key, or a realm with no world here"));
        }
        Ok(Some(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(v: &[(&str, &str)]) -> BTreeMap<String, String> {
        v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    const BOTH: [(&str, &str); 9] = [
        ("hosted.defs", "/d/defs.ts"),
        ("hosted.sleepwords", "/d/words.json"),
        ("hosted.tables", "/t"),
        ("hosted.realm.radium.nav", "/n/r"),
        ("hosted.realm.radium.placement", "/n/r/p.tsv"),
        ("hosted.realm.radium.definitions", "stock"),
        ("hosted.realm.kimchi.nav", "/n/k"),
        ("hosted.realm.kimchi.placement", "/n/k/p.tsv"),
        ("hosted.realm.kimchi.definitions", "kimchi"),
    ];

    #[test]
    fn the_keys_are_the_flags_settings() {
        assert!(Settings::of_properties(&keys(&[("world.1.realm", "radium")]), &["radium"]).unwrap().is_none());
        let s = Settings::of_properties(&keys(&BOTH), &["radium", "kimchi"]).expect("settings").expect("some");
        let flags = super::super::args_of(
            [
                "run",
                "--defs",
                "/d/defs.ts",
                "--sleepwords",
                "/d/words.json",
                "--tables",
                "/t",
                "--nice",
                "7",
                "--reconnect",
                "10",
                "--realm",
                "radium:socket=/s,nav=/n/r,placement=/n/r/p.tsv",
                "--realm",
                "kimchi:socket=/s,nav=/n/k,placement=/n/k/p.tsv,kimchi",
            ]
            .iter()
            .map(|s| s.to_string()),
        )
        .expect("flags");
        let unsocketed: Vec<RealmSettings> =
            flags.realms.iter().map(|r| RealmSettings { socket: None, ..r.clone() }).collect();
        assert_eq!(s.realms, unsocketed);
        assert_eq!((&s.defs, &s.sleepwords, &s.tables), (&flags.defs, &flags.sleepwords, &flags.tables));
        assert_eq!((s.nice, s.reconnect, s.threads, s.burst), (flags.nice, flags.reconnect, None, None));
        assert_eq!(s.ticks, 0, "no ticks' end: run until stopped");
    }

    #[test]
    fn a_key_missing_unknown_or_of_another_realm_is_refused() {
        let all = keys(&BOTH);
        let less = |k: &str| {
            let mut m = all.clone();
            m.remove(k);
            Settings::of_properties(&m, &["radium", "kimchi"]).err()
        };
        assert_eq!(less("hosted.tables").as_deref(), Some("hosted.tables is wanted"));
        assert!(less("hosted.realm.kimchi.definitions").is_some());
        let mut more = all.clone();
        more.insert("hosted.realm.radium.kimchi".into(), "true".into());
        assert!(Settings::of_properties(&more, &["radium", "kimchi"]).is_err());
        assert!(Settings::of_properties(&all, &["radium"]).is_err(), "kimchi's keys with no kimchi world");
        let mut bad = all.clone();
        bad.insert("hosted.realm.radium.definitions".into(), "authentic".into());
        assert!(Settings::of_properties(&bad, &["radium", "kimchi"]).is_err());
        bad = all.clone();
        bad.insert("hosted.nice".into(), "-5".into());
        assert!(Settings::of_properties(&bad, &["radium", "kimchi"]).is_err());
    }
}
