//! The staff rules, commands, sanction reach and staff index against the Java server's own classes:
//! tests/vectors/StaffVectors.java wrote staff.txt from them, and each line here is made again and compared.

mod support;

use fastrsc_server::persist::staff_index::{self, Entry, StaffIndex};
use fastrsc_server::staff::sanction_reach::{self, Kind};
use fastrsc_server::staff::staff_commands::{self, BRANCHES, StaffCommands};
use fastrsc_server::staff::{Capability, StaffRules};
use fastrsc_world::config::ConfSettings;
use std::collections::BTreeMap;

const VECTORS: &str = include_str!("vectors/staff.txt");

const GROUPS: [i32; 13] = [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const PLUGINS: [&str; 7] =
    ["PlayerModerator", "Moderator", "SuperModerator", "Admins", "Event", "Development", "RegularPlayer"];
const EXTRA: [&str; 9] = ["", "unknown", "defineslot5", "tpnpcs", "xtpnpc", "BAN", "follow", "testreset", "ban "];

fn bit(b: bool) -> char {
    if b { '1' } else { '0' }
}

fn mask(of: impl Fn(i32) -> bool) -> String {
    GROUPS.iter().map(|g| bit(of(*g))).collect()
}

fn rules() -> Vec<(&'static str, StaffRules)> {
    let moved = [
        (Capability::Ban, 1),
        (Capability::Mute, 3),
        (Capability::Kick, 8),
        (Capability::ManageRanks, 0),
        (Capability::IpSanctions, 1),
        (Capability::BanRelated, 0),
        (Capability::ManageFilter, 2),
        (Capability::SeePrivate, 8),
    ];
    let open: Vec<(Capability, i32)> = Capability::VALUES.iter().map(|c| (*c, 8)).collect();
    vec![
        ("default", StaffRules::default()),
        ("moved", StaffRules::with(&moved).expect("the moved rules")),
        ("open", StaffRules::with(&open).expect("the open rules")),
    ]
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn confs() -> Vec<(&'static str, BTreeMap<String, String>)> {
    let data_root = support::common::data_root().expect("the data root");
    let loaded = ConfSettings::for_server(&data_root, "default.conf").expect("the data root's conf");
    vec![
        ("data-root", loaded.settings.values().clone()),
        ("empty", BTreeMap::new()),
        (
            "off",
            map(&[
                ("staff_command_ban", "off"),
                ("staff_command_possessnpc", " OFF "),
                ("staff_command_bank", "off"),
                ("staff_command_defineslot", "Off"),
                ("staff_command_teleport", "on"),
                ("staff_command_setgroup", "off"),
                ("staff_command_droptest", "off"),
                ("staff_item_fluffs", "off"),
                ("staff_item_biggum", "ON"),
                ("staff_auction_delete", "off"),
                ("server_name", "staff_command_kick"),
            ]),
        ),
        (
            "bad",
            map(&[
                ("staff_command_tp", "off"),
                ("staff_command_BAN", "off"),
                ("staff_command_RHEL", "on"),
                ("staff_command_nothing", "on"),
                ("staff_command_", "on"),
                ("staff_command_kick", "maybe"),
                ("staff_command_grouptp", "off"),
                ("staff_command_quickbank", "off"),
                ("staff_item_wand", "off"),
                ("staff_item_biggum", "1"),
                ("staff_item_Fluffs", "off"),
                ("staff_auction_delete", "yes"),
            ]),
        ),
        ("bad-auction", map(&[("staff_auction_delete", "")])),
    ]
}

fn or<T: ToString>(o: Option<T>) -> String {
    o.map_or("-".to_string(), |v| v.to_string())
}

fn entry(id: i64, name: &str, group: i32, banned: i64, mutes: (Option<i64>, Option<i64>)) -> Entry {
    Entry {
        id,
        username: name.to_string(),
        group_id: group,
        banned,
        login_ip: None,
        creation_ip: None,
        login_date: 0,
        total_level: 0,
        mute_expires: mutes.0,
        global_mute: mutes.1,
    }
}

fn java_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Ban => "BAN",
        Kind::Mute => "MUTE",
        Kind::IpBan => "IP_BAN",
        Kind::IpMute => "IP_MUTE",
    }
}

fn ours() -> Vec<String> {
    let mut out = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for name in BRANCHES.iter().flat_map(|b| b.names.iter()).chain(EXTRA.iter()) {
        if !names.contains(name) {
            names.push(name);
        }
    }
    let keys = staff_commands::keys();
    out.push(format!("keys {}", keys.join(",")));
    for key in &keys {
        out.push(format!("home {key} {}", staff_commands::home(key).expect("a key's home")));
    }
    out.push(format!("home tp refused {}", staff_commands::home("tp").expect_err("no key").message.unwrap()));
    for plugin in PLUGINS {
        let full = format!("{}{plugin}", staff_commands::PLUGINS);
        out.push(format!("plugin {plugin} {}", mask(|g| staff_commands::plugin_reaches(&full, g))));
        for name in &names {
            out.push(format!(
                "key {plugin} [{name}] {} {}",
                or(staff_commands::key_of(&full, name)),
                or(staff_commands::capability(&full, name).map(|c| c.key().to_ascii_uppercase()))
            ));
        }
    }
    out.push(format!(
        "key bare {} {}",
        or(staff_commands::key_of("Moderator", "ban")),
        staff_commands::plugin_reaches("Moderator", 3)
    ));
    for (label, rules) in rules() {
        out.push(format!("rules {label} {rules}"));
        for c in Capability::VALUES {
            out.push(format!(
                "capability {label} {} {} {} {}",
                c.key(),
                rules.min_group(*c),
                mask(|g| rules.allows(g, *c)),
                Capability::of_key(c.key()).expect("a capability's key").key().to_ascii_uppercase()
            ));
        }
        for g in GROUPS {
            let held: Vec<&str> = rules.held(g).into_iter().map(Capability::key).collect();
            out.push(format!("held {label} {g} {} {}", rules.staff(g), held.join(",")));
        }
        for plugin in PLUGINS {
            let full = format!("{}{plugin}", staff_commands::PLUGINS);
            for name in &names {
                for words in 0..=2 {
                    let mut mask = String::new();
                    for g in GROUPS {
                        mask.push(bit(staff_commands::reaches(&rules, &full, name, words, g, false)));
                        mask.push(bit(staff_commands::reaches(&rules, &full, name, words, g, true)));
                    }
                    out.push(format!("reaches {label} {plugin} [{name}] {words} {mask}"));
                }
            }
        }
        for name in &names {
            for words in [0, 2] {
                out.push(format!(
                    "reached {label} [{name}] {words} {}",
                    mask(|g| staff_commands::reached(&rules, g, name, words))
                ));
            }
        }
    }
    for bad in [(Capability::Ban, 5), (Capability::Search, 10), (Capability::Auction, -1)] {
        out.push(format!("rules refused {}", StaffRules::with(&[bad]).expect_err("off the chain").message.unwrap()));
    }
    out.push(format!("capability refused {}", Capability::of_key("BAN").expect_err("no such key").message.unwrap()));
    for (label, conf) in confs() {
        let switches = match StaffCommands::read(&ConfSettings::new(conf)) {
            Ok(switches) => switches,
            Err(e) => {
                out.push(format!("read {label} refused {e}"));
                continue;
            }
        };
        let join = |set: &std::collections::BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(",");
        out.push(format!(
            "read {label} [{}] off={} items={} auction={}",
            switches.describe(),
            join(switches.off_keys()),
            join(switches.items_off()),
            switches.auction_delete()
        ));
        for item in ["resetcrystal", "superchisel", "fluffs", "biggum", "partychest"] {
            out.push(format!("item {label} {item} {}", switches.item_on(item).expect("a staff item")));
        }
        out.push(format!("item {label} refused {}", switches.item_on("wand").expect_err("no item").message.unwrap()));
        for plugin in PLUGINS {
            let full = format!("{}{plugin}", staff_commands::PLUGINS);
            for name in &names {
                if let Some(off) = switches.off(&full, name) {
                    out.push(format!("off {label} {plugin} [{name}] {off}"));
                }
            }
        }
    }
    let now: i64 = 1_750_000_000_000;
    let stored = [
        -1,
        0,
        now - 1,
        now + 1,
        now + 1_440 * 60_000,
        now + 1_440 * 60_000 + 1,
        now + 10_080 * 60_000,
        now + 10_080 * 60_000 + 1,
        i64::MAX,
    ];
    let ends = [-1, 0, now, now + 1000, now + 1_440 * 60_000 + 1, now + 10_080 * 60_000 + 1, i64::MAX];
    for kind in Kind::VALUES {
        let name = java_kind(kind);
        out.push(format!("line {name} {}", sanction_reach::line("a player", kind)));
        out.push(format!("spares {name} {}", mask(|g| sanction_reach::spares(kind, g))));
        for g in GROUPS {
            let cells: Vec<String> = stored
                .iter()
                .map(|s| ends.iter().map(|e| bit(sanction_reach::refused(kind, g, *s, *e, now))).collect())
                .collect();
            out.push(format!("refused {name} {g} {}", cells.join(" ")));
        }
    }
    for staff in GROUPS {
        out.push(format!("protects {staff} {}", mask(|target| sanction_reach::protects(staff, target))));
    }
    let laters = [-1, 0, 1, now, i64::MAX, i64::MIN];
    for a in laters {
        for b in laters {
            out.push(format!("later {a} {b} {}", sanction_reach::later(a, b)));
        }
    }
    let mut index = StaffIndex::new(vec![
        entry(7, "Zed Two", 10, 0, (None, None)),
        entry(3, "al_ice", 3, -1, (Some(9), None)),
        entry(5, "Al%ce", 1, 0, (None, Some(4))),
        entry(9, "\u{c9}lan", 10, 0, (None, None)),
        entry(4, "bob", 8, 0, (None, None)),
    ]);
    let patterns = [
        "zed two",
        "ZED TWO",
        "zed_two",
        "Zed.Two",
        "al_ice",
        "AL%",
        "al%ce",
        "%",
        "_o_",
        "%b",
        "b%b",
        "bo",
        "",
        "\u{e9}lan",
        "\u{c9}LAN",
        "_lan",
        "%e",
        "al\\_ice",
        "a%i%e",
        "%%o%%",
    ];
    index.renamed(4, "Bobby");
    index.renamed(99, "nobody");
    index.put(entry(3, "Alice", 3, -1, (Some(9), None)));
    for p in patterns {
        let all: String = index.all_like(p).iter().map(|e| format!("{},", e.id)).collect();
        out.push(format!(
            "index [{p}] like={} lower={} exact={} all={all} fold={}",
            or(index.like(p).map(|e| e.id)),
            or(index.lower_equals(p).map(|e| e.id)),
            or(index.exact(p).map(|e| e.id)),
            staff_index::fold(p)
        ));
    }
    let null = |v: Option<i64>| v.map_or("null".to_string(), |v| v.to_string());
    let scan: String =
        index.scan().map(|e| format!("{}:{}:{}:{},", e.id, e.username, null(e.mute(0)), null(e.mute(1)))).collect();
    out.push(format!("scan {scan}"));
    out
}

#[test]
fn the_staff_rules_and_commands_are_the_java_servers() {
    if support::common::data_root().is_none() {
        return;
    }
    support::same("staff", VECTORS, &ours());
}
