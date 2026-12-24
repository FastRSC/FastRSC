//! A player's turn in the tick (`PlayerTick.processTick`): its packets, its walk-to action, its events, its step
//! and its message queue.

use crate::action::actions;
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::player::packets::{self, Cx};
use crate::player::{friends, trades, walking};

/// `Player.processTick` (Player.java:2413-2423) as `PlayerTick.processTick` runs it: under the test capability the
/// follow target; the packets waiting; the walk-to action, the events and the step ([`after_packets`]); then
/// `processMessageQueue`: one private message, then the trade offers (GameStateUpdater.java:1328-1372).
pub fn process_tick(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if cx.packets.test_capability {
        follow_target(world, p)?;
    }
    packets::process_incoming(world, p, cx)?;
    after_packets(world, p)?;
    friends::process_message_queue(world, p, cx)?;
    trades::send_offer_update(world, p, cx)
}

/// The reference's embedded-only `processFollowTarget` (reference Player.java:2431-2439 at `b62470c93`), which its
/// test command `::follow` sets up: the player teleported, out of any fight, onto the tile of the online player it
/// names whenever it stands elsewhere, before its packets.
fn follow_target(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(name) = world
        .player(p)
        .mob
        .attributes
        .get(&"follow_target".to_string())
        .and_then(|v| v.downcast_ref::<String>())
        .cloned()
    else {
        return Ok(());
    };
    let Some(target) = world.online_player(crate::protocol::names::username_to_hash(&name)) else { return Ok(()) };
    if target == p {
        return Ok(());
    }
    let (tx, ty) = (world.player(target).mob.x, world.player(target).mob.y);
    if world.player(p).mob.x == tx && world.player(p).mob.y == ty {
        return Ok(());
    }
    walking::teleport(world, p, tx, ty, false)
}

/// `processTick` after the player's packets (GameStateUpdater.java:1293-1301, :1381-1398): the walk-to action, the
/// player's events, then, unless the player is leaving, its position and its appearance's id. With
/// `want_custom_walking_speed` the step is the between-ticks pass's instead ([`custom_walk`]).
pub fn after_packets(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    actions::execute_walk_to_action(world, p)?;
    world.run_player_events(p)?;
    let player = world.player(p);
    if !(player.unregistering && player.logged_in) {
        if !world.config.game.want_custom_walk_speed {
            update_position(world, p)?;
        }
        let player = world.player_mut(p);
        if player.appearance_changed {
            player.appearance_id += 1;
        }
    }
    Ok(())
}

/// `Player.updatePosition` (Player.java:2425-2451): the step, then the face and the follow's end.
pub fn update_position(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    let npc = player.interacting_npc;
    let interaction = player.npc_interaction;
    let now = world.game_time();
    let game = &world.config.game;
    let (custom, walking_tick) = (game.want_custom_walk_speed, game.walking_tick);
    if world.player_mut(p).mob.step_due(now, custom, walking_tick) {
        walking::step(world, p)?;
    }
    actions::after_step(world, p, npc, interaction)
}

/// `Server.run`'s pass between ticks with `want_custom_walking_speed`, for one player: its position, then its
/// walk-to action (Server.java:782-791).
pub fn custom_walk(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    update_position(world, p)?;
    actions::execute_walk_to_action(world, p)
}
