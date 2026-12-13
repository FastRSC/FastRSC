//! The skip: after a run, asking its reads again with the same answers finds nothing changed; with any one answer
//! different, it finds the change.

mod replay;

use bot_lang::{Machine, Watch, Watched};
use replay::{Answer, Quick, decode, program};

/// An answer that reads differently.
fn other(a: &Answer) -> Answer {
    match a {
        Answer::Undef => Answer::Null,
        Answer::Null => Answer::Undef,
        Answer::Bool(b) => Answer::Bool(!b),
        Answer::Num(n) => Answer::Num(if n.is_nan() { 0.0 } else { n + 1.0 }),
        Answer::Text(s) => Answer::Text(format!("{s}x")),
        Answer::List(items) => {
            let mut items = items.clone();
            items.push(Answer::Num(1.0));
            Answer::List(items)
        }
        Answer::Handle(k, id) => Answer::Handle(*k, id.wrapping_add(1)),
        Answer::Def(k, id) => Answer::Def(*k, id.wrapping_add(1)),
        Answer::Packet { packet, why, idle } => Answer::Packet { packet: *packet, why: format!("{why}x"), idle: *idle },
        Answer::Warn(s) => Answer::Warn(format!("{s}x")),
        Answer::Fault(s) => Answer::Fault(format!("{s}x")),
        Answer::NoDef(_) | Answer::Lacks(_) => unreachable!("not watched"),
        Answer::Tested(t) => Answer::Tested(match t {
            Some(true) => Some(false),
            _ => Some(true),
        }),
    }
}

#[test]
fn a_tick_skips_only_while_nothing_read_changed() {
    let corpus = replay::corpus();
    let mut m = Machine::new();
    let mut checked = 0;
    for rec in corpus["recordings"].as_array().expect("recordings") {
        let name = rec["name"].as_str().expect("a name");
        if ![
            "woodcutter every tick",
            "miner every tick",
            "clicker every tick",
            "edge facts seed 2",
            "edge identity seed 2",
        ]
        .contains(&name)
        {
            continue;
        }
        let p = program(&corpus, rec["program"].as_str().expect("a program"));
        let d = decode(rec);
        let mut host = Quick { kinds: &d.kinds, answers: &d.start, pos: 0 };
        let mut bot = m.start(&p, &mut host).expect("a start");
        let mut watch = Watch::new();
        for t in 0..d.ticks.len() - 1 {
            let tick = &d.answers[d.ticks[t]..d.ticks[t + 1]];
            let mut host = Quick { kinds: &d.kinds, answers: tick, pos: 0 };
            watch.clear();
            m.tick(&p, &mut bot, &mut Watched { host: &mut host, watch: &mut watch }, false);
            assert_eq!(host.pos, tick.len(), "{name}, tick {t}: every answer asked");
            watch.settle();
            let again: Vec<Answer> = watch.calls().map(|i| tick[i as usize].clone()).collect();
            let mut host = Quick { kinds: &d.kinds, answers: &again, pos: 0 };
            assert!(!watch.changed(&mut m, &p, &mut host), "{name}, tick {t}: nothing changed");
            assert_eq!(host.pos, again.len(), "{name}, tick {t}: every read asked again");
            for k in 0..again.len() {
                let mut changed = again.clone();
                changed[k] = other(&again[k]);
                let mut host = Quick { kinds: &d.kinds, answers: &changed, pos: 0 };
                assert!(watch.changed(&mut m, &p, &mut host), "{name}, tick {t}: read {k} changed");
                assert_eq!(host.pos, k + 1, "{name}, tick {t}: asked until read {k}");
            }
            checked += 1;
        }
    }
    assert!(checked > 9000, "{checked} ticks");
}
