//! A player's walk-to action.

use super::{movement, reach};
use crate::fault::Fault;
use crate::model::{GameWorld, ItemId, MobRef, ObjectId, PlayerId, mob};
use std::rc::Rc;

/// A walk-to action object, as upstream compares two by identity (`Player.lastExecutedWalkToAction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WalkToId(u64);

/// `ActionType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Other,
    Attack,
    AttackMagic,
}

/// A subclass's own `shouldExecuteInternal`.
pub type Ready = Rc<dyn Fn(&mut GameWorld, PlayerId) -> Result<bool, Fault>>;

/// `executeInternal`. It runs again at the next tick when it threw (WalkToAction.java:18-26).
pub type Run = Box<dyn FnMut(&mut GameWorld, PlayerId) -> Result<(), Fault>>;

/// `shouldExecuteInternal`: the arrival test of each kind of action.
#[derive(Clone)]
pub enum Arrival {
    /// `WalkToMobAction` (model/action/WalkToMobAction.java:36-51): within the radius of the mob, from the tile the
    /// next step leads to (or, without projectiles ignored, from where the player stands) and with the first step
    /// towards it open.
    Mob { mob: MobRef, radius: i32, ignore_projectile_allowed: bool, r#type: Type },
    /// `WalkToObjectAction` (model/action/WalkToObjectAction.java): `atObject`.
    Object { object: ObjectId },
    /// `WalkToPointAction` (model/action/WalkToPointAction.java): within a Pythagorean radius, truncated
    /// (Point.java:408-410).
    Point { x: i32, y: i32, radius: i32 },
    /// An action with a test of its own.
    Own(Ready),
}

/// A player's walk-to action, upstream's `WalkToAction` (model/action/WalkToAction.java): set by a packet, tested
/// once a tick right after the player's packets (`GameStateUpdater.executeWalkToActions`,
/// GameStateUpdater.java:1293-1301), and run once, the first tick its arrival test passes. A new one replaces it;
/// `resetAll` clears it.
pub struct WalkToAction {
    id: WalkToId,
    executed: bool,
    pub arrival: Arrival,
    /// None while it runs.
    run: Option<Run>,
    /// The ground item the action names, held with it.
    item: Option<ItemId>,
}

impl WalkToAction {
    pub fn id(&self) -> WalkToId {
        self.id
    }

    pub fn executed(&self) -> bool {
        self.executed
    }

    /// `isPvPAttack`: an attack or a spell at a player.
    pub fn is_pvp_attack(&self) -> bool {
        matches!(self.arrival, Arrival::Mob { mob, r#type, .. } if mob.is_player() && r#type != Type::Other)
    }

    /// The mob a walk to a mob names.
    fn mob(&self) -> Option<MobRef> {
        match self.arrival {
            Arrival::Mob { mob, .. } => Some(mob),
            _ => None,
        }
    }
}

impl GameWorld {
    /// A new walk-to action, its own object.
    pub fn walk_to_action(&mut self, arrival: Arrival, run: Run) -> WalkToAction {
        self.walk_to_actions += 1;
        WalkToAction { id: WalkToId(self.walk_to_actions), executed: false, arrival, run: Some(run), item: None }
    }

    /// A walk-to action that names a ground item, which it holds while it is a player's.
    pub fn walk_to_item(&mut self, arrival: Arrival, item: ItemId, run: Run) -> WalkToAction {
        WalkToAction { item: Some(item), ..self.walk_to_action(arrival, run) }
    }

    /// `WalkToMobAction(player, mob, radius)`: projectiles ignored, no attack.
    pub fn walk_to_mob(&mut self, mob: MobRef, radius: i32, run: Run) -> WalkToAction {
        self.walk_to_action(Arrival::Mob { mob, radius, ignore_projectile_allowed: true, r#type: Type::Other }, run)
    }

    /// `Player.walkToAction` set, none for cleared: the mob and the ground item the old one named let go, the new
    /// one's held.
    pub fn set_walk_to_action(&mut self, p: PlayerId, action: Option<WalkToAction>) {
        self.hold_mob(action.as_ref().and_then(WalkToAction::mob));
        if let Some(item) = action.as_ref().and_then(|a| a.item) {
            self.ground.hold(item);
        }
        let old = std::mem::replace(&mut self.player_mut(p).walk_to_action, action);
        self.release_mob(old.as_ref().and_then(WalkToAction::mob));
        if let Some(item) = old.as_ref().and_then(|a| a.item) {
            self.ground.release(item);
        }
    }
}

/// `shouldExecuteInternal` of the player's action `arrival`.
fn ready(world: &mut GameWorld, p: PlayerId, arrival: &Arrival) -> Result<bool, Fault> {
    match arrival {
        Arrival::Mob { mob, radius, ignore_projectile_allowed, r#type } => {
            let ipa = *ignore_projectile_allowed;
            let checked = if ipa {
                movement::next_movement(world, MobRef::Player(p))?
            } else {
                (world.player(p).mob.x, world.player(p).mob.y)
            };
            let (mx, my) = (world.mob(*mob).x, world.mob(*mob).y);
            let path_open = reach::adjacent_distance(world, checked.0, checked.1, mx, my, ipa, !ipa)?;
            let now = mob::within_range(checked.0, checked.1, mx, my, *radius) && path_open;
            if *r#type == Type::AttackMagic && world.player(p).mob.in_combat() && !now {
                world.set_walk_to_action(p, None);
            }
            Ok(now)
        }
        Arrival::Object { object } => {
            let player = world.player(p);
            let o = world.scenery_changes.get(*object);
            reach::at_object(world, player.mob.x, player.mob.y, o, player.walk_queue.is_empty())
        }
        Arrival::Point { x, y, radius } => {
            let m = &world.player(p).mob;
            Ok(mob::within_range(m.x, m.y, *x, *y, *radius))
        }
        Arrival::Own(test) => test(world, p),
    }
}

/// `shouldExecute` of the player's action: not run yet, and arrived.
pub fn should_execute(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let Some(a) = &world.player(p).walk_to_action else { return Ok(false) };
    if a.executed {
        return Ok(false);
    }
    let arrival = a.arrival.clone();
    ready(world, p, &arrival)
}

/// `execute`, then `finishExecution` (WalkToAction.java:18-26), of the player's action. While it runs, the player's
/// running action is this one: the walk-to action `handlePlugin` is given for a trigger it hands over, whose plugin
/// event never starts once another action has run since (PluginTickEvent.java:27-35). One that throws is not
/// finished.
pub fn execute(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(a) = world.player_mut(p).walk_to_action.as_mut() else { return Ok(()) };
    let id = a.id;
    let mut run = a.run.take().expect("a walk-to action runs once at a time");
    world.player_mut(p).running_walk_to_action = Some(id);
    let result = run(world, p);
    world.player_mut(p).running_walk_to_action = None;
    // The run may have replaced or cleared the player's action: this one is then held by nothing but its id.
    if let Some(a) = world.player_mut(p).walk_to_action.as_mut().filter(|a| a.id == id) {
        a.run = Some(run);
    }
    result?;
    finish_execution(world, p, id);
    Ok(())
}

/// `finishExecution` (WalkToAction.java:23-26) of the action `id`: done, never run again, the player's last executed
/// action.
pub fn finish_execution(world: &mut GameWorld, p: PlayerId, id: WalkToId) {
    let player = world.player_mut(p);
    if let Some(a) = player.walk_to_action.as_mut().filter(|a| a.id == id) {
        a.executed = true;
    }
    player.last_executed_walk_to_action = Some(id);
}

/// Whether a plugin handed the walk-to action `given` with its trigger, and not started yet, never starts: another
/// action has run since (PluginTickEvent.java:27-35). A plugin handed none always starts.
pub fn replaced(world: &GameWorld, owner: PlayerId, given: Option<WalkToId>) -> bool {
    given.is_some() && given != world.player(owner).last_executed_walk_to_action
}
