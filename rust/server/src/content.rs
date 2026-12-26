//! The seam between the engine and the content: the plugins' scripts, which another crate holds. The engine hands a
//! trigger to plugins only through [`Content`], upstream's `PluginHandler.handlePlugin(trigger, player, data,
//! walkToAction)` (PluginHandler.java:185-230), and runs a script only as the [`crate::event::Task`] of a
//! [`crate::event::PluginEvent`] in its owner's event slot; it knows nothing else of either. The core handlers
//! decide everything up to a dispatch and after it; the content supplies what runs inside it.

use crate::fault::Fault;
use crate::model::player::ItemRef;
use crate::model::{GameWorld, ItemId, NpcId, ObjectId, PlayerId};
use std::rc::Rc;

/// The triggers the walk-to handlers, combat and the packet handlers hand over, each with the data upstream gives
/// after the player ([`Trigger::data`]):
/// `Command` the command, lower-cased, and its arguments (CommandHandler.java: 126-130); `WearObj` and `RemoveObj`
/// the inventory slot, the bank slot (or the equipment slot), the item and where it comes from or goes to, the
/// request's fields (ItemEquip.java:80, ItemUnequip.java:89); `TimedEvent` none (GameStateUpdater.java:111-114);
/// `PlayerRangeNpc` and `PlayerRangePlayer` the target (RangeEvent.java:120-129); `TakeObj` the ground item
/// (GroundItemTake.java:101); `SpellNpc` the NPC (SpellHandler.java:620-621); `OpInv` the inventory slot (the worn
/// item's id for a worn one), the item and the command (ItemActionHandler.java:93); `DropObj` the inventory slot (-1
/// for a worn item), the item at the amount dropped and whether it comes from the inventory (Mob.java:236);
/// `SpellInv` the inventory slot, the item's id and the spell's `Spells` name (SpellHandler.java:511-512);
/// `SpellPlayer` the target and the spell's `Spells` name (SpellHandler.java:573-574); `SpellLoc` the object and the
/// spell's definition (SpellHandler.java:529-530); `UsePlayer` the target and the item (ItemUseOnPlayer.java:62);
/// `UseLoc` and `UseBound` the object and the item (ItemUseOnObject.java:36-39, :51-52, :72-74); `UseNpc` the NPC and
/// the item (ItemUseOnNpc.java:77-80); `UseObj` the ground item and the inventory item
/// (ItemUseOnGroundItem.java:80); `UseInv` the first item's slot and the two items (ItemUseOnItem.java:62);
/// `CatGrowth` none (Player.java:1950-1958); `WineFerment` none (Player.java:1974-1979); `TalkNpc`, `AttackNpc`,
/// `KillNpc` and `EscapeNpc` the NPC; `OpNpc` the NPC and the command; `OpLoc` the object and the command; `OpBound`
/// the object and the click; `AttackPlayer` the victim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TriggerKind {
    TalkNpc,
    OpNpc,
    OpLoc,
    OpBound,
    UseLoc,
    UseBound,
    UseNpc,
    UsePlayer,
    TakeObj,
    AttackNpc,
    AttackPlayer,
    KillNpc,
    EscapeNpc,
    Command,
    WearObj,
    RemoveObj,
    TimedEvent,
    PlayerRangeNpc,
    PlayerRangePlayer,
    SpellNpc,
    OpInv,
    DropObj,
    SpellInv,
    SpellPlayer,
    SpellLoc,
    UseObj,
    UseInv,
    CatGrowth,
    WineFerment,
}

impl TriggerKind {
    /// The trigger's name as upstream spells it: `WearObj`, the `<X>` of a plugin event's `<Plugin>.on<X>`.
    pub fn name(self) -> &'static str {
        match self {
            TriggerKind::TalkNpc => "TalkNpc",
            TriggerKind::OpNpc => "OpNpc",
            TriggerKind::OpLoc => "OpLoc",
            TriggerKind::OpBound => "OpBound",
            TriggerKind::UseLoc => "UseLoc",
            TriggerKind::UseBound => "UseBound",
            TriggerKind::UseNpc => "UseNpc",
            TriggerKind::UsePlayer => "UsePlayer",
            TriggerKind::TakeObj => "TakeObj",
            TriggerKind::AttackNpc => "AttackNpc",
            TriggerKind::AttackPlayer => "AttackPlayer",
            TriggerKind::KillNpc => "KillNpc",
            TriggerKind::EscapeNpc => "EscapeNpc",
            TriggerKind::Command => "Command",
            TriggerKind::WearObj => "WearObj",
            TriggerKind::RemoveObj => "RemoveObj",
            TriggerKind::TimedEvent => "TimedEvent",
            TriggerKind::PlayerRangeNpc => "PlayerRangeNpc",
            TriggerKind::PlayerRangePlayer => "PlayerRangePlayer",
            TriggerKind::SpellNpc => "SpellNpc",
            TriggerKind::OpInv => "OpInv",
            TriggerKind::DropObj => "DropObj",
            TriggerKind::SpellInv => "SpellInv",
            TriggerKind::SpellPlayer => "SpellPlayer",
            TriggerKind::SpellLoc => "SpellLoc",
            TriggerKind::UseObj => "UseObj",
            TriggerKind::UseInv => "UseInv",
            TriggerKind::CatGrowth => "CatGrowth",
            TriggerKind::WineFerment => "WineFerment",
        }
    }

    /// The trigger as the log names it: `WEAR_OBJ`.
    pub fn constant(self) -> String {
        let mut s = String::new();
        for (i, c) in self.name().chars().enumerate() {
            if c.is_ascii_uppercase() && i > 0 {
                s.push('_');
            }
            s.push(c.to_ascii_uppercase());
        }
        s
    }
}

/// `Items.Source`: where a worn item comes from or goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemSource {
    Inventory,
    Equipment,
    Bank,
}

/// One of a trigger's arguments after the player, upstream's `Object... data`.
#[derive(Clone, Debug)]
pub enum Datum {
    Int(i32),
    Bool(bool),
    Text(String),
    /// A command's arguments.
    Texts(Vec<String>),
    Npc(NpcId),
    Player(PlayerId),
    /// A scenery or a boundary.
    Object(ObjectId),
    GroundItem(ItemId),
    Item(ItemRef),
    Source(ItemSource),
    /// A spell's definition, by its place in the image's spells.
    Spell(i32),
}

/// What fires a plugin: the trigger, the player it fires for, and the trigger's own arguments.
pub struct Trigger<'a> {
    pub kind: TriggerKind,
    pub player: PlayerId,
    pub data: &'a [Datum],
}

fn mismatch(t: &Trigger<'_>, at: usize, wanted: &str) -> Fault {
    Fault::new(
        crate::fault::Kind::Runtime,
        "java.lang.ClassCastException",
        Some(format!("{} has no {wanted} at {at}", t.kind.name())),
    )
}

impl Trigger<'_> {
    pub fn npc(&self, at: usize) -> Result<NpcId, Fault> {
        match self.data.get(at) {
            Some(Datum::Npc(n)) => Ok(*n),
            _ => Err(mismatch(self, at, "NPC")),
        }
    }

    pub fn other_player(&self, at: usize) -> Result<PlayerId, Fault> {
        match self.data.get(at) {
            Some(Datum::Player(p)) => Ok(*p),
            _ => Err(mismatch(self, at, "player")),
        }
    }

    pub fn object(&self, at: usize) -> Result<ObjectId, Fault> {
        match self.data.get(at) {
            Some(Datum::Object(o)) => Ok(*o),
            _ => Err(mismatch(self, at, "object")),
        }
    }

    pub fn ground_item(&self, at: usize) -> Result<ItemId, Fault> {
        match self.data.get(at) {
            Some(Datum::GroundItem(g)) => Ok(*g),
            _ => Err(mismatch(self, at, "ground item")),
        }
    }

    pub fn item(&self, at: usize) -> Result<ItemRef, Fault> {
        match self.data.get(at) {
            Some(Datum::Item(i)) => Ok(i.clone()),
            _ => Err(mismatch(self, at, "item")),
        }
    }

    pub fn int(&self, at: usize) -> Result<i32, Fault> {
        match self.data.get(at) {
            Some(Datum::Int(i)) => Ok(*i),
            _ => Err(mismatch(self, at, "int")),
        }
    }

    pub fn bool(&self, at: usize) -> Result<bool, Fault> {
        match self.data.get(at) {
            Some(Datum::Bool(b)) => Ok(*b),
            _ => Err(mismatch(self, at, "boolean")),
        }
    }

    pub fn source(&self, at: usize) -> Result<ItemSource, Fault> {
        match self.data.get(at) {
            Some(Datum::Source(s)) => Ok(*s),
            _ => Err(mismatch(self, at, "source")),
        }
    }

    /// The text at `at`, none for anything else: upstream's `"…".equals(data[at])`.
    pub fn text(&self, at: usize) -> Option<&str> {
        match self.data.get(at) {
            Some(Datum::Text(s)) => Some(s),
            _ => None,
        }
    }
}

/// The content side: every dispatch point of the engine goes through here. One world's, shared with whatever of the
/// content the world's events hold; a dispatch may come while another is under way (a block that resets its player),
/// so the content keeps its own state behind `&self`.
pub trait Content {
    /// `PluginHandler.handlePlugin` (PluginHandler.java:185-230): the plugins that take the trigger are asked in
    /// their order, each that blocks has its action queued as a [`crate::event::PluginEvent`], and the default
    /// handler's is queued when none does. True when a plugin blocked the default handler. The walk-to action
    /// upstream passes along is the player's running one ([`crate::model::Player::running_walk_to_action`]): a
    /// script whose event first runs once another action has run since never starts (PluginTickEvent.java:27-35),
    /// which it tells by [`crate::model::Player::last_executed_walk_to_action`].
    fn dispatch(&self, world: &mut GameWorld, trigger: &Trigger<'_>) -> Result<bool, Fault>;

    /// `Player.interruptPlugins` (Player.java:858-870): the player's running plugins marked interrupted, the NPC
    /// each holds let go.
    fn interrupt_plugins(&self, _world: &mut GameWorld, _player: PlayerId) {}

    /// The player's object taken back at the tick's end ([`GameWorld::sweep`]): what the content keeps of the player,
    /// which Java's player object holds, goes with it.
    fn taken_back(&self, _player: PlayerId) {}

    /// `GameWorld.questComplete`, `Player.sendQuestComplete` (Player.java:2770-2782), which runs the quest's own
    /// reward: the content's (`ContentModule` sets it). A world without content has none. The reward runs in the
    /// plugin task that completes the quest, and may wait there: false when it does, and the same call again, once
    /// that task runs on, takes the reward up where it waited.
    fn quest_complete(&self, _world: &mut GameWorld, _player: PlayerId, _quest: i32) -> Result<bool, Fault> {
        Err(crate::not_built::unreachable(
            "content sets the quest reward ::testreset \"done\" runs; only a world without content, in a test, has \
             none",
        ))
    }

    /// `world.ownedScripts`: how many plugins of the player's run (`Player.getOwnedPlugins`, content's); none
    /// without content.
    fn owned_scripts(&self, _player: PlayerId) -> i32 {
        0
    }

    /// `world.crossingAtLogin` (GameServer.java:1687), content's: at a login, the crossing the player's cache records
    /// it was saved part-way through, run on. Nothing without content.
    /// A deliberate deviation (design §2, D-resumable-crossings).
    fn crossing_at_login(&self, _world: &mut GameWorld, _player: PlayerId) -> Result<(), Fault> {
        Ok(())
    }

    /// `world.sceneryMorphWalk` (Walking.java:371), content's `Player.doSceneryMorphWalk` (Player.java:2970-2977): a
    /// player morphed into scenery takes it to the tile `(x, y)` before it moves. Nothing without content.
    fn scenery_morph_walk(&self, _world: &mut GameWorld, _player: PlayerId, _x: i32, _y: i32) -> Result<(), Fault> {
        Ok(())
    }

    /// `world.sceneryMorphReset` (PlayerTick.java:308), content's `Player.resetSceneryMorph` (Player.java:4402-4405):
    /// the morph taken back as the player logs out. Nothing without content.
    fn scenery_morph_reset(&self, _world: &mut GameWorld, _player: PlayerId) -> Result<(), Fault> {
        Ok(())
    }

    /// `world.checkEquipment`, content's `Player.checkEquipment` (Player.java:1117-1171): what the max levels no
    /// longer allow, taken off.
    fn check_equipment(&self, _world: &mut GameWorld, _player: PlayerId) -> Result<(), Fault> {
        Err(crate::not_built::unreachable(
            "content sets Player.checkEquipment at boot; only a world without content, in a test, has none",
        ))
    }

    /// The plugin classes the engine implements itself, by their class's binary name, in their order: what a
    /// content installed over this one keeps running.
    fn natives(&self) -> Vec<(String, Rc<dyn crate::action::Native>)> {
        Vec::new()
    }

    /// The objects content has made that it holds now; none without content.
    fn objects(&self) -> usize {
        0
    }
}

/// No content, upstream's `Triggers.none`: every trigger logged as needing it, and taken as blocked.
pub struct NoContent;

impl Content for NoContent {
    fn dispatch(&self, world: &mut GameWorld, trigger: &Trigger<'_>) -> Result<bool, Fault> {
        let name = world.player_name(trigger.player);
        world.log(&format!("{} for {name} needs content", trigger.kind.constant()));
        Ok(true)
    }
}

impl GameWorld {
    /// A trigger fires: whether a plugin blocked its default handler.
    pub fn dispatch(&mut self, trigger: &Trigger<'_>) -> Result<bool, Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.dispatch(self, trigger)
    }

    /// `world.crossingAtLogin`.
    pub fn crossing_at_login(&mut self, player: PlayerId) -> Result<(), Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.crossing_at_login(self, player)
    }

    /// `Player.interruptPlugins`.
    pub fn interrupt_plugins(&mut self, player: PlayerId) {
        let content: Rc<dyn Content> = self.content.clone();
        content.interrupt_plugins(self, player);
    }

    /// `world.sceneryMorphWalk`.
    pub fn scenery_morph_walk(&mut self, player: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.scenery_morph_walk(self, player, x, y)
    }

    /// `world.sceneryMorphReset`.
    pub fn scenery_morph_reset(&mut self, player: PlayerId) -> Result<(), Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.scenery_morph_reset(self, player)
    }

    /// `world.checkEquipment`.
    pub fn check_equipment(&mut self, player: PlayerId) -> Result<(), Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.check_equipment(self, player)
    }

    /// `GameWorld.questComplete`: false while the quest's reward waits ([`Content::quest_complete`]).
    pub fn quest_complete(&mut self, player: PlayerId, quest: i32) -> Result<bool, Fault> {
        let content: Rc<dyn Content> = self.content.clone();
        content.quest_complete(self, player, quest)
    }

    /// `GameWorld.free`: the player freed, unless it owns more scripts than `callers`, the scripts the freeing
    /// belongs to, a deliberate deviation (design §2, D-menu-cancel-keeps-busy).
    pub fn free(&mut self, player: PlayerId, callers: i32) {
        if self.content.owned_scripts(player) <= callers {
            self.player_mut(player).mob.busy = false;
        }
    }
}
