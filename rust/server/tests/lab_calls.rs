//! The bot lab's calls on the world's NPCs and its players' looks, each made between ticks, as the Java server's
//! `LabCallsLiveTest` makes them: a spawn as `::spawnnpc`'s, an NPC's kill as a death to no player's hand and its
//! respawn as its event's, each player's look as the world feed shows it, and what the calls made shown at once. Only
//! under the test capability.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::GameServer;
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::{NpcId, Player, PlayerId};
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::memory::MemoryStore;
use fastrsc_server::tick::WallClock;
use std::collections::BTreeMap;
use std::sync::Arc;

const MUGGER: i32 = 21;

/// The host's clock, still.
struct Still;

impl WallClock for Still {
    fn millis(&self) -> i64 {
        1_750_000_000_000
    }
}

fn boot(test_capability: bool) -> Option<GameServer> {
    let data_root = common::data_root()?;
    let mut overrides = BTreeMap::new();
    // The lockstep, the seed and the clock origin need the test capability.
    if test_capability {
        for (k, v) in [("lockstep", "true"), ("boot_seed", "1"), ("clock_origin", "1750000000000")] {
            overrides.insert(k.to_string(), v.to_string());
        }
    }
    let mut overrides = fastrsc_server::boot::embedded_overrides(1, &overrides);
    overrides.insert("test_capability".to_string(), test_capability.to_string());
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
    let host = Host {
        secret: [0; 16],
        wall: Box::new(Still),
        log: Box::new(NoLog),
        sanction_lists: Box::new(MemoryLists::default()),
        keys: loaded.keys,
        june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
        stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
        zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
        session_id_timers: None,
        store: Some(Arc::new(MemoryStore::new())),
        jag_words: fastrsc_server::protocol::JagWords::of(None, None),
    };
    Some(GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host).expect("the world boots"))
}

/// A player loaded and logged in at 120,648, its account fenced, in its region, the world list and the friend index.
fn labbot(server: &mut GameServer) -> PlayerId {
    let hash = fastrsc_server::protocol::names::username_to_hash("labbot");
    let mut player = Player::new("labbot", hash, server.world.skills.count(), 14);
    player.membership.admitted().expect("a loaded player");
    player.logged_in = true;
    // A loaded player's row carries its password: a save without one throws.
    player.password = Some(String::new());
    player.level.fill(10);
    player.max_level.fill(10);
    player.mob.x = 120;
    player.mob.y = 648;
    let p = server.world.make_player(player);
    server.logins.fence.loaded(&server.world, p).expect("not fenced yet");
    server.world.hold_player(p);
    server.logins.fence.admitted(&server.world, p).expect("fenced");
    server.world.regions.moved_player(&mut server.world.players, p);
    server.world.roster_put(p).expect("a free slot");
    fastrsc_server::player::friends::entered(&mut server.world, p).expect("in the friend index");
    p
}

fn npcs(server: &GameServer, keep: impl Fn(&fastrsc_server::model::Npc) -> bool) -> Option<NpcId> {
    (0..server.world.npc_count).filter_map(|i| server.world.npcs[i]).find(|&n| keep(server.world.npc(n)))
}

fn tracked(server: &GameServer, name: &str, running: bool) -> bool {
    server
        .world
        .events
        .tracked()
        .into_iter()
        .any(|e| server.world.events.get(e).is_some_and(|e| e.name() == name && (!running || e.running())))
}

#[test]
fn each_call_is_made_between_ticks() {
    let Some(mut server) = boot(true) else { return };
    let p = labbot(&mut server);
    server.tick().expect("a tick");

    let looks = server.lab_looks().expect("the looks");
    let index = server.world.player(p).index;
    let (look, worn) = fastrsc_server::feed::FeedRecorder::shown(&server.world, p).expect("the look shown");
    let worn = worn.map_or("null".to_string(), |w| format!("\"{w}\""));
    assert_eq!(format!("[{{\"index\":{index},\"look\":\"{look}\",\"worn\":{worn}}}]"), looks);
    let token = look.split_once('|').expect("the look's two parts");
    assert_eq!((12, 4), (token.0.split(',').count(), token.1.split(',').count()), "{look}");

    assert_eq!("{}", server.lab_spawn_npc(MUGGER, 125, 651, 1, 5).expect("a spawn"));
    let mugger = npcs(&server, |n| n.id == MUGGER && n.loc.start_x == 125 && n.loc.start_y == 651).expect("spawned");
    let n = server.world.npc(mugger);
    assert!(!n.should_respawn, "never respawns");
    assert_eq!([124, 126, 650, 652], [n.loc.min_x, n.loc.max_x, n.loc.min_y, n.loc.max_y], "wanders within the radius");
    assert!(tracked(&server, "Spawn NPC Command", false), "its removal waits");
    assert!(server.lab_spawn_npc(-1, 125, 651, 1, 5).expect("a refusal").starts_with("{\"refused\":"), "no such NPC");
    assert!(server.lab_spawn_npc(MUGGER, 125, 651, -1, 5).expect("a refusal").starts_with("{\"refused\":"));

    // Shown at once: the player's view takes the NPC spawned between the ticks.
    assert!(!server.world.player(p).view.sees_npc(mugger), "not yet shown");
    server.lab_show().expect("shown");
    assert!(server.world.player(p).view.sees_npc(mugger), "shown at once");

    // An NPC killed by no one's hand: gone, nothing dropped, its respawn counting down; then back at once.
    let man = npcs(&server, |n| {
        n.should_respawn
            && server.world.image.definitions.npc(n.id).is_some_and(|d| d.respawn_time > 0)
            && !n.mob.killed
            && !n.mob.removed
    })
    .expect("an NPC that respawns");
    let (index, id, sx, sy) = {
        let n = server.world.npc(man);
        (n.index, n.id, n.loc.start_x, n.loc.start_y)
    };
    let (x, y) = (server.world.npc(man).mob.x, server.world.npc(man).mob.y);
    let ground_before = server.world.ground.at(x, y).len();
    assert_eq!("[]", server.lab_respawns().expect("the respawns"), "none waiting");
    assert_eq!("{}", server.lab_kill_npc(index).expect("a kill"));
    let n = server.world.npc(man);
    assert!(n.mob.killed && n.mob.removed && n.respawning, "removed, waiting to respawn");
    assert_eq!(ground_before, server.world.ground.at(x, y).len(), "nothing dropped");
    let waiting = server.lab_respawns().expect("the respawns");
    let head = format!("[{{\"index\":{index},\"id\":{id},\"x\":{sx},\"y\":{sy},\"ticks\":");
    assert!(waiting.starts_with(&head), "{waiting}");
    assert!(server.lab_kill_npc(index).expect("a refusal").starts_with("{\"refused\":"), "dead already");
    server.tick().expect("a tick");
    assert_eq!("{}", server.lab_respawn_npc(index).expect("a respawn"));
    let n = server.world.npc(man);
    assert_eq!((false, false, false, sx, sy), (n.mob.killed, n.mob.removed, n.respawning, n.mob.x, n.mob.y));
    assert_eq!("[]", server.lab_respawns().expect("the respawns"), "none waiting once back");
    assert!(!tracked(&server, "Respawn NPC", true), "its respawn's event stopped");
    assert!(server.lab_respawn_npc(index).expect("a refusal").starts_with("{\"refused\":"), "alive");
    assert!(server.lab_kill_npc(-1).expect("a refusal").starts_with("{\"refused\":"), "no NPC there");
}

#[test]
fn a_world_without_the_test_capability_takes_no_call() {
    let Some(mut server) = boot(false) else { return };
    assert!(server.lab_spawn_npc(MUGGER, 125, 651, 1, 5).is_err());
    assert!(server.lab_kill_npc(0).is_err());
    assert!(server.lab_respawn_npc(0).is_err());
    assert!(server.lab_respawns().is_err());
    assert!(server.lab_looks().is_err());
    assert!(server.lab_show().is_err());
}
