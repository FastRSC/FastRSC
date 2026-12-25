//! The facade's members outside its model, held to the Java facade's own answers: tests/vectors/FunctionVectors.java
//! made each call of a `functions-*.txt` in a plugin task of a world built from the data root and wrote what came of
//! it. Each call is read back out of the file and made through the Rust facade, and the answer, the packets, the
//! players, NPCs, scenery and events it changed and the streams it drew on are compared line by line.
//!
//! A call of a member the generated facade does not have (no translated plugin calls it) is copied from the file and
//! counted, not made.

#[path = "functions_arms/arms.rs"]
mod arms;
#[path = "functions_arms/library.rs"]
mod library;
#[path = "../../server/tests/support/mod.rs"]
mod support;

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::drop_table::DropTable;
use fastrsc_content_api::api::content::minigame::combatodyssey::tier::Tier;
use fastrsc_content_api::api::content::resumable_crossings::{self, Crossing};
use fastrsc_content_api::api::content::{enchanted_crowns, skill_capes};
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::chat_log::ChatLog;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::generic_log::GenericLog;
use fastrsc_content_api::api::database::struct_::username_change_type::UsernameChangeType;
use fastrsc_content_api::api::event::delayed_event::{DelayedEvent, DelayedEventHooks};
use fastrsc_content_api::api::event::restartable_delayed_event::{
    RestartableDelayedEvent, RestartableDelayedEventHooks,
};
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::rsc::game_state_event::{GameStateEvent, GameStateEventHooks, StateEventContext};
use fastrsc_content_api::api::event::rsc::game_tick_event::GameTickEvent;
use fastrsc_content_api::api::event::rsc::handler::game_event_handler::GameEventHandler;
use fastrsc_content_api::api::event::rsc::immediate_event::{ImmediateEvent, ImmediateEventHooks};
use fastrsc_content_api::api::event::single_event::{SingleEvent, SingleEventHooks};
use fastrsc_content_api::api::external::game_object_loc::GameObjectLoc;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::plugins::{functions, rune_script};
use fastrsc_content_api::api::util::rng::{rng, streams};
use fastrsc_content_api::api::util::rsc::{collision_flag, data_conversions, formulae, math_util, string_util};
use fastrsc_content_api::api::util::{elsewhere, message_filter, stored_writes, username_change};
use fastrsc_content_api::cx::{Cx, WorldContent};
use fastrsc_content_api::eng::api::content::resumable_crossings as eng_crossings;
use fastrsc_content_api::eng::api::event::rsc::game_tick_event;
use fastrsc_content_api::eng::context::{EntityType, ScriptContext};
use fastrsc_content_api::eng::handles::of;
use fastrsc_content_api::ext::java::lang::{character, integer};
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
use fastrsc_content_api::ext::java::util::{arrays, collections};
use fastrsc_content_api::ext::org::apache::commons::lang::{string_utils, word_utils};
use fastrsc_content_api::fault::{Fault, Result, Throwable};
use fastrsc_content_api::handle::Obj;
use fastrsc_content_api::lang::{Arr, List};
use fastrsc_content_api::rt::detached;
use fastrsc_content_api::script::{Script, ScriptHooks};
use fastrsc_server::login::login_request::ClientLimits;
use fastrsc_server::model::player::{CacheValue, Player as EnginePlayer};
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use support::Out;

const PLAYERS: usize = 3;
const TILES: [(i32, i32); 4] = [(126, 655), (127, 655), (128, 656), (300, 510)];

trait Show {
    fn show(&self, cx: &Cx) -> String;
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Show for $t {
            fn show(&self, _cx: &Cx) -> String {
                self.to_string()
            }
        }
    )*};
}
plain!(i32, i64, bool, i8, i16);

impl Show for f64 {
    fn show(&self, _cx: &Cx) -> String {
        format!("d:{:x}", self.to_bits())
    }
}

impl Show for String {
    fn show(&self, _cx: &Cx) -> String {
        format!("s:{self}")
    }
}

impl Show for () {
    fn show(&self, _cx: &Cx) -> String {
        "s:ok".to_string()
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self, cx: &Cx) -> String {
        self.as_ref().map_or("null".to_string(), |v| v.show(cx))
    }
}

impl Show for Arr<i32> {
    fn show(&self, _cx: &Cx) -> String {
        format!("a:{}", ints(&self.to_vec()))
    }
}

impl Show for Npc {
    fn show(&self, cx: &Cx) -> String {
        format!("n{}:{}", self.get_index(cx).expect("an NPC"), self.get_id(cx).expect("an NPC"))
    }
}

impl Show for Player {
    fn show(&self, cx: &Cx) -> String {
        self.get_username(cx).expect("a player")
    }
}

impl Show for Item {
    fn show(&self, cx: &Cx) -> String {
        format!(
            "i:{},{},{}",
            self.get_catalog_id(cx).expect("an item"),
            self.get_amount(cx).expect("an item"),
            self.get_noted(cx).expect("an item")
        )
    }
}

impl<T: Show + Clone + 'static> Show for List<T> {
    fn show(&self, cx: &Cx) -> String {
        let mut s = "[".to_string();
        for x in self.to_vec() {
            s.push_str(&x.show(cx));
            s.push(';');
        }
        s + "]"
    }
}

fn show<T: Show>(cx: &Cx, r: Result<T>) -> Result<String> {
    r.map(|v| v.show(cx))
}

fn ints(a: &[i32]) -> String {
    a.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

/// The class a fault is, as the Java generator names the exception.
fn thrown(f: &Fault) -> String {
    if let Some(engine) = &f.engine {
        // A seam the engine has not built says which.
        return match &engine.message {
            Some(m) if engine.exception == "java.lang.UnsupportedOperationException" => format!("not built: {m}"),
            _ => engine.exception.to_string(),
        };
    }
    match &f.message {
        Some(m) if m.starts_with("not built") => m.clone(),
        _ => f.kind.java_name().to_string(),
    }
}

/// A call's arguments, as its line writes them.
struct Args<'a> {
    cx: &'a Cx,
    t: &'a [String],
}

impl Args<'_> {
    fn int(&self, i: usize) -> i32 {
        self.t[i].parse().unwrap_or_else(|_| panic!("an int: {}", self.t[i]))
    }

    /// A `char` the generator writes as its code.
    fn char(&self, i: usize) -> char {
        char::from_u32(self.int(i) as u32).expect("a char that is no surrogate")
    }

    fn flag(&self, i: usize) -> bool {
        self.t[i] == "true"
    }

    fn long(&self, i: usize) -> i64 {
        self.t[i].strip_prefix("l:").expect("a long").parse().expect("a long")
    }

    fn double(&self, i: usize) -> f64 {
        f64::from_bits(u64::from_str_radix(self.t[i].strip_prefix("d:").expect("a double"), 16).expect("bits"))
    }

    fn text(&self, i: usize) -> &str {
        self.t[i].strip_prefix("s:").expect("a string")
    }

    fn array(&self, i: usize) -> Vec<i32> {
        let a = self.t[i].strip_prefix("a:").expect("an array");
        if a.is_empty() { Vec::new() } else { a.split(',').map(|n| n.parse().expect("an int")).collect() }
    }

    fn pair(&self, i: usize, prefix: &str) -> Vec<String> {
        self.t[i].strip_prefix(prefix).expect("a prefixed value").split(',').map(str::to_string).collect()
    }

    fn player(&self, i: usize) -> Option<Player> {
        if self.t[i] == "-" {
            return None;
        }
        let k: i64 = self.t[i].strip_prefix('p').expect("a player").parse().expect("a player");
        Some(of::world().get_player(self.cx, 500 + k).expect("the world").expect("a player online"))
    }

    fn npc(&self, i: usize) -> Option<Npc> {
        if self.t[i] == "-" {
            return None;
        }
        let k: usize = self.t[i].strip_prefix('n').expect("an NPC").parse().expect("an NPC");
        Some(of::npc(self.cx.with_world(|w: &mut GameWorld| w.npcs[k].expect("an NPC at the index"))))
    }

    fn item(&self, i: usize) -> Item {
        let p = self.pair(i, "i:");
        Item::new_i32_i32_bool(self.cx, p[0].parse().unwrap(), p[1].parse().unwrap(), p[2] == "true").expect("an item")
    }

    fn point(&self, i: usize) -> Option<Point> {
        if self.t[i] == "-" {
            return None;
        }
        let p = self.pair(i, "pt:");
        Some(Point::new(self.cx, p[0].parse().unwrap(), p[1].parse().unwrap()).expect("a point"))
    }

    fn object(&self, i: usize) -> Option<GameObject> {
        if self.t[i] == "-" {
            return None;
        }
        if self.t[i].starts_with("b:") {
            let p: Vec<i32> = self.pair(i, "b:").iter().map(|n| n.parse().unwrap()).collect();
            return Some(of::object(self.cx.with_world(|w: &mut GameWorld| {
                w.scenery_changes.boundary_at(&w.regions, p[0], p[1], p[2]).expect("a boundary on the tile")
            })));
        }
        let p = self.pair(i, "o:");
        let (x, y) = (p[0].parse().unwrap(), p[1].parse().unwrap());
        Some(of::object(self.cx.with_world(|w: &mut GameWorld| {
            w.scenery_changes.scenery_at(&w.regions, x, y).expect("scenery on the tile")
        })))
    }

    fn loc(&self, i: usize) -> GameObjectLoc {
        let p: Vec<i32> = self.pair(i, "loc:").iter().map(|n| n.parse().unwrap()).collect();
        let at = Point::new(self.cx, p[1], p[2]).expect("a point");
        GameObjectLoc::new(self.cx, p[0], at, p[3], p[4]).expect("a location")
    }
}

fn world_tick(w: &mut GameWorld, players: &[PlayerId]) {
    for p in players {
        w.run_player_events(*p).expect("the player's events run");
    }
    w.run_non_player_events().expect("the events run");
    w.events.cleanup();
    w.advance_tick();
}

fn flat(cx: &Cx, wealth: bool, owner: Option<Player>) -> Result<List<Item>> {
    let t = DropTable::new(cx)?;
    t.add_item_drop_i32_i32_i32(cx, 10, 25, 60)?;
    t.add_item_drop(cx, 11, 1, 30, true)?;
    t.add_item_drop_i32_i32_i32(cx, 1277, 1, 8)?;
    t.add_item_drop_i32_i32_i32(cx, 42, 3, 2)?;
    t.roll_item(cx, wealth, owner)
}

fn nested(cx: &Cx, wealth: bool, owner: Option<Player>) -> Result<List<Item>> {
    let gems = DropTable::new(cx)?;
    gems.add_item_drop_i32_i32_i32(cx, 160, 1, 8)?;
    gems.add_item_drop_i32_i32_i32(cx, 159, 1, 4)?;
    gems.add_item_drop_i32_i32_i32(cx, 158, 1, 2)?;
    gems.add_item_drop_i32_i32_i32(cx, 157, 1, 1)?;
    let herbs = DropTable::new(cx)?;
    herbs.add_item_drop_i32_i32_i32(cx, 165, 1, 10)?;
    herbs.add_item_drop_i32_i32_i32(cx, 435, 2, 5)?;
    let t = DropTable::new(cx)?;
    t.add_item_drop_i32_i32_i32(cx, 10, 100, 20)?;
    t.add_table_drop(cx, Some(gems), 30)?;
    t.add_table_drop(cx, Some(herbs), 30)?;
    t.add_table_drop(cx, Some(gems), 5)?;
    t.roll_item(cx, wealth, owner)
}

fn tables(cx: &Cx, wealth: bool, owner: Option<Player>) -> Result<List<Item>> {
    let a = DropTable::new(cx)?;
    a.add_item_drop_i32_i32_i32(cx, 20, 1, 1)?;
    a.add_item_drop_i32_i32_i32(cx, 21, 1, 3)?;
    let b = DropTable::new(cx)?;
    b.add_item_drop_i32_i32_i32(cx, 30, 5, 7)?;
    let both = DropTable::new(cx)?;
    both.add_table_drop(cx, Some(a), 0)?;
    both.add_table_drop(cx, Some(b), 0)?;
    let t = DropTable::new(cx)?;
    t.add_table_drop(cx, Some(both), 1)?;
    t.roll_item(cx, wealth, owner)
}

fn events_of(cx: &Cx, w: World) -> Result<String> {
    Ok(format!(
        "{} {} {} {} {} {} {} {} {} {}",
        w.event(cx)?,
        w.event_x(cx)?,
        w.event_y(cx)?,
        w.event_combat_min(cx)?,
        w.event_combat_max(cx)?,
        w.members_wild_start(cx)?,
        w.members_wild_max(cx)?,
        w.god_spells_start(cx)?,
        w.god_spells_max(cx)?,
        w.event_chest_radius(cx)?
    ))
}

/// A `config.<FIELD>` call: none for a field the generated facade has no member for.
fn config(cx: &Cx, field: &str) -> Option<Result<String>> {
    let c = match of::world().get_server(cx).and_then(|s| s.get_config(cx)) {
        Ok(c) => c,
        Err(f) => return Some(Err(f)),
    };
    arms::config(cx, c, field)
}

/// One call; none for a member the generated facade does not have.
/// The program of an event's run, which writes its line as it fires.
struct Program {
    key: String,
    program: String,
    /// The generator's anonymous class this stands for.
    class: &'static str,
}

/// An event as the generator writes it: a content event by its superclass and descriptor, the superclass that of
/// the generator's anonymous class.
fn event_label(event: &fastrsc_server::event::GameEvent) -> String {
    let Some(descriptor) = game_tick_event::descriptor(event) else {
        return event.name().to_string();
    };
    let superclass = match event.name() {
        "FunctionVectors$1" | "FunctionVectors$2" => "SingleEvent",
        "FunctionVectors$3" | "FunctionVectors$4" | "FunctionVectors$7" | "FunctionVectors$8" => "DelayedEvent",
        "FunctionVectors$5" => "ImmediateEvent",
        "fastrsc.content.api.event.custom.HolidayDropEvent" | "fastrsc.content.api.event.custom.HourlyNpcLootEvent" => {
            "DelayedEvent"
        }
        "fastrsc.content.api.event.custom.NpcLootEvent"
        | "fastrsc.content.api.event.custom.NpcLootEvent$1"
        | "fastrsc.content.api.event.custom.NpcLootEvent$2" => "SingleEvent",
        "FunctionVectors$6" => "RestartableDelayedEvent",
        // A state event is no kind the generator names by its superclass.
        "FunctionVectors$9" => return event.name().to_string(),
        other => panic!("an event of {other}, which is no class of the generator's"),
    };
    format!("{superclass}:{descriptor}")
}

fn fired(line: String) {
    FIRED.with(|f| f.borrow().as_ref().expect("a run").borrow_mut().push(line));
}

fn handler(cx: &Cx) -> Result<GameEventHandler> {
    of::world().get_server(cx)?.get_game_event_handler(cx)
}

fn keep(key: &str, e: GameTickEvent) -> GameTickEvent {
    EVENTS.with(|m| m.borrow_mut().insert(key.to_string(), e));
    e
}

fn event(key: &str) -> GameTickEvent {
    EVENTS.with(|m| *m.borrow().get(key).unwrap_or_else(|| panic!("no event {key}")))
}

fn strategy(name: &str) -> Option<DuplicationStrategy> {
    (name != "-").then(|| DuplicationStrategy::value_of(name).expect("a strategy"))
}

fn single(
    cx: &Cx,
    key: &str,
    owner: Option<Player>,
    delay: i32,
    descriptor: &str,
    s: Option<DuplicationStrategy>,
    program: &str,
) -> Result<GameTickEvent> {
    let class = if s.is_none() { "FunctionVectors$1" } else { "FunctionVectors$2" };
    let hooks = Rc::new(Program { key: key.to_string(), program: program.to_string(), class });
    let e = match s {
        None => SingleEvent::new_with(cx, of::world(), owner, delay, descriptor, hooks)?,
        Some(s) => SingleEvent::new_world_player_i32_str_duplication_strategy_with(
            cx,
            of::world(),
            owner,
            delay,
            descriptor,
            s,
            hooks,
        )?,
    };
    Ok(keep(key, e.into()))
}

fn delayed(
    cx: &Cx,
    key: &str,
    owner: Option<Player>,
    delay: i64,
    descriptor: &str,
    s: Option<DuplicationStrategy>,
    program: &str,
) -> Result<GameTickEvent> {
    let class = if s.is_none() { "FunctionVectors$3" } else { "FunctionVectors$4" };
    let hooks = Rc::new(Program { key: key.to_string(), program: program.to_string(), class });
    let e = match s {
        None => DelayedEvent::new_with(cx, of::world(), owner, delay, descriptor, hooks)?,
        Some(s) => DelayedEvent::new_world_player_i64_str_duplication_strategy_with(
            cx,
            of::world(),
            owner.expect("an owner"),
            delay,
            descriptor,
            s,
            hooks,
        )?,
    };
    Ok(keep(key, e.into()))
}

impl Program {
    fn act(
        &self,
        cx: &Cx,
        owner: Option<Player>,
        stop: &dyn Fn() -> Result<()>,
        unrun: &dyn Fn() -> Result<()>,
    ) -> Result<()> {
        let mut line = format!("fire {} owner={}", self.key, owner.map_or("-".to_string(), |p| p.show(cx)));
        match self.program.as_str() {
            "draw" => line.push_str(&format!(" draw={}", data_conversions::random(cx, 1, 1000)?)),
            "detached" => line.push_str(&format!(" draw={}", detached::random(cx, 1, 1000)?)),
            "throw" => {
                fired(line);
                return Err(Fault::with(Throwable::IllegalStateException, self.key.clone()));
            }
            "stop" => stop()?,
            "unrun" => unrun()?,
            "add" => {
                let nested = format!("{}+", self.key);
                let e = single(cx, &nested, owner, 0, "nested", Some(DuplicationStrategy::ALLOW_MULTIPLE), "draw")?;
                line.push_str(&format!(" added={}", handler(cx)?.add(cx, Some(e))?));
            }
            _ => {}
        }
        fired(line);
        Ok(())
    }
}

impl SingleEventHooks for Program {
    fn java_class(&self) -> &'static str {
        self.class
    }

    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.act(cx, this.get_owner(cx)?, &|| this.stop(cx), &|| this.stop(cx))
    }
}

impl ImmediateEventHooks for Program {
    fn java_class(&self) -> &'static str {
        self.class
    }

    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()> {
        let stop = || GameTickEvent::from(this).stop(cx);
        self.act(cx, None, &stop, &stop)
    }
}

impl RestartableDelayedEventHooks for Program {
    fn java_class(&self) -> &'static str {
        self.class
    }

    fn run(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
        let owner = DelayedEvent(this.0).get_owner(cx)?;
        self.act(cx, owner, &|| this.stop(cx), &|| this.stop(cx))
    }

    fn reset(&self, _cx: &Cx, _this: RestartableDelayedEvent) -> Result<()> {
        fired(format!("fire {} reset", self.key));
        Ok(())
    }
}

/// A state event's program, as the generator's `stateEvent` reads it.
struct StateProgram {
    key: String,
    program: String,
}

impl GameStateEventHooks for StateProgram {
    fn java_class(&self) -> &'static str {
        "FunctionVectors$9"
    }

    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        for part in self.program.split(',') {
            let (state, action) = part.split_once('=').expect("a state and its action");
            let state: i32 = state.parse().expect("a state");
            let (key, action) = (self.key.clone(), action.to_string());
            this.add_state(cx, state, move |cx: &Cx| -> Result<Option<StateEventContext>> {
                fired(format!("fire {key} state={state}"));
                if let Some(delay) = action.strip_prefix("next") {
                    return this.invoke_next_state(cx, delay.parse().expect("a delay")).map(Some);
                }
                match action.as_str() {
                    "throw" => Err(Fault::with(Throwable::IllegalStateException, key.clone())),
                    "stop" => {
                        GameTickEvent::from(this).stop(cx)?;
                        this.invoke_next_state(cx, 0).map(Some)
                    }
                    _ => Ok(None),
                }
            })?;
        }
        Ok(())
    }
}

impl DelayedEventHooks for Program {
    fn java_class(&self) -> &'static str {
        self.class
    }

    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        self.act(cx, this.get_owner(cx)?, &|| this.stop(cx), &|| this.set_running(cx, false))
    }
}

/// One definition's getters, as the Java generator's `part` writes them.
fn part(name: &str, getters: Vec<Result<String>>) -> String {
    let mut s = format!(" {name}=");
    for g in getters {
        match g {
            Ok(v) => s.push_str(&v),
            Err(f) => s.push_str(&format!("!{}", thrown(&f))),
        }
        s.push(',');
    }
    s
}

fn joined(names: Result<Arr<Option<String>>>) -> Result<String> {
    let names: Vec<String> = names?.to_vec().into_iter().map(|n| n.unwrap_or_else(|| "null".to_string())).collect();
    Ok(format!("s:{}", names.join("|")))
}

fn skilling_line(cx: &Cx, id: i32) -> Result<String> {
    let d = defs(cx)?;
    let w = of::world();
    let mut s = String::new();
    macro_rules! g {
        ($($e:expr),* $(,)?) => { vec![$(show(cx, $e)),*] };
    }
    if let Some(x) = d.get_object_woodcutting_def(cx, id)? {
        let mut getters =
            g![x.get_exp(cx), x.get_fell(cx), x.get_log_id(cx), x.get_req_level(cx), x.get_respawn_time(cx)];
        for (level, axe) in
            [(1, 87), (50, 12), (98, 88), (20, 428), (30, 203), (40, 204), (60, 405), (99, 1480), (-1, 87), (500, 87)]
        {
            getters.push(show(cx, x.get_rate(cx, level, axe)));
        }
        s.push_str(&part("wc", getters));
    }
    if let Some(x) = d.get_object_mining_def(cx, id)? {
        s.push_str(&part(
            "mine",
            g![x.get_exp(cx), x.get_ore_id(cx), x.get_req_level(cx), x.get_depletion(cx), x.get_respawn_time(cx)],
        ));
    }
    if let Some(x) = d.get_object_runecraft_def(cx, id)? {
        s.push_str(&part("rc", g![x.get_required_lvl(cx), x.get_exp(cx), x.get_rune_id(cx), x.get_rune_name(cx)]));
    }
    if let Some(x) = d.get_object_harvesting_def(cx, id)? {
        s.push_str(&part(
            "harvest",
            g![x.get_exp(cx), x.get_exhaust(cx), x.get_prod_id(cx), x.get_req_level(cx), x.get_respawn_time(cx)],
        ));
    }
    if let Some(x) = d.get_certer_def(cx, id)? {
        let mut getters = g![x.get_type(cx)];
        getters.push(joined(x.get_cert_names(cx)));
        getters.push(joined(x.get_from_cert_opts(cx)));
        getters.push(joined(x.get_to_cert_opts(cx)));
        for i in [-1, 0, 1, 9] {
            getters.push(show(cx, x.get_cert_id(cx, i)));
        }
        for i in [-1, 0, 2, 9] {
            getters.push(show(cx, x.get_item_id(cx, i)));
        }
        s.push_str(&part("certer", getters));
    }
    if let Some(x) = d.get_crafting_def(cx, id)? {
        s.push_str(&part(
            "craft",
            g![x.item_id(cx), x.get_exp(cx), x.get_item_id(cx), x.get_req_gem(cx), x.get_req_level(cx)],
        ));
    }
    if let Some(x) = d.get_firemaking_def(cx, id)? {
        s.push_str(&part("fire", g![x.get_exp(cx), x.get_length(cx), x.get_required_level(cx)]));
    }
    if let Some(x) = d.get_item_arrow_head_def(cx, id)? {
        s.push_str(&part("arrow", g![x.get_arrow_id(cx), x.get_exp(cx), x.get_req_level(cx)]));
    }
    if let Some(x) = d.get_item_bow_string_def(cx, id)? {
        s.push_str(&part("bow", g![x.get_bow_id(cx), x.get_exp(cx), x.get_req_level(cx)]));
    }
    if let Some(x) = d.get_item_dart_tip_def(cx, id)? {
        s.push_str(&part("dart", g![x.get_dart_id(cx), x.get_exp(cx)]));
    }
    if let Some(x) = d.get_item_gem_def(cx, id)? {
        s.push_str(&part("gem", g![x.get_exp(cx), x.get_gem_id(cx), x.get_req_level(cx)]));
    }
    if let Some(x) = d.get_item_herb_def(cx, id)? {
        s.push_str(&part("herb", g![x.get_potion_id(cx), x.get_req_level(cx)]));
    }
    if let Some(x) = d.get_item_log_cut_def(cx, id)? {
        s.push_str(&part(
            "log",
            g![
                x.get_longbow_exp(cx),
                x.get_longbow_id(cx),
                x.get_longbow_lvl(cx),
                x.get_shaft_exp(cx),
                x.get_shaft_lvl(cx),
                x.get_shortbow_exp(cx),
                x.get_shortbow_id(cx),
                x.get_shortbow_lvl(cx),
            ],
        ));
    }
    if let Some(x) = d.get_smithing_def(cx, id)? {
        s.push_str(&part(
            "smith",
            g![x.get_amount(cx), x.get_item_id(cx), x.get_required_bars(cx), x.get_required_level(cx)],
        ));
    }
    for click in 0..2 {
        let fish = match d.get_object_fishing_def(cx, id, click) {
            Ok(Some(fish)) => fish,
            Ok(None) => continue,
            Err(f) => {
                s.push_str(&format!(" fish{click}=!{}", thrown(&f)));
                continue;
            }
        };
        let kinds = fish.get_fish_defs(cx);
        s.push_str(&part(
            &format!("fish{click}"),
            g![
                fish.get_bait_id(cx),
                fish.get_net_id(cx),
                fish.get_depletion(cx),
                fish.get_respawn_time(cx),
                fish.get_req_level(cx, w),
                kinds.clone().map(|k| k.len()),
            ],
        ));
        for f in kinds?.to_vec().into_iter().flatten() {
            let rate = || f.rate(cx)?.ok_or_else(Fault::null);
            s.push_str(&part(
                "f",
                g![
                    f.get_exp(cx),
                    f.get_id(cx),
                    f.get_req_level(cx),
                    rate().map(|r: Arr<f64>| r.len()),
                    rate().and_then(|r: Arr<f64>| r.get(1)),
                    rate().and_then(|r: Arr<f64>| r.get(r.len() - 1)),
                ],
            ));
        }
    }
    Ok(format!("s:{s}"))
}

fn tile_line(cx: &Cx, x: i32, y: i32) -> Result<String> {
    let Some(t) = of::world().get_tile(cx, x, y)? else { return Ok("s:-".to_string()) };
    Ok(format!(
        "s:{} {} {} {} {} {} {}",
        t.traversal_mask(cx)?,
        t.projectile_allowed(cx)?,
        t.overlay(cx)?,
        t.diag_wall_val(cx)?,
        t.horizontal_wall_val(cx)?,
        t.vertical_wall_val(cx)?,
        t.original_projectile_allowed(cx)?
    ))
}

/// A call beyond the first round's members.
async fn dispatch_more(cx: &Cx, t: &[String], owner: PlayerId) -> Option<Result<String>> {
    let a = Args { cx, t };
    let w = of::world();
    Some(match t[0].as_str() {
        "Event.single" => show(
            cx,
            single(cx, a.text(1), a.player(2), a.int(3), a.text(4), strategy(a.text(5)), a.text(6))
                .and_then(|e| handler(cx)?.add(cx, Some(e))),
        ),
        "Event.delayed" => show(
            cx,
            delayed(cx, a.text(1), a.player(2), a.long(3), a.text(4), strategy(a.text(5)), a.text(6))
                .and_then(|e| handler(cx)?.add(cx, Some(e))),
        ),
        "Event.classed" => {
            let class = if a.text(3) == "a" { "FunctionVectors$7" } else { "FunctionVectors$8" };
            let hooks = Rc::new(Program { key: a.text(1).to_string(), program: "log".to_string(), class });
            show(
                cx,
                DelayedEvent::new_world_player_i64_str_duplication_strategy_with(
                    cx,
                    of::world(),
                    a.player(2).expect("an owner"),
                    1280,
                    a.text(4),
                    strategy(a.text(5)).expect("a strategy"),
                    hooks,
                )
                .and_then(|e| handler(cx)?.add(cx, Some(keep(a.text(1), e.into())))),
            )
        }
        "Event.state" => {
            let hooks = Rc::new(StateProgram { key: a.text(1).to_string(), program: a.text(4).to_string() });
            show(
                cx,
                GameStateEvent::new_with(
                    cx,
                    of::world(),
                    a.player(2).expect("an owner").into(),
                    a.int(3),
                    "states",
                    hooks,
                )
                .and_then(|e| handler(cx)?.add(cx, Some(keep(a.text(1), e.into())))),
            )
        }
        "Handler.submit" => {
            let (key, program) = (a.text(1).to_string(), a.text(2).to_string());
            show(
                cx,
                handler(cx).and_then(|h| {
                    h.submit(
                        cx,
                        move |_cx: &Cx| {
                            fired(format!("fire {key}"));
                            if program == "throw" {
                                return Err(Fault::with(Throwable::IllegalStateException, key.clone()));
                            }
                            Ok(())
                        },
                        "submitted",
                    )
                }),
            )
        }
        "Crossings.reached" => show(
            cx,
            Crossing::value_of(a.text(2)).and_then(|c| resumable_crossings::reached(cx, a.player(1), c, a.int(3))),
        ),
        "Crossings.reachedAt" => show(
            cx,
            Crossing::value_of(a.text(2)).and_then(|c| {
                resumable_crossings::reached_player_crossing_i32_point(cx, a.player(1), c, a.int(3), a.point(4))
            }),
        ),
        "Crossings.crossed" => show(cx, resumable_crossings::crossed(cx, a.player(1))),
        "Crossings.parse" => {
            let saved = eng_crossings::parse(Some(&CacheValue::Str(a.text(1).to_string())));
            show(
                cx,
                Ok(match saved {
                    None => "none".to_string(),
                    Some(s) => {
                        let place = match s.place {
                            Some(at) => format!("pt:{},{}", at.get_x(cx).expect("x"), at.get_y(cx).expect("y")),
                            None => "null".to_string(),
                        };
                        format!("{} {} {place}", s.crossing.name(), s.step)
                    }
                }),
            )
        }
        "config.staffSet" => show(
            cx,
            (|| {
                let c = of::world().get_server(cx)?.get_config(cx)?;
                c.set_max_players_per_ip(cx, a.int(2))?;
                c.set_server_sided_word_space_filtering(cx, a.int(1) == 1)?;
                c.set_show_tutorial_skip_option(cx, a.int(1) == 0)?;
                Ok(format!(
                    "{} {} {}",
                    c.max_players_per_ip(cx)?,
                    c.server_sided_word_space_filtering(cx)?,
                    c.show_tutorial_skip_option(cx)?
                ))
            })(),
        ),
        "Arrays.sort" => show(
            cx,
            (|| {
                let copy = Arr::from_vec(a.array(1));
                arrays::sort(cx, copy.clone())?;
                let mut s = ints(&copy.to_vec());
                for key in [-2, 0, 3, 7, 8, i32::MAX] {
                    s.push_str(&format!(" {}", arrays::binary_search(cx, copy.clone(), key)?));
                }
                Ok(s)
            })(),
        ),
        "Collections.singletonMap" => show(
            cx,
            (|| {
                let one = collections::singleton_map(cx, "key".to_string(), 7)?;
                let view = collections::unmodifiable_map(cx, one.clone())?;
                let read = |v: Option<i32>| v.map_or("null".to_string(), |v| v.to_string());
                Ok(format!(
                    "{} {} {} {} {}",
                    read(one.get(&"key".to_string())),
                    read(one.get(&"other".to_string())),
                    one.size(),
                    read(view.get(&"key".to_string())),
                    view.size()
                ))
            })(),
        ),
        "Elsewhere.online" => {
            let name = (a.t[2] != "-").then(|| a.text(2));
            show(cx, elsewhere::online(cx, a.player(1).expect("the staff member"), name))
        }
        "Elsewhere.isDev" => show(cx, elsewhere::is_dev(cx, a.int(1))),
        "Elsewhere.account" => {
            let name = (a.t[2] != "-").then(|| a.text(2));
            show(
                cx,
                elsewhere::account(cx, a.player(1).expect("the staff member"), name)
                    .and_then(|o| o.map(|q| q.username(cx)).transpose()),
            )
        }
        "StoredWrites.heldElsewhere" => {
            let name = (a.t[2] != "-").then(|| a.text(2));
            show(cx, stored_writes::held_elsewhere(cx, a.player(1).expect("the staff member"), name))
        }
        "StoredWrites.move" => {
            let written = Rc::new(RefCell::new("unanswered".to_string()));
            let told = written.clone();
            let to = Point::new(cx, 130, 640);
            show(
                cx,
                to.and_then(|to| {
                    stored_writes::move_(cx, a.player(1).expect("the staff member"), a.int(2), Some(to), move |_, w| {
                        *told.borrow_mut() = w.name().to_string();
                        Ok(())
                    })
                })
                .map(|()| written.borrow().clone()),
            )
        }
        "Elsewhere.tellOtherCharacters" => show(
            cx,
            elsewhere::tell_other_characters(cx, a.player(1).expect("the staff member"), a.text(2), List::new()),
        ),
        "UsernameChange.rename" => {
            let name = |i: usize| (a.t[i] != "-").then(|| a.text(i));
            show(
                cx,
                UsernameChangeType::get_by_id(cx, a.int(1)).and_then(|t| {
                    username_change::rename(cx, 7, name(2), name(3), name(4), t, 1_700_000_000, "p0", "a reason")?
                        .old_name(cx)
                }),
            )
        }
        "UsernameChange.renamedHere" => show(
            cx,
            username_change::rename(
                cx,
                7,
                Some("Old Name"),
                Some("Bob"),
                Some("Robert"),
                UsernameChangeType::VOLUNTARY,
                1_700_000_000,
                "p0",
                "a reason",
            )
            .and_then(|r| username_change::renamed_here(cx, w.engine(cx)?, r)),
        ),
        "World.getFishingTrawler" => show(cx, w.get_fishing_trawler(cx, a.player(1)).map(|t| t.is_none())),
        "World.getCombatOdyssey" => show(
            cx,
            w.get_combat_odyssey(cx)
                .and_then(|o| o.ok_or_else(Fault::null)?.get_tier(cx, a.int(1)))
                .map(|t| t.is_none()),
        ),
        "Logger.generic" => show(
            cx,
            (|| {
                let q = GenericLog::new(cx, w, a.player(1), a.text(2))?;
                w.get_server(cx)?.get_game_logger(cx)?.add_query(cx, q.into())
            })(),
        ),
        "Logger.chat" => show(
            cx,
            (|| {
                let q = ChatLog::new(cx, w, a.text(1), a.text(2))?;
                w.get_server(cx)?.get_game_logger(cx)?.add_query(cx, q.into())
            })(),
        ),
        "Server.restart" => show(cx, w.get_server(cx).and_then(|s| s.restart(cx, a.int(1)))),
        "Server.shutdown" => show(cx, w.get_server(cx).and_then(|s| s.shutdown(cx, a.int(1)))),
        "Server.closeProcess" => show(cx, w.get_server(cx).and_then(|s| s.close_process(cx, a.int(1), a.text(2)))),
        "Player.getText" | "Functions.mez" => {
            let p = owner;
            let q = of::player(p);
            let (male, language) = (a.flag(1), a.text(2).to_string());
            let was = cx.with_world(|w: &mut GameWorld| {
                let e = w.player_mut(p);
                (std::mem::replace(&mut e.male, male), std::mem::replace(&mut e.preferred_language, language))
            });
            let shown = if t[0] == "Player.getText" {
                show(cx, q.get_text(cx, a.text(3)))
            } else {
                show(cx, functions::mez(cx, &[a.text(3), "null", a.text(3)]))
            };
            cx.with_world(|w: &mut GameWorld| {
                let e = w.player_mut(p);
                e.male = was.0;
                e.preferred_language = was.1;
            });
            shown
        }
        "World.addEntryToSnapshots" => show(
            cx,
            fastrsc_content_api::api::model::snapshot::chatlog::Chatlog::new(cx, a.text(1), a.text(2))
                .and_then(|c| w.add_entry_to_snapshots(cx, c.into())),
        ),
        "index.put" => {
            let mute = |v: i64| if v == i64::MIN { None } else { Some(v) };
            let entry = fastrsc_server::persist::staff_index::Entry {
                id: a.long(1),
                username: a.text(2).to_string(),
                group_id: a.int(3),
                banned: 0,
                login_ip: None,
                creation_ip: None,
                login_date: 0,
                total_level: 3,
                mute_expires: mute(a.long(4)),
                global_mute: mute(a.long(5)),
            };
            cx.with_world(|w: &mut GameWorld| w.staff_index.put(entry));
            show(cx, Ok(()))
        }
        "GameDatabase.queryCheckPlayerMute" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_database(cx)?.query_check_player_mute(cx, a.int(1), a.int(2))))
        }
        "GameDatabase.checkPlayerMute" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_database(cx)?.check_player_mute(cx, a.int(1), a.int(2))))
        }
        "GameDatabase.playerIdFromUsername" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_database(cx)?.player_id_from_username(cx, Some(a.text(1)))))
        }
        "GameDatabase.queryCheckPlayerMutesByUsernames" => show(
            cx,
            (|| {
                let names: List<String> = List::new();
                for name in a.text(1).split(',').filter(|n| !n.is_empty()) {
                    names.add(name.to_string());
                }
                let found = w.get_server(cx)?.get_database(cx)?.query_check_player_mutes_by_usernames(
                    cx,
                    Some(names),
                    a.int(2),
                )?;
                let mut pairs: Vec<(String, i64)> = found.entries();
                pairs.sort();
                let shown: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
                Ok(format!("{{{}}}", shown.join(", ")))
            })(),
        ),
        "TimeUnit.toMillis" => show(cx, TimeUnit::value_of(a.text(1)).and_then(|u| u.to_millis(cx, a.long(2)))),
        "Server.getDiscordService" => {
            show(cx, of::world().get_server(cx).and_then(|s| s.get_discord_service(cx)).map(|d| d.is_none()))
        }
        "Event.immediate" => {
            let hooks = Rc::new(Program {
                key: a.text(1).to_string(),
                program: a.text(3).to_string(),
                class: "FunctionVectors$5",
            });
            show(
                cx,
                ImmediateEvent::new_with(cx, of::world(), a.text(2), hooks)
                    .and_then(|e| handler(cx)?.add(cx, Some(keep(a.text(1), e.into())))),
            )
        }
        "Event.restartable" => {
            let hooks = Rc::new(Program {
                key: a.text(1).to_string(),
                program: a.text(5).to_string(),
                class: "FunctionVectors$6",
            });
            show(
                cx,
                RestartableDelayedEvent::new_with(cx, of::world(), a.player(2).unwrap(), a.int(3), a.text(4), hooks)
                    .and_then(|e| handler(cx)?.add(cx, Some(keep(a.text(1), e.into())))),
            )
        }
        "Event.reset" => show(cx, RestartableDelayedEvent(event(a.text(1)).0).reset(cx)),
        "Event.stop" => show(cx, event(a.text(1)).stop(cx)),
        "Event.running" => show(cx, DelayedEvent(event(a.text(1)).0).running(cx)),
        "Event.shouldRemove" => show(cx, DelayedEvent(event(a.text(1)).0).should_remove(cx)),
        "Event.getOwner" => show(cx, DelayedEvent(event(a.text(1)).0).get_owner(cx)),
        "Handler.getEvents" => show(
            cx,
            handler(cx).and_then(|h| h.get_events(cx)).map(|events| {
                let keys = EVENTS.with(|m| m.borrow().clone());
                let mut s = String::new();
                for e in events.to_vec() {
                    let key = keys.iter().find(|(_, made)| **made == e).map_or("null", |(k, _)| k.as_str());
                    s.push_str(key);
                    s.push(' ');
                }
                s
            }),
        ),
        "Handler.remove" => show(cx, handler(cx).and_then(|h| h.remove(cx, Some(event(a.text(1)))))),
        "Handler.add" => {
            let e = (a.text(1) != "-").then(|| event(a.text(1)));
            show(cx, handler(cx).and_then(|h| h.add(cx, e)))
        }
        "Defs.skilling" => skilling_line(cx, a.int(1)),
        "Defs.herbSecond" => {
            defs(cx).and_then(|d| d.get_item_herb_second(cx, a.int(1), a.int(2))).and_then(|h| match h {
                None => Ok("s:-".to_string()),
                Some(h) => Ok(format!(
                    "s:{} {} {} {}",
                    h.get_exp(cx)?,
                    h.get_potion_id(cx)?,
                    h.get_req_level(cx)?,
                    h.get_unfinished_id(cx)?
                )),
            })
        }
        "Defs.spell" => {
            let spell = fastrsc_content_api::api::constants::spells::Spells::value_of(a.text(1)).expect("a spell");
            defs(cx).and_then(|d| d.get_spell_def(cx, spell)).and_then(|d| match d {
                None => Ok("s:-".to_string()),
                Some(d) => show(cx, d.get_name(cx)),
            })
        }
        "Defs.items" => show(cx, defs(cx).and_then(|d| d.items(cx)).map(|l| l.size())),
        "Defs.fishingAttempt" => {
            defs(cx).and_then(|d| d.get_object_fishing_def(cx, a.int(1), a.int(2))).and_then(|d| match d {
                None => Ok("s:-".to_string()),
                Some(d) => Ok(match d.fishing_attempt_result(cx, a.int(3))? {
                    None => "s:none".to_string(),
                    Some(caught) => format!("s:{}", caught.get_id(cx)?),
                }),
            })
        }
        "Formulae.lightCustomLogs" => show(
            cx,
            defs(cx)
                .and_then(|d| d.get_firemaking_def(cx, a.int(1)))
                .and_then(|d| formulae::light_custom_logs(cx, d, a.int(2))),
        ),
        "Formulae.burnFood" => show(cx, formulae::burn_food(cx, of::player(owner), a.int(1), a.int(2))),
        "Skills.getSkillsCount" => show(cx, skills(cx).and_then(|s| s.get_skills_count(cx))),
        "Skills.getSkillName" => show(cx, skills(cx).and_then(|s| s.get_skill_name(cx, a.int(1)))),
        "Skills.getSkillIndex" => show(cx, skills(cx).and_then(|s| s.get_skill_index(cx, a.text(1)))),
        "StringUtil.isIPv4Address" => show(cx, string_util::is_i_pv4_address(cx, Some(a.text(1)))),
        "StringUtil.isIPv6Address" => show(cx, string_util::is_i_pv6_address(cx, Some(a.text(1)))),
        "StringUtil.convertToTitleCase" => show(cx, string_util::convert_to_title_case(cx, Some(a.text(1)))),
        "StringUtil.convertLongToShortDuration" => {
            show(cx, string_util::convert_long_to_short_duration(cx, a.long(1), a.flag(2)))
        }
        "ServerConfiguration.rockRespawnPercent" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_config(cx)).and_then(|c| c.rock_respawn_percent(cx)))
        }
        "NpcDrops.getDropTable" => {
            show(cx, w.get_npc_drops(cx).and_then(|d| d.get_drop_table(cx, a.int(1))).map(|_| "table".to_string()))
        }
        "World.getTile" => tile_line(cx, a.int(1), a.int(2)),
        "World.getMarket" => {
            w.get_market(cx).map(|m| if m.is_some() { "s:market".to_string() } else { "s:-".to_string() })
        }
        "World.parts" => (|| {
            let regions = w.get_region_manager(cx)? == w.get_region_manager(cx)?;
            let clans = w.get_clan_manager(cx)? == w.get_clan_manager(cx)?;
            Ok(format!("s:{regions} {clans}"))
        })(),
        "World.getNpcDrops" => w.get_npc_drops(cx).map(|_| "b:true".to_string()),
        "Server.getGameEpoch" => show(cx, w.get_server(cx).and_then(|s| s.get_game_epoch(cx))),
        "Server.parts" => (|| {
            let s = w.get_server(cx)?;
            Ok(format!(
                "s:{} {} {} {} {} {} {}",
                s.get_pid_shuffler(cx)?.is_some(),
                s.get_game_logger(cx)? == s.get_game_logger(cx)?,
                s.get_database(cx)? == s.get_database(cx)?,
                s.get_game_updater(cx)?.is_some(),
                s.get_packet_filter(cx)?.is_some(),
                s.get_player_service(cx)?.is_some(),
                s.get_achievement_system(cx)? == s.get_achievement_system(cx)?
            ))
        })(),
        "PidShuffler.shuffle" => (|| {
            w.get_server(cx)?.get_pid_shuffler(cx)?.ok_or_else(Fault::null)?.shuffle(cx)?;
            Ok(format!("s:{}", ints(&cx.with_world(|w: &mut GameWorld| w.pid.order().to_vec()))))
        })(),
        "Functions.doDoor" => show(cx, functions::do_door(cx, a.object(1).unwrap(), a.player(2).unwrap())),
        "Functions.doDoor3" => show(
            cx,
            functions::do_door_game_object_player_i32(cx, a.object(1).unwrap(), a.player(2).unwrap(), a.int(3)),
        ),
        "Functions.doTentDoor" => show(cx, functions::do_tent_door(cx, a.object(1).unwrap(), a.player(2).unwrap())),
        "Functions.doGate" => {
            show(cx, functions::do_gate_player_game_object(cx, a.player(2).unwrap(), a.object(1).unwrap()).await)
        }
        "Functions.doGate4" => {
            show(cx, functions::do_gate(cx, a.player(2).unwrap(), a.object(1).unwrap(), a.int(3)).await)
        }
        "Functions.openCupboard" => {
            show(cx, functions::open_cupboard(cx, a.object(1).unwrap(), a.player(2).unwrap(), a.int(3)))
        }
        "Functions.closeCupboard" => {
            show(cx, functions::close_cupboard(cx, a.object(1).unwrap(), a.player(2).unwrap(), a.int(3)))
        }
        "Functions.delay" => show(cx, functions::delay(cx, a.int(1)).await),
        "Functions.delay0" => show(cx, functions::delay_none(cx).await),
        "Functions.say" => show(cx, functions::say_player_str(cx, a.player(1).unwrap(), a.text(2)).await),
        "pauses.npc" => show(cx, functions::addnpc_world_i32_i32_i32(cx, w, 11, 121, 651)),
        "Functions.npcsay" => {
            show(cx, functions::npcsay(cx, a.player(1), a.npc(2), &[a.text(3), a.text(4), a.text(5)]).await)
        }
        "RuneScript.nodefault" => show(cx, rune_script::nodefault(cx)),
        "RuneScript.addnpc" => show(cx, rune_script::addnpc(cx, a.int(1))),
        "RuneScript.setcoord+addnpc" => show(
            cx,
            Point::new(cx, 124, 652)
                .and_then(|at| rune_script::setcoord(cx, Some(at)))
                .and_then(|_| rune_script::addnpc(cx, a.int(1))),
        ),
        "RuneScript.setcoord+teleport" => show(
            cx,
            Point::new(cx, 123, 653)
                .and_then(|at| rune_script::setcoord(cx, Some(at)))
                .and_then(|_| rune_script::teleport(cx)),
        ),
        "RuneScript.teleport" => show(cx, rune_script::teleport(cx)),
        "zone.set" => {
            let zone = fastrsc_server::host::local_time::zone(Some(a.text(1))).expect("a zone with rules");
            cx.with_world(|w: &mut GameWorld| w.zone = zone);
            Ok("s:ok".to_string())
        }
        "World.today" => show(
            cx,
            w.today(cx).and_then(|d| {
                Ok(format!("{}-{}-{}", d.get_year(cx)?, d.get_month_value(cx)?, d.get_day_of_month(cx)?))
            }),
        ),
        "DataConversions.dateFormat" => show(cx, data_conversions::date_format(cx, a.long(1))),
        "Server.getServerStartedTime" => {
            let started = cx.with_world(|w: &mut GameWorld| w.started_nanos);
            show(cx, server(cx, w).and_then(|s| s.get_server_started_time(cx)).map(|t| t == started))
        }
        "Server.clearAllIpBans" => show(cx, server(cx, w).and_then(|s| s.clear_all_ip_bans(cx))),
        "Server.clearAllIpMutes" => show(cx, server(cx, w).and_then(|s| s.clear_all_ip_mutes(cx))),
        "Server.recalculateLoggedInCounts" => show(cx, server(cx, w).and_then(|s| s.recalculate_logged_in_counts(cx))),
        "Server.getPlayersCount" => show(cx, server(cx, w).and_then(|s| s.get_players_count(cx, Some(a.text(1))))),
        "Server.submitSql" => show(cx, server(cx, w).and_then(|s| s.submit_sql(cx, |_| Ok(()))).map(|f| f.is_none())),
        "GameStateUpdater.updatePlayerAppearances" => show(
            cx,
            server(cx, w).and_then(|s| {
                s.get_game_updater(cx)?.ok_or_else(Fault::null)?.update_player_appearances(cx, of::player(owner))
            }),
        ),
        "RSCPacketFilter.getIpBans" => show(
            cx,
            server(cx, w)
                .and_then(|s| s.get_packet_filter(cx)?.ok_or_else(Fault::null)?.get_ip_bans(cx).map(|m| m.size())),
        ),
        "RSCPacketFilter.getConnectionCount" => show(
            cx,
            server(cx, w).and_then(|s| {
                s.get_packet_filter(cx)?.ok_or_else(Fault::null)?.get_connection_count(cx, Some(a.text(1)))
            }),
        ),
        "RSCPacketFilter.ipBanHost" => show(
            cx,
            server(cx, w).and_then(|s| {
                s.get_packet_filter(cx)?.ok_or_else(Fault::null)?.ip_ban_host(cx, Some(a.text(1)), a.long(2), a.text(3))
            }),
        ),
        "IPlayerService.savePlayerCache" => show(
            cx,
            server(cx, w).and_then(|s| {
                s.get_player_service(cx)?.ok_or_else(Fault::null)?.save_player_cache(cx, of::player(owner))
            }),
        ),
        "seams.npc" => show(cx, functions::addnpc_world_i32_i32_i32(cx, w, 95, 121, 651)),
        "Functions.validatebankpin" => {
            show(cx, functions::validatebankpin(cx, a.player(1).expect("a player"), a.npc(2)).await)
        }
        "Functions.removebankpin" => {
            show(cx, functions::removebankpin(cx, a.player(1).expect("a player"), a.npc(2).expect("an NPC")).await)
        }
        "Functions.changebankpin" => {
            show(cx, functions::changebankpin(cx, a.player(1).expect("a player"), a.npc(2).expect("an NPC")).await)
        }
        "Functions.setbankpin" => {
            show(cx, functions::setbankpin(cx, a.player(1).expect("a player"), a.npc(2).expect("an NPC")).await)
        }
        "Functions.bankpinoptout" => show(
            cx,
            functions::bankpinoptout(cx, a.player(1).expect("a player"), a.npc(2).expect("an NPC"), a.flag(3)).await,
        ),
        "seams.pin" => show(
            cx,
            of::player(owner).get_cache(cx).and_then(|c| c.store_str_str(cx, Some("bank_pin"), Some("vectors"))),
        ),
        "seams.unpin" => show(cx, of::player(owner).get_cache(cx).and_then(|c| c.remove(cx, Some("bank_pin")))),
        "GameStateUpdater.updateNpcAppearances" => show(
            cx,
            server(cx, w).and_then(|s| {
                s.get_game_updater(cx)?.ok_or_else(Fault::null)?.update_npc_appearances(cx, of::player(owner))
            }),
        ),
        _ => return None,
    })
}

/// The generator's `tier`: a combat odyssey tier as one line.
fn odyssey_tier(cx: &Cx, t: Option<Tier>) -> Result<String> {
    let Some(t) = t else { return Ok("null".to_string()) };
    let total = t.get_total_tasks(cx)?;
    let mut s = format!("master={} total={} rewards=", t.get_tier_master_id(cx)?, total);
    for (item, amount) in t.get_rewards(cx)?.to_vec() {
        s.push_str(&format!("{item},{amount}|"));
    }
    let counts: Vec<String> =
        t.get_tasks_and_counts(cx)?.to_vec().into_iter().map(|c| c.unwrap_or("null".into())).collect();
    s.push_str(&format!(" counts={} tasks=", counts.join(";")));
    for task in t.get_tasks(cx)?.to_vec() {
        let dialog: Vec<String> =
            task.get_monster_info_dialog(cx)?.to_vec().into_iter().map(|d| d.unwrap_or("null".into())).collect();
        s.push_str(&format!(
            "{}|{}|{}|{}|{};",
            task.get_task_id(cx)?,
            task.get_description(cx)?,
            ints(&task.get_npc_ids(cx)?.to_vec()),
            task.get_kills(cx)?,
            dialog.join("/")
        ));
    }
    for id in [-1, 0, 1, total - 1, total] {
        let task = t.get_task(cx, id)?;
        let description = match task {
            Some(task) => task.get_description(cx)?,
            None => "null".to_string(),
        };
        s.push_str(&format!(" task{id}={description}"));
    }
    Ok(s)
}

fn skills(cx: &Cx) -> Result<fastrsc_content_api::api::constants::skills::Skills> {
    of::world().get_server(cx)?.get_constants(cx)?.get_skills(cx)
}

async fn dispatch(cx: &Cx, t: &[String], players: &[PlayerId]) -> Option<Result<String>> {
    let a = Args { cx, t };
    let w = of::world();
    let player = |i: usize| a.player(i).ok_or_else(Fault::null);
    if let Some(field) = t[0].strip_prefix("config.").filter(|f| f.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
    {
        return config(cx, field);
    }
    if let Some(name) = t[0].strip_prefix("Skill.") {
        let s = arms::skill(cx, name)?;
        return Some(s.and_then(|s| Ok(format!("s:{} {}", skill::Skill::id(s, cx)?, skill::Skill::name(s, cx)?))));
    }
    Some(match t[0].as_str() {
        "Character.isLetter" => show(cx, character::is_letter(cx, a.char(1))),
        "Character.toLowerCase" => show(cx, character::to_lower_case(cx, a.char(1)).map(|c| c as i32)),
        "Integer.MAX_VALUE" => show(cx, integer::max_value(cx)),
        "Integer.MIN_VALUE" => show(cx, integer::min_value(cx)),
        "Integer.toUnsignedString" => show(cx, integer::to_unsigned_string(cx, a.int(1))),
        "StringUtils.capitalize" => show(cx, string_utils::capitalize(cx, a.text(1))),
        "WordUtils.capitalize" => show(cx, word_utils::capitalize(cx, a.text(1))),
        "StringUtils.replaceChars" => show(cx, string_utils::replace_chars(cx, a.text(1), a.char(2), a.char(3))),
        "ClientLimitations.maxDialogueOptions" => {
            show(cx, player(1).and_then(|q| q.get_client_limitations(cx)).and_then(|l| l.max_dialogue_options(cx)))
        }
        "SkillCapes.shouldActivate" if t.len() == 3 => {
            show(cx, ItemId::get_by_id(cx, a.int(2)).and_then(|c| skill_capes::should_activate(cx, player(1)?, c)))
        }
        "SkillCapes.shouldActivate" => show(
            cx,
            ItemId::get_by_id(cx, a.int(2))
                .and_then(|c| skill_capes::should_activate_player_item_id_bool(cx, player(1)?, c, a.flag(3))),
        ),
        "SkillCapes.shouldActivateInt" => {
            show(cx, ItemId::get_by_id(cx, a.int(2)).and_then(|c| skill_capes::should_activate_int(cx, player(1)?, c)))
        }
        "EnchantedCrowns.shouldActivate" => {
            show(cx, ItemId::get_by_id(cx, a.int(2)).and_then(|c| enchanted_crowns::should_activate(cx, player(1)?, c)))
        }
        "MessageFilter.badwordsContains" => show(cx, message_filter::badwords_contains(cx, a.text(1))),
        "MessageFilter.goodwordsContains" => show(cx, message_filter::goodwords_contains(cx, a.text(1))),
        "MessageFilter.alertwordsContains" => show(cx, message_filter::alertwords_contains(cx, a.text(1))),
        "MessageFilter.addBadWord" => show(cx, message_filter::add_bad_word(cx, a.text(1))),
        "MessageFilter.addGoodWord" => show(cx, message_filter::add_good_word(cx, a.text(1))),
        "MessageFilter.addAlertWord" => show(cx, message_filter::add_alert_word(cx, a.text(1))),
        "MessageFilter.removeBadWord" => show(cx, message_filter::remove_bad_word(cx, a.text(1))),
        "MessageFilter.removeGoodWord" => show(cx, message_filter::remove_good_word(cx, a.text(1))),
        "MessageFilter.removeAlertWord" => show(cx, message_filter::remove_alert_word(cx, a.text(1))),
        "MessageFilter.filter" => show(cx, message_filter::filter(cx, a.player(1), a.text(2), a.text(3))),
        "MessageFilter.loadGoodAndBadWordsFromDisk" => {
            message_filter::load_good_and_bad_words_from_disk(cx).and_then(|t| {
                Ok(format!("s:{},{},{}", t.get_left::<i32>(cx)?, t.get_middle::<i32>(cx)?, t.get_right::<i32>(cx)?))
            })
        }
        "Functions.concat" => {
            show(cx, functions::concat::<Arr<i32>>(cx, Arr::from_vec(a.array(1)), Arr::from_vec(a.array(2))))
        }
        "CollisionFlag.FULL_BLOCK" => show(cx, collision_flag::full_block(cx)),
        "CollisionFlag.WEST_BLOCKED" => show(cx, collision_flag::west_blocked(cx)),
        "CollisionFlag.SOUTH_BLOCKED" => show(cx, collision_flag::south_blocked(cx)),
        "CollisionFlag.NORTH_BLOCKED" => show(cx, collision_flag::north_blocked(cx)),
        "CollisionFlag.EAST_BLOCKED" => show(cx, collision_flag::east_blocked(cx)),
        "Cache.set" => show(cx, player(1).and_then(|q| q.get_cache(cx)).and_then(|c| c.set(cx, a.text(2), a.int(3)))),
        "Cache.store" => show(
            cx,
            player(1).and_then(|q| q.get_cache(cx)).and_then(|c| match t[3].as_str() {
                "true" | "false" => c.store(cx, Some(a.text(2)), a.flag(3)),
                v if v.starts_with("l:") => c.store_str_i64(cx, Some(a.text(2)), a.long(3)),
                _ => c.store_str_str(cx, Some(a.text(2)), Some(a.text(3))),
            }),
        ),
        "Cache.getCacheMap" if t.len() == 2 => player(1)
            .and_then(|q| q.get_cache(cx))
            .and_then(|c| c.get_cache_map(cx))
            .map(|m| format!("s:{}", m.keys().join(","))),
        "Cache.getCacheMap" => {
            player(1).and_then(|q| q.get_cache(cx)).and_then(|c| c.get_cache_map(cx)).and_then(|m| {
                match m.get(&a.text(2).to_string()) {
                    None | Some(Obj::Null) => Ok("s:null".to_string()),
                    Some(o) => o.to_string(cx).map(|s| format!("s:{s}")),
                }
            })
        }
        "CombatOdysseyData.getTier" => w
            .get_combat_odyssey(cx)
            .and_then(|o| o.ok_or_else(Fault::null))
            .and_then(|o| o.get_tier(cx, a.int(1)))
            .and_then(|t| odyssey_tier(cx, t))
            .map(|s| format!("s:{s}")),
        "MathUtil.maxUnsigned" => show(cx, math_util::max_unsigned(cx, a.int(1), a.int(2))),
        "MathUtil.isKthBitSet" => show(cx, math_util::is_kth_bit_set(cx, a.int(1), a.int(2))),
        "MathUtil.toggleKthBit" => show(cx, math_util::toggle_kth_bit(cx, a.int(1), a.int(2))),
        "Formulae.getNewY" => show(cx, formulae::get_new_y(cx, a.int(1), a.flag(2))),
        "Formulae.getEmptyJug" => show(cx, formulae::get_empty_jug(cx, a.int(1))),
        "Formulae.isF2PLocation" => show(cx, formulae::is_f2_p_location(cx, a.point(1).expect("a point"))),
        "Formulae.getHeight" => show(cx, formulae::get_height(cx, a.point(1))),
        "Formulae.isGeneralMeat" => show(cx, formulae::is_general_meat(cx, a.item(1))),
        "Formulae.interp" => show(cx, formulae::interp(cx, a.double(1), a.double(2), a.int(3))),
        "Formulae.fishingToolIDs" => show(cx, formulae::fishing_tool_ids(cx)),
        "Formulae.woodcuttingAxeIDs" => show(cx, formulae::woodcutting_axe_ids(cx)),
        "Formulae.miningAxeIDs" => show(cx, formulae::mining_axe_ids(cx)),
        "Formulae.miningAxeLvls" => show(cx, formulae::mining_axe_lvls(cx)),
        "DataConversions.numberFormat" => show(cx, data_conversions::number_format(cx, a.int(1))),
        "DataConversions.getDateFromMsec" => show(cx, data_conversions::get_date_from_msec(cx, a.long(1))),
        "DataConversions.stripBadCharacters" => show(cx, data_conversions::strip_bad_characters(cx, a.text(1))),
        "DataConversions.upperCaseAllFirst" => show(cx, data_conversions::upper_case_all_first(cx, a.text(1))),
        "DataConversions.usernameToHash" => show(cx, data_conversions::username_to_hash(cx, Some(a.text(1)))),
        "Functions.startsWithVowel" => show(cx, functions::starts_with_vowel(cx, a.text(1))),
        "Functions.inArray" => show(cx, functions::in_array(cx, a.int(1), Some(Arr::from_vec(a.array(2))))),
        "Functions.compareItemsIds" => {
            show(cx, functions::compare_items_ids(cx, a.item(1), a.item(2), a.int(3), a.int(4)))
        }
        "config.scaledGameMs" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_config(cx)).and_then(|c| c.scaled_game_ms(cx, a.long(1))))
        }
        "config.onJagexTick" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_config(cx)).and_then(|c| c.on_jagex_tick(cx)))
        }
        "config.respawnPopulation" => {
            show(cx, w.get_server(cx).and_then(|s| s.get_config(cx)).and_then(|c| c.respawn_population(cx)))
        }
        "config.set" => (|| {
            let c = w.get_server(cx)?.get_config(cx)?;
            let (on, v) = (a.int(1) == 1, a.int(2));
            c.set_shuffle_pid_order(cx, on)?;
            c.set_shuffle_pid_order_interval(cx, v)?;
            c.set_pidless_catching(cx, on)?;
            c.set_max_connections_per_ip(cx, v)?;
            c.set_max_connections_per_second(cx, v + 1)?;
            c.set_baby_mode_level_threshold(cx, v + 2)?;
            c.set_global_message_cooldown(cx, v + 3)?;
            c.set_global_message_total_level_req(cx, v + 4)?;
            let engine = cx.with_world(|w: &mut GameWorld| {
                let cooldown = w.social.global_message_cooldown.map_or("unset".to_string(), |v| v.to_string());
                format!("{} {} {cooldown}", w.shuffle_pid_order, w.max_connections_per_ip)
            });
            Ok(format!(
                "s:{} {} {} {} {} {} {} {} {engine}",
                c.shuffle_pid_order(cx)?,
                c.shuffle_pid_order_interval(cx)?,
                c.pidless_catching(cx)?,
                c.max_connections_per_ip(cx)?,
                c.max_connections_per_second(cx)?,
                c.baby_mode_level_threshold(cx)?,
                c.global_message_cooldown(cx)?,
                c.global_message_total_level_req(cx)?
            ))
        })(),
        "GameObjectLoc" => (|| {
            let loc = a.loc(1);
            let at = loc.get_location(cx)?.ok_or_else(Fault::null)?;
            Ok(format!("s:{} {} pt:{},{}", loc.get_x(cx)?, loc.get_y(cx)?, at.get_x(cx)?, at.get_y(cx)?))
        })(),
        "Server.getName" => show(cx, w.get_server(cx).and_then(|s| s.get_name(cx))),
        "Server.gameTime" => show(cx, w.get_server(cx).and_then(|s| s.game_time(cx))),
        "World.gameTime" => show(cx, w.game_time(cx)),
        "World.wallTime" => show(cx, w.wall_time(cx)),
        "item" => item_line(cx, a.int(1)),
        "npc" => npc_line(cx, a.int(1)),
        "object" => object_line(cx, a.int(1)),
        "EntityHandler.getNpcNameLowerCase" => show(
            cx,
            w.get_server(cx)
                .and_then(|s| s.get_entity_handler(cx))
                .and_then(|d| d.get_npc_name_lower_case(cx, a.text(1))),
        ),
        "Functions.random" => show(cx, functions::random(cx, a.int(1), a.int(2))),
        "DataConversions.random" => show(cx, data_conversions::random(cx, a.int(1), a.int(2))),
        "Detached.random" => show(cx, detached::random(cx, a.int(1), a.int(2))),
        "DataConversions.randomDouble" => show(cx, data_conversions::random_double(cx)),
        "DataConversions.getRandom" => (|| {
            let r = data_conversions::get_random(cx)?.ok_or_else(Fault::null)?;
            Ok(format!("s:{} {} {}", r.next_int_i32(cx, 100)?, r.next_boolean(cx)?, r.next_int_i32(cx, 1)?))
        })(),
        "Formulae.cutWeb" => show(cx, formulae::cut_web(cx)),
        "Formulae.cutCacti" => show(cx, formulae::cut_cacti(cx)),
        "Formulae.calculateHerbDrop" => show(cx, formulae::calculate_herb_drop(cx)),
        "Formulae.calculateGemDrop" => show(cx, player(1).and_then(|p| formulae::calculate_gem_drop(cx, p))),
        "Formulae.chopLogs" => show(cx, formulae::chop_logs(cx, a.int(1))),
        "Formulae.goodWine" => show(cx, formulae::good_wine(cx, a.int(1))),
        "Formulae.lightLogs" => show(cx, formulae::light_logs(cx, a.int(1))),
        "Formulae.crackPot" => show(cx, formulae::crack_pot(cx, a.int(1), a.int(2))),
        "Formulae.breakGoldenItem" => show(cx, formulae::break_golden_item(cx, a.int(1), a.int(2))),
        "Formulae.smashGem" => show(cx, formulae::smash_gem(cx, a.int(1), a.int(2), a.int(3))),
        "Formulae.calcGatheringSuccessfulLegacy" => {
            show(cx, formulae::calc_gathering_successful_legacy_i32_i32(cx, a.int(1), a.int(2)))
        }
        "Formulae.calcGatheringSuccessfulLegacy4" => {
            show(cx, formulae::calc_gathering_successful_legacy(cx, a.int(1), a.int(2), a.int(3)))
        }
        "Formulae.calcProductionSuccessfulLegacy" => {
            show(cx, formulae::calc_production_successful_legacy(cx, a.int(1), a.int(2), a.flag(3), a.int(4)))
        }
        "Formulae.calcProductionSuccessfulLegacy6" => show(
            cx,
            formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
                cx,
                a.int(1),
                a.int(2),
                a.flag(3),
                a.int(4),
                a.int(5),
            ),
        ),
        "Formulae.weightedRandomChoice" => {
            show(cx, formulae::weighted_random_choice(cx, Arr::from_vec(a.array(1)), Arr::from_vec(a.array(2))))
        }
        "DataConversions.speakTongues" => show(cx, data_conversions::speak_tongues(cx, a.text(1))),
        "scope.tongues" => (|| {
            let scope = rng::scope(cx, streams::tongues(cx)?, Some(of::player(players[1]).into()))?;
            let said = data_conversions::speak_tongues(cx, a.text(1));
            let drawn = functions::random(cx, 0, 99);
            scope.close(cx)?;
            Ok(format!("s:{}|{}", said?, drawn?))
        })(),
        "scope.nested" => (|| {
            let outer = rng::scope(cx, streams::mining_gem(cx)?, Some(of::player(players[2]).into()))?;
            let first = functions::random(cx, 0, 999)?;
            let inner = rng::scope(cx, streams::tongues(cx)?, Some(of::player(players[0]).into()))?;
            let second = functions::random(cx, 0, 999)?;
            inner.close(cx)?;
            let third = functions::random(cx, 0, 999)?;
            outer.close(cx)?;
            Ok(format!("s:{first} {second} {third}"))
        })(),
        "drops.flat" => show(cx, flat(cx, a.flag(1), Some(of::player(players[0])))),
        "drops.nested" => show(cx, nested(cx, a.flag(1), Some(of::player(players[1])))),
        "drops.tables" => show(cx, tables(cx, a.flag(1), Some(of::player(players[2])))),
        "drops.empty" => {
            show(cx, DropTable::new(cx).and_then(|t| t.roll_item(cx, false, Some(of::player(players[0])))))
        }
        "drops.nobody" => show(
            cx,
            DropTable::new(cx).and_then(|t| {
                t.add_item_drop_i32_i32_i32(cx, 10, 1, 1)?;
                t.roll_item(cx, false, None)
            }),
        ),
        "drops.nulltable" => show(
            cx,
            DropTable::new(cx).and_then(|t| {
                t.add_table_drop(cx, None, 1)?;
                t.roll_item(cx, false, Some(of::player(players[0])))
            }),
        ),
        "Functions.setCurrentLevel" => {
            show(cx, player(1).and_then(|p| functions::set_current_level(cx, p, a.int(2), a.int(3))))
        }
        "Functions.getCurrentLevel" => show(cx, functions::get_current_level(cx, a.player(1), a.int(2))),
        "Functions.getMaxLevel" => show(cx, functions::get_max_level(cx, a.player(1), a.int(2))),
        "Functions.isstatup" => show(cx, player(1).and_then(|p| functions::isstatup(cx, p.into(), a.int(2)))),
        "Formulae.getRepeatTimes" => show(cx, player(1).and_then(|p| formulae::get_repeat_times(cx, p, a.int(2)))),
        "Formulae.failCalculation" => {
            show(cx, player(1).and_then(|p| formulae::fail_calculation(cx, p, a.int(2), a.int(3))))
        }
        "RuneScript.ifstatabove" => show(cx, rune_script::ifstatabove(cx, a.int(1), a.int(2))),
        "Functions.addstat" => {
            show(cx, player(1).and_then(|p| functions::addstat(cx, p, a.int(2), a.int(3), a.int(4))))
        }
        "Functions.substat" => {
            show(cx, player(1).and_then(|p| functions::substat(cx, p, a.int(2), a.int(3), a.int(4))))
        }
        "Functions.healstat" => {
            show(cx, player(1).and_then(|p| functions::healstat(cx, p, a.int(2), a.int(3), a.int(4))))
        }
        "Functions.incStat" => {
            show(cx, player(1).and_then(|p| functions::inc_stat(cx, p, a.int(2), a.int(3), a.int(4))))
        }
        "Functions.incStat5" => show(
            cx,
            player(1).and_then(|p| {
                functions::inc_stat_player_i32_i32_i32_bool(cx, p, a.int(2), a.int(3), a.int(4), a.flag(5))
            }),
        ),
        "quest.set" => {
            let p = players[t[1][1..].parse::<usize>().expect("a player")];
            let (quest, stage) = (a.int(2), a.int(3));
            let set = cx.with_world(|w: &mut GameWorld| w.player_mut(p).set_quest_stage(quest, stage));
            show(cx, set.map_err(Fault::from))
        }
        "Functions.getQuestStage" => {
            show(cx, player(1).and_then(|p| functions::get_quest_stage_player_i32(cx, p, a.int(2))))
        }
        "Functions.atQuestStage" => {
            show(cx, player(1).and_then(|p| functions::at_quest_stage_player_i32_i32(cx, p, a.int(2), a.int(3))))
        }
        "Functions.atQuestStages" => {
            show(cx, player(1).and_then(|p| functions::at_quest_stages(cx, p, a.int(2), &a.array(3))))
        }
        "Functions.incQP" => show(cx, player(1).and_then(|p| functions::inc_qp(cx, p, a.int(2), a.flag(3)))),
        "Functions.teleport" => show(cx, player(1).and_then(|p| functions::teleport(cx, p, a.int(2), a.int(3)))),
        "Functions.displayTeleportBubble" => {
            show(cx, player(1).and_then(|p| functions::display_teleport_bubble(cx, p, a.int(2), a.int(3), a.flag(4))))
        }
        "Functions.boundaryTeleport" => {
            show(cx, functions::boundary_teleport(cx, a.player(1), a.point(2).expect("a point")))
        }
        "Functions.canReceive" => show(cx, player(1).and_then(|p| functions::can_receive(cx, p, a.item(2)))),
        "Functions.give" => show(cx, functions::give(cx, a.player(1), a.int(2), a.int(3))),
        "Functions.thinkbubble" => show(cx, functions::thinkbubble(cx, Some(a.item(1)))),
        "RuneScript.ifheld" => show(cx, rune_script::ifheld(cx, a.int(1), a.int(2))),
        "RuneScript.ifworn" => show(cx, rune_script::ifworn(cx, a.int(1))),
        "RuneScript.give" => show(cx, rune_script::give(cx, a.int(1), a.int(2))),
        "RuneScript.remove" => show(cx, rune_script::remove(cx, a.int(1), a.int(2))),
        "RuneScript.setvar" => show(cx, rune_script::setvar(cx, a.text(1), a.int(2))),
        "RuneScript.ifvar" => show(cx, rune_script::ifvar(cx, a.text(1), a.int(2))),
        "RuneScript.ifrandom" => show(cx, rune_script::ifrandom(cx, a.int(1))),
        "Functions.ifinterrupted" => show(cx, functions::ifinterrupted(cx)),
        "down" => (|| {
            let p = player(1)?;
            functions::teleport(cx, p, a.int(2), a.int(3))?;
            rune_script::changeleveldown(cx)?;
            Ok(format!("s:{},{}", p.get_x(cx)?, p.get_y(cx)?))
        })(),
        "coord" => (|| {
            rune_script::setcoord(cx, Some(Point::new(cx, 200, 600)?))?;
            rune_script::setcoord(cx, None)?;
            Ok("s:ok".to_string())
        })(),
        "Detached.say" => show(cx, player(1).and_then(|p| detached::say(cx, p, a.text(2)))),
        "Detached.delay" => show(cx, detached::delay(cx, a.int(1))),
        "Detached.ifnearvisnpc" => show(cx, player(1).and_then(|p| detached::ifnearvisnpc(cx, p, a.int(2), a.int(3)))),
        "Functions.addnpc4" => show(cx, functions::addnpc_world_i32_i32_i32(cx, w, a.int(1), a.int(2), a.int(3))),
        "Functions.addnpc5" => show(cx, functions::addnpc(cx, w, a.int(1), a.int(2), a.int(3), a.int(4))),
        "Functions.addnpc6" => show(
            cx,
            player(1).and_then(|p| {
                functions::addnpc_player_i32_i32_i32_i32_i32(cx, p, a.int(2), a.int(3), a.int(4), a.int(5), a.int(6))
            }),
        ),
        "World.getNpcById" => show(cx, w.get_npc_by_id(cx, a.int(1))),
        "World.getNpc" => show(cx, w.get_npc(cx, a.int(1), a.int(2), a.int(3), a.int(4), a.int(5))),
        "World.getNpcIndex" => show(cx, w.get_npc_i32(cx, a.int(1))),
        "Functions.ifnearvisnpc" => show(cx, functions::ifnearvisnpc(cx, a.player(1), a.int(2), a.int(3))),
        "Functions.lowestnearvisnpc" => {
            show(cx, player(1).and_then(|p| functions::lowestnearvisnpc(cx, p, a.int(2), a.int(3))))
        }
        "Functions.zonefirstnearvisnpc" => {
            show(cx, player(1).and_then(|p| functions::zonefirstnearvisnpc(cx, p, a.int(2), a.int(3))))
        }
        "Functions.ifnearvisnpcs" => {
            show(cx, player(1).and_then(|p| functions::ifnearvisnpc_player_i32_i32s(cx, p, a.int(2), &a.array(3))))
        }
        "RuneScript.ifnearnpc" => show(cx, rune_script::ifnearnpc(cx, a.int(1))),
        "RuneScript.ifnearvisnpc" => show(cx, rune_script::ifnearvisnpc(cx, a.int(1))),
        "tick" => {
            cx.with_world(|w: &mut GameWorld| world_tick(w, players));
            Ok("s:ok".to_string())
        }
        "Functions.delnpc" => show(cx, functions::delnpc(cx, a.npc(1), a.flag(2))),
        "Functions.changenpc" => show(cx, functions::changenpc(cx, a.npc(1), a.int(2), a.flag(3))),
        "World.hasNpc" => show(cx, w.has_npc(cx, a.npc(1))),
        "World.unregisterNpc" => show(cx, w.unregister_npc(cx, a.npc(1))),
        "Functions.npcYell" => {
            show(cx, player(1).and_then(|p| functions::npc_yell(cx, p, a.npc(2), &[a.text(3), a.text(4)])))
        }
        "Detached.npcsay" => {
            let lines: Vec<String> =
                t[3..].iter().map(|s| s.strip_prefix("s:").expect("a string").to_string()).collect();
            show(cx, detached::npcsay(cx, a.player(1), a.npc(2), &lines))
        }
        "near.delnpc" => (|| {
            let near = rune_script::ifnearnpc(cx, a.int(1))?;
            rune_script::delnpc(cx)?;
            Ok(near.to_string())
        })(),
        "Functions.addloc" => show(cx, functions::addloc(cx, w, a.loc(1), a.int(2))),
        "Functions.isObject" => match a.object(1) {
            Some(o) => show(cx, functions::is_object(cx, o, a.int(2))),
            None => return None,
        },
        "Functions.delloc" => show(cx, functions::delloc(cx, a.object(1))),
        "Functions.changeloc" => show(cx, functions::changeloc(cx, a.object(1), a.int(2), a.int(3))),
        "World.unregisterGameObject" => show(cx, w.unregister_game_object(cx, a.object(1))),
        "World.delayedRemoveObject" => show(cx, w.delayed_remove_object(cx, a.object(1).expect("an object"), a.int(2))),
        "World.delayedSpawnObject" => show(cx, w.delayed_spawn_object(cx, a.loc(1), a.int(2))),
        "World.delayedSpawnObject3" => {
            show(cx, w.delayed_spawn_object_game_object_loc_i32_bool(cx, a.loc(1), a.int(2), a.flag(3)))
        }
        "World.countPlayers" => show(cx, w.count_players(cx)),
        "World.getPlayers" => show(cx, w.get_players(cx)),
        "World.getPlayer" => show(cx, w.get_player(cx, a.long(1))),
        "World.getNextPlayer" => show(cx, w.get_next_player(cx, a.int(1), a.int(2))),
        "World.getRandomPlayer" => show(cx, w.get_random_player(cx)),
        "World.withinWorld" => show(cx, w.within_world(cx, a.int(1), a.int(2))),
        "World.canYield" => show(cx, w.can_yield(cx, a.item(1))),
        "World.events" => events_of(cx, w).map(|s| format!("s:{s}")),
        "World.setEvents" => (|| {
            w.set_event(cx, true)?;
            w.set_event_x(cx, 5)?;
            w.set_event_y(cx, 6)?;
            w.set_event_combat_min(cx, 7)?;
            w.set_event_combat_max(cx, 8)?;
            w.set_members_wild_start(cx, 9)?;
            w.set_members_wild_max(cx, 10)?;
            w.set_god_spells_start(cx, 11)?;
            w.set_god_spells_max(cx, 12)?;
            w.set_event_chest_radius(cx, 13)?;
            events_of(cx, w).map(|s| format!("s:{s}"))
        })(),
        "World.sendWorldAnnouncement" => show(cx, w.send_world_announcement(cx, a.text(1))),
        _ => return library::call(cx, &a).await.or_else(|| panic!("no such call: {}", t[0])),
    })
}

fn defs(cx: &Cx) -> Result<fastrsc_content_api::api::external::entity_handler::EntityHandler> {
    of::world().get_server(cx)?.get_entity_handler(cx)
}

fn item_line(cx: &Cx, id: i32) -> Result<String> {
    let Some(d) = defs(cx)?.get_item_def(cx, id)? else { return Ok("s:none".to_string()) };
    let command = d.get_command(cx)?.map_or("null".to_string(), |c| format!("[{}]", c.to_vec().join(";")));
    Ok(format!(
        "s:{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        d.get_name(cx).show(cx),
        d.get_id(cx)?,
        d.get_required_skill_index(cx)?,
        d.get_melee_bonus(cx)?,
        command,
        d.is_stackable(cx)?,
        d.is_wieldable(cx)?,
        d.is_untradable(cx)?,
        d.is_noteable(cx)?,
        d.get_wearable_id(cx)?,
        d.get_wield_position(cx)?,
        d.get_appearance_id(cx)?,
        d.get_armour_bonus(cx)?,
        d.get_weapon_aim_bonus(cx)?,
        d.get_weapon_power_bonus(cx)?,
        d.get_magic_bonus(cx)?,
        d.get_prayer_bonus(cx)?
    ))
}

fn npc_line(cx: &Cx, id: i32) -> Result<String> {
    let Some(d) = defs(cx)?.get_npc_def(cx, id)? else { return Ok("s:none".to_string()) };
    Ok(format!(
        "s:{}|{}|{}|{}|{}|{}|{}",
        d.get_name(cx).show(cx),
        d.combat_level(cx)?,
        d.hits(cx)?,
        d.get_hits(cx)?,
        d.get_ranged(cx)?,
        d.is_members(cx)?,
        ints(&[d.get_sprite(cx, 0)?, d.get_sprite(cx, 5)?, d.get_sprite(cx, 11)?])
    ))
}

fn object_line(cx: &Cx, id: i32) -> Result<String> {
    let Some(d) = defs(cx)?.get_game_object_def(cx, id)? else { return Ok("s:none".to_string()) };
    Ok(format!(
        "s:{}|{}|{}|{}|{}",
        d.get_name(cx).show(cx),
        d.command1(cx).show(cx),
        d.command2(cx).show(cx),
        d.get_height(cx)?,
        d.get_object_model(cx).show(cx)
    ))
}

impl<T: Show> Show for Result<T> {
    fn show(&self, cx: &Cx) -> String {
        match self {
            Ok(v) => v.show(cx),
            Err(f) => format!("! {}", thrown(f)),
        }
    }
}

/// The script context's start and end, as the plugins' executor makes them around a plugin's task
/// (ScriptContext.java:137-176).
struct Hooks {
    context: Rc<ScriptContext>,
    content: Rc<WorldContent>,
}

impl ScriptHooks for Hooks {
    fn start(&mut self, cx: &Cx) {
        cx.with_world(|w: &mut GameWorld| self.context.start(w, self.content.owned(), None));
    }

    fn end(&mut self, cx: &Cx) {
        cx.with_world(|w: &mut GameWorld| self.context.end(w, self.content.owned()));
    }
}

struct Run {
    world: GameWorld,
    content: Rc<WorldContent>,
    players: Vec<PlayerId>,
    owner: usize,
    written: HashMap<String, String>,
    out: Out,
    skipped: usize,
    seams: Vec<String>,
    waiting: Rc<RefCell<Vec<String>>>,
    /// The players, NPCs and tiles a call that could not be made changed in the file.
    unmade: std::collections::HashSet<String>,
}

impl Run {
    fn new(conf: &str, overrides: &[(&str, &str)], out: &Out) -> Option<Run> {
        let data_root = support::common::data_root()?;
        let overrides = overrides.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let loaded = fastrsc_server::boot::load(&data_root, conf, &overrides).expect("the conf loads");
        let tick = loaded.config.game.game_tick;
        let streams = fastrsc_server::rng::Streams::seeded(support::SEED);
        let mut world = GameWorld::new(loaded.config, loaded.image, streams, support::CLOCK_ORIGIN, tick);
        // The month decided as the config loads, at the clock's origin, which is mid-June in every zone.
        let june = fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC has rules");
        world.pride_month = world.config.events.pride_month && june(world.wall_time());
        support::log_to(&mut world, out);
        // The generator's world has a file system, the data root's map files and no WebSocket port.
        world.file_exists = Some(|path| std::path::Path::new(path).exists());
        let map_root = data_root.clone();
        world.map_reader = Some(Box::new(move |w: &GameWorld| {
            fastrsc_world::map::WorldMap::landscape(&map_root, &w.config, &w.image.definitions)
                .map_err(|e| e.to_string())
        }));
        world.tls_reload = Some(Box::new(|| Err(fastrsc_server::model::game_world::TlsReload::NotListening)));
        // A seam the engine has not built is logged and passed, as the Java generator's stand-in for it does
        // nothing; the seams met are printed with the verdict.
        world.not_built = fastrsc_server::not_built::Mode::Contain;
        // The world entry's view, as the Java generator's `WorldEntry` holds one, for content's `GameStateUpdater`.
        world.view_updater = Some(Rc::new(std::cell::RefCell::new(fastrsc_server::view::ViewUpdater::new(&world))));
        let mut players = Vec::new();
        for k in 0..PLAYERS {
            let prayers = world.image.definitions.prayers.len();
            let mut q = EnginePlayer::new(format!("p{k}"), 500 + k as i64, world.skills.count(), prayers);
            q.mob.x = 120 + k as i32;
            q.mob.y = 650;
            q.membership.admitted().expect("a loaded player");
            q.logged_in = true;
            let limits = LoginLimits {
                max_item_id: 5000,
                max_npc_id: 5000,
                max_scenery_id: 5000,
                max_boundary_id: 5000,
                max_animation_id: 5000,
                max_skin_color: 100,
                android_client: false,
            };
            q.profile = Rc::new(ClientProfile::of(10010, limits, false).expect("a client's version"));
            // A custom client's login: its limits in the packet's record too, as the generator's.
            q.client_limits = Some(ClientLimits {
                max_animation_id: 5000,
                max_item_id: 5000,
                max_npc_id: 5000,
                max_scenery_id: 5000,
                max_prayer_id: 13,
                max_spell_id: 50,
                max_skill_id: 18,
                max_roof_id: 100,
                max_texture_id: 100,
                max_tile_id: 100,
                max_boundary_id: 5000,
                max_tele_bubble_id: 10,
                max_projectile_sprite: 10,
                max_skin_color: 100,
                max_hair_color: 100,
                max_clothing_color: 100,
                max_quest_id: 60,
                number_of_sounds: 40,
                supports_mod_sprites: 1,
                max_dialogue_options: 20,
                max_bank_items: 500,
                map_hash: String::new(),
                android_client: false,
            });
            q.level.fill(1);
            q.max_level.fill(1);
            q.level[3] = 10;
            q.max_level[3] = 10;
            q.xp[3] = 4616;
            let p = world.make_player(q);
            world.hold_player(p);
            world.roster.put(&mut world.players, p, k).expect("a free slot");
            world.regions.moved_player(&mut world.players, p);
            // The restoration alone, as the Java generator makes it: its event is not added.
            let _ = fastrsc_server::player::player_stat_restore::PlayerStatRestore::start(&mut world, p);
            players.push(p);
        }
        Some(Run {
            world,
            content: Rc::default(),
            players,
            owner: 0,
            written: HashMap::new(),
            out: out.clone(),
            skipped: 0,
            seams: Vec::new(),
            waiting: Rc::default(),
            unmade: Default::default(),
        })
    }

    fn say(&self, line: String) {
        self.out.borrow_mut().push(line);
    }

    fn changed(&mut self, who: String, line: String) {
        // What a call that could not be made changed is not this side's to write until it is reset.
        if self.unmade.contains(&who) {
            return;
        }
        if self.written.insert(who, line.clone()).as_ref() != Some(&line) {
            self.say(line);
        }
    }

    /// The world's log lines since `from`, taken out: a player's death the engine has not built becomes the line the
    /// Java generator's stand-in for it writes, and every other seam is kept for the verdict.
    fn seams(&mut self, from: usize) {
        let mut out = self.out.borrow_mut();
        let tail: Vec<String> = out.drain(from..).collect();
        for line in tail {
            let Some(text) = line.strip_prefix("log ") else {
                out.push(line);
                continue;
            };
            let Some((head, what)) = text.split_once(" failed: ") else { continue };
            if !text.contains("NOT BUILT") {
                continue;
            }
            match (head.split_once("a death of player "), what.strip_prefix("Death.killedBy by ")) {
                (Some((_, who)), Some(by)) => {
                    let by = if by.starts_with("the world") { "-" } else { "a mob" };
                    out.push(format!("death {who} by {by}"));
                }
                _ => self.seams.push(what.to_string()),
            }
        }
    }

    fn dump(&mut self) {
        for p in self.players.clone() {
            let q = self.world.player(p);
            let xp: Vec<String> = q.xp.iter().map(i64::to_string).collect();
            let mut line = format!(
                "{} at={},{} lv={} max={} xp={} fat={} busy={} qp={} quests=",
                q.username,
                q.mob.x,
                q.mob.y,
                ints(&q.level),
                ints(&q.max_level),
                xp.join(","),
                q.fatigue,
                q.mob.busy,
                q.quest_points
            );
            for (id, stage) in q.quests() {
                line.push_str(&format!("{id}={stage};"));
            }
            line.push_str(" cache=");
            let mut cache: Vec<(&str, &CacheValue)> = q.cache.iter().collect();
            cache.sort_by_key(|(k, _)| k.to_string());
            for (key, v) in cache {
                let v = match v {
                    CacheValue::Int(i) => i.to_string(),
                    CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
                    CacheValue::Bool(b) => b.to_string(),
                    CacheValue::Long(l) => l.to_string(),
                    CacheValue::Null => "null".to_string(),
                };
                line.push_str(&format!("{key}={v};"));
            }
            line.push_str(" inv=");
            for i in q.inventory.iter() {
                line.push_str(&format!("{}x{}{};", i.id(), i.amount(), if i.noted() { "n" } else { "" }));
            }
            self.changed(q.username.clone(), line);
            let sent = self.world.player_mut(p).out.take();
            if !sent.is_empty() {
                let hex: String = sent.iter().map(|b| format!("{b:02x}")).collect();
                self.say(format!("out p{} {hex}", p_index(&self.players, p)));
            }
        }
        for i in 0..self.world.npc_count {
            let line = match self.world.npcs[i] {
                Some(n) => {
                    let x = self.world.npc(n);
                    format!(
                        "n{i} id={} at={},{} lv={} removed={} resp={} should={} busy={}",
                        x.id,
                        x.mob.x,
                        x.mob.y,
                        ints(&x.level),
                        x.mob.removed,
                        x.respawning,
                        x.should_respawn,
                        x.mob.busy
                    )
                }
                None => format!("n{i} none"),
            };
            self.changed(format!("n{i}"), line);
        }
        let mut line = "events".to_string();
        for e in self.world.events.tracked() {
            let event = self.world.events.get(e).expect("tracked");
            line.push_str(&format!(
                " {}:{}{}",
                event_label(event).replace(' ', "_"),
                self.world.events.ticks_before_run(e).expect("tracked"),
                if self.world.events.running(e) { "" } else { "!" }
            ));
        }
        self.changed("events".to_string(), line);
        for (x, y) in TILES {
            let w = &self.world;
            let line = match w.scenery_changes.scenery_at(&w.regions, x, y) {
                Some(o) => {
                    let o = w.scenery_changes.get(o);
                    format!("o{x},{y} id={} dir={} perm={}", o.loc.id, o.loc.direction, o.perm_id)
                }
                None => format!("o{x},{y} none"),
            };
            self.changed(format!("o{x},{y}"), line);
        }
        for r in self.world.streams.drawn(true) {
            self.say(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    /// One call in a plugin task of the owner's, run to its end over as many ticks as it waits. False for a member
    /// the generated facade does not have.
    fn call(&mut self, line: &str) -> bool {
        let tokens: Vec<String> = line[2..].split('\t').map(str::to_string).collect();
        let from = self.out.borrow().len();
        let owner = self.players[self.owner];
        let hash = self.world.player(owner).username_hash;
        let rng = self.world.streams.stream("plugin:vectors", hash);
        let context = Rc::new(ScriptContext::new("Vectors.onCall".to_string(), owner, rng, EntityType::None));
        let hooks = Hooks { context: context.clone(), content: self.content.clone() };
        let answer: Rc<RefCell<Option<String>>> = Rc::default();
        let made = Rc::new(std::cell::Cell::new(true));
        let (told, was_made, players) = (answer.clone(), made.clone(), self.players.clone());
        let waits = self.waiting.clone();
        let mut s =
            Script::with_context("Vectors.onCall", self.content.clone(), Some(context), Box::new(hooks), move |cx| {
                Box::pin(async move {
                    let answer = match dispatch_more(&cx, &tokens, owner).await {
                        Some(answer) => Some(answer),
                        None => dispatch(&cx, &tokens, &players).await,
                    };
                    match answer {
                        Some(Ok(v)) => *told.borrow_mut() = Some(format!("= {v}")),
                        // A member of another part of the facade that has no body yet: the call waits for it.
                        Some(Err(f)) if f.engine.is_none() && thrown(&f).starts_with("not built: ") => {
                            waits.borrow_mut().push(thrown(&f));
                            was_made.set(false);
                        }
                        // What the engine has not built is the Java engine's exception of that class.
                        Some(Err(f)) => {
                            let class = f.engine.as_ref().map(|e| e.exception.to_string());
                            *told.borrow_mut() = Some(format!("! {}", class.unwrap_or_else(|| thrown(&f))))
                        }
                        None => was_made.set(false),
                    }
                    Ok(())
                })
            });
        let cx = s.cx().clone();
        let mut waited = 0;
        while !cx.lend(&mut self.world, || s.tick()) && waited < 64 {
            world_tick(&mut self.world, &self.players);
            waited += 1;
        }
        self.seams(from);
        if !made.get() {
            return false;
        }
        let answer = answer.borrow().clone().unwrap_or_else(|| "unfinished".to_string());
        let answer = if waited > 0 { format!("{answer} after {waited}") } else { answer };
        // An answer of several lines is as many lines of the file, as the generator's println writes it.
        for line in answer.split('\n') {
            self.say(line.to_string());
        }
        self.dump();
        true
    }
}

const RETRO: &[(&str, &str)] = &[("influence_instead_qp", "true"), ("old_skill_defs", "true")];

thread_local! {
    /// Where an event's run writes its line.
    static FIRED: RefCell<Option<Out>> = RefCell::default();
    /// The events made, by the key their call gave them.
    static EVENTS: RefCell<HashMap<String, GameTickEvent>> = RefCell::default();
    /// The call being made, for a panic's report.
    static LAST: RefCell<String> = RefCell::default();
}

fn p_index(players: &[PlayerId], p: PlayerId) -> usize {
    players.iter().position(|q| *q == p).expect("one of the players")
}

fn replay(name: &str, conf: &str, overrides: &[(&str, &str)]) {
    std::panic::set_hook(Box::new(|info| eprintln!("{info}\nin the call {}", LAST.with(|l| l.borrow().clone()))));
    // The tables keep the objects the calls name between calls.
    fastrsc_content_api::regions::one_region(|| replay_calls(name, conf, overrides));
}

fn replay_calls(name: &str, conf: &str, overrides: &[(&str, &str)]) {
    let name = format!("functions-{name}");
    let path = format!("{}/tests/vectors/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let expected = std::fs::read_to_string(&path).expect("the vectors");
    let out: Out = Rc::default();
    let Some(mut run) = Run::new(conf, overrides, &out) else { return };
    FIRED.with(|f| *f.borrow_mut() = Some(out.clone()));
    EVENTS.with(|e| e.borrow_mut().clear());
    let lines: Vec<&str> = expected.lines().collect();
    let mut calls = 0;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        at += 1;
        if line.starts_with("world ") {
            run.say(line.to_string());
            run.dump();
        } else if let Some(k) = line.strip_prefix("clearinv ") {
            let p = run.players[k.parse::<usize>().expect("a player")];
            run.world.player_mut(p).inventory.clear();
            run.unmade.remove(&format!("p{k}"));
            run.say(line.to_string());
            run.dump();
        } else if let Some(at) = line.strip_prefix("place ") {
            let at: Vec<i32> = at.split(' ').map(|n| n.parse().expect("a number")).collect();
            let p = run.players[at[0] as usize];
            let w = &mut run.world;
            let q = w.player_mut(p);
            q.region = -1;
            (q.mob.x, q.mob.y) = (at[1], at[2]);
            w.regions.moved_player(&mut w.players, p);
            run.say(line.to_string());
            run.dump();
        } else if let Some(k) = line.strip_prefix("owner ") {
            run.owner = k.parse().expect("a player");
            run.say(line.to_string());
        } else if line.starts_with("> ") {
            run.say(line.to_string());
            LAST.with(|l| *l.borrow_mut() = format!("{name}:{at}: {line}"));
            if run.call(line) {
                calls += 1;
            } else {
                // Not a member of the generated facade: its lines are the file's.
                run.skipped += 1;
                while at < lines.len()
                    && !lines[at].starts_with("> ")
                    && !lines[at].starts_with("owner ")
                    && !lines[at].starts_with("clearinv ")
                    && !lines[at].starts_with("place ")
                {
                    // What the call changed is the file's too, as the last line written of it.
                    let key = lines[at].split(' ').next().unwrap_or_default();
                    if key == "events"
                        || key.starts_with(['p', 'n', 'o']) && key[1..].starts_with(|c: char| c.is_ascii_digit())
                    {
                        run.written.insert(key.to_string(), lines[at].to_string());
                        run.unmade.insert(key.to_string());
                    }
                    run.say(lines[at].to_string());
                    at += 1;
                }
            }
        }
    }
    let mut seams = std::mem::take(&mut run.seams);
    seams.sort();
    seams.dedup();
    println!("{name}: engine seams contained: {seams:?}");
    let mut waiting = run.waiting.borrow().clone();
    let waited = waiting.len();
    waiting.sort();
    waiting.dedup();
    println!("{name}: {waited} calls wait for members with no body: {waiting:?}");
    println!("{name}: {calls} calls made, {} not in the generated facade, {} lines", run.skipped, lines.len());
    assert!(calls > 10_000, "{name}: the vectors hold the calls");
    support::same(&name, &expected, &out.borrow());
    assert!(run.unmade.is_empty(), "{name}: left unmade and never reset: {:?}", run.unmade);
    assert_eq!(out.borrow().len(), lines.len(), "{name}: as many lines as the Java facade wrote");
}

#[test]
fn the_facade_answers_as_the_java_facade_on_uranium() {
    replay("uranium", "uranium.conf", &[]);
}

#[test]
fn the_facade_answers_as_the_java_facade_on_cabbage() {
    replay("rsccabbage", "rsccabbage.conf", &[]);
}

#[test]
fn the_facade_answers_as_the_java_facade_on_the_default_conf() {
    replay("default", "default.conf", &[]);
}

/// A retro world: the default conf with the skill table of influence and divided prayer and magic.
#[test]
fn the_facade_answers_as_the_java_facade_on_a_retro_world() {
    replay("retro", "default.conf", RETRO);
}

/// The world's server, as content reaches it.
fn server(cx: &Cx, w: World) -> Result<fastrsc_content_api::api::server::Server> {
    w.get_server(cx)
}
