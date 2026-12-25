//! `NoDuplicateCrossingsTest`.

use std::collections::{BTreeMap, HashMap};

use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::all_transports;

use crate::real_defs;

#[test]
fn uranium_declares_each_crossing_once() {
    assert_eq!(BTreeMap::new(), duplicates(real_defs::server_data()));
}

#[test]
fn coleslaw_declares_each_crossing_once() {
    assert_eq!(BTreeMap::new(), duplicates(real_defs::server_data_of(real_defs::COLESLAW)));
}

fn duplicates(env: &ServerData) -> BTreeMap<String, Vec<String>> {
    let mut by_crossing: HashMap<String, Vec<String>> = HashMap::new();
    for t in all_transports::default_registry(env).iter() {
        let engage = match t.engage_spec() {
            Some(d) => d.describe(),
            None => t.name().to_string(),
        };
        let tail = format!(" | gate={} | engage={engage}", t.prereq().description());
        for e in t.entries() {
            by_crossing
                .entry(format!("{e} -> {}{tail}", t.destination_from(e)))
                .or_default()
                .push(t.name().to_string());
        }
    }
    by_crossing.into_iter().filter(|(_, names)| names.len() > 1).collect()
}
