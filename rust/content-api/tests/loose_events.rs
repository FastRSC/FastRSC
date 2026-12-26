//! An event content makes lives while the store holds it or content can still reach it, as Java's collector keeps
//! it: one the store refused, or one content never added, goes once the call or script that made it has ended, with
//! the mobs it held. A player who can make events the store refuses, or that content drops, makes nothing that stays.
//! Needs the test data root (`FASTRSC_DATA_ROOT`).

#[path = "../../server/tests/support/mod.rs"]
mod support;

use fastrsc_content_api::api::event::custom::underground_pass_messages::UndergroundPassMessages;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::rsc::handler::game_event_handler::GameEventHandler;
use fastrsc_content_api::api::event::single_event::{SingleEvent, SingleEventHooks};
use fastrsc_content_api::cx::{Cx, WorldContent};
use fastrsc_content_api::eng::handles::of;
use fastrsc_content_api::fault::Result;
use fastrsc_server::model::GameWorld;
use fastrsc_server::model::player::Player;
use std::rc::Rc;

/// The calls each test makes, each in a region of its own.
const CALLS: usize = 400;
/// The delay of the event the store takes first, in ms: longer than the test.
const LONG: i32 = 3_600_000;

struct Spam;

impl SingleEventHooks for Spam {
    fn java_class(&self) -> &'static str {
        "LooseEvents$1"
    }

    fn action(&self, _cx: &Cx, _this: SingleEvent) -> Result<()> {
        Ok(())
    }
}

fn handler(cx: &Cx) -> Result<GameEventHandler> {
    of::world().get_server(cx)?.get_game_event_handler(cx)
}

/// One per server, as its class names it: the store refuses each after the first while that one runs.
fn single(cx: &Cx) -> Result<SingleEvent> {
    SingleEvent::new_world_player_i32_str_duplication_strategy_with(
        cx,
        of::world(),
        None,
        LONG,
        "Loose Events",
        DuplicationStrategy::ONE_PER_SERVER,
        Rc::new(Spam),
    )
}

/// The tick's end as the events see it: the store's cleanup, then the arenas' sweep.
fn tick(world: &mut GameWorld) {
    world.events.cleanup();
    world.advance_tick();
}

/// `calls` calls into content, each its own region, each making an event and adding it where `add` says, a tick
/// apart; then a tick for what they let go. The events the arena still has.
fn calls(add: bool) -> Option<(usize, usize)> {
    let out = support::Out::default();
    let mut world = support::world("uranium.conf", &out)?;
    let cx = Cx::new(Rc::new(WorldContent::default()));
    let before = world.events.live();
    for _ in 0..CALLS {
        cx.lend(&mut world, || -> Result<()> {
            let e = single(&cx)?;
            if add {
                handler(&cx)?.add(&cx, Some(e.into()))?;
            }
            Ok(())
        })
        .expect("the event made");
        tick(&mut world);
    }
    tick(&mut world);
    Some((world.events.live() - before, world.events.listed()))
}

#[test]
fn the_events_the_store_refuses_go_with_the_calls_that_made_them() {
    let Some((live, listed)) = calls(true) else { return };
    assert!(listed >= 1, "the first is in the store");
    assert_eq!(1, live, "of {CALLS} events the store took the first alone, and the arena has that one alone");
}

#[test]
fn the_events_content_never_adds_go_with_the_calls_that_made_them() {
    let Some((live, _)) = calls(false) else { return };
    assert_eq!(0, live, "none of {CALLS} events never added stays");
}

/// `UndergroundPassMessages` names its player, whose object it holds as Java's field keeps it: one content never
/// adds lets the player go with it, and the player's object goes once nothing else holds it.
#[test]
fn an_event_content_never_adds_lets_go_of_the_player_it_names() {
    let out = support::Out::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let prayers = world.image.definitions.prayers.len();
    let p = world.make_player(Player::new("whispered".to_string(), 7, world.skills.count(), prayers));
    world.hold_player(p);
    let cx = Cx::new(Rc::new(WorldContent::default()));
    for _ in 0..CALLS {
        cx.lend(&mut world, || UndergroundPassMessages::new(&cx, of::world(), of::player(p), LONG).map(|_| ()))
            .expect("the event made");
    }
    tick(&mut world);
    tick(&mut world);
    world.release_player(p);
    tick(&mut world);
    assert!(!world.has_player(p), "the player's object is taken back: {} holds", world.player_holds(p));
}
