//! A world's feed read in the process into the map hub (`MapFeed`, docs/2026-11-24-world-map.md §7.3): the feed's
//! binary frames applied to the hub's rows of the world, as its own reader reads them, and the players the hub's
//! viewers inspect watched. A deliberate deviation (design §2, D-map-link).

mod support;

use fastrsc_map::map_hub::MapHub;
use fastrsc_map::public_ids::PublicIds;
use fastrsc_map::view_scope::ViewScope;
use fastrsc_server::feed::map_feed::MapFeed;
use fastrsc_server::feed::world_feed::{DEFAULT_TICK_MS, Identity, WorldFeed};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::rng::Streams;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ROUND_KEYS: [i64; 4] = [0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321, 0x0bad_cafe_dead_beef, 42];

fn join(world: &mut GameWorld, name: &str, x: i32, y: i32) -> PlayerId {
    let skills = SkillTable::of(&world.config);
    let mut p = Player::new(name, fastrsc_server::protocol::names::username_to_hash(name), skills.count(), 0);
    p.mob.x = x;
    p.mob.y = y;
    p.logged_in = true;
    let id = world.make_player(p);
    world.hold_player(id);
    world.regions.moved_player(&mut world.players, id);
    world.roster_put(id).expect("a free index");
    id
}

/// The world's sample handed to the feed: what the game thread's cleanup does.
fn sample(world: &mut GameWorld, feed: &WorldFeed, tick: i64, players: &[PlayerId]) {
    let mut recorder = world.feed.take().expect("the recorder");
    assert!(recorder.begin(world, tick));
    for &p in players {
        recorder.player(world, p);
    }
    for i in 0..world.npc_count {
        let n = world.npcs[i];
        recorder.npc(world, i, n);
    }
    recorder.end(world);
    world.feed = Some(recorder);
    assert!(feed.step(), "a sample handed over");
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The feed's players are the hub's world's rows; a player the hub watches is watched in the feed, its details sent.
#[test]
fn the_feed_is_the_hubs_world_and_its_watch_the_feeds() {
    let Some(data_root) = support::common::data_root() else { return };
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &BTreeMap::new()).expect("the conf loads");
    let tick_ms = loaded.config.game.game_tick;
    let mut world = GameWorld::new(loaded.config, loaded.image, Streams::seeded(1), 0, tick_ms);
    let feed = Arc::new(WorldFeed::new(
        Identity { world: 1, realm: "radium".to_string(), name: "1".to_string(), interval: 1 },
        DEFAULT_TICK_MS,
        Arc::new(|_: &str| {}),
    ));
    world.feed = Some(Box::new(feed.recorder(&mut world)));
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = lines.clone();
    let hub = Arc::new(MapHub::new(
        ViewScope::Everything,
        PublicIds::new(ROUND_KEYS, 777),
        Arc::new(|| 1_000_000),
        Arc::new(move |l: &str| kept.lock().unwrap().push(l.to_string())),
    ));
    let mut map = MapFeed::new(feed.clone(), 1, hub.clone(), Arc::new(|_: &str| {}));
    assert_eq!(vec![1], hub.worlds());

    let alpha = join(&mut world, "Alpha", 120, 648);
    let bravo = join(&mut world, "Bravo", 122, 650);
    let players = [alpha, bravo];
    sample(&mut world, &feed, 100, &players);
    until("the hub's world holds both players", || hub.with_world(1, |w| w.count("players")) == Some(2));

    let key = i64::from(world.player(alpha).index);
    hub.with_world(1, |w| w.watch(&BTreeSet::from([key])));
    let mut tick = 101;
    until("Alpha's details are sent", || {
        world.player_mut(alpha).mob.x += if tick % 2 == 0 { 1 } else { -1 };
        world.player_mut(alpha).mob.has_moved = true;
        sample(&mut world, &feed, tick, &players);
        tick += 1;
        std::thread::sleep(Duration::from_millis(20));
        hub.with_world(1, |w| w.details(key).is_some()) == Some(true)
    });
    assert_eq!(Some(None), hub.with_world(1, |w| w.details(i64::from(world.player(bravo).index)).map(|_| ())));
    map.close();
    assert!(lines.lock().unwrap().is_empty(), "{:?}", lines.lock().unwrap());
}

/// A feed with nothing to read closes at once: its thread's wait for a frame is interrupted (MapFeed.java:88-97).
#[test]
fn an_idle_feed_closes_without_waiting_out_its_poll() {
    let feed = Arc::new(WorldFeed::new(
        Identity { world: 1, realm: "radium".to_string(), name: "1".to_string(), interval: 1 },
        DEFAULT_TICK_MS,
        Arc::new(|_: &str| {}),
    ));
    let hub = Arc::new(MapHub::new(
        ViewScope::Everything,
        PublicIds::new(ROUND_KEYS, 777),
        Arc::new(|| 1_000_000),
        Arc::new(|_: &str| {}),
    ));
    let mut map = MapFeed::new(feed, 1, hub, Arc::new(|_: &str| {}));
    std::thread::sleep(Duration::from_millis(50));
    let t = std::time::Instant::now();
    map.close();
    assert!(t.elapsed() < Duration::from_millis(200), "closed in {:?}", t.elapsed());
}
