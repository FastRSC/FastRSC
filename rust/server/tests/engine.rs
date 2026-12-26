//! The engine's parts a world without players never reaches in a golden run: the event store's order and its
//! stops, a taken ground item's return, an NPC's stat restoration, and the settings' refusals. Each expectation is
//! the Java server's rule, cited where the code makes it.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::event::{Body, Dedup, EventId, GameEvent, Stopper, WorldEvent};
use fastrsc_server::fault::Fault;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::npc::HITS;
use fastrsc_server::model::player::Player;
use fastrsc_server::model::shop::{CYCLE_TICKS, Shop, Stock};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, PlayerId};
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::not_built::Mode;
use fastrsc_server::npc::npc_stat_restore;
use fastrsc_server::plugin_census::{self, Instance};
use fastrsc_server::settings::Settings;
use fastrsc_server::tick::WallClock;
use fastrsc_world::config::ConfSettings;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

struct NoClock;

impl WallClock for NoClock {
    fn millis(&self) -> i64 {
        panic!("a world with a clock origin reads no host clock")
    }
}

fn boot(conf: &str) -> Option<GameServer> {
    let data_root = common::data_root()?;
    let mut overrides = BTreeMap::new();
    for (k, v) in [("lockstep", "true"), ("boot_seed", "7"), ("clock_origin", "1750000000000")] {
        overrides.insert(k.to_string(), v.to_string());
    }
    let overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    let loaded = fastrsc_server::boot::load(&data_root, conf, &overrides).expect("the conf loads");
    let host = Host {
        secret: [0; 16],
        wall: Box::new(NoClock),
        log: Box::new(NoLog),
        sanction_lists: Box::new(MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: None,
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    Some(GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots"))
}

type Ran = Rc<RefCell<Vec<String>>>;

fn noting(ran: &Ran, name: &'static str, delay: i64) -> GameEvent {
    let ran = ran.clone();
    WorldEvent::of(name, delay, move |_w: &mut GameWorld| {
        ran.borrow_mut().push(name.to_string());
        Ok(())
    })
}

/// An event that runs every `delay` ticks until stopped.
struct Repeating {
    ran: Ran,
    fails: Option<Fault>,
}

impl Body for Repeating {
    fn run(&mut self, _id: EventId, _world: &mut GameWorld) -> Result<(), Fault> {
        self.ran.borrow_mut().push("repeating".to_string());
        match self.fails.take() {
            Some(f) => Err(f),
            None => Ok(()),
        }
    }
}

struct NotesStop(Ran);

impl Stopper for NotesStop {
    fn stopped(&mut self, _world: &mut GameWorld) {
        self.0.borrow_mut().push("stopped".to_string());
    }
}

#[test]
fn events_run_in_insertion_order_once_their_ticks_have_passed() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let ran: Ran = Rc::default();
    let w = &mut server.world;
    assert!(w.add_event(noting(&ran, "second tick", 2)));
    assert!(w.add_event(noting(&ran, "first", 0)));
    assert!(w.add_event(noting(&ran, "also first", 1)));
    // An event added in a pass is not in that pass's snapshot (GameTickEventStore.java:46-56).
    let inner = ran.clone();
    assert!(w.add_event(WorldEvent::of("adds one", 0, move |w: &mut GameWorld| {
        inner.borrow_mut().push("adds one".to_string());
        w.add_event(noting(&inner, "added in the pass", 0));
        Ok(())
    })));
    server.tick().expect("a tick");
    assert_eq!(*ran.borrow(), ["first", "also first", "adds one"]);
    ran.borrow_mut().clear();
    server.tick().expect("a tick");
    assert_eq!(*ran.borrow(), ["second tick", "added in the pass"]);
    // Each ran once and stopped itself: the cleanup took them out.
    assert!(server.world.events.tracked().is_empty());
}

#[test]
fn one_event_per_server_under_a_name_and_a_stopped_one_leaves_at_the_cleanup() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let ran: Ran = Rc::default();
    let w = &mut server.world;
    let event = |ran: &Ran| {
        GameEvent::new(None, "Only One", Dedup::OnePerServer, 3, Box::new(Repeating { ran: ran.clone(), fails: None }))
            .on_stop(Box::new(NotesStop(ran.clone())))
    };
    let first = w.events.make(event(&ran));
    assert!(w.add_made_event(first));
    assert!(!w.add_event(event(&ran)), "a second event of one key is refused");
    for _ in 0..7 {
        server.tick().expect("a tick");
    }
    // Counted down from its delay each time it ran: ticks 3 and 6 (GameTickEvent.java:43-65).
    assert_eq!(*ran.borrow(), ["repeating", "repeating"]);
    server.world.stop_event(first);
    assert_eq!(ran.borrow().last().map(String::as_str), Some("stopped"));
    // Until the cleanup its key holds the name.
    assert!(!server.world.add_event(event(&ran)));
    server.tick().expect("a tick");
    assert!(!server.world.events.contains(first));
    assert!(server.world.add_event(event(&ran)));
    server.world.events.release(first);
}

#[test]
fn an_event_that_throws_is_stopped_and_what_is_not_built_stops_the_tick() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let ran: Ran = Rc::default();
    let fails = Fault::illegal_state("a plugin's bug");
    let e = GameEvent::new(
        None,
        "Throws",
        Dedup::AllowMultiple,
        0,
        Box::new(Repeating { ran: ran.clone(), fails: Some(fails) }),
    )
    .on_stop(Box::new(NotesStop(ran.clone())));
    let id = server.world.events.make(e);
    assert!(server.world.add_made_event(id));
    server.tick().expect("a runtime exception is logged, and the tick goes on");
    assert_eq!(*ran.borrow(), ["repeating", "stopped"]);
    assert!(!server.world.events.running(id));
    assert!(!server.world.events.contains(id));

    let gap = |ran: &Ran| {
        let body = Repeating { ran: ran.clone(), fails: Some(Fault::not_built("a member not ported")) };
        GameEvent::new(None, "Not Built", Dedup::AllowMultiple, 0, Box::new(body))
            .on_stop(Box::new(NotesStop(ran.clone())))
    };
    assert_eq!(server.world.not_built, Mode::Stop, "a world with the test capability stops");
    assert!(server.world.add_event(gap(&ran)));
    let failed = server.tick().expect_err("the gap shows");
    assert_eq!(failed.to_string(), "java.lang.UnsupportedOperationException: a member not ported");

    // Live, it is contained: logged, the event stopped, the tick whole.
    let Some(mut live) = boot("uranium.conf") else { return };
    live.world.not_built = Mode::Contain;
    assert!(live.world.add_event(gap(&ran)));
    live.tick().expect("contained");
    assert!(live.world.events.tracked().is_empty());
}

#[test]
fn a_taken_world_spawn_comes_back_after_its_ticks() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let image = server.world.image.clone();
    let loc = *image.spawns.ground_items.iter().find(|l| l.respawn_time > 0).expect("a spawn that respawns");
    let before = server.world.ground.count();
    let item = *server
        .world
        .ground
        .at(loc.x, loc.y)
        .iter()
        .find(|i| server.world.ground.get(**i).id == loc.id)
        .expect("the spawn");
    let ticks = server.world.item_respawn_ticks(&loc);
    assert!(ticks >= 1);
    server.world.unregister_item(item);
    assert!(server.world.ground.get(item).removed);
    assert_eq!(server.world.ground.count(), before - 1);
    // The event's first visit is the next pass: it runs on the pass its count reaches zero.
    for _ in 0..ticks - 1 {
        server.tick().expect("a tick");
        assert_eq!(server.world.ground.count(), before - 1);
    }
    server.tick().expect("a tick");
    assert_eq!(server.world.ground.count(), before);
    let back = *server
        .world
        .ground
        .at(loc.x, loc.y)
        .iter()
        .find(|i| server.world.ground.get(**i).id == loc.id)
        .expect("the spawn");
    assert_ne!(back, item, "a new item, not the taken one");
}

/// The player whose run shuffled, and the order the shuffle left.
type Shuffled = Rc<RefCell<Option<(i32, Vec<i32>)>>>;

/// A player's event that notes each run, and on the first run of any of them shuffles the PID order, noting where the
/// pass stood in the order and the order the shuffle left.
struct ShufflesOnce {
    pid: i32,
    runs: Rc<RefCell<Vec<i32>>>,
    shuffled: Shuffled,
}

impl Body for ShufflesOnce {
    fn run(&mut self, _id: EventId, w: &mut GameWorld) -> Result<(), Fault> {
        self.runs.borrow_mut().push(self.pid);
        if self.shuffled.borrow().is_none() {
            w.pid.shuffle(&mut w.streams);
            *self.shuffled.borrow_mut() = Some((self.pid, w.pid.order().to_vec()));
        }
        Ok(())
    }
}

#[test]
fn a_shuffle_in_a_players_turn_orders_the_rest_of_the_pass() {
    let Some(mut server) = boot("uranium.conf") else { return };
    assert!(server.world.shuffle_pid_order);
    let runs: Rc<RefCell<Vec<i32>>> = Rc::default();
    let shuffled: Shuffled = Rc::default();
    let count = 40;
    let prayers = server.world.image.definitions.prayers.len();
    for k in 0..count {
        let w = &mut server.world;
        let mut q = Player::new(format!("p{k}"), 500 + i64::from(k), w.skills.count(), prayers);
        q.mob.x = 120 + k;
        q.mob.y = 650;
        q.membership.admitted().expect("a loaded player");
        q.logged_in = true;
        let p: PlayerId = w.make_player(q);
        server.logins.fence.loaded(&server.world, p).expect("not fenced yet");
        let w = &mut server.world;
        w.hold_player(p);
        server.logins.fence.admitted(w, p).expect("fenced");
        w.roster.put(&mut w.players, p, k as usize).expect("a free slot");
        w.regions.moved_player(&mut w.players, p);
        fastrsc_server::player::friends::entered(w, p).expect("in the friend index");
        let body = ShufflesOnce { pid: k, runs: runs.clone(), shuffled: shuffled.clone() };
        assert!(w.add_event(GameEvent::new(Some(MobRef::Player(p)), "notes", Dedup::AllowMultiple, 1, Box::new(body))));
    }
    let before = server.world.pid.order().to_vec();
    server.tick().expect("a tick");
    let (by, after) = shuffled.borrow().clone().expect("a shuffle in the pass");
    let at = |order: &[i32], pid: i32| order.iter().position(|o| *o == pid).expect("every slot");
    // GameServer.java:1539-1544 reads each slot of the order as the pass reaches it: the players before the shuffle
    // in the old order, then those after its place in the new one.
    let cut = at(&before, by);
    for k in 0..count {
        let expected = usize::from(at(&before, k) <= cut) + usize::from(at(&after, k) > cut);
        let got = runs.borrow().iter().filter(|r| **r == k).count();
        assert_eq!(got, expected, "player {k}'s runs");
    }
}

#[test]
fn an_npcs_hits_come_back_a_point_each_cycle() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let (index, id): (usize, NpcId) = (0..server.world.npc_count)
        .find_map(|i| {
            server.world.npcs[i]
                .filter(|n| server.world.npc(*n).max_level[HITS] > 5 && !server.world.npc(*n).mob.removed)
                .map(|n| (i, n))
        })
        .expect("an NPC with hits");
    let _ = index;
    let period = npc_stat_restore::hits_period(server.world.npc(id).id);
    let max = server.world.npc(id).max_level[HITS];
    server.world.npc_mut(id).level[HITS] = max - 2;
    let mut restored_at = Vec::new();
    for t in 0..period * 2 + 2 {
        let was = server.world.npc(id).level[HITS];
        server.tick().expect("a tick");
        if server.world.npc(id).level[HITS] != was {
            restored_at.push(t);
        }
    }
    // A tick into each cycle of the NPC's own, counted from its spawn (StatRestorationEvent.java:79-83).
    assert_eq!(restored_at, [1, period + 1]);
    assert_eq!(server.world.npc(id).level[HITS], max);
    assert_eq!(server.world.npc(id).mob.opponent, None::<MobRef>);
}

#[test]
fn a_shop_on_the_cycle_restocks_on_the_tick_each_cycle_ends() {
    let Some(mut server) = boot("uranium.conf") else { return };
    let mut shop = Shop::new(false, 30000, 100, 60, 3, vec![Stock::new(1, 5)]);
    shop.set_on_cycle(&[1]).expect("a period for the base item");
    let at = server.world.register_shop(shop);
    server.world.shops[at].remove_shop_item(1, 2);
    let mut restocked_at = Vec::new();
    for _ in 0..2 * CYCLE_TICKS {
        let (was, running) = (server.world.shops[at].get_item_count(1), server.world.ticks_run());
        server.tick().expect("a tick");
        if server.world.shops[at].get_item_count(1) != was {
            restocked_at.push(running);
        }
    }
    // The world's shop cycle, a deliberate deviation (design §2, U243): on every CYCLE_TICKS-th tick run.
    assert_eq!(restocked_at.iter().map(|t| t % CYCLE_TICKS).collect::<Vec<_>>(), [0, 0]);
    assert_eq!(server.world.shops[at].get_item_count(1), 5);
}

fn settings(pairs: &[(&str, &str)]) -> Result<Settings, String> {
    let map: BTreeMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    Settings::read(&ConfSettings::new(map), 640).map_err(|e| e.to_string())
}

#[test]
fn the_settings_refuse_what_the_java_server_refuses() {
    assert_eq!(
        settings(&[("lockstep", "true")]).unwrap_err(),
        "lockstep, boot_seed, clock_origin and duration_tick need test_capability"
    );
    assert_eq!(settings(&[("digest", "true")]).unwrap_err(), "digest needs test_capability");
    assert_eq!(settings(&[("npc_sleep", "false")]).unwrap_err(), "npc_sleep needs test_capability");
    assert_eq!(
        settings(&[("test_capability", "true"), ("digest", "Yes")]).unwrap_err(),
        "digest is true or false, not yes"
    );
    assert_eq!(settings(&[("not_built", "halt")]).unwrap_err(), "not_built is stop or contain, not halt");
    assert_eq!(settings(&[("respawn_population", "1")]).unwrap_err(), "respawn_population is 0, or 2 or more, not 1");
    assert_eq!(settings(&[("item_respawn_percent", "0")]).unwrap_err(), "item_respawn_percent is 1 or more, not 0");
    let live = settings(&[]).expect("no key is needed");
    assert!(
        !live.digest && live.not_built == Mode::Contain && live.duration_tick == 640 && live.respawn_population == 1000
    );
    let test = settings(&[("test_capability", "true"), ("boot_seed", "-5"), ("duration_tick", "420")]).expect("reads");
    assert!(test.digest && test.not_built == Mode::Stop && test.boot_seed == Some(-5) && test.duration_tick == 420);
}

/// The retired `uncapped_experience` is refused where it disagrees with `want_experience_cap`, and taken where it agrees
/// (SettingsTest.java:75-87).
#[test]
fn the_retired_uncapped_experience_key_is_refused_where_it_disagrees() {
    for (uncapped, cap) in [("true", Some("true")), ("false", Some("false")), ("false", None)] {
        let mut pairs = vec![("uncapped_experience", uncapped)];
        pairs.extend(cap.map(|c| ("want_experience_cap", c)));
        let e = settings(&pairs).err().unwrap_or_else(|| panic!("{pairs:?}: taken"));
        assert!(e.starts_with("uncapped_experience is gone") && e.contains("want_experience_cap"), "{e}");
    }
    for pairs in [
        &[("uncapped_experience", "true"), ("want_experience_cap", "false")][..],
        &[("uncapped_experience", "TRUE")],
        &[("uncapped_experience", "false"), ("want_experience_cap", "true")],
    ] {
        assert!(settings(pairs).is_ok(), "{pairs:?}");
    }
}

#[test]
fn a_census_reads_back_what_it_wrote() {
    let instances = vec![
        Instance {
            name: "com.openrsc.server.plugins.authentic.npcs.Shop".to_string(),
            triggers: ["OpNpcTrigger", "TalkNpcTrigger"].iter().map(|s| s.to_string()).collect(),
            registers: false,
        },
        Instance {
            name: "com.openrsc.server.plugins.authentic.quests.Quest".to_string(),
            triggers: Default::default(),
            registers: true,
        },
    ];
    let text = plugin_census::text(&instances);
    assert_eq!(
        text,
        "com.openrsc.server.plugins.authentic.npcs.Shop\t0\tOpNpcTrigger,TalkNpcTrigger\ncom.openrsc.server.plugins.authentic.quests.Quest\t1\t\n"
    );
    assert_eq!(plugin_census::parse(&text).expect("parses"), instances);
    assert_eq!(plugin_census::parse("no tabs").unwrap_err(), "not a census line: no tabs");
}
