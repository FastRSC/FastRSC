//! `FishingTrawler` (content/minigame/fishingtrawler/FishingTrawler.java): one boat's game, a world event every tick,
//! and the world's game of each boat (World.java:643-683). Every draw is on the boat's own stream,
//! `fishing-trawler` owned by the boat's id, whoever bails or whichever tick runs it.
//!
//! A player in the game's lists is held in the arena while listed, as the Java lists keep their `Player` objects
//! readable after a logout.

use crate::api::constants::npc_id::NpcId;
use crate::api::content::minigame::fishingtrawler::fishing_trawler::{FishingTrawler, TrawlerBoat};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::update::chat_message::ChatMessage;
use crate::api::model::point::Point;
use crate::api::model::world::area::Area;
use crate::api::model::world::world::World;
use crate::cx::{Cx, Statics};
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, ClassRun, Run};
use crate::eng::api::model::world::world as worlds;
use crate::eng::api::net::rsc::action_sender;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result, Throwable};
use crate::handle::{Handle, HandleType};
use fastrsc_server::model::MobRef;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const MAX_PLAYERS: usize = 10;
const SHIP_WATER_LIMIT_SECOND_BOAT: i32 = 500;
const SHIP_WATER_LIMIT_SINK: i32 = 1000;
const LEAK1: i32 = 1077;
const BASE_TICK: i32 = 640;
const MURPHYS_MESSAGES_SHIP1: [&str; 3] =
    ["That's the stuff, fill those holes", "it's a fierce sea today traveller", "check those nets"];
const MURPHYS_MESSAGES_SHIP2: [&str; 3] =
    ["we're going under", "we'll all end up in a watery grave", "check those nets"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Cleanup,
    Standby,
    FirstShip,
    SecondShip,
}

/// One boat's game: the fields of FishingTrawler.java:25-61.
struct Game {
    boat: TrawlerBoat,
    ship_area: Area,
    spawn_location: (i32, i32),
    ship_area_water: Area,
    ship_area_water_spawn: (i32, i32),
    spawn_fail: (i32, i32),
    net_broken: Cell<bool>,
    water_level: Cell<i32>,
    fish_caught: Cell<i32>,
    time_till_return: Cell<i32>,
    ticks_till_next_leak: Cell<i32>,
    current_stage: Cell<Stage>,
    current_clean_tries: Cell<i32>,
    leaks: RefCell<[Option<GameObject>; 14]>,
    players: RefCell<Vec<Player>>,
    unteled_players: RefCell<Vec<Player>>,
    /// `subscribers`: whether the world is told when the game ends; only the world subscribes.
    subscribed: Cell<bool>,
    /// The event's handle, once made.
    this: Cell<Option<FishingTrawler>>,
}

/// The world's games: `World.fishingTrawler`, and each game made, by its handle.
#[derive(Default)]
struct Games {
    by_boat: RefCell<HashMap<i32, FishingTrawler>>,
    made: RefCell<HashMap<Handle, Rc<Game>>>,
}

impl Statics for Games {
    fn init(_cx: &Cx) -> Result<Games> {
        Ok(Games::default())
    }
}

fn boat_id(boat: TrawlerBoat) -> i32 {
    match boat {
        TrawlerBoat::WEST => 0,
        TrawlerBoat::EAST => 1,
    }
}

fn game(cx: &Cx, this: FishingTrawler) -> Result<Rc<Game>> {
    let games = cx.statics::<Games>()?;
    let found = games.made.borrow().get(&this.handle()).cloned();
    found.ok_or_else(|| Fault::new(Throwable::ClassCastException))
}

fn point(cx: &Cx, (x, y): (i32, i32)) -> Result<Point> {
    Point::new(cx, x, y)
}

fn game_tick(cx: &Cx) -> i32 {
    world(cx, |w| w.config.game.game_tick)
}

fn hash(cx: &Cx, p: Player) -> Result<i64> {
    p.get_username_hash(cx)
}

/// A player into one of the game's lists: held while listed.
fn listed(cx: &Cx, list: &RefCell<Vec<Player>>, p: Player) -> Result<()> {
    let id = handles::player_id(p)?;
    world(cx, |w| w.hold_mob(Some(MobRef::Player(id))));
    list.borrow_mut().push(p);
    Ok(())
}

/// `List.remove(Object)`: the first player equal to `p` (Player.java:338-340, by username hash), let go.
fn unlisted(cx: &Cx, list: &RefCell<Vec<Player>>, p: Player) -> Result<()> {
    let h = hash(cx, p)?;
    let mut at = None;
    for (i, q) in list.borrow().iter().enumerate() {
        if hash(cx, *q)? == h {
            at = Some(i);
            break;
        }
    }
    if let Some(i) = at {
        let q = list.borrow_mut().remove(i);
        let id = handles::player_id(q)?;
        world(cx, |w| w.release_mob(Some(MobRef::Player(id))));
    }
    Ok(())
}

/// `List.clear()`: every player let go.
fn cleared(cx: &Cx, list: &RefCell<Vec<Player>>) -> Result<()> {
    let all = std::mem::take(&mut *list.borrow_mut());
    for q in all {
        let id = handles::player_id(q)?;
        world(cx, |w| w.release_mob(Some(MobRef::Player(id))));
    }
    Ok(())
}

/// `CopyOnWriteArrayList.contains`: by username hash.
fn contains(cx: &Cx, list: &RefCell<Vec<Player>>, p: Player) -> Result<bool> {
    let h = hash(cx, p)?;
    for q in list.borrow().clone() {
        if hash(cx, q)? == h {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What a `catch (RuntimeException e)` or `catch (Exception e)` takes: an exception, not an `Error`.
fn caught(f: &Fault) -> bool {
    f.is(Throwable::Exception)
}

impl Game {
    /// `random(low, high)` (FishingTrawler.java:106-108): the boat's stream.
    fn random(&self, cx: &Cx, low: i32, high: i32) -> Result<i32> {
        let owner = i64::from(boat_id(self.boat));
        let drawn = engine(cx, |w| {
            let s = w.streams.stream("fishing-trawler", owner);
            w.streams.next_int_below(s, high - low + 1)
        })?;
        Ok(low + drawn)
    }

    /// `refusal` (FishingTrawler.java:262-266): a refusal of the port, which stops the tick or is contained.
    fn refusal(&self, cx: &Cx, e: Fault) -> Result<()> {
        if e.is(Throwable::UnsupportedOperationException) {
            world(cx, |w| w.contain(e.to_engine(), "the world", "the Fishing Trawler")).map_err(|f| {
                let mut back = e.clone();
                back.engine = Some(Rc::new(f));
                back
            })?;
        }
        Ok(())
    }

    /// A `try { ... } catch (RuntimeException e) { refusal(e); ... }`: whether the body threw.
    fn attempt(&self, cx: &Cx, body: Result<()>) -> Result<bool> {
        match body {
            Ok(()) => Ok(false),
            Err(e) if caught(&e) => {
                self.refusal(cx, e)?;
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    fn set_location(&self, cx: &Cx, p: Player, at: (i32, i32)) -> Result<()> {
        p.set_location_point_bool(cx, Some(point(cx, at)?), true)
    }

    /// `run` (FishingTrawler.java:115-259): its catch logs every exception and goes on; a refusal of the port is
    /// rethrown.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        match self.tick(cx, this) {
            Ok(()) => Ok(()),
            Err(e) if caught(&e) => {
                self.refusal(cx, e.clone())?;
                let text = match &e.message {
                    Some(m) => format!("{}: {m}", e.kind.java_name()),
                    None => e.kind.java_name().to_string(),
                };
                world(cx, |w| w.log(&format!("Fishing Trawler ERROR: {text}")));
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn tick(&self, cx: &Cx, this: Handle) -> Result<()> {
        let w = worlds::handle();
        if self.current_stage.get() == Stage::Cleanup {
            self.current_clean_tries.set(self.current_clean_tries.get() + 1);
            for p in self.unteled_players.borrow().clone() {
                let body = self.set_location(cx, p, self.spawn_fail);
                let body = body.and_then(|()| unlisted(cx, &self.unteled_players, p));
                self.attempt(cx, body)?;
            }
            if self.unteled_players.borrow().is_empty() || self.current_clean_tries.get() > 5 {
                cleared(cx, &self.unteled_players)?;
                self.reset_game(cx)?;
                event::stop(cx, this)?;
                if self.subscribed.get() {
                    update(cx, FishingTrawler(this))?;
                }
                self.subscribed.set(false);
            }
            return Ok(());
        }
        if self.current_stage.get() == Stage::Standby {
            return Ok(());
        }
        for p in self.players.borrow().clone() {
            if !p.is_logged_in(cx)? || p.is_removed(cx)? {
                let body = self.disconnect_player(cx, p, false);
                self.attempt(cx, body)?;
            }
        }
        if self.players.borrow().is_empty() {
            self.reset_game(cx)?;
        } else if self.current_stage.get() == Stage::FirstShip {
            if self.water_level.get() >= SHIP_WATER_LIMIT_SECOND_BOAT {
                for p in self.players.borrow().clone() {
                    p.message(cx, Some("the boats full of water"))?;
                    p.message(cx, Some("it's sinking!"))?;
                    let body = self.set_location(cx, p, self.ship_area_water_spawn);
                    if self.attempt(cx, body)? {
                        listed(cx, &self.unteled_players, p)?;
                    }
                }
                self.unregister_leaks(cx, w)?;
                self.current_stage.set(Stage::SecondShip);
            }
        } else if self.current_stage.get() == Stage::SecondShip {
            for p in self.unteled_players.borrow().clone() {
                let body = self.set_location(cx, p, self.ship_area_water_spawn);
                let body = body.and_then(|()| unlisted(cx, &self.unteled_players, p));
                self.attempt(cx, body)?;
            }
            if self.water_level.get() >= SHIP_WATER_LIMIT_SINK {
                for p in self.players.borrow().clone() {
                    p.message(cx, Some("the boats gone under"))?;
                    p.message(cx, Some("you're lost at sea!"))?;
                    self.register_failure(cx, p)?;
                    let body = self.set_location(cx, p, self.spawn_fail);
                    if self.attempt(cx, body)? {
                        listed(cx, &self.unteled_players, p)?;
                    }
                    action_sender::hide_fishing_trawler_interface(cx, Some(p))?;
                }
                self.reset_game(cx)?;
            }
        }
        self.clean_removed_leaks(cx)?;
        let ticks_till_next_leak = self.ticks_till_next_leak.get();
        self.ticks_till_next_leak.set(ticks_till_next_leak - 1);
        if ticks_till_next_leak <= 0 {
            let players = self.players.borrow().len() as i32;
            let (mut minimum_leaks, mut maximum_leaks) = (4, 5 + players);
            if players == 2 {
                (minimum_leaks, maximum_leaks) = (2, 6);
            } else if players == 1 {
                (minimum_leaks, maximum_leaks) = (1, 5);
            }
            let new_leak_max = self.random(cx, minimum_leaks, maximum_leaks)?;
            self.create_leaks(cx, w, new_leak_max)?;
            self.catch_fish(cx)?;
            self.net_break(cx)?;
            self.murphy_speak(cx, w)?;
            let players = self.players.borrow().len() as i32;
            let (mut minimum_break, mut maximum_break) = (5 - players / 2, 10);
            if players == 2 {
                (minimum_break, maximum_break) = (8, 15);
            } else if players == 1 {
                (minimum_break, maximum_break) = (15, 24);
            }
            let drawn = self.random(cx, minimum_break, maximum_break)?;
            self.ticks_till_next_leak.set(drawn.wrapping_mul(BASE_TICK) / game_tick(cx));
        }
        self.water_level.set(self.water_level.get().wrapping_add(self.leak_count()));
        self.update_interfaces(cx)?;
        let time_till_return = self.time_till_return.get();
        self.time_till_return.set(time_till_return - 1);
        if time_till_return <= 0 {
            self.end_game(cx)?;
        }
        Ok(())
    }

    fn unregister_leaks(&self, cx: &Cx, w: World) -> Result<()> {
        for i in 0..14 {
            let leak = self.leaks.borrow()[i];
            if let Some(leak) = leak {
                w.unregister_game_object(cx, Some(leak))?;
                self.leaks.borrow_mut()[i] = None;
            }
        }
        Ok(())
    }

    /// `updateInterfaces` (FishingTrawler.java:269-274).
    fn update_interfaces(&self, cx: &Cx) -> Result<()> {
        let minutes_left = self.time_till_return.get().wrapping_mul(game_tick(cx)) / (1000 * 60);
        for p in self.players.borrow().clone() {
            action_sender::update_fishing_trawler(
                cx,
                Some(p),
                self.water_level.get(),
                minutes_left,
                self.fish_caught.get(),
                self.net_broken.get(),
            )?;
        }
        Ok(())
    }

    /// `cleanRemovedLeaks` (FishingTrawler.java:277-284).
    fn clean_removed_leaks(&self, cx: &Cx) -> Result<()> {
        for i in 0..14 {
            let leak = self.leaks.borrow()[i];
            if let Some(leak) = leak
                && leak.is_removed(cx)?
            {
                self.leaks.borrow_mut()[i] = None;
            }
        }
        Ok(())
    }

    /// `catchFish` (FishingTrawler.java:287-291).
    fn catch_fish(&self, cx: &Cx) -> Result<()> {
        if !self.net_broken.get() && self.random(cx, 0, 1)? == 0 {
            let players = self.players.borrow().len() as i32;
            let caught = self.random(cx, 0, players + 3)?;
            self.fish_caught.set(self.fish_caught.get().wrapping_add(caught));
        }
        Ok(())
    }

    /// `netBreak` (FishingTrawler.java:294-303).
    fn net_break(&self, cx: &Cx) -> Result<()> {
        if self.random(cx, 0, 100)? >= 75 {
            self.net_broken.set(true);
            for p in self.players.borrow().clone() {
                action_sender::send_box(
                    cx,
                    Some(p),
                    "@red@ The trawler net is damaged% %you cannot catch any fish with a damaged net",
                    false,
                )?;
            }
        }
        Ok(())
    }

    /// `murphySpeak` (FishingTrawler.java:306-321).
    fn murphy_speak(&self, cx: &Cx, w: World) -> Result<()> {
        let murphy = NpcId::MURPHY_BOAT.id();
        let area = match self.current_stage.get() {
            Stage::FirstShip => Some((self.ship_area, &MURPHYS_MESSAGES_SHIP1)),
            Stage::SecondShip => Some((self.ship_area_water, &MURPHYS_MESSAGES_SHIP2)),
            Stage::Cleanup | Stage::Standby => None,
        };
        let Some((area, messages)) = area else { return Ok(()) };
        let (min_x, max_x) = (area.get_min_x(cx)?, area.get_max_x(cx)?);
        let (min_y, max_y) = (area.get_min_y(cx)?, area.get_max_y(cx)?);
        let npc = worlds::world_get_npc(cx, w, murphy, min_x, max_x, min_y, max_y)?;
        let message = messages[self.random(cx, 0, messages.len() as i32 - 1)? as usize];
        if let Some(npc) = npc {
            let chat = ChatMessage::new(cx, Some(Mob::from(npc)), message, None)?;
            npc.get_update_flags(cx)?.set_chat_message(cx, Some(chat))?;
        }
        Ok(())
    }

    /// `endGame` (FishingTrawler.java:324-347).
    fn end_game(&self, cx: &Cx) -> Result<()> {
        let players = self.players.borrow().clone();
        if !players.is_empty() && self.fish_caught.get() != 0 {
            let reward_for_each = 2i32.wrapping_mul(self.fish_caught.get()) / players.len() as i32;
            for p in players {
                let mut successful_trips = 1;
                let cache = p.get_cache(cx)?;
                if cache.has_key(cx, Some("fishing_trawler_success"))? {
                    successful_trips += cache.get_int(cx, "fishing_trawler_success")?;
                }
                action_sender::send_box(
                    cx,
                    Some(p),
                    "@yel@you have trawled a full net% %@yel@It's time to go back in and inspect the catch",
                    false,
                )?;
                p.message(cx, Some("murphy turns the boat towards shore"))?;
                p.set_location_point_bool(cx, Some(Point::new(cx, 538, 703)?), true)?;
                p.get_cache(cx)?.set(cx, "fishing_trawler_reward", reward_for_each)?;
                p.get_cache(cx)?.set(cx, "fishing_trawler_success", successful_trips)?;
                action_sender::hide_fishing_trawler_interface(cx, Some(p))?;
            }
        }
        cleared(cx, &self.players)?;
        self.reset_game(cx)?;
        self.current_stage.set(Stage::Cleanup);
        Ok(())
    }

    /// `start` (FishingTrawler.java:350-354): the time in ms, then the world's ticks.
    fn start(&self, cx: &Cx) -> Result<()> {
        let minutes = self.random(cx, 5, 12)?;
        self.time_till_return.set(minutes * 60 * 1000 / game_tick(cx));
        self.current_stage.set(Stage::FirstShip);
        Ok(())
    }

    /// `resetGame` (FishingTrawler.java:357-370).
    fn reset_game(&self, cx: &Cx) -> Result<()> {
        self.fish_caught.set(0);
        self.time_till_return.set(-1);
        self.water_level.set(0);
        self.net_broken.set(false);
        self.unregister_leaks(cx, worlds::handle())?;
        cleared(cx, &self.players)
    }

    /// `createLeaks` (FishingTrawler.java:400-431): a tile drawn for each leak, two draws kept even when the tile is
    /// taken or the leaks are full.
    fn create_leaks(&self, cx: &Cx, w: World, count: i32) -> Result<()> {
        let stage = self.current_stage.get();
        for _ in 0..count {
            let (mut x, mut y) = (-1, -1);
            if stage == Stage::FirstShip {
                x = self.random(cx, self.ship_area.get_min_x(cx)? + 1, self.ship_area.get_max_x(cx)? - 1)?;
                let (_, sy) = self.spawn_location;
                y = if self.random(cx, 0, 1)? == 0 { sy - 1 } else { sy + 1 };
            } else if stage == Stage::SecondShip {
                let water = self.ship_area_water;
                x = self.random(cx, water.get_min_x(cx)? + 1, water.get_max_x(cx)? - 1)?;
                let (_, sy) = self.ship_area_water_spawn;
                y = if self.random(cx, 0, 1)? == 0 { sy - 1 } else { sy + 1 };
            }
            let Some(free) = self.free_leak_index() else { break };
            let at = Point::new(cx, x, y)?;
            let region = w.get_region_manager(cx)?.ok_or_else(Fault::null)?.get_region(cx, Some(at))?;
            if region.get_game_object_point(cx, at)?.is_some() {
                continue;
            }
            let side = if stage == Stage::FirstShip { self.spawn_location.1 } else { self.ship_area_water_spawn.1 };
            let direction = if y == side - 1 {
                0
            } else if y == side + 1 {
                4
            } else {
                continue;
            };
            let hole = GameObject::new(cx, w, Some(Point::new(cx, x, y)?), LEAK1, direction, 0)?;
            w.register_game_object(cx, Some(hole))?;
            crate::regions::escaped();
            self.leaks.borrow_mut()[free] = Some(hole);
        }
        Ok(())
    }

    fn free_leak_index(&self) -> Option<usize> {
        self.leaks.borrow().iter().position(Option::is_none)
    }

    fn leak_count(&self) -> i32 {
        self.leaks.borrow().iter().filter(|l| l.is_some()).count() as i32
    }

    /// `disconnectPlayer` (FishingTrawler.java:499-506).
    fn disconnect_player(&self, cx: &Cx, p: Player, from_action: bool) -> Result<()> {
        self.register_failure(cx, p)?;
        unlisted(cx, &self.players, p)?;
        self.set_location(cx, p, self.spawn_fail)?;
        if from_action {
            action_sender::hide_fishing_trawler_interface(cx, Some(p))?;
        }
        Ok(())
    }

    /// `registerFailure` (FishingTrawler.java:520-526).
    fn register_failure(&self, cx: &Cx, p: Player) -> Result<()> {
        let mut failed_trips = 1;
        let cache = p.get_cache(cx)?;
        if cache.has_key(cx, Some("fishing_trawler_failures"))? {
            failed_trips += cache.get_int(cx, "fishing_trawler_failures")?;
        }
        p.get_cache(cx)?.set(cx, "fishing_trawler_failures", failed_trips)
    }
}

struct Tick(Rc<Game>);

impl ClassRun for Tick {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler"
    }

    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        self.0.run(cx, this)
    }
}

/// `new FishingTrawler(world, boat)` (FishingTrawler.java:64-84): a world event, its delay one tick.
fn made(cx: &Cx, boat: TrawlerBoat) -> Result<FishingTrawler> {
    let east = boat == TrawlerBoat::EAST;
    let (ship_area, spawn_location, ship_area_water, ship_area_water_spawn, spawn_fail) = if east {
        (Area::new(cx, 270, 278, 740, 744)?, (272, 742), Area::new(cx, 245, 253, 727, 731)?, (251, 729), (254, 759))
    } else {
        (Area::new(cx, 318, 326, 740, 744)?, (320, 742), Area::new(cx, 293, 301, 727, 731)?, (299, 729), (302, 759))
    };
    let game = Rc::new(Game {
        boat,
        ship_area,
        spawn_location,
        ship_area_water,
        ship_area_water_spawn,
        spawn_fail,
        net_broken: Cell::new(false),
        water_level: Cell::new(0),
        fish_caught: Cell::new(0),
        time_till_return: Cell::new(0),
        ticks_till_next_leak: Cell::new(6),
        current_stage: Cell::new(Stage::Standby),
        current_clean_tries: Cell::new(0),
        leaks: RefCell::new([None; 14]),
        players: RefCell::new(Vec::new()),
        unteled_players: RefCell::new(Vec::new()),
        subscribed: Cell::new(false),
        this: Cell::new(None),
    });
    let tick = i64::from(game_tick(cx));
    let this: FishingTrawler = delayed_event::new(
        cx,
        None,
        tick,
        "Fishing Trawler Event",
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Class(Rc::new(Tick(game.clone()))),
    )?;
    game.this.set(Some(this));
    crate::regions::escaped();
    cx.statics::<Games>()?.made.borrow_mut().insert(this.handle(), game);
    Ok(this)
}

/// `World.update` (World.java:977-983): told by a game that has ended; a boat with no players left forgets it.
fn update(cx: &Cx, ctx: FishingTrawler) -> Result<()> {
    let game = game(cx, ctx)?;
    if game.players.borrow().is_empty() {
        cx.statics::<Games>()?.by_boat.borrow_mut().remove(&boat_id(game.boat));
    }
    Ok(())
}

/// `World.getFishingTrawler(boat)` (World.java:646-659): the boat's game, or a new one in the event handler when it
/// has none or its game is over.
pub(crate) fn of_boat(cx: &Cx, boat: TrawlerBoat) -> Result<FishingTrawler> {
    let games = cx.statics::<Games>()?;
    let existing = games.by_boat.borrow().get(&boat_id(boat)).copied();
    if let Some(t) = existing
        && event::running(cx, t.handle())?
    {
        return Ok(t);
    }
    let t = made(cx, boat)?;
    game(cx, t)?.subscribed.set(true);
    crate::regions::escaped();
    games.by_boat.borrow_mut().insert(boat_id(boat), t);
    // getGameEventHandler().add (GameEventHandler.java), whose answer is unread.
    let id = event::made(cx, t.handle())?.id();
    let _ = world(cx, |w| w.events.get(id).is_none() || w.add_made_event(id));
    Ok(t)
}

/// `World.getFishingTrawler(player)` (World.java:661-673): the east boat's game first.
pub(crate) fn of_player(cx: &Cx, player: Option<Player>) -> Result<Option<FishingTrawler>> {
    let games = cx.statics::<Games>()?;
    for boat in [TrawlerBoat::EAST, TrawlerBoat::WEST] {
        let t = games.by_boat.borrow().get(&boat_id(boat)).copied();
        if let Some(t) = t {
            let g = game(cx, t)?;
            let p = player.ok_or_else(Fault::null);
            // CopyOnWriteArrayList.contains(null) is false, never a dereference.
            if let Ok(p) = p
                && contains(cx, &g.players, p)?
            {
                return Ok(Some(t));
            }
        }
    }
    Ok(None)
}

/// `isAvailable` (FishingTrawler.java:91-94): fairness rule, if 4 minutes is remaining just play with current
/// players.
pub fn fishing_trawler_is_available(cx: &Cx, this: FishingTrawler) -> Result<bool> {
    let g = game(cx, this)?;
    let stage = g.current_stage.get();
    Ok(stage == Stage::Standby
        || (stage == Stage::FirstShip
            && g.time_till_return.get() >= 4 * (60 * 1000) / game_tick(cx)
            && g.players.borrow().len() < MAX_PLAYERS))
}

pub fn fishing_trawler_is_net_broken(cx: &Cx, this: FishingTrawler) -> Result<bool> {
    Ok(game(cx, this)?.net_broken.get())
}

pub fn fishing_trawler_set_net_broken(cx: &Cx, this: FishingTrawler, net_broken: bool) -> Result<()> {
    game(cx, this)?.net_broken.set(net_broken);
    Ok(())
}

pub fn fishing_trawler_get_ship_area(cx: &Cx, this: FishingTrawler) -> Result<Option<Area>> {
    Ok(Some(game(cx, this)?.ship_area))
}

pub fn fishing_trawler_get_ship_area_water(cx: &Cx, this: FishingTrawler) -> Result<Option<Area>> {
    Ok(Some(game(cx, this)?.ship_area_water))
}

/// `bailWater` (FishingTrawler.java:477-486).
pub fn fishing_trawler_bail_water(cx: &Cx, this: FishingTrawler) -> Result<()> {
    let g = game(cx, this)?;
    match g.current_stage.get() {
        Stage::FirstShip => {
            let d = g.random(cx, 1, 3)?;
            g.water_level.set(g.water_level.get().wrapping_sub(d));
        }
        Stage::SecondShip => {
            let d = g.random(cx, 2, 4)?;
            g.water_level.set(g.water_level.get().wrapping_sub(d));
        }
        Stage::Cleanup | Stage::Standby => {}
    }
    if g.water_level.get() < 0 {
        g.water_level.set(0);
    }
    Ok(())
}

/// `addPlayer` (FishingTrawler.java:489-496).
pub fn fishing_trawler_add_player(cx: &Cx, this: FishingTrawler, player: Player) -> Result<()> {
    let g = game(cx, this)?;
    g.set_location(cx, player, g.spawn_location)?;
    listed(cx, &g.players, player)?;
    action_sender::show_fishing_trawler_interface(cx, Some(player))?;
    if g.current_stage.get() == Stage::Standby {
        g.start(cx)?;
    }
    Ok(())
}

/// `quitPlayer` (FishingTrawler.java:512-517): quitting players (by talking to Murphy) always got the west fail
/// spawn regardless of chosen boat.
pub fn fishing_trawler_quit_player(cx: &Cx, this: FishingTrawler, player: Player) -> Result<()> {
    let g = game(cx, this)?;
    g.register_failure(cx, player)?;
    unlisted(cx, &g.players, player)?;
    g.set_location(cx, player, (302, 759))?;
    action_sender::hide_fishing_trawler_interface(cx, Some(player))
}
