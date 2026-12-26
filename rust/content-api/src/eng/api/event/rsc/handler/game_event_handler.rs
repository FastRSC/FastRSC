//! `GameEventHandler` (event/rsc/handler/GameEventHandler.java): the world's event store as content sees it.

use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::event::rsc::handler::game_event_handler::GameEventHandler;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, Made};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::List;

/// `add` (GameEventHandler.java:23-28). An event added by work on the SQL lane waits for the work's end
/// (`SqlLane.added`). A stopped event the arena
/// has let go is taken as added: Java's store would hold it until its next cleanup.
pub fn game_event_handler_add(cx: &Cx, _this: GameEventHandler, event: Option<GameTickEvent>) -> Result<bool> {
    let made = event::made(cx, event.ok_or_else(Fault::null)?.0)?;
    let id = made.id();
    // An event the SQL lane's work adds waits for the work's end (GameEventHandler.java:20-25), what its run
    // reads kept until then.
    Ok(world(cx, |w| {
        if w.sql.added(id) {
            fastrsc_server::event::Listing::listed(&*made.lifetime, true);
            return true;
        }
        w.events.get(id).is_none() || w.add_made_event(id)
    }))
}

/// `getEvents` (GameEventHandler.java:91-99): the store's events content made, in insertion order.
pub fn game_event_handler_get_events(cx: &Cx, _this: GameEventHandler) -> Result<List<GameTickEvent>> {
    let made = world(cx, |w| {
        let tracked = w.events.tracked();
        tracked
            .into_iter()
            .filter_map(|id| w.events.get(id)?.shared()?.downcast::<Made>().ok())
            .map(|made| GameTickEvent(made.found()))
            .collect::<Vec<_>>()
    });
    Ok(List::from_vec(made))
}

/// `buildProfilingDebugInformation` (GameEventHandler.java:142-241, `::serverstats`): the tick's figures, then the
/// events by name, the most first, at most 15 in game. The store's events are counted as a cleanup counts them, so
/// a command lists them, a deliberate deviation (design §2, U93, U115). The last tick's time is the live tick's;
/// the phases, the events and the packets it does not time read 0. Where Java's fourth line has the JVM's threads
/// and heap, this has the process's threads, resident and virtual memory and CPU time, `-` for one the host does
/// not give, and none at all on a world with no host.
pub fn game_event_handler_build_profiling_debug_information(
    cx: &Cx,
    _this: GameEventHandler,
    for_in_game: bool,
) -> Result<String> {
    let shops = cx.content().registered.shops().len();
    let text = world(cx, |w| {
        let new_line = if for_in_game { "%" } else { "\r\n" };
        // In the order each name first comes, then the most first: a stable sort, as `List.sort` is.
        let mut counts: Vec<(String, i32)> = Vec::new();
        for id in w.events.tracked() {
            let Some(e) = w.events.get(id) else { continue };
            match counts.iter_mut().find(|(name, _)| name == e.name()) {
                Some((_, n)) => *n += 1,
                None => counts.push((e.name().to_string(), 1)),
            }
        }
        let count_all_events: i32 = counts.iter().map(|(_, n)| n).sum();
        counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut s = String::new();
        if !for_in_game {
            s.push_str(&format!("========================{new_line}"));
            s.push_str(&format!("===     Events       ==={new_line}"));
            s.push_str(&format!("========================{new_line}"));
        }
        for (idx, (name, n)) in counts.iter().enumerate() {
            if for_in_game && idx >= 15 {
                break;
            }
            s.push_str(&format!("{name} : 0ms : 0us : {n}{new_line}"));
        }
        if !for_in_game {
            s.push_str(&format!("========================{new_line}"));
            s.push_str(&format!("=== Incoming Packets ==={new_line}"));
            s.push_str(&format!("========================{new_line}"));
        }
        let npcs = w.npcs[..w.npc_count].iter().filter(|n| n.is_some()).count();
        let players = w.roster.by_index_now().len();
        let process = match w.process_figures {
            Some(read) => {
                let f = read();
                let bytes = |b: Option<i64>| b.map_or_else(|| "-".to_string(), format_bytes);
                format!(
                    "Threads: {}, Resident: {}, Virtual: {}, CPU: {}{new_line}",
                    f.threads.map_or_else(|| "-".to_string(), |t| t.to_string()),
                    bytes(f.resident_bytes),
                    bytes(f.virtual_bytes),
                    f.cpu_seconds.map_or_else(|| "-".to_string(), |c| format!("{c:.1}s")),
                )
            }
            None => String::new(),
        };
        let return_string = format!(
            "Tick: {}ms, Server: {}ms 0ms 0ms 0ms{new_line}Game Updater: 0ms 0ms 0ms 0ms 0ms 0ms 0ms {new_line}Events: \
             {count_all_events}, NPCs: {npcs}, Players: {players}, Shops: {shops}{new_line}{process}{s}",
            w.config.game.game_tick,
            w.last_tick_nanos / 1_000_000,
        );
        if !for_in_game {
            w.log(&return_string);
        }
        return_string
    });
    // `substring(0, 1999)`, in UTF-16 units.
    let mut units = 0;
    Ok(text
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 1999
        })
        .collect())
}

/// `DataConversions.formatBytes` (DataConversions.java:693-700): the bytes in the largest unit of 1024 that leaves
/// at least 1 of it, rounded half to even with no decimals.
fn format_bytes(memory_size: i64) -> String {
    const SUFFIXES: [&str; 9] = ["B", "kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    if memory_size < 1 {
        return "0B".to_string();
    }
    let base = (memory_size as f64).ln() / 1024f64.ln();
    format!("{}{}", 1024f64.powf(base - base.floor()).round_ties_even(), SUFFIXES[base.floor() as usize])
}

/// `remove` (GameEventHandler.java:119-121).
pub fn game_event_handler_remove(cx: &Cx, _this: GameEventHandler, event: Option<GameTickEvent>) -> Result<()> {
    let id = event::made(cx, event.ok_or_else(Fault::null)?.0)?.id();
    world(cx, |w| {
        if w.events.get(id).is_some() {
            w.events.remove(id);
        }
    });
    Ok(())
}

/// `submit` (GameEventHandler.java:131-133): an event with no owner and no delay, which runs once in the next pass
/// of the event phase. What it throws is the event's, as the engine's events throw.
pub fn game_event_handler_submit(
    cx: &Cx,
    _this: GameEventHandler,
    r: impl Fn(&Cx) -> Result<()> + 'static,
    descriptor: &str,
) -> Result<()> {
    let content = cx.content().clone();
    let regions = crate::regions::held();
    let event =
        fastrsc_server::event::WorldEvent::of(descriptor, 0, move |w: &mut fastrsc_server::model::GameWorld| {
            let _in = crate::regions::enter_held(&regions);
            let cx = Cx::new(content.clone());
            cx.lend(w, || r(&cx)).map_err(|f| f.to_engine())
        });
    world(cx, |w| w.add_event(event));
    Ok(())
}

/// The store's events content made of exactly the class `type_` names, by its simple name, in insertion order. An
/// event's class is the name the store de-duplicates it under (GameEvent.java:71), a binary name whose last part
/// is the simple name of a named class.
fn of_class(cx: &Cx, type_: &str) -> Vec<std::rc::Rc<Made>> {
    world(cx, |w| {
        w.events
            .tracked()
            .into_iter()
            .filter_map(|id| {
                let e = w.events.get(id)?;
                let made = e.shared()?.downcast::<Made>().ok()?;
                let simple = e.name().rsplit('.').next().unwrap_or("");
                (simple == type_).then_some(made)
            })
            .collect()
    })
}

/// `hasEvent(type)` (GameEventHandler.java:249-251): an event of exactly that class.
pub fn game_event_handler_has_event(cx: &Cx, _this: GameEventHandler, type_: &str) -> Result<bool> {
    Ok(!of_class(cx, type_).is_empty())
}

/// `getEvents(type)` (GameEventHandler.java:253-255): the events of exactly that class, in insertion order.
pub fn game_event_handler_get_events_class(
    cx: &Cx,
    _this: GameEventHandler,
    type_: &str,
) -> Result<List<GameTickEvent>> {
    Ok(List::from_vec(of_class(cx, type_).iter().map(|made| GameTickEvent(made.found())).collect()))
}
