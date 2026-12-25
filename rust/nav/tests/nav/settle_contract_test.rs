//! `SettleContractTest`: seeded stops on each world keep `settle`'s own contract.

use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::map::LinkedHashMap;

use crate::{real_defs, settle_cases};

const CASES: i64 = 20_000;

#[test]
fn uranium_stops_keep_their_contract() {
    holds(real_defs::server_data(), 1);
}

#[test]
fn coleslaw_stops_keep_their_contract() {
    holds(real_defs::server_data_of(real_defs::COLESLAW), 2);
}

fn holds(defs: &'static ServerData, salt: i64) {
    let mut broken: LinkedHashMap<String, Vec<String>> = LinkedHashMap::new();
    let digits = regex_free_kind;
    for i in 0..CASES {
        let c = settle_cases::generate(salt * 1_000_003 + i, defs);
        let settle = c.spec.settle(c.pack.clone(), &*c.bank, defs, c.keep_free);
        if let Some(why) = c.spec.settle_violation(&*c.pack, &*c.bank, c.keep_free, &settle, defs) {
            let kind = digits(&why);
            broken
                .compute_if_absent(kind, |_| Vec::new())
                .push(format!("{why} \u{2014} {:?} \u{2014} {c}", settle.manifest));
        }
    }
    let mut report = String::new();
    for (kind, cases) in broken.iter() {
        report.push_str(&format!("\n{} \u{d7} {kind}\n    e.g. {}", cases.len(), cases[0]));
    }
    assert!(broken.is_empty(), "{report}");
}

/// Java's three `replaceAll`s: digit runs to `N`, everything from the first `[` dropped, and a space before three or
/// more of `A-Z_` to ` X`.
fn regex_free_kind(why: &str) -> String {
    let mut s = String::new();
    let mut in_digits = false;
    for ch in why.chars() {
        if ch.is_ascii_digit() {
            if !in_digits {
                s.push('N');
            }
            in_digits = true;
        } else {
            in_digits = false;
            s.push(ch);
        }
    }
    if let Some(at) = s.find('[') {
        s.truncate(at);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ' ' {
            let run = chars[i + 1..].iter().take_while(|c| c.is_ascii_uppercase() || **c == '_').count();
            if run >= 3 {
                out.push_str(" X");
                i += 1 + run;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
