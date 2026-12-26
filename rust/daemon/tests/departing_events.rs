//! An event a player's script made runs on after the player has left the world, on the world's game thread as it
//! runs, its plugins installed: the fires players light burn out into ashes on the tiles they were lit on
//! (Firemaking.java:191-203), though every one of them logged out, alone or many in one tick, and their objects
//! were taken back. What the event lays is still the player's to have left (`GameTickEvent.madeFor`), as Java's
//! field keeps the player's object. Needs the test data root (`FASTRSC_DATA_ROOT`).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_java::SplittableRandom;
use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use fastrsc_server::model::PlayerId;
use fastrsc_server::model::player::player::Force;
use fastrsc_server::model::player::{Item, Player};
use fastrsc_server::net::Frame;
use fastrsc_server::persist::login_history::End;
use fastrsc_server::persist::new_character::NewCharacter;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::generator::Generator;
use fastrsc_server::protocol::outbound::Outbound;
use fastrsc_server::protocol::outbox::Outbox;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TINDERBOX: i32 = 166;
const LOGS: i32 = 14;
const ASHES: i32 = 181;
const FIRE: i32 = 97;
const FIREMAKING: usize = 11;
/// `GROUND_ITEM_USE_ITEM` of the custom client: the item's tile, the inventory slot, the item's id, shorts each.
const USE_ON_GROUND_ITEM: i32 = 53;
const TICK: Duration = Duration::from_secs(120);
/// Longer than any log burns for (FiremakingDef's lengths), in ticks of 640 ms.
const BURN: usize = 600;

/// A client that is sent nothing: the test reads the world.
struct Mute;

impl Generator for Mute {
    fn opcode(&self, _: &Outbound) -> i32 {
        -1
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, _: &Outbound, _: &mut Outbox) -> Result<bool, fastrsc_server::fault::Fault> {
        Ok(false)
    }

    fn send(&self, _: &Outbound, _: &mut Outbox) -> Result<(), fastrsc_server::fault::Fault> {
        Ok(())
    }
}

struct Live {
    world: WorldThread,
    exits: Arc<Mutex<Vec<i32>>>,
    logs: PathBuf,
}

/// A lockstep world of `rsccabbage.conf` (custom firemaking, as kimchi's), its plugins installed.
fn boot(name: &str) -> Option<Live> {
    let data_root = common::data_root()?;
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("departing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&logs);
    let overrides: BTreeMap<String, String> = [
        ("server_port", "0"),
        ("server_name", name),
        ("test_capability", "true"),
        ("lockstep", "true"),
        ("boot_seed", "1"),
        ("clock_origin", "1750000000000"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let exits: Arc<Mutex<Vec<i32>>> = Arc::default();
    let exited = exits.clone();
    let world = WorldThread::start(Boot {
        data_root,
        conf: "rsccabbage.conf".to_string(),
        overrides,
        log: Arc::new(ServerLog::open(&logs, name).expect("the log")),
        process: Arc::new(countdown::Process::default()),
        exit: Some(Arc::new(move |status| exited.lock().unwrap().push(status))),
        zone: Some("UTC".to_string()),
        content: Some(fastrsc_daemon::content::installer()),
        engines: None,
        engine_hub: None,
        hosted_owners: None,
        bot_host: None,
    })
    .expect("the world boots");
    Some(Live { world, exits, logs })
}

/// A player as a login and its join leave it, in slot `k` at `(x, y)`: its row in the store, its account fenced, in
/// its region and the world list; a tinderbox in its pack and logs at its feet, which it uses the tinderbox on.
fn lights(server: &mut fastrsc_server::GameServer, k: usize, x: i32, y: i32) -> Result<PlayerId, String> {
    let name = format!("burner{k}");
    let hash = fastrsc_server::protocol::names::username_to_hash(&name);
    let skills = server.world.skills.count();
    let row = server
        .logins
        .store()
        .create(NewCharacter {
            username: name.clone(),
            password: String::new(),
            creation_ip: "127.0.0.1".to_string(),
            last_ip: "127.0.0.1".to_string(),
            group_id: 10,
            x,
            y,
            created_at: 0,
            last_login: 0,
            level: vec![10; skills],
            xp: vec![0; skills],
        })
        .take()
        .ok_or("made at once")?
        .map_err(|e| e.to_string())?;
    let w = &mut server.world;
    let prayers = w.image.definitions.prayers.len();
    let mut q = Player::new(name, hash, skills, prayers);
    q.set_database_id(row.id);
    let now = w.game_time();
    q.session_start = now;
    q.last_exchange_time = now;
    q.last_client_activity = now;
    q.last_save_time = now;
    q.last_timed_event = now;
    q.last_moved = now;
    q.password = Some(String::new());
    q.membership.admitted().map_err(|e| e.to_string())?;
    q.logged_in = true;
    q.level.fill(10);
    q.max_level.fill(10);
    q.level[FIREMAKING] = 99;
    q.max_level[FIREMAKING] = 99;
    q.mob.x = x;
    q.mob.y = y;
    q.inventory.push(Item::new(TINDERBOX, 1, false, false));
    q.out.plain(Framing::U16, Rc::new(Mute));
    let p = w.make_player(q);
    server.logins.fence.loaded(&server.world, p).map_err(|e| e.to_string())?;
    server.world.hold_player(p);
    server.logins.fence.admitted(&server.world, p).map_err(|e| e.to_string())?;
    let w = &mut server.world;
    w.regions.moved_player(&mut w.players, p);
    w.roster.put(&mut w.players, p, k).map_err(|e| e.to_string())?;
    fastrsc_server::player::friends::entered(w, p).map_err(|e| e.to_string())?;
    w.drop_item(LOGS, 1, false, Some(p), x, y, false, 150);
    let mut payload = Vec::new();
    for v in [x, y, 0, LOGS] {
        payload.extend_from_slice(&(v as u16).to_be_bytes());
    }
    w.player_mut(p).incoming.push_back(Frame::read(USE_ON_GROUND_ITEM, payload, 8, true));
    Ok(p)
}

/// The scenery at `(x, y)`'s id, none for none.
fn scenery(server: &fastrsc_server::GameServer, x: i32, y: i32) -> Option<i32> {
    let w = &server.world;
    w.scenery_changes.scenery_at(&w.regions, x, y).map(|o| w.scenery_changes.get(o).id())
}

fn tick(live: &Live) {
    assert_eq!(Ok(true), live.world.tick(TICK), "the world ticks on");
    assert!(live.exits.lock().unwrap().is_empty(), "the world has not failed");
}

/// `n` players light fires, each on a tile of its own; they log out, in `waves` ticks apart (one wave: all in one
/// tick), as soon as their fires are lit, and are taken back while the fires burn. Every fire burns out into ashes,
/// and nothing of a player outlives its fire.
fn burn_and_leave(name: &str, n: usize, waves: &[usize]) {
    let Some(live) = boot(name) else { return };
    let tiles: Vec<(i32, i32)> = live.world.call(move |server| Ok(field(server, n))).expect("the tiles");
    let lit = tiles.clone();
    let players: Vec<PlayerId> = live
        .world
        .call(move |server| lit.iter().enumerate().map(|(k, &(x, y))| lights(server, k, x, y)).collect())
        .expect("the players");
    let mut burning = false;
    for _ in 0..30 {
        tick(&live);
        let at = tiles.clone();
        burning = live
            .world
            .call(move |server| Ok(at.iter().all(|&(x, y)| scenery(server, x, y) == Some(FIRE))))
            .expect("the fires");
        if burning {
            break;
        }
    }
    assert!(burning, "every player has lit its fire");

    let mut from = 0;
    for &n in waves {
        let leaving: Vec<PlayerId> = players[from..from + n].to_vec();
        from += n;
        live.world
            .call(move |server| {
                for &p in &leaving {
                    server.world.player_mut(p).unregister_with(Force::Forced, Some(End::Logout), None);
                }
                Ok(())
            })
            .expect("the logouts");
        tick(&live);
    }
    assert_eq!(players.len(), from, "every player logs out");
    let gone = players.clone();
    let mut taken = false;
    for _ in 0..20 {
        tick(&live);
        let gone = gone.clone();
        taken = live.world.call(move |server| Ok(gone.iter().all(|&p| !server.world.has_player(p)))).unwrap();
        if taken {
            break;
        }
    }
    let at = tiles.clone();
    let burns =
        live.world.call(move |server| Ok(at.iter().any(|&(x, y)| scenery(server, x, y) == Some(FIRE)))).unwrap();
    assert!(burns, "the fires still burn once their players are gone");
    if !taken {
        let held = live.world.call(move |server| Ok(gone.iter().all(|&p| server.world.has_player(p)))).unwrap();
        assert!(held, "the fires hold their players' objects alike");
    }

    let at = tiles.clone();
    let mut out = false;
    for _ in 0..BURN {
        tick(&live);
        let at = at.clone();
        out = live.world.call(move |server| Ok(at.iter().all(|&(x, y)| scenery(server, x, y).is_none()))).unwrap();
        if out {
            break;
        }
    }
    assert!(out, "every fire has burnt out");
    let at = tiles.clone();
    let ashes = live
        .world
        .call(move |server| {
            let w = &server.world;
            Ok(at
                .iter()
                .map(|&(x, y)| w.ground.at(x, y).iter().filter(|g| w.ground.get(**g).id == ASHES).count())
                .collect::<Vec<_>>())
        })
        .unwrap();
    assert_eq!(vec![1; tiles.len()], ashes, "ashes where each fire burnt");
    tick(&live);
    let gone = players.clone();
    let left = live.world.call(move |server| Ok(gone.iter().filter(|&&p| server.world.has_player(p)).count())).unwrap();
    assert_eq!(0, left, "nothing of a player outlives its fire");
    let log = std::fs::read_to_string(live.world.log_file()).expect("the log");
    assert!(!log.contains("ALERT stopping the world"), "{log}");
    live.world.close();
    let _ = std::fs::remove_dir_all(&live.logs);
}

/// `n` tiles with no scenery on them, two apart, from (110, 646) on: a fire is lit on none other
/// (Firemaking.java:163-166).
fn field(server: &fastrsc_server::GameServer, n: usize) -> Vec<(i32, i32)> {
    let grid = (0..20).flat_map(|j| (0..12).map(move |i| (110 + 2 * i, 646 + 2 * j)));
    let tiles: Vec<(i32, i32)> = grid.filter(|&(x, y)| scenery(server, x, y).is_none()).take(n).collect();
    assert_eq!(n, tiles.len(), "tiles enough");
    tiles
}

#[test]
fn a_fire_its_player_logged_out_of_burns_out_into_ashes() {
    burn_and_leave("one-fire", 1, &[1]);
}

/// Radium's mass logout: many players leave in one tick, then the rest over the next few, their fires burning on.
#[test]
fn the_fires_of_a_mass_logout_burn_out_into_ashes() {
    let mut waves = vec![24];
    let mut rest = 40 - 24;
    let mut random = SplittableRandom::new(0x6669_7265);
    while rest > 0 {
        let n = (1 + random.next_int_bound(5) as usize).min(rest);
        waves.push(n);
        rest -= n;
    }
    burn_and_leave("mass-logout", 40, &waves);
}
