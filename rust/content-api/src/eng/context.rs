//! What a plugin's task knows besides its code: upstream's `ScriptContext`
//! (model/entity/player/ScriptContext.java), and each player's running plugins (`Player.ownedPlugins`).

use fastrsc_server::event::EventId;
use fastrsc_server::model::{GameWorld, NpcId, PlayerId};
use fastrsc_server::player::batch::BatchRef;
use fastrsc_server::rng::StreamId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// What is left of a quest's reward that waits.
pub(crate) type Reward = std::pin::Pin<Box<dyn std::future::Future<Output = crate::fault::Result<()>>>>;

/// `EntityType` (model/states/EntityType.java).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityType {
    None,
    Player,
    Npc,
    Location,
    Boundary,
    GroundItem,
    InventoryItem,
    Coordinate,
}

/// A trigger's second argument, which the script's interaction starts as (ScriptContext.java:367-395).
#[derive(Clone, Copy, Debug)]
pub enum Initial {
    Player(i32),
    Npc(NpcId),
    /// A scenery, a boundary or a ground item: its id and its tile.
    Thing(i32, (i32, i32)),
    Inventory(i32),
    Nothing,
}

/// A plugin task's context. Its owner is held here, where upstream looks it up by index
/// (ScriptContext.java:56-61): the two differ only once the owner has left the world, and a logout stops its
/// scripts first.
pub struct ScriptContext {
    /// The plugin event's name, `<class simple name>.on<Trigger>`.
    pub name: String,
    pub owner: PlayerId,
    /// The dispatch stream: every draw the plugin makes outside a scope of its own takes it.
    pub rng: StreamId,
    default_entity: EntityType,
    entity: Cell<EntityType>,
    index: Cell<Option<i32>>,
    entity_coordinate: Cell<Option<(i32, i32)>>,
    interacting_coordinate: Cell<Option<(i32, i32)>>,
    interrupted: Cell<bool>,
    /// `batch` (ScriptContext.java:478-484): the engine's, which `startbatch` sets on the player too.
    pub batch: RefCell<Option<BatchRef>>,
    /// A quest's reward the task waits in, off content's own code: the fixture's "done", which the engine runs.
    pub(crate) reward: RefCell<Option<Reward>>,
    /// `executionFlag`: the last RuneScript test's answer (ScriptContext.java:34, :494-500).
    pub execution_flag: Cell<bool>,
    /// The plugin's event (`PluginTask.pluginTickEvent`), once queued.
    pub event: Cell<Option<EventId>>,
}

impl ScriptContext {
    pub fn new(name: String, owner: PlayerId, rng: StreamId, default_entity: EntityType) -> ScriptContext {
        ScriptContext {
            name,
            owner,
            rng,
            default_entity,
            entity: Cell::new(EntityType::None),
            index: Cell::new(None),
            entity_coordinate: Cell::new(None),
            interacting_coordinate: Cell::new(None),
            interrupted: Cell::new(false),
            batch: RefCell::new(None),
            reward: RefCell::new(None),
            execution_flag: Cell::new(false),
            event: Cell::new(None),
        }
    }

    pub fn entity_type(&self) -> EntityType {
        self.entity.get()
    }

    pub fn interrupted(&self) -> bool {
        self.interrupted.get()
    }

    pub fn set_interrupted(&self, interrupted: bool) {
        self.interrupted.set(interrupted);
    }

    /// `getInteractingNpc` (ScriptContext.java:81-95): an NPC only while the interaction is one, looked up by its
    /// index.
    pub fn interacting_npc(&self, world: &GameWorld) -> Option<NpcId> {
        if self.entity.get() != EntityType::Npc {
            return None;
        }
        let index = self.index.get()?;
        world.npcs.get(usize::try_from(index).ok()?).copied().flatten()
    }

    /// `getInteractingPlayer` (ScriptContext.java:97-111): the index while the interaction is a player.
    pub fn interacting_player_index(&self) -> Option<i32> {
        if self.entity.get() != EntityType::Player {
            return None;
        }
        self.index.get()
    }

    /// The coordinate a script set (ScriptContext.java:63-79), before the interacting entity's and the owner's.
    pub fn set_coordinate(&self) -> Option<(i32, i32)> {
        self.interacting_coordinate.get()
    }

    /// `setInteractingCoordinate` (ScriptContext.java:207-213).
    pub fn set_interacting_coordinate(&self, at: Option<(i32, i32)>) {
        self.interacting_coordinate.set(at);
    }

    /// The NPC an interaction held lets go: not busy, and not this owner's any more (ScriptContext.java:220-227).
    fn release_old_npc(&self, world: &mut GameWorld) {
        if let Some(old) = self.interacting_npc(world) {
            world.npc_mut(old).mob.busy = false;
            if world.npc(old).interacting_player == Some(self.owner) {
                world.npc_mut(old).npc_interaction = None;
                world.set_npc_interacting_player(old, None);
            }
        }
    }

    /// `setInteractingNpc` (ScriptContext.java:215-235): the NPC becomes busy.
    pub fn set_interacting_npc(&self, world: &mut GameWorld, npc: NpcId) {
        self.release_old_npc(world);
        world.npc_mut(npc).mob.busy = true;
        self.index.set(Some(world.npc(npc).index));
        self.entity_coordinate.set(None);
        self.entity.set(EntityType::Npc);
    }

    /// `setInteractingPlayer` (ScriptContext.java:237-256).
    pub fn set_interacting_player(&self, world: &mut GameWorld, index: i32) {
        self.release_old_npc(world);
        self.index.set(Some(index));
        self.entity_coordinate.set(None);
        self.entity.set(EntityType::Player);
    }

    /// `setInteractingGroundItem`, `setInteractingLocation` and `setInteractingBoundary`
    /// (ScriptContext.java:258-319): the entity's id and its tile.
    pub fn set_interacting_thing(&self, world: &mut GameWorld, entity: EntityType, id: i32, at: (i32, i32)) {
        self.release_old_npc(world);
        self.index.set(Some(id));
        self.entity_coordinate.set(Some(at));
        self.entity.set(entity);
    }

    /// `setInteractingInventory` (ScriptContext.java:321-340).
    pub fn set_interacting_inventory(&self, world: &mut GameWorld, index: i32) {
        self.release_old_npc(world);
        self.index.set(Some(index));
        let owner = &world.player(self.owner).mob;
        self.entity_coordinate.set(Some((owner.x, owner.y)));
        self.entity.set(EntityType::InventoryItem);
    }

    /// `setInteractingNothing` (ScriptContext.java:342-365): an NPC another player took from a menu keeps its busy
    /// flag, the owner's `multiEndedEarly` cleared instead.
    pub fn set_interacting_nothing(&self, world: &mut GameWorld) {
        if let Some(old) = self.interacting_npc(world) {
            if world.player(self.owner).multi_ended_early {
                world.player_mut(self.owner).multi_ended_early = false;
            } else {
                world.npc_mut(old).mob.busy = false;
                if world.npc(old).interacting_player == Some(self.owner) {
                    world.npc_mut(old).npc_interaction = None;
                    world.set_npc_interacting_player(old, None);
                }
            }
        }
        self.index.set(None);
        self.entity_coordinate.set(None);
        self.entity.set(EntityType::None);
    }

    /// `startScript` (ScriptContext.java:397-409): the owner busy, the plugin its own, and the trigger's second
    /// argument the interaction.
    pub fn start(self: &Rc<Self>, world: &mut GameWorld, owned: &Owned, initial: Option<Initial>) {
        world.player_mut(self.owner).mob.busy = true;
        owned.0.borrow_mut().entry(self.owner).or_default().push(self.clone());
        let Some(initial) = initial else { return };
        match (self.default_entity, initial) {
            (EntityType::Player, Initial::Player(index)) => self.set_interacting_player(world, index),
            (EntityType::Npc, Initial::Npc(n)) => self.set_interacting_npc(world, n),
            (e @ (EntityType::GroundItem | EntityType::Location | EntityType::Boundary), Initial::Thing(id, at)) => {
                self.set_interacting_thing(world, e, id, at)
            }
            (EntityType::InventoryItem, Initial::Inventory(index)) => self.set_interacting_inventory(world, index),
            (EntityType::None, _) => self.set_interacting_nothing(world),
            (e, i) => panic!("a trigger whose entity is {e:?} starts on {i:?}"),
        }
    }

    /// `endScript` (ScriptContext.java:411-445): the owner is free once its last plugin ends, and lets its NPC go;
    /// a running batch's bar is closed, and the batch dropped.
    pub fn end(self: &Rc<Self>, world: &mut GameWorld, owned: &Owned) {
        self.reward.take();
        self.set_interacting_nothing(world);
        let none_left = {
            let mut all = owned.0.borrow_mut();
            let none_left = match all.get_mut(&self.owner) {
                Some(mine) => {
                    mine.retain(|s| !Rc::ptr_eq(s, self));
                    mine.is_empty()
                }
                None => true,
            };
            if none_left {
                all.remove(&self.owner);
            }
            none_left
        };
        if none_left {
            let p = world.player_mut(self.owner);
            p.mob.busy = false;
            p.npc_interaction = None;
            let npc = p.interacting_npc.take();
            if let Some(n) = npc
                && world.npc(n).interacting_player == Some(self.owner)
            {
                world.set_npc_interacting_player(n, None);
            }
        }
        self.interacting_coordinate.set(None);
        if let Some(batch) = self.batch.take() {
            let showing = batch.borrow().is_showing_bar();
            if showing {
                batch.borrow_mut().stop(world);
            }
        }
    }
}

/// Each player's running plugins, in the order they started.
#[derive(Default)]
pub struct Owned(pub(crate) RefCell<HashMap<PlayerId, Vec<Rc<ScriptContext>>>>);

impl Owned {
    pub fn count(&self, p: PlayerId) -> i32 {
        self.0.borrow().get(&p).map_or(0, |v| v.len() as i32)
    }

    pub fn of(&self, p: PlayerId) -> Vec<Rc<ScriptContext>> {
        self.0.borrow().get(&p).cloned().unwrap_or_default()
    }
}
