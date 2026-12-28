//! `::serverstats`' text (`GameEventHandler.buildProfilingDebugInformation`, GameEventHandler.java:142-241) on a
//! world of the data root's Uranium conf, not populated, its events and process figures set by the test.

#[path = "../../server/tests/support/mod.rs"]
mod support;

use fastrsc_content_api::cx::{Cx, WorldContent};
use fastrsc_content_api::eng::handles::of;
use fastrsc_server::model::GameWorld;
use fastrsc_server::ops::process_figures::ProcessFigures;
use std::rc::Rc;
use support::Out;

/// None in the public mode without the data root.
fn world(out: &Out) -> Option<GameWorld> {
    support::world("uranium.conf", out)
}

/// The events, each submitted under its name, then the stats in game or not.
fn stats(world: &mut GameWorld, events: &[&str], for_in_game: bool) -> String {
    let cx = Cx::new(Rc::new(WorldContent::default()));
    cx.lend(world, || {
        let handler = of::world().get_server(&cx)?.get_game_event_handler(&cx)?;
        for name in events {
            handler.submit(&cx, |_| Ok(()), name)?;
        }
        handler.build_profiling_debug_information(&cx, for_in_game)
    })
    .expect("the stats")
}

fn figures() -> ProcessFigures {
    ProcessFigures {
        threads: Some(17),
        resident_bytes: Some(8 << 20),
        virtual_bytes: Some(3 << 30),
        cpu_seconds: Some(2.5),
    }
}

#[test]
fn in_game_the_events_are_listed_the_most_first_and_the_process_stands_in_for_the_jvm() {
    let out = Out::default();
    let Some(mut w) = world(&out) else { return };
    w.last_tick_nanos = 12_900_000;
    w.process_figures = Some(figures);
    let text = stats(&mut w, &["a", "b", "c", "b"], true);
    assert_eq!(
        "Tick: 640ms, Server: 12ms 0ms 0ms 0ms%Game Updater: 0ms 0ms 0ms 0ms 0ms 0ms 0ms %Events: 4, NPCs: 0, \
         Players: 0, Shops: 0%Threads: 17, Resident: 8MB, Virtual: 3GB, CPU: 2.5s%b : 0ms : 0us : 2%\
         a : 0ms : 0us : 1%c : 0ms : 0us : 1%",
        text
    );
    assert!(out.borrow().is_empty(), "in game nothing is logged: {:?}", out.borrow());
}

#[test]
fn for_discord_the_text_has_its_sections_and_is_logged() {
    let out = Out::default();
    let Some(mut w) = world(&out) else { return };
    let text = stats(&mut w, &["a"], false);
    let expected = "Tick: 640ms, Server: 0ms 0ms 0ms 0ms\r\nGame Updater: 0ms 0ms 0ms 0ms 0ms 0ms 0ms \r\nEvents: 1, \
                    NPCs: 0, Players: 0, Shops: 0\r\n========================\r\n===     Events       ===\r\n\
                    ========================\r\na : 0ms : 0us : 1\r\n========================\r\n\
                    === Incoming Packets ===\r\n========================\r\n";
    assert_eq!(expected, text, "a world with no host has no process line");
    assert_eq!(vec![format!("log {expected}")], *out.borrow());
}

#[test]
fn in_game_at_most_15_names_are_listed_and_the_text_stops_at_1999_units() {
    let out = Out::default();
    let Some(mut w) = world(&out) else { return };
    let names: Vec<String> = (0..80).map(|i| format!("{i:02}{}", "x".repeat(40))).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let in_game = stats(&mut w, &names, true);
    assert_eq!(15, in_game.matches(" : 0ms : 0us : 1%").count());
    assert!(in_game.ends_with(&format!("14{} : 0ms : 0us : 1%", "x".repeat(40))), "{in_game}");
    let text = stats(&mut w, &[], false);
    assert!(text.contains("Events: 80,"), "{text}");
    assert_eq!(1999, text.len());
}
