//! The event store against the Java server's own: tests/vectors/EventVectors.java ran each script on
//! `fastrsc.server.event.EventStore` and wrote what happened; the same script runs here, and every line is compared.

mod support;

use fastrsc_server::event::{Body, Dedup, EventId, EventStore, GameEvent, Stopper};
use fastrsc_server::fault::{Fault, Kind};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::not_built::Mode;
use fastrsc_world::spawn::NpcLoc;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use support::Out;

#[derive(Default)]
struct Table {
    players: Vec<PlayerId>,
    npcs: Vec<NpcId>,
    /// The events by script id, in the order first defined.
    order: Vec<String>,
    evs: HashMap<String, EventId>,
    ids: HashMap<EventId, String>,
}

struct St {
    out: Out,
    table: RefCell<Table>,
}

impl St {
    fn say(&self, line: String) {
        self.out.borrow_mut().push(line);
    }

    fn ev(&self, id: &str) -> EventId {
        self.table.borrow().evs[id]
    }

    fn name(&self, e: EventId) -> String {
        self.table.borrow().ids[&e].clone()
    }
}

struct Ev {
    id: String,
    runs: Vec<String>,
    n: usize,
    st: Rc<St>,
}

impl Body for Ev {
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        self.st.say(format!("run {}", self.id));
        let acts = self.runs[self.n.min(self.runs.len() - 1)].clone();
        self.n += 1;
        for a in acts.split(',') {
            if !a.is_empty() && a != "nop" {
                let a: Vec<&str> = a.split(':').filter(|s| !s.is_empty()).collect();
                exec(world, &self.st, &a)?;
            }
        }
        Ok(())
    }
}

/// An overridden `stop()`: the line, then its operations, inside the stop.
struct StopEv {
    id: String,
    stops: String,
    st: Rc<St>,
}

impl Stopper for StopEv {
    fn stopped(&mut self, world: &mut GameWorld) {
        self.st.say(format!("stopped {}", self.id));
        for a in self.stops.clone().split(',') {
            if !a.is_empty() && a != "nop" {
                let a: Vec<&str> = a.split(':').filter(|s| !s.is_empty()).collect();
                exec(world, &self.st, &a).expect("a stop throws nothing");
            }
        }
    }
}

fn live(world: &GameWorld, e: EventId) -> bool {
    match world.events.get(e).and_then(GameEvent::owner) {
        Some(MobRef::Player(p)) => world.membership_live(p),
        _ => true,
    }
}

fn exec(world: &mut GameWorld, st: &Rc<St>, a: &[&str]) -> Result<(), Fault> {
    match a[0] {
        "new" => {
            world.not_built = Mode::Stop;
            world.events = EventStore::default();
            let mut t = st.table.borrow_mut();
            let npcs = std::mem::take(&mut t.npcs);
            *t = Table::default();
            t.npcs = npcs;
            for k in 0..4 {
                let p = world.make_player(Player::new(format!("player{k}"), 1000 + k, 18, 14));
                world.hold_player(p);
                t.players.push(p);
            }
            if t.npcs.is_empty() {
                for k in 0..4 {
                    let n = world.new_npc(NpcLoc {
                        id: 1,
                        start_x: 100 + k,
                        start_y: 500,
                        min_x: 90,
                        max_x: 110,
                        min_y: 490,
                        max_y: 510,
                    });
                    world.npc_mut(n).index = k;
                    t.npcs.push(n);
                }
            }
            drop(t);
            st.say("new".to_string());
        }
        "ev" | "evs" => {
            let mut t = st.table.borrow_mut();
            let owner = match a[2].as_bytes()[0] {
                b'-' => None,
                b'p' => Some(MobRef::Player(t.players[a[2][1..].parse::<usize>().unwrap()])),
                _ => Some(MobRef::Npc(t.npcs[a[2][1..].parse::<usize>().unwrap()])),
            };
            let dedup = match a[4] {
                "ALLOW_MULTIPLE" => Dedup::AllowMultiple,
                "ONE_PER_MOB" => Dedup::OnePerMob,
                _ => Dedup::OnePerServer,
            };
            let body =
                Ev { id: a[1].to_string(), runs: a[6].split('|').map(str::to_string).collect(), n: 0, st: st.clone() };
            let mut event = GameEvent::new(owner, a[3], dedup, a[5].parse().unwrap(), Box::new(body));
            if let Some(MobRef::Player(p)) = owner {
                event = event.of_player(world.player(p).username_hash);
            }
            if a[0] == "evs" {
                event =
                    event.on_stop(Box::new(StopEv { id: a[1].to_string(), stops: a[7].to_string(), st: st.clone() }));
            }
            let e = world.events.make(event);
            if !t.evs.contains_key(a[1]) {
                t.order.push(a[1].to_string());
            }
            t.evs.insert(a[1].to_string(), e);
            t.ids.insert(e, a[1].to_string());
        }
        "add" => {
            let added = world.add_made_event(st.ev(a[1]));
            st.say(format!("add {} {added}", a[1]));
        }
        "upd" => {
            let e = st.ev(a[1]);
            let live = live(world, e);
            let added = world.events.add_or_update(e, live);
            st.say(format!("upd {} {added}", a[1]));
        }
        "rm" => world.events.remove(st.ev(a[1])),
        "stop" => world.stop_event(st.ev(a[1])),
        "restart" => world.restart_event(st.ev(a[1])),
        "reset" => world.events.reset_countdown(st.ev(a[1])),
        "delay" => world.events.set_delay_ticks(st.ev(a[1]), a[2].parse().unwrap()),
        "throw" => {
            return Err(match a[1] {
                "rt" => Fault::new(Kind::Runtime, "java.lang.RuntimeException", Some("boom".to_string())),
                "err" => Fault::new(Kind::Error, "java.lang.Error", Some("bad".to_string())),
                _ => Fault::not_built("gap"),
            });
        }
        "pass" => match world.run_non_player_events() {
            Ok(()) => st.say("pass ok".to_string()),
            Err(f) => st.say(format!("pass threw {f}")),
        },
        "player" => {
            let p = st.table.borrow().players[a[1].parse::<usize>().unwrap()];
            match world.run_player_events(p) {
                Ok(()) => st.say("player ok".to_string()),
                Err(f) => st.say(format!("player threw {f}")),
            }
        }
        "cleanup" => world.events.cleanup(),
        "stopplayer" => {
            let p = st.table.borrow().players[a[1].parse::<usize>().unwrap()];
            world.stop_player_events(p);
        }
        "admit" => {
            let p = st.table.borrow().players[a[1].parse::<usize>().unwrap()];
            world.player_mut(p).membership.admitted().expect("a loaded player");
        }
        "gone" => {
            let p = st.table.borrow().players[a[1].parse::<usize>().unwrap()];
            world.player_mut(p).membership.ended();
        }
        "mode" => world.not_built = if a[1] == "stop" { Mode::Stop } else { Mode::Contain },
        "state" => {
            let mut line = String::from("tracked");
            for e in world.events.tracked() {
                line.push(' ');
                line.push_str(&st.name(e));
            }
            st.say(line);
            let players = st.table.borrow().players.clone();
            for (k, p) in players.iter().enumerate() {
                let mut line = format!("player {k}");
                for e in world.events.player_events(*p) {
                    line.push(' ');
                    line.push_str(&st.name(e));
                }
                st.say(line);
            }
            let order = st.table.borrow().order.clone();
            for id in order {
                let e = st.ev(&id);
                let ev = world.events.get(e).expect("held");
                st.say(format!(
                    "  {id} running={} left={} ran={} delay={} contains={}",
                    ev.running(),
                    world.events.ticks_before_run(e).expect("held"),
                    ev.times_ran(),
                    ev.delay_ticks(),
                    world.events.contains(e)
                ));
            }
        }
        other => panic!("no such operation: {other}"),
    }
    Ok(())
}

fn replay(name: &str, script: &str, expected: &str, echo: bool) {
    let out: Out = Rc::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let st = Rc::new(St { out: out.clone(), table: RefCell::default() });
    for line in script.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if echo {
            st.say(format!("> {line}"));
        }
        let a: Vec<&str> = line.split(' ').collect();
        exec(&mut world, &st, &a).expect("only a run throws");
    }
    support::same(name, expected, &out.borrow());
}

#[test]
fn the_scenarios_run_as_on_the_java_store() {
    replay("events", include_str!("vectors/events.script"), include_str!("vectors/events.txt"), true);
}

#[test]
fn the_fuzzed_script_runs_as_on_the_java_store() {
    replay("events-fuzz", include_str!("vectors/events-fuzz.script"), include_str!("vectors/events-fuzz.txt"), true);
}

/// An event's own `stop()` runs inside the call that stops it, its run under way or not.
#[test]
fn a_stop_override_runs_inside_the_stop_as_on_the_java_store() {
    replay("events-stop", include_str!("vectors/events-stop.script"), include_str!("vectors/events-stop.txt"), true);
}

#[test]
fn the_fuzzed_stop_overrides_run_as_on_the_java_store() {
    replay(
        "events-stop-fuzz",
        include_str!("vectors/events-stop-fuzz.script"),
        include_str!("vectors/events-stop-fuzz.txt"),
        true,
    );
}

/// An audit file that keeps nothing.
struct NoAudit;

impl fastrsc_server::audit::audit_log::AuditFile for NoAudit {
    fn now(&self) -> i64 {
        0
    }
    fn hand(&self, _bytes: Vec<u8>, _lines: i32, _at: i64) -> i64 {
        0
    }
    fn handed(&self) -> i64 {
        0
    }
    fn end(&self) {}
}

/// An event's body that panics on its first run, and counts its runs.
struct Panics(Rc<std::cell::Cell<u32>>);

impl Body for Panics {
    fn run(&mut self, _id: EventId, _world: &mut GameWorld) -> Result<(), Fault> {
        self.0.set(self.0.get() + 1);
        if self.0.get() == 1 {
            panic!("a bug in the event");
        }
        Ok(())
    }
}

/// A panic that unwinds out of an event's run leaves the event as a run that returns does: its body back in it, so
/// it runs again at the next pass, and the audit log's scope let go.
#[test]
fn an_event_whose_run_panics_keeps_its_body_and_the_audit_scope_is_let_go() {
    let out = Out::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    world.audit = fastrsc_server::audit::audit_log::AuditLog::open(Box::new(NoAudit), 1, true);
    let p = world.make_player(Player::new("player0".to_string(), 1000, 18, 14));
    world.hold_player(p);
    let runs = Rc::new(std::cell::Cell::new(0));
    let event =
        GameEvent::new(Some(MobRef::Player(p)), "Panics", Dedup::AllowMultiple, 0, Box::new(Panics(runs.clone())))
            .of_player(world.player(p).username_hash);
    let e = world.events.make(event);
    assert!(world.add_made_event(e));
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| world.run_player_events(p)));
    assert!(unwound.is_err());
    assert!(world.audit.scope.is_none(), "the scope is let go as the panic unwinds");
    world.run_player_events(p).expect("the event runs again");
    assert_eq!(runs.get(), 2);
}
