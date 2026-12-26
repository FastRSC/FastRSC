//! Plugin dispatch: the engine's [`Content`] over the translated plugins, upstream's `PluginHandler.handlePlugin`
//! (PluginHandler.java:185-230) as the Java registry runs it (`fastrsc.content.runtime.Registry`): each trigger's
//! plugins in the order upstream tries them, every block called in that order, every plugin that blocks queued as
//! its event, and the default handler only when none did.
//!
//! The order. Upstream keeps each trigger's plugins in a `HashMultimap` keyed by trigger (PluginHandler.java:44),
//! whose per-key `HashSet` iterates in the identity-hash order of the instances. The reference draws each
//! instance's hash once per boot (reference PluginHandler.java:76-133); the engine draws the same values and hands
//! them over. Entries with those hashes go into a Java `HashSet` of initial capacity 3 per trigger, in load order,
//! and its iteration order is taken once, at boot.
//!
//! A plugin's run. Its action is a [`Script`], the task of a [`PluginEvent`] in its owner's event pass: polled once
//! each run of that event, which is once a tick from the tick it was queued in, in the place the store gives the
//! event among the owner's events. Stopping the event drops the script's future. The world is lent to the script's
//! context for the length of each poll, each stop and each block.

use crate::api::constants::spells::Spells;
use crate::api::content::resumable_crossings::Crossing;
use crate::api::external::spell_def::SpellDef;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::struct_::equip_request::EquipRequest;
use crate::api::model::struct_::unequip_request::UnequipRequest;
use crate::api::model::world::world::World;
use crate::api::server::Server;
use crate::cx::{Cx, WorldContent};
use crate::eng::api::content::resumable_crossings;
use crate::eng::api::model::entity::player::lifecycle;
use crate::eng::context::{EntityType, Initial, ScriptContext};
use crate::eng::handles::{self, Tag};
use crate::eng::objects::{self, WearRequest};
use crate::eng::registered;
use crate::fault::{Fault, Result, Throwable};
use crate::lang::{Arr, ScriptFuture};
use crate::registry::Plugin;
use crate::script::{Script, ScriptHooks};
use fastrsc_server::action::{CoreTriggers, Native};
use fastrsc_server::content::{Content, Datum, ItemSource, Trigger, TriggerKind};
use fastrsc_server::event::{PluginEvent, Task};
use fastrsc_server::fault::Fault as EngineFault;
use fastrsc_server::model::player::player_cache::RESUMABLE_CROSSING;
use fastrsc_server::model::player::{CacheValue, ItemRef};
use fastrsc_server::model::{GameWorld, ItemId, MobRef, PlayerId};
use fastrsc_server::not_built;
use fastrsc_server::staff::{StaffCommands, staff_audit, staff_commands};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// The default handler: the first `DefaultHandler` in the jar (PluginHandler.java:76-90).
const DEFAULT: &str = "com.openrsc.server.plugins.authentic.defaults.Default";
const UPSTREAM_PLUGINS: &str = "com.openrsc.server.plugins.";
const PORTED_PLUGINS: &str = "fastrsc.content.plugins.";

/// What makes the plugin of a ported class's name for the world of a context: the plugin crates' table.
pub type Maker = fn(&Cx, &str) -> Result<Option<Plugin>>;

/// A plugin class upstream acts on at boot, in load order: its class's binary name, the simple names of the
/// triggers it implements, and the hash the boot drew for it (0 for one with no trigger).
pub struct Listed {
    pub name: String,
    pub triggers: Vec<String>,
    pub hash: i32,
}

impl Listed {
    /// The boot's census with the place it drew for each class.
    pub fn of(plugins: &[(fastrsc_server::plugin_census::Instance, i32)]) -> Vec<Listed> {
        plugins
            .iter()
            .map(|(i, place)| Listed {
                name: i.name.clone(),
                triggers: i.triggers.iter().cloned().collect(),
                hash: *place,
            })
            .collect()
    }
}

/// PluginHandler.java:82-114: a minigame, then a quest, registered with the world, a registrar's `init` run, then a
/// shop plugin's shops added, each to the world's list and then the engine's with its restock, as the plugins load.
fn register(cx: &Cx, plugin: &Plugin) -> Result<()> {
    if let Some(mini_game) = &plugin.mini_game {
        registered::register_mini_game(cx, mini_game.clone())?;
    }
    if let Some(quest) = &plugin.quest {
        registered::register_quest(cx, quest.clone())?;
    }
    if let Some(registrar) = &plugin.registrar {
        registrar.init(cx, Server(handles::make(Tag::Server, 0)))?;
    }
    if let Some(shop_plugin) = &plugin.shop {
        let shops = shop_plugin.get_shops(cx, Some(World(handles::make(Tag::World, 0))))?.ok_or_else(Fault::null)?;
        for shop in shops.to_vec() {
            registered::register_shop(cx, shop.ok_or_else(Fault::null)?)?;
        }
    }
    Ok(())
}

/// A plugin as the registry holds it.
struct Entry {
    /// Upstream's class name.
    name: String,
    simple: String,
    plugin: Option<Plugin>,
    native: Option<Rc<dyn Native>>,
    /// The dispatch stream's purpose: `plugin:<class after the plugin root>` (rng-streams §4).
    stream: &'static str,
}

impl Entry {
    fn new(name: &str, plugin: Option<Plugin>, native: Option<Rc<dyn Native>>) -> Entry {
        let after_root = name.strip_prefix(UPSTREAM_PLUGINS).unwrap_or(name);
        Entry {
            name: name.to_string(),
            simple: name.rsplit('.').next().unwrap_or(name).to_string(),
            plugin,
            native,
            // One per plugin class of a world, for as long as the process runs.
            stream: Box::leak(format!("plugin:{after_root}").into_boxed_str()),
        }
    }

    fn present(&self) -> bool {
        self.plugin.is_some() || self.native.is_some()
    }
}

/// An entry in a trigger's `HashSet`: hashed by its drawn value, equal only to itself.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Placed {
    hash: i32,
    at: usize,
}

impl fastrsc_java::JavaHash for Placed {
    fn java_hash(&self) -> i32 {
        self.hash
    }
}

/// A trigger's arguments as upstream's, the player first.
#[derive(Clone)]
enum Args {
    Alone(Player),
    Npc(Player, Npc),
    Other(Player, Player),
    NpcText(Player, Npc, String),
    ObjectText(Player, GameObject, String),
    ObjectInt(Player, GameObject, i32),
    OtherItem(Player, Player, Item),
    ObjectItem(Player, GameObject, Item),
    GroundItemItem(Player, GroundItem, Item),
    SlotItems(Player, i32, Item, Item),
    NpcItem(Player, Npc, Item),
    SlotItemText(Player, i32, Item, String),
    SlotItemBool(Player, i32, Item, bool),
    Ground(Player, GroundItem),
    SlotIdSpell(Player, i32, i32, Spells),
    ObjectSpell(Player, GameObject, SpellDef),
    OtherSpell(Player, Player, Spells),
    Command(Player, String, Vec<String>),
    Wear(Player, i32, EquipRequest),
    Remove(Player, i32, UnequipRequest),
}

/// The trigger interface's simple name, as the plugin census lists it.
fn interface(kind: TriggerKind) -> &'static str {
    static NAMES: std::sync::LazyLock<Vec<(TriggerKind, String)>> =
        std::sync::LazyLock::new(|| KINDS.iter().map(|&k| (k, format!("{}Trigger", k.name()))).collect());
    &NAMES.iter().find(|(k, _)| *k == kind).expect("every kind in KINDS").1
}

/// The trigger's `Action` default entity (states/Action.java:5-46), which the script context takes from the second
/// argument. `OpNpc` is the action `trade` (states/Action.java:42), whose entity is none.
fn entity(kind: TriggerKind) -> EntityType {
    use TriggerKind as K;
    match kind {
        K::Command | K::OpNpc | K::TimedEvent | K::CatGrowth | K::WineFerment => EntityType::None,
        K::WearObj | K::RemoveObj | K::UseInv | K::OpInv | K::DropObj | K::SpellInv => EntityType::InventoryItem,
        K::TalkNpc | K::UseNpc | K::AttackNpc | K::KillNpc | K::SpellNpc | K::EscapeNpc | K::PlayerRangeNpc => {
            EntityType::Npc
        }
        K::OpLoc | K::UseLoc | K::SpellLoc => EntityType::Location,
        K::OpBound | K::UseBound => EntityType::Boundary,
        K::UsePlayer | K::AttackPlayer | K::SpellPlayer | K::PlayerRangePlayer => EntityType::Player,
        K::UseObj | K::TakeObj => EntityType::GroundItem,
    }
}

/// Whether the handler hands its walk-to action over, which a plugin then never starts without
/// (PluginTickEvent.java:27-35).
fn passes_walk_to(kind: TriggerKind) -> bool {
    use TriggerKind as K;
    !matches!(
        kind,
        K::TalkNpc
            | K::UseInv
            | K::OpInv
            | K::DropObj
            | K::KillNpc
            | K::SpellInv
            | K::SpellLoc
            | K::SpellPlayer
            | K::SpellNpc
            | K::EscapeNpc
            | K::PlayerRangeNpc
            | K::PlayerRangePlayer
            | K::CatGrowth
            | K::WineFerment
    )
}

/// The player's own items the trigger names, the inventory's or the equipment's objects, which each of its plugins
/// finds still carried at its first run or never starts; none for a trigger that names no container's item. A drop
/// names a copy at the amount dropped, which its own handler looks up again.
fn carried(t: &Trigger<'_>) -> std::result::Result<Vec<ItemRef>, EngineFault> {
    use TriggerKind as K;
    Ok(match t.kind {
        K::UsePlayer | K::UseLoc | K::UseBound | K::UseObj | K::UseNpc | K::OpInv => vec![t.item(1)?],
        K::UseInv => vec![t.item(1)?, t.item(2)?],
        _ => Vec::new(),
    })
}

/// The very object in the inventory or the equipment, not another of its id.
fn carries(world: &GameWorld, p: PlayerId, item: &ItemRef) -> bool {
    let player = world.player(p);
    player.inventory.iter().any(|i| Rc::ptr_eq(i, item))
        || player.equipment.iter().flatten().any(|i| Rc::ptr_eq(i, item))
}

/// The owner's items a trigger names, shared by the plugins one dispatch starts. Whether they are all still
/// carried is asked once, when the first of those plugins first runs, and holds for the rest: upstream runs each
/// plugin that took the trigger, the later ones after the earlier have used the items.
struct Carried {
    items: Vec<ItemRef>,
    held: Cell<Option<bool>>,
}

impl Carried {
    fn held(&self, world: &GameWorld, owner: PlayerId) -> bool {
        if let Some(held) = self.held.get() {
            return held;
        }
        let held = self.items.iter().all(|i| carries(world, owner, i));
        self.held.set(Some(held));
        held
    }
}

/// What a script keeps of the world past the tick: the other players and the ground item its trigger named, held
/// until it has ended.
#[derive(Clone, Default)]
struct Holds {
    players: Vec<PlayerId>,
    ground: Vec<ItemId>,
}

impl Holds {
    fn of(data: &[Datum]) -> Holds {
        let mut holds = Holds::default();
        for d in data {
            match d {
                Datum::Player(p) => holds.players.push(*p),
                Datum::GroundItem(g) => holds.ground.push(*g),
                _ => {}
            }
        }
        holds
    }

    fn hold(&self, world: &mut GameWorld) {
        for p in &self.players {
            world.hold_player(*p);
        }
        for g in &self.ground {
            world.ground.hold(*g);
        }
    }

    fn release(&self, world: &mut GameWorld) {
        for p in &self.players {
            world.release_player(*p);
        }
        for g in &self.ground {
            world.ground.release(*g);
        }
    }
}

/// What starting and ending a plugin's task does (PluginTask.java:102-124): its script context started and ended,
/// and what the script held of the world let go.
struct Hooks {
    context: Rc<ScriptContext>,
    initial: Option<Initial>,
    holds: Holds,
    owner: PlayerId,
    audit: Rc<AuditSlot>,
}

/// The staff row a script writes once it has ended, set after the dispatch that queued it has chosen it
/// ([`Registry::audit`]); none for a script that writes none.
type AuditSlot = RefCell<Option<AuditOf>>;

/// A staff command's row to be: the command, its arguments as typed, and the text the script answers its staff
/// member with from its start to its end.
struct AuditOf {
    command: String,
    args: Vec<String>,
    answer: Rc<RefCell<String>>,
}

/// A result of a plugin's event the store would not take: one of its name stands (EventStore.add).
const REFUSED: &str = "refused: an event of its name stands";

/// A blocking plugin whose branch takes a staff command: its key, its script's slot when it runs one, and its
/// result when it is known at dispatch.
struct Audit {
    entry: Rc<Entry>,
    key: Option<&'static str>,
    script: Option<Rc<AuditSlot>>,
    result: Option<String>,
}

impl ScriptHooks for Hooks {
    fn start(&mut self, cx: &Cx) {
        let (context, initial) = (self.context.clone(), self.initial);
        cx.with_world(|w: &mut GameWorld| context.start(w, &cx.content().owned, initial));
        if let Some(audit) = self.audit.borrow().as_ref() {
            let answer = audit.answer.clone();
            cx.with_world(|w: &mut GameWorld| w.player_mut(self.owner).out.staff_answer = Some(answer));
        }
    }

    /// The staff row of a staff command whose script ran, a deliberate deviation (design §2, D-staff-audit): with
    /// what it answered the staff member with as it ran, and how it ended.
    fn ended(&mut self, cx: &Cx, finished: bool, failure: Option<&Fault>) {
        let Some(audit) = self.audit.borrow_mut().take() else { return };
        let owner = self.owner;
        cx.with_world(|w: &mut GameWorld| {
            let out = &mut w.player_mut(owner).out;
            if out.staff_answer.as_ref().is_some_and(|a| Rc::ptr_eq(a, &audit.answer)) {
                out.staff_answer = None;
            }
            // What is not built fails the tick of a world that stops on it, and is no failure of the plugin's.
            let failure = failure
                .filter(|f| !(f.is(Throwable::UnsupportedOperationException) && w.not_built == not_built::Mode::Stop));
            let result = match failure {
                Some(f) => {
                    let class = f.to_engine().exception;
                    format!("failed: {}", class.rsplit(['.', '$']).next().unwrap_or(class))
                }
                None if finished => staff_audit::RAN.to_string(),
                None => "stopped".to_string(),
            };
            let answer = audit.answer.borrow().clone();
            staff_audit::used(w, owner, &format!("::{}", audit.command), &audit.args, &result, &answer);
        });
    }

    fn end(&mut self, cx: &Cx) {
        let context = self.context.clone();
        let holds = self.holds.clone();
        cx.with_world(|w: &mut GameWorld| {
            context.end(w, &cx.content().owned);
            holds.release(w);
            if let Some(event) = context.event.take() {
                w.events.release(event);
            }
        });
    }
}

/// A plugin's run as its event drives it, upstream's `PluginTickEvent.run` (PluginTickEvent.java:27-58).
struct ScriptEvent {
    owner: PlayerId,
    walk_to: Option<fastrsc_server::action::WalkToId>,
    carried: Rc<Carried>,
    script: Script,
    /// A plugin class the engine implements: its failures fail the tick, as the engine's own code does.
    engine_code: bool,
    failures: Rc<Failures>,
    running: Rc<Running>,
}

/// The scripts being run, innermost last: upstream's `PluginTask.getContextPluginTask`, which the engine's own
/// plugin classes reach content's waits through.
#[derive(Default)]
struct Running(RefCell<Vec<Cx>>);

impl Running {
    /// `cx` innermost until the guard goes, as its script's run returns or unwinds.
    fn push(&self, cx: Cx) -> impl Drop + '_ {
        struct Popped<'a>(&'a Running);
        impl Drop for Popped<'_> {
            fn drop(&mut self) {
                self.0.0.borrow_mut().pop();
            }
        }
        self.0.borrow_mut().push(cx);
        Popped(self)
    }
}

impl Task for ScriptEvent {
    /// A plugin first runs in its owner's event pass, after the rest of the tick's packets and the plugins queued
    /// before it, and its owner is busy only from that run, so an item of the trigger's may be gone by then. Here a
    /// plugin whose trigger's item is no longer carried never starts, as one whose walk-to action was replaced
    /// never does, a deliberate deviation (design §2, U178).
    fn tick(&mut self, world: &mut GameWorld) -> std::result::Result<bool, EngineFault> {
        if !self.script.started() {
            if self.walk_to.is_some() && self.walk_to != world.player(self.owner).last_executed_walk_to_action {
                return Ok(true);
            }
            if !self.carried.held(world, self.owner) {
                return Ok(true);
            }
        }
        if self.script.ended() {
            return Ok(true);
        }
        let cx = self.script.cx().clone();
        let done = {
            let _running = self.running.push(cx.clone());
            // The audit log names a movement the script makes after it (World.java:44-47, Script.java:198-204).
            let outer = world.audit.movements().then(|| {
                let name = std::borrow::Cow::Owned(self.script.name().to_string());
                world.audit.running.replace(name)
            });
            let script = &mut self.script;
            fastrsc_server::restore::restoring(
                world,
                |w| cx.lend(w, || script.tick()),
                |w| {
                    if let Some(outer) = outer {
                        w.audit.running = outer;
                    }
                },
            )
        };
        if let Some(failure) = self.script.failure().filter(|_| done) {
            let failure = failure.clone();
            let who = not_built::who(world, Some(MobRef::Player(self.owner)));
            let unsupported = failure.is(Throwable::UnsupportedOperationException);
            if self.engine_code {
                return Err(failure.to_engine());
            }
            if unsupported {
                // What fastrsc has not built yet: the tick fails, as the engine's own events do; contained, the
                // plugin is over as one that throws is (PluginHandler.java:254-272).
                world.contain(failure.to_engine(), &who, &format!("the plugin {}", self.script.name()))?;
            } else {
                self.failures.plugin(world, self.script.name(), &failure);
            }
        }
        Ok(done)
    }

    /// `PluginTickEvent.stop` (PluginTickEvent.java:61-64): the event and its script.
    fn stop(&mut self, world: &mut GameWorld) {
        let cx = self.script.cx().clone();
        cx.lend(world, || self.script.stop());
    }
}

/// What upstream logs and then goes on past: a block that throws counts as not blocking
/// (PluginHandler.java:214-216), and a plugin that throws is over (PluginHandler.java:256-275,
/// PluginTask.java:53-64). With the test capability on, each is logged with its trigger, plugin class and
/// exception, and counted for the world.
struct Failures {
    flagged: bool,
    blocks: Cell<i32>,
    plugins: Cell<i32>,
}

impl Failures {
    fn block(&self, world: &GameWorld, trigger: &str, plugin: &str, e: &Fault) {
        world.metrics.plugin_exception();
        if !self.flagged {
            world.log(&format!("Error while handling shouldBlockDefault plugin: {trigger}: {e}"));
            return;
        }
        self.blocks.set(self.blocks.get() + 1);
        world.log(&format!("content: block threw #{}: {trigger} {plugin}: {e}", self.blocks.get()));
    }

    fn plugin(&self, world: &GameWorld, event: &str, e: &Fault) {
        world.metrics.plugin_exception();
        if self.flagged {
            self.plugins.set(self.plugins.get() + 1);
            world.log(&format!("content: plugin threw #{}: {event}: {e}", self.plugins.get()));
        }
    }
}

/// The plugins of one world, in their orders.
pub struct Registry {
    content: Rc<WorldContent>,
    entries: Vec<Rc<Entry>>,
    /// Each trigger's plugins, by the trigger interface's simple name.
    order: HashMap<String, Vec<Rc<Entry>>>,
    handled: Vec<TriggerKind>,
    default_handler: Rc<Entry>,
    /// What runs a trigger the registry does not take.
    core: CoreTriggers,
    failures: Rc<Failures>,
    /// A dispatch under way: its blocks run with the world lent to this context.
    blocks: RefCell<Vec<Cx>>,
    running: Rc<Running>,
    /// The plugin that runs each resumable crossing on at a login.
    resumers: HashMap<Crossing, Rc<Entry>>,
    /// The staff commands the deployment turns off.
    staff_commands: StaffCommands,
}

const KINDS: [TriggerKind; 29] = [
    TriggerKind::TalkNpc,
    TriggerKind::OpNpc,
    TriggerKind::OpLoc,
    TriggerKind::OpBound,
    TriggerKind::UseLoc,
    TriggerKind::UseBound,
    TriggerKind::UseNpc,
    TriggerKind::UsePlayer,
    TriggerKind::TakeObj,
    TriggerKind::AttackNpc,
    TriggerKind::AttackPlayer,
    TriggerKind::KillNpc,
    TriggerKind::EscapeNpc,
    TriggerKind::Command,
    TriggerKind::WearObj,
    TriggerKind::RemoveObj,
    TriggerKind::TimedEvent,
    TriggerKind::PlayerRangeNpc,
    TriggerKind::PlayerRangePlayer,
    TriggerKind::SpellNpc,
    TriggerKind::OpInv,
    TriggerKind::DropObj,
    TriggerKind::SpellInv,
    TriggerKind::SpellPlayer,
    TriggerKind::SpellLoc,
    TriggerKind::UseObj,
    TriggerKind::UseInv,
    TriggerKind::CatGrowth,
    TriggerKind::WineFerment,
];

impl Registry {
    /// The registry's plugins made and put in their order, each class made in load order as upstream's loop makes
    /// it (PluginHandler.java:76-121).
    ///
    /// `natives` are the plugin classes the engine implements, by upstream class name; `flag_failures` is the test
    /// capability: whether every block and plugin that throws is logged and counted.
    pub fn build(
        world: &mut GameWorld,
        plugins: &[Listed],
        natives: Vec<(String, Rc<dyn Native>)>,
        maker: Maker,
        flag_failures: bool,
        staff_commands: StaffCommands,
    ) -> Result<Registry> {
        // ContentModule.java:32: `new I18NService(dataRoot)` as the content installs, its refusal the install's.
        if let Err(e) = &world.image.languages {
            return Err(Fault::with(Throwable::of_java_name(e.exception), e.message.clone().unwrap_or_default()));
        }
        let content = Rc::new(WorldContent::default());
        content.embedded.set(flag_failures);
        let cx = Cx::new(content.clone());
        let make = |world: &mut GameWorld, upstream: &str, load: bool| -> Result<Option<Plugin>> {
            let Some(rest) = upstream.strip_prefix(UPSTREAM_PLUGINS) else { return Ok(None) };
            // A plugin whose making reaches what is not built is not there yet: its triggers stay the core's.
            let made = match cx.lend(world, || maker(&cx, &format!("{PORTED_PLUGINS}{rest}"))) {
                Err(e) if e.is(Throwable::UnsupportedOperationException) => {
                    world.log(&format!("content: {upstream} is not made: {e}"));
                    return Ok(None);
                }
                made => made?,
            };
            let Some(plugin) = made else { return Ok(None) };
            if load {
                // And one whose loading does is forgotten, so that whatever asks for it is refused.
                match cx.lend(world, || register(&cx, &plugin)) {
                    Err(e) if e.is(Throwable::UnsupportedOperationException) => {
                        world.log(&format!("content: {upstream} is not made: it is not loaded: {e}"));
                        content.forget_plugin(&plugin.instance);
                        return Ok(None);
                    }
                    loaded => loaded?,
                }
            }
            Ok(Some(plugin))
        };
        let default_handler = Rc::new(Entry::new(DEFAULT, make(world, DEFAULT, false)?, None));
        let mut entries = Vec::with_capacity(plugins.len());
        let mut sets: HashMap<String, fastrsc_java::map::HashSet<Placed>> = HashMap::new();
        for p in plugins {
            let native = natives.iter().find(|(name, _)| *name == p.name).map(|(_, n)| n.clone());
            let plugin = if native.is_some() { None } else { make(world, &p.name, true)? };
            entries.push(Rc::new(Entry::new(&p.name, plugin, native)));
            for t in &p.triggers {
                sets.entry(t.clone())
                    .or_insert_with(|| fastrsc_java::map::HashSet::with_capacity(3))
                    .add(Placed { hash: p.hash, at: entries.len() - 1 });
            }
        }
        // Registry.java:154-161: a crossing has one plugin that resumes it.
        let mut resumers: HashMap<Crossing, Rc<Entry>> = HashMap::new();
        for e in &entries {
            let Some(resumer) = e.plugin.as_ref().and_then(|p| p.resumer.clone()) else { continue };
            for c in cx.lend(world, || resumer.crossings(&cx))?.to_vec() {
                if let Some(was) = resumers.insert(c, e.clone()) {
                    return Err(Fault::with(
                        Throwable::IllegalStateException,
                        format!("{c} is resumed by both {} and {}", was.name, e.name),
                    ));
                }
            }
        }
        let order: HashMap<String, Vec<Rc<Entry>>> = sets
            .into_iter()
            .map(|(trigger, set)| (trigger, set.iter().map(|placed| entries[placed.at].clone()).collect()))
            .collect();
        let mut handled = Vec::new();
        if default_handler.plugin.is_some() {
            for kind in KINDS {
                if order.get(interface(kind)).is_none_or(|entries| entries.iter().all(|e| e.present())) {
                    handled.push(kind);
                }
            }
        }
        Ok(Registry {
            content,
            entries,
            order,
            handled,
            default_handler,
            core: CoreTriggers { natives },
            failures: Rc::new(Failures { flagged: flag_failures, blocks: Cell::new(0), plugins: Cell::new(0) }),
            blocks: RefCell::default(),
            running: Rc::default(),
            resumers,
            staff_commands,
        })
    }

    /// What this world keeps for its content.
    pub fn content(&self) -> &Rc<WorldContent> {
        &self.content
    }

    /// The triggers the registry runs; the rest go to the core's stand-in.
    pub fn handled(&self) -> &[TriggerKind] {
        &self.handled
    }

    /// The upstream class names a trigger tries, in order.
    pub fn order(&self, trigger: &str) -> Vec<String> {
        self.order.get(trigger).map_or(Vec::new(), |entries| entries.iter().map(|e| e.name.clone()).collect())
    }

    /// Per trigger the registry could run but does not, the plugin classes it waits for.
    pub fn missing(&self) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        for kind in KINDS {
            if self.handled.contains(&kind) {
                continue;
            }
            let mut waits = Vec::new();
            if self.default_handler.plugin.is_none() {
                waits.push(DEFAULT.to_string());
            }
            for e in self.order.get(interface(kind)).into_iter().flatten() {
                if !e.present() {
                    waits.push(e.name.clone());
                }
            }
            out.push((interface(kind).to_string(), waits));
        }
        out.sort();
        out
    }

    /// The plugins made, of the classes listed.
    pub fn made(&self) -> usize {
        self.entries.iter().filter(|e| e.plugin.is_some()).count()
    }

    /// The engine's data made into upstream's arguments, the player first.
    fn args(&self, cx: &Cx, world: &GameWorld, t: &Trigger<'_>) -> std::result::Result<Args, EngineFault> {
        use TriggerKind as K;
        let player = handles::player(t.player);
        let view = |item: ItemRef| objects::item_of(cx, &item);
        Ok(match t.kind {
            K::TimedEvent | K::CatGrowth | K::WineFerment => Args::Alone(player),
            K::TalkNpc | K::AttackNpc | K::KillNpc | K::EscapeNpc | K::PlayerRangeNpc | K::SpellNpc => {
                Args::Npc(player, handles::npc(t.npc(0)?))
            }
            K::AttackPlayer | K::PlayerRangePlayer => Args::Other(player, handles::player(t.other_player(0)?)),
            K::OpNpc => Args::NpcText(player, handles::npc(t.npc(0)?), t.text(1).unwrap_or_default().to_string()),
            K::OpLoc => {
                Args::ObjectText(player, handles::object(t.object(0)?), t.text(1).unwrap_or_default().to_string())
            }
            K::OpBound => Args::ObjectInt(player, handles::object(t.object(0)?), t.int(1)?),
            K::UsePlayer => Args::OtherItem(player, handles::player(t.other_player(0)?), view(t.item(1)?)),
            K::UseLoc | K::UseBound => Args::ObjectItem(player, handles::object(t.object(0)?), view(t.item(1)?)),
            K::UseObj => Args::GroundItemItem(player, handles::ground_item(t.ground_item(0)?), view(t.item(1)?)),
            K::UseInv => Args::SlotItems(player, t.int(0)?, view(t.item(1)?), view(t.item(2)?)),
            K::UseNpc => Args::NpcItem(player, handles::npc(t.npc(0)?), view(t.item(1)?)),
            K::OpInv => {
                // An option asked for several names a copy at that amount, an item content made
                // (ItemActionHandler.java:61), which a removal finds by its id.
                let item = t.item(1)?;
                let shown = if carries(world, t.player, &item) {
                    view(item)
                } else {
                    objects::item_made(cx, item.id(), item.amount(), item.noted())
                };
                Args::SlotItemText(player, t.int(0)?, shown, t.text(2).unwrap_or_default().to_string())
            }
            K::DropObj => Args::SlotItemBool(player, t.int(0)?, view(t.item(1)?), t.bool(2)?),
            K::TakeObj => Args::Ground(player, handles::ground_item(t.ground_item(0)?)),
            K::SpellInv => Args::SlotIdSpell(player, t.int(0)?, t.int(1)?, spell(t.text(2))?),
            K::SpellLoc => {
                let Some(Datum::Spell(index)) = t.data.get(1) else {
                    return Err(EngineFault::new(
                        fastrsc_server::fault::Kind::Runtime,
                        "java.lang.ClassCastException",
                        Some("SpellLoc has no spell at 1".to_string()),
                    ));
                };
                Args::ObjectSpell(
                    player,
                    handles::object(t.object(0)?),
                    SpellDef(handles::make(Tag::SpellDef, *index as u32 as u64)),
                )
            }
            K::SpellPlayer => Args::OtherSpell(player, handles::player(t.other_player(0)?), spell(t.text(1))?),
            K::Command => {
                let arguments = match t.data.get(1) {
                    Some(Datum::Texts(a)) => a.clone(),
                    _ => Vec::new(),
                };
                Args::Command(player, t.text(0).unwrap_or_default().to_string(), arguments)
            }
            K::WearObj | K::RemoveObj => {
                // ItemEquip.java:30-80, ItemUnequip.java:31-89: the request, and its inventory slot.
                let (slot, other, item, source) = (t.int(0)?, t.int(1)?, t.item(2)?, t.source(3)?);
                let wear = t.kind == K::WearObj;
                let request_type = match (wear, source) {
                    (true, ItemSource::Bank) => 1,
                    (true, _) => 0,
                    (false, ItemSource::Inventory) => 0,
                    (false, ItemSource::Equipment) => 1,
                    (false, ItemSource::Bank) => 2,
                };
                let request = WearRequest {
                    player: Some(player),
                    item: Some(view(item)),
                    sound: Cell::new(true),
                    request_type,
                    inventory_slot: slot,
                    other_slot: other,
                };
                if wear {
                    Args::Wear(player, slot, cx.content().heap.alloc(request))
                } else {
                    Args::Remove(player, slot, cx.content().heap.alloc(request))
                }
            }
        })
    }

    /// The trigger's second argument, which a script's interaction starts as; none for a trigger of the player
    /// alone.
    fn initial(world: &GameWorld, t: &Trigger<'_>) -> std::result::Result<Option<Initial>, EngineFault> {
        use TriggerKind as K;
        Ok(Some(match t.kind {
            K::TimedEvent | K::CatGrowth | K::WineFerment => return Ok(None),
            K::Command | K::OpNpc => Initial::Nothing,
            K::TalkNpc | K::UseNpc | K::AttackNpc | K::KillNpc | K::SpellNpc | K::EscapeNpc | K::PlayerRangeNpc => {
                Initial::Npc(t.npc(0)?)
            }
            K::UsePlayer | K::AttackPlayer | K::SpellPlayer | K::PlayerRangePlayer => {
                Initial::Player(world.player(t.other_player(0)?).index)
            }
            K::OpLoc | K::UseLoc | K::SpellLoc | K::OpBound | K::UseBound => {
                let o = world.scenery_changes.get(t.object(0)?);
                Initial::Thing(o.id(), (o.x(), o.y()))
            }
            K::UseObj | K::TakeObj => {
                let g = world.ground.get(t.ground_item(0)?);
                Initial::Thing(g.id, (g.x, g.y))
            }
            K::WearObj | K::RemoveObj | K::UseInv | K::OpInv | K::DropObj | K::SpellInv => {
                Initial::Inventory(t.int(0)?)
            }
        }))
    }

    /// The plugin's `block*` for the trigger.
    fn block(e: &Entry, cx: &Cx, kind: TriggerKind, a: &Args) -> Result<bool> {
        use TriggerKind as K;
        let t = &e.plugin.as_ref().expect("a ported plugin").triggers;
        let missing = || Fault::with(Throwable::ClassCastException, format!("{} has no {}", e.name, interface(kind)));
        macro_rules! of {
            ($field:ident) => {
                t.$field.as_ref().ok_or_else(missing)?
            };
        }
        match (kind, a.clone()) {
            (K::TimedEvent, Args::Alone(p)) => of!(timed_event).block_timed_event(cx, p),
            (K::CatGrowth, Args::Alone(p)) => of!(cat_growth).block_cat_growth(cx, p),
            (K::WineFerment, Args::Alone(p)) => of!(wine_ferment).block_wine_ferment(cx, p),
            (K::TalkNpc, Args::Npc(p, n)) => of!(talk_npc).block_talk_npc(cx, p, n),
            (K::AttackNpc, Args::Npc(p, n)) => of!(attack_npc).block_attack_npc(cx, p, n),
            (K::KillNpc, Args::Npc(p, n)) => of!(kill_npc).block_kill_npc(cx, p, n),
            (K::EscapeNpc, Args::Npc(p, n)) => of!(escape_npc).block_escape_npc(cx, p, n),
            (K::PlayerRangeNpc, Args::Npc(p, n)) => of!(player_range_npc).block_player_range_npc(cx, p, n),
            (K::SpellNpc, Args::Npc(p, n)) => of!(spell_npc).block_spell_npc(cx, p, n),
            (K::AttackPlayer, Args::Other(p, o)) => of!(attack_player).block_attack_player(cx, p, o),
            (K::PlayerRangePlayer, Args::Other(p, o)) => of!(player_range_player).block_player_range_player(cx, p, o),
            (K::OpNpc, Args::NpcText(p, n, s)) => of!(op_npc).block_op_npc(cx, p, n, s),
            (K::OpLoc, Args::ObjectText(p, o, s)) => of!(op_loc).block_op_loc(cx, p, o, s),
            (K::OpBound, Args::ObjectInt(p, o, i)) => of!(op_bound).block_op_bound(cx, p, o, i),
            (K::UsePlayer, Args::OtherItem(p, o, i)) => of!(use_player).block_use_player(cx, p, o, i),
            (K::UseLoc, Args::ObjectItem(p, o, i)) => of!(use_loc).block_use_loc(cx, p, o, i),
            (K::UseBound, Args::ObjectItem(p, o, i)) => of!(use_bound).block_use_bound(cx, p, o, i),
            (K::UseObj, Args::GroundItemItem(p, g, i)) => of!(use_obj).block_use_obj(cx, p, g, i),
            (K::UseInv, Args::SlotItems(p, s, a, b)) => of!(use_inv).block_use_inv(cx, p, s, a, b),
            (K::UseNpc, Args::NpcItem(p, n, i)) => of!(use_npc).block_use_npc(cx, p, n, i),
            (K::OpInv, Args::SlotItemText(p, s, i, c)) => of!(op_inv).block_op_inv(cx, p, s, i, c),
            (K::DropObj, Args::SlotItemBool(p, s, i, b)) => of!(drop_obj).block_drop_obj(cx, p, s, i, b),
            (K::TakeObj, Args::Ground(p, g)) => of!(take_obj).block_take_obj(cx, p, g),
            (K::SpellInv, Args::SlotIdSpell(p, s, i, sp)) => of!(spell_inv).block_spell_inv(cx, p, s, i, sp),
            (K::SpellLoc, Args::ObjectSpell(p, o, sp)) => of!(spell_loc).block_spell_loc(cx, p, o, sp),
            (K::SpellPlayer, Args::OtherSpell(p, o, sp)) => of!(spell_player).block_spell_player(cx, p, o, sp),
            (K::Command, Args::Command(p, c, a)) => of!(command).block_command(cx, p, c, strings(a)),
            (K::WearObj, Args::Wear(p, s, r)) => of!(wear_obj).block_wear_obj(cx, p, s, r),
            (K::RemoveObj, Args::Remove(p, s, r)) => of!(remove_obj).block_remove_obj(cx, p, s, r),
            _ => unreachable!("a trigger's arguments are made for its kind"),
        }
    }

    /// The plugin's `on*` for the trigger, from the script's context.
    fn on(e: Rc<Entry>, cx: Cx, kind: TriggerKind, a: Args) -> ScriptFuture<'static, ()> {
        use TriggerKind as K;
        Box::pin(async move {
            let t = &e.plugin.as_ref().expect("a ported plugin").triggers;
            let missing =
                || Fault::with(Throwable::ClassCastException, format!("{} has no {}", e.name, interface(kind)));
            macro_rules! of {
                ($field:ident) => {
                    t.$field.as_ref().ok_or_else(missing)?
                };
            }
            let cx = &cx;
            match (kind, a) {
                (K::TimedEvent, Args::Alone(p)) => of!(timed_event).on_timed_event(cx, p).await,
                (K::CatGrowth, Args::Alone(p)) => of!(cat_growth).on_cat_growth(cx, p).await,
                (K::WineFerment, Args::Alone(p)) => of!(wine_ferment).on_wine_ferment(cx, p).await,
                (K::TalkNpc, Args::Npc(p, n)) => of!(talk_npc).on_talk_npc(cx, p, n).await,
                (K::AttackNpc, Args::Npc(p, n)) => of!(attack_npc).on_attack_npc(cx, p, n).await,
                (K::KillNpc, Args::Npc(p, n)) => of!(kill_npc).on_kill_npc(cx, p, n).await,
                (K::EscapeNpc, Args::Npc(p, n)) => of!(escape_npc).on_escape_npc(cx, p, n).await,
                (K::PlayerRangeNpc, Args::Npc(p, n)) => of!(player_range_npc).on_player_range_npc(cx, p, n).await,
                (K::SpellNpc, Args::Npc(p, n)) => of!(spell_npc).on_spell_npc(cx, p, n).await,
                (K::AttackPlayer, Args::Other(p, o)) => of!(attack_player).on_attack_player(cx, p, o).await,
                (K::PlayerRangePlayer, Args::Other(p, o)) => {
                    of!(player_range_player).on_player_range_player(cx, p, o).await
                }
                (K::OpNpc, Args::NpcText(p, n, s)) => of!(op_npc).on_op_npc(cx, p, n, s).await,
                (K::OpLoc, Args::ObjectText(p, o, s)) => of!(op_loc).on_op_loc(cx, p, o, s).await,
                (K::OpBound, Args::ObjectInt(p, o, i)) => of!(op_bound).on_op_bound(cx, p, o, i).await,
                (K::UsePlayer, Args::OtherItem(p, o, i)) => of!(use_player).on_use_player(cx, p, o, i).await,
                (K::UseLoc, Args::ObjectItem(p, o, i)) => of!(use_loc).on_use_loc(cx, p, o, i).await,
                (K::UseBound, Args::ObjectItem(p, o, i)) => of!(use_bound).on_use_bound(cx, p, o, i).await,
                (K::UseObj, Args::GroundItemItem(p, g, i)) => of!(use_obj).on_use_obj(cx, p, g, i).await,
                (K::UseInv, Args::SlotItems(p, s, a, b)) => of!(use_inv).on_use_inv(cx, p, s, a, b).await,
                (K::UseNpc, Args::NpcItem(p, n, i)) => of!(use_npc).on_use_npc(cx, p, n, i).await,
                (K::OpInv, Args::SlotItemText(p, s, i, c)) => of!(op_inv).on_op_inv(cx, p, s, i, c).await,
                (K::DropObj, Args::SlotItemBool(p, s, i, b)) => of!(drop_obj).on_drop_obj(cx, p, s, i, b).await,
                (K::TakeObj, Args::Ground(p, g)) => of!(take_obj).on_take_obj(cx, p, g).await,
                (K::SpellInv, Args::SlotIdSpell(p, s, i, sp)) => of!(spell_inv).on_spell_inv(cx, p, s, i, sp).await,
                (K::SpellLoc, Args::ObjectSpell(p, o, sp)) => of!(spell_loc).on_spell_loc(cx, p, o, sp).await,
                (K::SpellPlayer, Args::OtherSpell(p, o, sp)) => of!(spell_player).on_spell_player(cx, p, o, sp).await,
                (K::Command, Args::Command(p, c, a)) => of!(command).on_command(cx, p, c, strings(a)).await,
                (K::WearObj, Args::Wear(p, s, r)) => of!(wear_obj).on_wear_obj(cx, p, s, r).await,
                (K::RemoveObj, Args::Remove(p, s, r)) => of!(remove_obj).on_remove_obj(cx, p, s, r).await,
                _ => unreachable!("a trigger's arguments are made for its kind"),
            }
        })
    }

    /// `Registry.start` (Registry.java:410-444): the crossing `record` names, queued for `owner`, who is busy from
    /// then on; a record that names none cleared.
    fn start_crossing(&self, world: &mut GameWorld, owner: PlayerId, record: &CacheValue, text: &str) -> Result<()> {
        let saved = resumable_crossings::parse(Some(record));
        let found = saved.and_then(|saved| self.resumers.get(&saved.crossing).cloned().map(|e| (saved, e)));
        let Some((saved, e)) = found else {
            world.log(&format!("crossing: {}'s record {text} resumes nothing: cleared", world.player(owner).username));
            world.player_mut(owner).cache.remove(RESUMABLE_CROSSING);
            return Ok(());
        };
        let name = format!("{}.onResumeCrossing", e.simple);
        let resumer = e.plugin.as_ref().and_then(|p| p.resumer.clone()).expect("a resumer's entry");
        let (failures, script_name, text) = (self.failures.clone(), name.clone(), text.to_string());
        let player = handles::player(owner);
        // The translated `resume` declares its place as never null; a crossing whose record holds none reads none,
        // and a read of this one is a read of null.
        let place = saved.place.unwrap_or(crate::api::model::point::Point(crate::handle::Handle(0)));
        let carried = Rc::new(Carried { items: Vec::new(), held: Cell::new(None) });
        let queued = self.queue(world, &e, owner, name, EntityType::None, &[], None, None, carried, move |cx: Cx| {
            Box::pin(async move {
                let ran = resumer.resume(&cx, Some(player), saved.crossing, saved.step, place).await;
                if let Err(ex) = &ran
                    && !ex.is(Throwable::ScriptEnd)
                {
                    // A record whose run throws would throw again at every login.
                    cx.with_world(|w: &mut GameWorld| {
                        w.player_mut(owner).cache.remove(RESUMABLE_CROSSING);
                        w.log(&format!("crossing: {}'s record {text} threw: cleared", w.player(owner).username));
                        if !ex.is(Throwable::UnsupportedOperationException) {
                            failures.plugin(w, &script_name, ex);
                        }
                    });
                }
                ran
            })
        });
        if queued.is_some() {
            world.player_mut(owner).mob.busy = true;
        }
        Ok(())
    }

    /// `PluginHandler.invokePluginAction` (PluginHandler.java:232-305): the plugin's task and its event; the
    /// script's slot for its staff row when the store took it, none when it took none.
    #[allow(clippy::too_many_arguments)]
    fn invoke(
        &self,
        world: &mut GameWorld,
        e: &Rc<Entry>,
        t: &Trigger<'_>,
        initial: Option<Initial>,
        walk_to: Option<fastrsc_server::action::WalkToId>,
        carried: Rc<Carried>,
        body: impl FnOnce(Cx) -> ScriptFuture<'static, ()>,
    ) -> Option<Rc<AuditSlot>> {
        let name = format!("{}.on{}", e.simple, t.kind.name());
        self.queue(world, e, t.player, name, entity(t.kind), t.data, initial, walk_to, carried, body)
    }

    /// The task of a plugin's script and its event, queued (`Registry.queue`); the script's slot for its staff row
    /// when the store took it, none when it took none.
    #[allow(clippy::too_many_arguments)]
    fn queue(
        &self,
        world: &mut GameWorld,
        e: &Rc<Entry>,
        owner: PlayerId,
        name: String,
        entity: EntityType,
        data: &[Datum],
        initial: Option<Initial>,
        walk_to: Option<fastrsc_server::action::WalkToId>,
        carried: Rc<Carried>,
        body: impl FnOnce(Cx) -> ScriptFuture<'static, ()>,
    ) -> Option<Rc<AuditSlot>> {
        let hash = world.player(owner).username_hash;
        let rng = world.streams.stream(e.stream, hash);
        let context = Rc::new(ScriptContext::new(name.clone(), owner, rng, entity));
        let holds = Holds::of(data);
        holds.hold(world);
        let audit = Rc::new(AuditSlot::default());
        let hooks = Hooks { context: context.clone(), initial, holds: holds.clone(), owner, audit: audit.clone() };
        let script = Script::with_context(&name, self.content.clone(), Some(context.clone()), Box::new(hooks), body);
        let task = ScriptEvent {
            owner,
            walk_to,
            carried,
            script,
            engine_code: e.native.is_some(),
            failures: self.failures.clone(),
            running: self.running.clone(),
        };
        // PluginHandler.java:276-291: the plugin's event queued. A player who walked away from a menu and asks
        // again while an event of that name stands has the first plugin talking to an NPC stopped and taken out
        // first. The store takes none while one of its name and owner stands.
        let event = world.events.make(PluginEvent::of(owner, hash, &name, Box::new(task)));
        context.event.set(Some(event));
        if world.player(owner).canceled_menu_handler && world.events.contains(event) {
            world.player_mut(owner).canceled_menu_handler = false;
            for s in self.content.owned.of(owner) {
                if s.interacting_npc(world).is_some() {
                    if let Some(standing) = s.event.get() {
                        world.stop_event(standing);
                        world.events.remove(standing);
                    }
                    break;
                }
            }
        }
        let added = world.add_made_event(event);
        if !added {
            holds.release(world);
            context.event.set(None);
            world.events.release(event);
        }
        added.then_some(audit)
    }

    /// The staff row of a staff command, a deliberate deviation (design §2, D-staff-audit): one for the command, by
    /// the plugin whose branch is the command's own (its key's first in the branches, so Moderator's `::bank`
    /// rather than the Event plugin's branch for one account), else the first that took it; at dispatch for a
    /// command turned off, unsupported or refused, else once its script has ended, with what it answered the staff
    /// member with as it ran.
    fn audit(world: &mut GameWorld, audits: Vec<Audit>, owner: PlayerId, command: &str, args: &[String]) {
        let mut chosen: Option<&Audit> = None;
        for x in &audits {
            let Some(key) = x.key else { continue };
            if staff_commands::home(key).is_ok_and(|home| home == x.entry.name) {
                chosen = Some(x);
                break;
            }
            if chosen.is_none() {
                chosen = Some(x);
            }
        }
        let Some(a) = chosen else { return };
        if let Some(result) = &a.result {
            staff_audit::used(world, owner, &format!("::{command}"), args, result, "");
            return;
        }
        let slot = a.script.as_ref().expect("a staff command with no result at dispatch queued its script");
        *slot.borrow_mut() = Some(AuditOf { command: command.to_string(), args: args.to_vec(), answer: Rc::default() });
    }

    fn run(&self, world: &mut GameWorld, t: &Trigger<'_>) -> std::result::Result<bool, EngineFault> {
        let owner = t.player;
        let cx = Cx::new(self.content.clone());
        let args = self.args(&cx, world, t)?;
        let initial = Self::initial(world, t)?;
        let walk_to = if passes_walk_to(t.kind) { world.player(owner).running_walk_to_action } else { None };
        let named: Vec<ItemRef> = carried(t)?.into_iter().filter(|i| carries(world, owner, i)).collect();
        let carried = Rc::new(Carried { items: named, held: Cell::new(None) });
        let trigger = interface(t.kind);
        let mut blocked = false;
        let mut silenced = false;
        let command: Option<(String, Vec<String>)> = match &args {
            Args::Command(_, command, arguments) => Some((command.clone(), arguments.clone())),
            _ => None,
        };
        let mut audits: Vec<Audit> = Vec::new();
        let entries = self.order.get(trigger).map_or(&[][..], Vec::as_slice);
        for e in entries {
            if let Some(native) = &e.native {
                if native.block(world, t)? {
                    blocked = true;
                    let (native, kind, data) = (native.clone(), t.kind, t.data.to_vec());
                    self.invoke(world, e, t, initial, walk_to, carried.clone(), move |cx| {
                        Box::pin(async move {
                            let mut waiting = cx
                                .with_world(|w: &mut GameWorld| {
                                    native.start(w, &Trigger { kind, player: owner, data: &data })
                                })
                                .map_err(Fault::from)?;
                            // What the action called of content waits (a quest's reward): the action runs on when
                            // the task does.
                            while let Some(rest) = waiting.as_mut() {
                                crate::script::carry_on_waiting().await;
                                if cx.with_world(|w: &mut GameWorld| rest.resume(w)).map_err(Fault::from)? {
                                    waiting = None;
                                }
                            }
                            Ok(())
                        })
                    });
                }
                continue;
            }
            self.blocks.borrow_mut().push(cx.clone());
            let block = cx.lend(world, || Self::block(e, &cx, t.kind, &args));
            self.blocks.borrow_mut().pop();
            let block = match block {
                Ok(block) => block,
                Err(ex) => {
                    if ex.is(Throwable::UnsupportedOperationException) {
                        let who = not_built::who(world, Some(MobRef::Player(owner)));
                        world.contain(ex.to_engine(), &who, &format!("the block {}.{}", e.name, t.kind.name()))?;
                    }
                    // Logged, and not blocking (PluginHandler.java:214-216): an Error too, which Method.invoke
                    // hands over as an InvocationTargetException (:209).
                    self.failures.block(world, trigger, &e.name, &ex);
                    false
                }
            };
            if block {
                blocked = true;
                let key = command.as_ref().and_then(|(c, _)| staff_commands::key_of(&e.name, c));
                let off = command.as_ref().and_then(|(c, _)| self.staff_commands.off(&e.name, c));
                if let (Some(_), Some((command, _))) = (off, &command) {
                    if !silenced {
                        let name = world.player_name(owner);
                        world.log(&format!("staff command ::{command} of {name}: off"));
                        silenced = true;
                    }
                    // A staff command the deployment turns off, a deliberate deviation (design §2, D-staff-commands):
                    // its plugin's task is queued as for a command the plugin has no branch for, which runs `onCommand`
                    // through a chain that matches nothing and sends nothing (CommandHandler.java:126-130), so the
                    // player is answered as for an unknown command.
                    let queued = self
                        .invoke(world, e, t, initial, walk_to, carried.clone(), |_| Box::pin(async { Ok(()) }))
                        .is_some();
                    let result = if queued { staff_audit::OFF.to_string() } else { format!("off, {REFUSED}") };
                    audits.push(Audit { entry: e.clone(), key, script: None, result: Some(result) });
                    continue;
                }
                if let Some((command, _)) = &command
                    && unsupported_command(&e.simple, command)
                {
                    let command = command.clone();
                    let queued =
                        self.invoke(world, e, t, Some(Initial::Nothing), walk_to, carried.clone(), move |cx| {
                            Box::pin(async move {
                                cx.with_world(|w: &mut GameWorld| {
                                    fastrsc_server::action::actions::message(w, owner, UNSUPPORTED_REPLY)?;
                                    let name = w.player_name(owner);
                                    w.log(&format!("unsupported command ::{command} of player {name}: refused"));
                                    Ok(())
                                })
                                .map_err(|e: EngineFault| Fault::from(e))
                            })
                        });
                    let result = if queued.is_some() {
                        staff_audit::UNSUPPORTED.to_string()
                    } else {
                        format!("unsupported, {REFUSED}")
                    };
                    audits.push(Audit { entry: e.clone(), key, script: None, result: Some(result) });
                    continue;
                }
                let (entry, kind, a) = (e.clone(), t.kind, args.clone());
                let script =
                    self.invoke(world, e, t, initial, walk_to, carried.clone(), move |cx| Self::on(entry, cx, kind, a));
                if key.is_some() {
                    let result = script.is_none().then(|| REFUSED.to_string());
                    audits.push(Audit { entry: e.clone(), key, script, result });
                }
            }
        }
        if let Some((command, arguments)) = &command {
            Self::audit(world, audits, owner, command, arguments);
        }
        if !blocked {
            // For a trigger that names an item the default only says nothing happens, or opens a door for its
            // key, making no item (Default.java:37-194, DoorAction.java:1097-1098), so it runs whatever the
            // items have become.
            let none = Rc::new(Carried { items: Vec::new(), held: Cell::new(None) });
            let (entry, kind, a) = (self.default_handler.clone(), t.kind, args.clone());
            self.invoke(world, &self.default_handler, t, initial, walk_to, none, move |cx| {
                Self::on(entry, cx, kind, a)
            });
        }
        Ok(blocked)
    }
}

/// `UnsupportedCommands`: the commands this server refuses, each by the simple name of the plugin class that
/// would handle it.
fn unsupported_command(plugin: &str, command: &str) -> bool {
    matches!(
        (command, plugin),
        ("droptest", "Development")
            | ("simlogin", "SuperModerator")
            | ("simregister", "SuperModerator")
            | ("resetevent", "Admins")
    )
}

const UNSUPPORTED_REPLY: &str = "That command is not supported on this server.";

/// `Spells.valueOf` of a trigger's spell name.
/// `String.valueOf` of a cached object.
fn cache_text(v: &CacheValue) -> String {
    match v {
        CacheValue::Int(i) => i.to_string(),
        CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
        CacheValue::Bool(b) => b.to_string(),
        CacheValue::Long(l) => l.to_string(),
        CacheValue::Null => "null".to_string(),
    }
}

fn spell(name: Option<&str>) -> std::result::Result<Spells, EngineFault> {
    Spells::value_of(name.unwrap_or_default()).map_err(|e| e.to_engine())
}

fn strings(a: Vec<String>) -> Arr<Option<String>> {
    Arr::from_vec(a.into_iter().map(Some).collect())
}

impl Content for Registry {
    fn dispatch(&self, world: &mut GameWorld, t: &Trigger<'_>) -> std::result::Result<bool, EngineFault> {
        // The trigger's arguments, its blocks and the scripts it starts share a region.
        let _region = crate::regions::enter_outermost();
        if !self.handled.contains(&t.kind) {
            return self.core.dispatch(world, t);
        }
        self.run(world, t)
    }

    /// `Player.interruptPlugins` (Player.java:858-870): interrupted, which only `ifinterrupted` reads, and the NPC
    /// let go.
    fn interrupt_plugins(&self, world: &mut GameWorld, player: PlayerId) {
        for s in self.content.owned.of(player) {
            s.set_interrupted(true);
            if let Some(n) = s.interacting_npc(world) {
                world.npc_mut(n).mob.busy = false;
            }
        }
    }

    /// The facade player's fields kept beside the player (`suspicious`, `sleepwords`), forgotten with it.
    fn taken_back(&self, player: PlayerId) {
        self.content.suspicious.borrow_mut().remove(&player);
        self.content.sleepwords.borrow_mut().remove(&player);
    }

    /// `Player.sendQuestComplete` on the running plugin's task (`ContentModule`'s `questComplete`), whose wait is
    /// the task's: the reward is polled here, inside the task's own run, and kept by its context while it waits.
    fn quest_complete(
        &self,
        world: &mut GameWorld,
        player: PlayerId,
        quest: i32,
    ) -> std::result::Result<bool, EngineFault> {
        let Some(cx) = self.running.0.borrow().last().cloned() else {
            return Err(EngineFault::new(
                fastrsc_server::fault::Kind::Runtime,
                "java.lang.IllegalStateException",
                Some("a quest completed outside the fixture's plugin task".to_string()),
            ));
        };
        let context = cx.context().map_err(|e| e.to_engine())?.clone();
        let mut reward = context.reward.take().unwrap_or_else(|| {
            let (cx, player) = (cx.clone(), handles::player(player));
            Box::pin(async move { registered::send_quest_complete(&cx, player, quest).await })
        });
        let polled = cx.lend(world, || reward.as_mut().poll(&mut Context::from_waker(Waker::noop())));
        match polled {
            Poll::Pending => {
                *context.reward.borrow_mut() = Some(reward);
                Ok(false)
            }
            Poll::Ready(done) => done.map(|()| true).map_err(|e| e.to_engine()),
        }
    }

    fn owned_scripts(&self, player: PlayerId) -> i32 {
        self.content.owned.count(player)
    }

    /// `Registry.resumeCrossing` (Registry.java:395-407): the crossing the player's cache records it was saved
    /// part-way through, run on from the recorded step as the plugin's event. A record that names no crossing a plugin
    /// here resumes is logged and cleared, as is one whose crossing fails to start.
    /// A deliberate deviation (design §2, D-resumable-crossings).
    fn crossing_at_login(&self, world: &mut GameWorld, owner: PlayerId) -> std::result::Result<(), EngineFault> {
        let _region = crate::regions::enter_outermost();
        let Some(record) = resumable_crossings::record(world, owner) else { return Ok(()) };
        let text = cache_text(&record);
        if let Err(ex) = self.start_crossing(world, owner, &record, &text) {
            world.player_mut(owner).cache.remove(RESUMABLE_CROSSING);
            world.log(&format!("crossing: {}'s record {text} could not start: cleared", world.player(owner).username));
            self.failures.plugin(world, "onResumeCrossing", &ex);
        }
        Ok(())
    }

    fn natives(&self) -> Vec<(String, Rc<dyn Native>)> {
        self.core.natives.clone()
    }

    fn objects(&self) -> usize {
        self.content.objects()
    }

    /// `ContentModule`'s `sceneryMorphWalk`: `Player.doSceneryMorphWalk`, where no script runs.
    fn scenery_morph_walk(
        &self,
        world: &mut GameWorld,
        player: PlayerId,
        x: i32,
        y: i32,
    ) -> std::result::Result<(), EngineFault> {
        let cx = Cx::new(self.content.clone());
        cx.lend(world, || lifecycle::do_scenery_morph_walk(&cx, handles::player(player), x, y))
            .map_err(|e| e.to_engine())
    }

    /// `ContentModule`'s `sceneryMorphReset`: `Player.resetSceneryMorph`, where no script runs.
    fn scenery_morph_reset(&self, world: &mut GameWorld, player: PlayerId) -> std::result::Result<(), EngineFault> {
        let cx = Cx::new(self.content.clone());
        cx.lend(world, || lifecycle::reset_scenery_morph(&cx, handles::player(player))).map_err(|e| e.to_engine())
    }

    /// `ContentModule`'s `checkEquipment`: `Player.checkEquipment`, where no script runs.
    fn check_equipment(&self, world: &mut GameWorld, player: PlayerId) -> std::result::Result<(), EngineFault> {
        let cx = Cx::new(self.content.clone());
        cx.lend(world, || lifecycle::check_equipment(&cx, handles::player(player))).map_err(|e| e.to_engine())
    }
}

/// The registry over `maker`'s plugins, in place of the world's content: the plugin classes are `plugins`, the
/// boot's census with the hash it drew for each, and the engine's own plugin classes are those of the content the
/// world has. `flag_failures` is the test capability. The staff commands the deployment turns off are the world's
/// (`Settings.staffCommands`, which the server hands the world at its boot).
pub fn install(
    world: &mut GameWorld,
    plugins: &[Listed],
    maker: Maker,
    flag_failures: bool,
) -> std::result::Result<Rc<Registry>, EngineFault> {
    let natives = world.content.natives();
    let switches = world.staff_switches.clone();
    let registry =
        Rc::new(Registry::build(world, plugins, natives, maker, flag_failures, switches).map_err(|e| e.to_engine())?);
    // ContentModule.java:64: the boot's line of the staff commands and items that are off.
    world.log(&format!("content: {}: {}", world.config.config_file, registry.staff_commands.describe()));
    let waits: Vec<String> =
        registry.missing().into_iter().map(|(trigger, classes)| format!("{trigger}={classes:?}")).collect();
    world.log(&format!(
        "content: the registry runs {} of {} triggers over {} plugins; the core's stand-in the rest; waiting for {{{}}}",
        registry.handled.len(),
        KINDS.len(),
        registry.made(),
        waits.join(", ")
    ));
    world.content = registry.clone();
    Ok(registry)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A script's run that panics is no longer the innermost: what reaches the running script after it finds the
    /// one that was before.
    #[test]
    fn a_run_that_panics_leaves_the_running_scripts() {
        let running = Running::default();
        let _outer = running.push(Cx::new(Rc::default()));
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _inner = running.push(Cx::new(Rc::default()));
            assert_eq!(running.0.borrow().len(), 2);
            panic!("a bug in the script");
        }));
        assert!(unwound.is_err());
        assert_eq!(running.0.borrow().len(), 1, "the outer script is the innermost again");
    }
}
