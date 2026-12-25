//! What the store and the backbone hand a world as bytes: the bus's messages of the other worlds (clans, staff,
//! presence, accounts, the map's sessions, notices, the market's news), and an import's inputs: a website export as the
//! admin API takes one, and a bank preset's bytes.

use fastrsc_backbone::social::wire;
use fastrsc_importer::Realm;
use fastrsc_importer::importer::decode_preset;
use fastrsc_importer::website_export;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The message kinds, in the order an input's first byte picks them, as `rust/backbone/tests/wire/vectors.tsv`
/// names them.
pub const KINDS: [&str; 11] = [
    "clan",
    "invite",
    "note",
    "staff",
    "presence",
    "account",
    "mapyield",
    "mapsession",
    "noticeto",
    "notice",
    "auction",
];

/// Whether Java's readers took each message of the vectors, by kind and bytes: the values it wrote and the bytes it
/// read (`vector`, `decode`) and those it refused (`refused`).
fn oracle() -> &'static HashMap<(String, Vec<u8>), bool> {
    static O: OnceLock<HashMap<(String, Vec<u8>), bool>> = OnceLock::new();
    O.get_or_init(|| {
        let path = super::rust_dir().join("backbone/tests/wire/vectors.tsv");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut o = HashMap::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 4 && matches!(f[0], "vector" | "decode" | "refused") {
                o.insert((f[1].to_string(), super::unhex(f[3])), f[0] != "refused");
            }
        }
        o
    })
}

/// A bus message's body of any bytes, read as each kind is; one of the vectors' is taken or refused as Java did.
pub fn social_wire(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let b = &data[1..];
    let kind = usize::from(data[0]) % KINDS.len();
    let read = match kind {
        0 => wire::read_clan(b).is_ok(),
        1 => wire::read_clan_invite(b).is_ok(),
        2 => wire::read_clan_note(b).is_ok(),
        3 => wire::read_staff(b).is_ok(),
        4 => wire::read_presence(b).is_ok(),
        5 => wire::read_account(b).is_ok(),
        6 => wire::read_map_yield(b).is_ok(),
        7 => wire::read_map_session(b).is_ok(),
        8 => wire::notice_to(b).is_ok(),
        9 => wire::read_notice(b).is_ok(),
        _ => wire::read_auction(b).is_ok(),
    };
    if let Some(&java) = oracle().get(&(KINDS[kind].to_string(), b.to_vec())) {
        assert_eq!(read, java, "Java's reader took the {} message: {java}", KINDS[kind]);
    }
}

fn realm() -> &'static Realm {
    static R: OnceLock<Realm> = OnceLock::new();
    R.get_or_init(|| Realm {
        skills: vec!["attack".into(), "defense".into(), "strength".into(), "hits".into()],
        start_level: vec![1, 1, 1, 10],
        start_xp: vec![0, 0, 0, 4000],
        wield_position: Arc::new(|id| id % 12),
        name_can_contain_mod: false,
        name_can_equal_global: false,
        max_bank_size: 192,
        bank_presets: true,
        item_defined: Arc::new(|id| (0..1500).contains(&id)),
        stackable: Arc::new(|id| id % 5 == 2 || id == 10),
        auction_house: true,
        account_recovery: true,
    })
}

/// A website export of any bytes, read as the admin API reads an upload, with no key trusted; and a bank preset's
/// inventory and equipment bytes.
pub fn importer(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let rest = &data[1..];
    if data[0] & 1 == 0 {
        drop(website_export::from_bytes(rest, &|_| None));
    } else {
        let cut = usize::from(data[0] >> 1).min(rest.len());
        drop(decode_preset(&rest[..cut], &rest[cut..], realm()));
    }
}
