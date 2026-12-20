//! The runtime against the TypeScript interpreter it replaced in the lab, on every tick that one ran as
//! harness/record.ts recorded it (tests/corpus.json.gz, kept as it last recorded; the recorder, which records the
//! runtime now, writes the same bytes): each host call the same, asked in the same order with the same arguments, and the same result (sent, marks, chain, wrote, error, work,
//! the host's part of the work, and the work by function) and state. Each tick runs twice: without the trace first, which must send, write and work the same, then with it.

mod replay;

use bot_lang::{Machine, NodeKind, Outcome};
use replay::{Replay, corpus, enc_outcome, enc_state, program};
use serde_json::Value as Json;

#[test]
fn every_recorded_tick_runs_as_the_lab_ran_it() {
    let corpus = corpus();
    let mut m = Machine::new();
    // The traced ticks keep their profile, as the lab's do: what they work, send and write is the same.
    m.set_profile(true);
    let (mut scenarios, mut ticks, mut calls) = (0, 0, 0);
    for rec in corpus.recordings() {
        let name = rec["name"].as_str().expect("a name");
        let p = program(corpus, rec["program"].as_str().expect("a program"));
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
            // The work by function is the trace's.
            let by = std::mem::replace(&mut want["by"], serde_json::json!({}));
            assert_eq!(got, want, "{at} without the trace");
            want["by"] = by;
            let quiet_state = enc_state(&host.book, &m, &p, &quiet, true);

            host.set(tick_calls, at.clone());
            let o = m.tick(&p, &mut bot, &mut host, true);
            let over = o.over;
            let got = enc_outcome(&host.book, &o, true);
            profile_adds_up(&o, &at);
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
            // A tick past its limit is as if it had not run, as the page has it (page.rs `run_tick`).
            if over {
                m.undo(&mut bot);
            }
            ticks += 1;
            calls += tick_calls.len();
        }
        scenarios += 1;
    }
    eprintln!("{scenarios} scenarios, {ticks} ticks, {calls} host calls: all as the lab ran them");
    assert!(ticks > 30_000, "the whole corpus ran");
}

/// A tick's profile: each node within its parent, in the order each began; the host's answers' own the host's part of
/// the work, the routes' what the host took beside it; and onTick's call all of it but what its result's commands took.
fn profile_adds_up<P>(o: &Outcome<P>, at: &str) {
    let nodes = o.profile();
    assert!(!nodes.is_empty(), "{at}: a profile");
    let (mut host, mut routes) = (0, 0);
    for (i, n) in nodes.iter().enumerate() {
        assert!(n.start <= n.end, "{at}: node {i} ends before it begins");
        if i == 0 {
            assert_eq!((n.kind, n.parent), (NodeKind::Call, u32::MAX), "{at}: onTick's call first");
            assert_eq!(n.start, 0, "{at}: onTick's call from the start");
            assert!(n.end <= o.work + o.aside(), "{at}: onTick's call within the tick");
            continue;
        }
        let p = &nodes[n.parent as usize];
        assert!((n.parent as usize) < i, "{at}: node {i}'s parent before it");
        assert!(p.start <= n.start && n.end <= p.end, "{at}: node {i} within its parent");
        match n.kind {
            NodeKind::Host => host += n.end - n.start,
            NodeKind::Route => {
                assert_eq!(p.kind, NodeKind::Host, "{at}: a route within a host's answer");
                routes += n.end - n.start;
            }
            _ => {}
        }
    }
    assert_eq!(host - routes, o.host, "{at}: the host's answers' own");
    assert_eq!(routes, o.aside(), "{at}: the routes'");
}

/// Where two results first differ.
fn diff(got: &Json, want: &Json) -> String {
    for k in ["sent", "chain", "wrote", "error", "work", "host", "by"] {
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

/// Each `bot.route` call the corpus recorded that stepped its navigator and planned nothing is charged `ROUTE_STEP` and
/// the walker's work, the call coming to `ROUTE_PLAN` at most with its node and cost (api.rs `route_step_units`); a
/// call that plans is charged the plan's price alone, aside, so no call costs more than a new plan.
#[test]
fn no_recorded_route_call_costs_more_than_a_new_plan() {
    use bot_lang::api::{CALL_NODE, Name, ROUTE_PLAN, ROUTE_STEP, host_cost};
    let corpus = corpus();
    let (mut stepped, mut worked) = (0, 0);
    for rec in corpus.recordings() {
        for t in std::iter::once(&rec["start"]).chain(rec["ticks"].as_array().expect("ticks")) {
            let calls = t["calls"].as_array().expect("calls");
            for (k, c) in calls.iter().enumerate() {
                if c[0] != "bot" || c[1] != "route" || k == 0 || calls[k - 1][0] != "charge" {
                    continue;
                }
                let charged = calls[k - 1][1].as_u64().expect("a charge") as u32;
                assert!(charged >= ROUTE_STEP, "{}: a step charged {charged}", rec["name"]);
                assert!(
                    CALL_NODE + host_cost(Name::Route) + charged <= ROUTE_PLAN,
                    "{}: a step charged {charged}",
                    rec["name"]
                );
                stepped += 1;
                worked += (charged > ROUTE_STEP) as u32;
            }
        }
    }
    assert!(stepped > 1_000 && worked > 0, "{stepped} steps, {worked} with the walker's work");
}
