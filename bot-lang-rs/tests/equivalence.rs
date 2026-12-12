//! The Rust runtime against the lab's TypeScript one, on every tick harness/record.ts recorded: each host call the
//! same, asked in the same order with the same arguments, and the same result (sent, marks, chain, wrote, error, work)
//! and state. Each tick runs twice: without the trace first, which must send, write and work the same, then with it.

mod replay;

use bot_lang::Machine;
use replay::{Replay, corpus, enc_outcome, enc_state, program};
use serde_json::Value as Json;

#[test]
fn every_recorded_tick_runs_as_the_lab_ran_it() {
    let corpus = corpus();
    let mut m = Machine::new();
    let (mut scenarios, mut ticks, mut calls) = (0, 0, 0);
    for rec in corpus["recordings"].as_array().expect("recordings") {
        let name = rec["name"].as_str().expect("a name");
        let p = program(&corpus, rec["program"].as_str().expect("a program"));
        let mut host = Replay::new();
        host.set(rec["start"]["calls"].as_array().expect("calls"), format!("{name}, start"));
        let mut bot = m.start(&p, &mut host).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        host.done();
        assert_eq!(enc_state(&host.book, &m, &p, &bot, true), rec["start"]["state"], "{name}: the state started");
        assert_eq!(enc_state(&host.book, &m, &p, &bot, false), rec["start"]["consts"], "{name}: the constants");
        for (i, t) in rec["ticks"].as_array().expect("ticks").iter().enumerate() {
            let at = format!("{name}, tick {i}");
            let tick_calls = t["calls"].as_array().expect("calls");
            let mut want = t["result"].clone();

            let mut quiet = bot.clone();
            host.set(tick_calls, format!("{at} without the trace"));
            let o = m.tick(&p, &mut quiet, &mut host, false);
            let got = enc_outcome(&host.book, &o, false);
            host.done();
            let marks = want.as_object_mut().expect("a result").remove("marks").expect("marks");
            assert_eq!(got, want, "{at} without the trace");
            let quiet_state = enc_state(&host.book, &m, &p, &quiet, true);

            host.set(tick_calls, at.clone());
            let o = m.tick(&p, &mut bot, &mut host, true);
            let got = enc_outcome(&host.book, &o, true);
            host.done();
            want["marks"] = marks;
            if got != want {
                panic!("{at}:\n{}", diff(&got, &want));
            }
            let state = enc_state(&host.book, &m, &p, &bot, true);
            assert_eq!(state, quiet_state, "{at}: the state, with and without the trace");
            if let Some(s) = t.get("state") {
                assert_eq!(&state, s, "{at}: the state written");
            }
            ticks += 1;
            calls += tick_calls.len();
        }
        scenarios += 1;
    }
    eprintln!("{scenarios} scenarios, {ticks} ticks, {calls} host calls: all as the lab ran them");
    assert!(ticks > 30_000, "the whole corpus ran");
}

/// Where two results first differ.
fn diff(got: &Json, want: &Json) -> String {
    for k in ["sent", "chain", "wrote", "error", "work"] {
        if got[k] != want[k] {
            return format!("{k}: got {} want {}", got[k], want[k]);
        }
    }
    let (g, w) = (got["marks"].as_array().unwrap(), want["marks"].as_array().unwrap());
    for i in 0..g.len().max(w.len()) {
        if g.get(i) != w.get(i) {
            return format!("mark {i} of {}/{}: got {:?} want {:?}", g.len(), w.len(), g.get(i), w.get(i));
        }
    }
    "?".into()
}
