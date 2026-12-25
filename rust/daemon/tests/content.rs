//! The translated plugins against the Java server's own: tests/vectors/ContentVectors.java ran each packet script
//! with the content module of the server's jar in place of the core's triggers, and wrote every player's line and
//! what its outbox took as the client's bytes, what each script changed of its player and of the NPCs near by, and
//! the streams drawn. The same scripts run here over the registry of the translated plugins, and every line is
//! compared.

#[path = "../../server/tests/support/packet_run.rs"]
mod packet_run;
#[path = "../../server/tests/support/mod.rs"]
mod support;

use fastrsc_content_api::exec::{self, Listed};
use fastrsc_server::action::CoreTriggers;
use fastrsc_server::ops::ops_event::{EventSink, OpsEvent};
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};
use fastrsc_server::persist::staff_index::Entry;
use fastrsc_server::plugin_census;
use fastrsc_server::rng::purpose;
use fastrsc_server::social::GameLogs;
use fastrsc_server::staff::{Capability, StaffCommands, StaffRules};
use packet_run::Run;
use std::rc::Rc;
use support::Out;

/// `ContentVectors.content`: the registry over the data root's census, each class at the place the boot draws for
/// it, and the engine's own plugin classes. What the install logs is left out.
///
/// `content staff [key=value ...]`: the settings' keys, whose staff switches the world gets, as the server's boot
/// hands them over, and each staff row and staff line written out.
fn content(run: &mut Run, out: &Out, a: &[&str]) {
    let data_root = support::common::data_root().expect("the data root");
    let jar = std::fs::read(data_root.join("plugins.jar")).expect("the data root's plugins.jar");
    let census = plugin_census::instances(Some(jar)).expect("the census");
    let world = &mut run.world;
    let order = world.streams.stream(purpose::PLUGIN_ORDER, 0);
    let mut plugins = Vec::with_capacity(census.len());
    for i in census {
        let place =
            if i.triggers.is_empty() { 0 } else { 1 + world.streams.next_int_below(order, i32::MAX).expect("a draw") };
        plugins.push((i, place));
    }
    world.content = Rc::new(CoreTriggers { natives: fastrsc_server::player::commands::natives(false) });
    // The zone the generator's JVM ran in, its default, which a `java.util.Date` prints in (::time).
    world.zone = fastrsc_server::host::local_time::zone(Some("Europe/Amsterdam")).expect("the zone");
    if a.len() > 1 {
        let keys = a[2..].iter().map(|kv| kv.split_once('=').expect("key=value")).map(|(k, v)| (k.into(), v.into()));
        let raw = fastrsc_world::config::ConfSettings::new(keys.collect());
        world.staff_switches = StaffCommands::read(&raw).expect("the staff switches");
        world.social.game_logs = Some(Box::new(StaffRows(out.clone())));
        STAFF_LINES.with(|lines| *lines.borrow_mut() = Some(out.clone()));
        world.ops_events = std::sync::Arc::new(StaffLines);
    }
    let lines = out.borrow().len();
    exec::install(world, &Listed::of(&plugins), fastrsc_content::table::make, false).expect("the content installs");
    out.borrow_mut().truncate(lines);
    run.scripted = true;
}

thread_local! {
    /// Where [`StaffLines`] writes, the script's output: the world runs on the test's thread.
    static STAFF_LINES: std::cell::RefCell<Option<Out>> = const { std::cell::RefCell::new(None) };
}

/// The world's operator events, each staff line written out as the Java generator's sink writes it.
struct StaffLines;

impl EventSink for StaffLines {
    fn accept(&self, event: OpsEvent) {
        let OpsEvent::StaffCommand { world, group, player, x, y, command, .. } = event else { return };
        STAFF_LINES.with(|lines| {
            if let Some(out) = &*lines.borrow() {
                out.borrow_mut().push(format!("staffline {} {group} {player} {x},{y} {}", hex(&world), hex(&command)));
            }
        });
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The staff rows, each a line as the Java generator's tap writes it: the values as a Java list prints them.
struct StaffRows(Out);

impl GameLogs for StaffRows {
    fn add(&mut self, row: GameLogRow) {
        if row.table != Table::StaffCommands {
            return;
        }
        let values: Vec<String> = row
            .values
            .iter()
            .map(|v| match v {
                Value::Null => "null".to_string(),
                Value::Int(n) => n.to_string(),
                Value::Long(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Text(s) => s.clone(),
            })
            .collect();
        self.0.borrow_mut().push(format!(
            "staffrow {} {} {} {}",
            row.time,
            row.actor,
            row.target,
            hex(&format!("[{}]", values.join(", ")))
        ));
    }
}

fn replay(name: &str, script: &str, expected: &str) {
    replay_at(name, script, expected, None);
}

/// [`replay`], the world's monotonic clock `clock` where one is given, read from the content's install on.
fn replay_at(name: &str, script: &str, expected: &str, clock: Option<fn() -> i64>) {
    packet_run::replay_with(name, script, expected, &mut |run, out, a| match a[0] {
        "content" => {
            content(run, out, a);
            if let Some(clock) = clock {
                run.world.nano_clock = Some(clock);
                run.world.started_nanos = 0;
            }
            true
        }
        // `staffrules capability=group ...`: the world's staff rules, the defaults with these in their place.
        "staffrules" => {
            let min: Vec<(Capability, i32)> = a[1..]
                .iter()
                .map(|kv| kv.split_once('=').expect("capability=group"))
                .map(|(k, v)| (Capability::of_key(k).expect("a capability"), v.parse().expect("a group")))
                .collect();
            run.world.staff_rules = StaffRules::with(&min).expect("the staff rules");
            true
        }
        // `staffindex id name group`: a character of the staff index, the name's underscores its spaces.
        "staffindex" => {
            run.world.staff_index.put(Entry {
                id: a[1].parse().expect("an id"),
                username: a[2].replace('_', " "),
                group_id: a[3].parse().expect("a group"),
                banned: 0,
                login_ip: Some("0.0.0.0".to_string()),
                creation_ip: Some("0.0.0.0".to_string()),
                login_date: 0,
                total_level: 0,
                mute_expires: None,
                global_mute: None,
            });
            true
        }
        // `unregisterhook`: the world's `unregisterPlayer` as the server sets it, the script's players for its list: its
        // test and the request taken, then a line of the player, whether it was taken, its end and whether it is
        // unregistering. The logout that follows is the logout phase's, which a script does not run.
        "unregisterhook" => {
            let lines = out.clone();
            run.world.unregister_player = Rc::new(move |w, p| {
                let taken = fastrsc_server::game_server::unregister_taken(w, p);
                let player = w.player(p);
                lines.borrow_mut().push(format!(
                    "unregister p{} {taken} {} {}",
                    player.index,
                    player.logout_end().map_or("-", |e| e.db()),
                    player.unregistering
                ));
                Ok(())
            });
            true
        }
        _ => false,
    });
}

macro_rules! vectors {
    ($($(#[$attribute:meta])* $test:ident: $name:literal,)*) => {
        $(
            #[test]
            $(#[$attribute])*
            fn $test() {
                replay(
                    $name,
                    include_str!(concat!("../../server/tests/vectors/", $name, ".script")),
                    include_str!(concat!("../../server/tests/vectors/", $name, ".txt")),
                );
            }
        )*
    };
}

/// The staff commands' dispatch: a command turned off, one this server does not support, one refused, and the staff
/// row and staff line of each use.
#[test]
fn staff() {
    replay(
        "content-staff",
        include_str!("../../server/tests/vectors/content-staff.script"),
        include_str!("../../server/tests/vectors/content-staff.txt"),
    );
}

/// The staff rows of commands that run on to what the facade has not built. `::uptime` off lockstep answers from the
/// host's monotonic clock (PlayerModerator.java:1499-1507): the generator's JVM answered its own, 2 s after the world's
/// start, which the world's clock here stands at.
#[test]
fn staff_ran() {
    replay_at(
        "content-staff-ran",
        include_str!("../../server/tests/vectors/content-staff-ran.script"),
        include_str!("../../server/tests/vectors/content-staff-ran.txt"),
        Some(|| 2_000_000_000),
    );
}

/// The commands over clans and parties of a player in none, the tutorial's skip, possession, lain and the scenery
/// morph.
#[test]
fn seams() {
    replay(
        "content-seams",
        include_str!("../../server/tests/vectors/content-seams.script"),
        include_str!("../../server/tests/vectors/content-seams.txt"),
    );
}

/// The dwarf multicannon: its base set down, the stand, the barrels and the furnace added, firing and picking it up,
/// with the player on the cannon's own tile and beside it.
#[test]
fn cannon() {
    replay(
        "content-cannon",
        include_str!("../../server/tests/vectors/content-cannon.script"),
        include_str!("../../server/tests/vectors/content-cannon.txt"),
    );
}

/// The Dwarven ring, whose appearance is no morph's, wielded from the inventory on a world without the equipment tab:
/// leaving the morph skips the ring's own slot, a deliberate deviation (design §2, U253), so the wield's plugin
/// finishes and sends the equipment stats.
#[test]
fn morph_ring() {
    replay(
        "content-morph-ring",
        include_str!("../../server/tests/vectors/content-morph-ring.script"),
        include_str!("../../server/tests/vectors/content-morph-ring.txt"),
    );
}

vectors! {
    smoke: "content-smoke",
    unregister: "content-unregister",
    dialogue: "content-dialogue",
    rules: "content-rules",
    commands: "content-commands",
    teleports: "content-teleports",
    world: "content-world",
}
