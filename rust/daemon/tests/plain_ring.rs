//! A ring whose appearance is no morph's, wielded from the inventory on a world without the equipment tab, on the
//! world's game thread as it runs, its plugins installed: leaving the morph puts back what is wielded in the shown slots
//! and skips the ring's own slot, as the equipment tab's pass does, a deliberate deviation (design §2, U253). The
//! Default plugin's wield finishes, the ring stays wielded, the items wielded before and after it are shown, and the
//! equipment stats are sent. Needs the test data root (`FASTRSC_DATA_ROOT`).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use fastrsc_server::model::PlayerId;
use fastrsc_server::model::player::{Item, Player};
use fastrsc_server::net::Frame;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::generator::Generator;
use fastrsc_server::protocol::outbound::{EquipmentStats, Outbound};
use fastrsc_server::protocol::outbox::Outbox;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `ItemId.DWARVEN_RING`: wear slot 13, appearance 0 (ItemDefsCustom.json).
const DWARVEN_RING: i32 = 1320;
/// `ItemId.LARGE_IRON_HELMET`, wear slot 0 and appearance 14, and `IRON_SHORT_SWORD`, wear slot 4 and appearance 49.
const LARGE_IRON_HELMET: i32 = 6;
const LARGE_IRON_HELMET_APPEARANCE: i32 = 14;
const IRON_SHORT_SWORD: i32 = 1;
const IRON_SHORT_SWORD_APPEARANCE: i32 = 49;
/// `ITEM_EQUIP_FROM_INVENTORY` of the custom client, its inventory slot a short.
const EQUIP: i32 = 169;
const TICK: Duration = Duration::from_secs(120);

thread_local! {
    /// The equipment stats the player is sent, on the world's thread.
    static STATS: RefCell<Vec<EquipmentStats>> = const { RefCell::new(Vec::new()) };
}

/// The player's client: it keeps each equipment stats message and is sent nothing else.
struct Stats;

impl Generator for Stats {
    fn opcode(&self, _: &Outbound) -> i32 {
        -1
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, _: &Outbound, _: &mut Outbox) -> Result<bool, fastrsc_server::fault::Fault> {
        Ok(false)
    }

    fn send(&self, p: &Outbound, _: &mut Outbox) -> Result<(), fastrsc_server::fault::Fault> {
        if let Outbound::EquipmentStats(s) = p {
            STATS.with(|stats| stats.borrow_mut().push(s.clone()));
        }
        Ok(())
    }
}

#[test]
fn a_plain_ring_wielded_from_the_inventory_finishes_its_plugin_and_stays_wielded() {
    let Some(data_root) = common::data_root() else { return };
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plain-ring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&logs);
    let overrides: BTreeMap<String, String> = [
        ("server_port", "0"),
        ("server_name", "ringed"),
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
        conf: "uranium.conf".to_string(),
        overrides,
        log: Arc::new(ServerLog::open(&logs, "ringed").expect("the log")),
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

    // Wielded in the inventory before the ring, the helmet; after it, the sword. The ring is slot 1.
    let p: PlayerId = world
        .call(|server| {
            assert!(!server.world.config.custom.want_equipment_tab, "a world without the equipment tab");
            let w = &mut server.world;
            let prayers = w.image.definitions.prayers.len();
            let mut player = Player::new(
                "ringed".to_string(),
                fastrsc_server::protocol::names::username_to_hash("ringed"),
                w.skills.count(),
                prayers,
            );
            player.membership.admitted().expect("a loaded player");
            player.logged_in = true;
            // A loaded player's row carries its password: a save without one throws.
            player.password = Some(String::new());
            player.level.fill(10);
            player.max_level.fill(10);
            player.mob.x = 120;
            player.mob.y = 648;
            player.inventory.push(Item::new(LARGE_IRON_HELMET, 1, false, true));
            player.inventory.push(Item::new(DWARVEN_RING, 1, false, false));
            player.inventory.push(Item::new(IRON_SHORT_SWORD, 1, false, true));
            player.worn_items[0] = LARGE_IRON_HELMET_APPEARANCE;
            player.worn_items[4] = IRON_SHORT_SWORD_APPEARANCE;
            player.out.plain(Framing::U16, Rc::new(Stats));
            let p = w.make_player(player);
            w.hold_player(p);
            w.roster.put(&mut w.players, p, 0).expect("a free slot");
            w.regions.moved_player(&mut w.players, p);
            // Held by the account fence, as a login holds it: its saves are the fence's.
            server.logins.fence.loaded(&server.world, p).map_err(|e| e.to_string())?;
            server.logins.fence.admitted(&server.world, p).map_err(|e| e.to_string())?;
            // In the friend index, as a join puts it.
            fastrsc_server::player::friends::entered(&mut server.world, p).map_err(|e| e.to_string())?;
            Ok(p)
        })
        .expect("the player");
    assert_eq!(Ok(true), world.tick(TICK));
    world
        .call(move |server| {
            server.world.player_mut(p).incoming.push_back(Frame::read(EQUIP, vec![0, 1], 2, true));
            Ok(())
        })
        .expect("the wield sent");
    for _ in 0..3 {
        assert_eq!(Ok(true), world.tick(TICK), "the world ticks on");
    }

    let (worn, wielded, base, stats, now) = world
        .call(move |server| {
            let q = server.world.player(p);
            let wielded: Vec<(i32, bool)> = q.inventory.iter().map(|i| (i.id(), i.wielded())).collect();
            let now =
                fastrsc_server::login::world_entry::equipment_stats(&server.world, q).map_err(|e| e.to_string())?;
            let stats = STATS.with(|stats| stats.borrow().clone());
            Ok((q.worn_items, wielded, [q.head_sprite, q.body_sprite], stats, now))
        })
        .expect("the player's state");
    assert_eq!(
        vec![(LARGE_IRON_HELMET, true), (DWARVEN_RING, true), (IRON_SHORT_SWORD, true)],
        wielded,
        "all three wielded"
    );
    let mut shown = [0; 12];
    shown[0] = LARGE_IRON_HELMET_APPEARANCE;
    shown[1] = base[1];
    shown[2] = 3;
    shown[4] = IRON_SHORT_SWORD_APPEARANCE;
    assert_eq!(shown, worn[..12], "the helmet and the sword shown over the player's own body and legs");
    assert_eq!(vec![now], stats, "the equipment stats sent once, the plugin finished");

    let log = std::fs::read_to_string(world.log_file()).expect("the log");
    assert!(!log.contains("plugin threw"), "{log}");
    assert!(!log.contains("ALERT stopping the world"), "{log}");
    assert!(exits.lock().unwrap().is_empty(), "the world has not failed");
    world.close();
    let _ = std::fs::remove_dir_all(&logs);
}
