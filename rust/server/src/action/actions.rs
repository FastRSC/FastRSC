//! What a player is doing beyond its walk, and upstream's resets of it (`Player.resetAll` and the rest,
//! Player.java:2583-2652): the walk-to action, the NPC it is busy with, the menu, the bank, the shop, following, the
//! shooting, the trade and the duel, a drop waiting on the walk, and content's cannon event.

use super::{following, movement, walk_to_action};
use crate::fault::Fault;
use crate::model::npc::Interaction;
use crate::model::{GameWorld, MobRef, NpcId, PlayerId};
use crate::protocol::outbound::{self, Outbound};
use std::rc::Rc;

/// `Player.send`: the packet into the player's outbox, as its client's generator writes it.
pub fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

/// `ActionSender.sendMessage`: a server message.
pub fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::ServerMessage { icon: 0, r#type: 0, message: text.to_string() })
}

/// A server message of `MessageType.QUEST`.
pub fn quest_message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::ServerMessage { icon: 0, r#type: 3, message: text.to_string() })
}

/// `ActionSender.sendSound`: members worlds only (ActionSender.java:1343-1352).
pub fn sound(world: &mut GameWorld, p: PlayerId, name: &str) -> Result<(), Fault> {
    if world.config.game.member_world {
        return send(world, p, outbound::PlaySound { name: name.to_string() });
    }
    Ok(())
}

/// `Player.resetAll()`.
pub fn reset_all(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    reset_all_but(world, p, true, true)
}

/// `Player.resetAll(resetWalkAction, resetFollowing)` (Player.java:2587-2601).
pub fn reset_all_but(
    world: &mut GameWorld,
    p: PlayerId,
    reset_walk_action: bool,
    reset_following: bool,
) -> Result<(), Fault> {
    world.interrupt_plugins(p);
    if let Some(npc) = world.player(p).interacting_npc
        && world.npc(npc).interacting_player == Some(p)
    {
        world.npc_mut(npc).npc_interaction = None;
        world.set_npc_interacting_player(npc, None);
    }
    let player = world.player_mut(p);
    player.npc_interaction = None;
    player.interacting_npc = None;
    reset_all_except_trade_or_duel(world, p, true, reset_walk_action, reset_following)?;
    world.trade_reset_all(p)?;
    world.duel_reset_all(p)?;
    let player = world.player_mut(p);
    player.drop_item_event = None;
    player.mob.attributes.put("auctionhouse".to_string(), Rc::new(false));
    Ok(())
}

/// `Player.resetAllExceptTrading` (Player.java:2649-2652).
pub fn reset_all_except_trading(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    reset_all_except_trade_or_duel(world, p, true, true, true)?;
    world.duel_reset_all(p)
}

/// `Player.resetAllExceptDueling` (Player.java:2609-2612).
pub fn reset_all_except_dueling(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    reset_all_except_trade_or_duel(world, p, true, true, true)?;
    world.trade_reset_all(p)
}

/// `Player.resetAllExceptBank` (Player.java:2603-2607).
pub fn reset_all_except_bank(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    reset_all_except_trade_or_duel(world, p, false, true, true)?;
    world.trade_reset_all(p)?;
    world.duel_reset_all(p)
}

/// `resetCannonEvent` (Player.java:598-603): the cannon's firing stopped and forgotten.
pub fn reset_cannon_event(world: &mut GameWorld, p: PlayerId) {
    if let Some(e) = world.player_mut(p).cannon_event.take() {
        world.stop_event(e);
        world.events.release(e);
    }
}

/// `resetAllExceptTradeOrDuel` (Player.java:2618-2647), of what is modelled: the cannon's firing
/// (`resetCannonEvent`, Player.java:598-603), a bank PIN being entered cancelled (`bank_pin_entered`, which content's
/// `showbankpin` waits on, Functions.java:743-751), the walk-to action, the open menu (a 252), the bank (a 203), the
/// shop (a 137), the follow, a possession (Player.java:2641-2643), the shooting.
fn reset_all_except_trade_or_duel(
    world: &mut GameWorld,
    p: PlayerId,
    reset_bank_too: bool,
    reset_walk_action: bool,
    reset_following: bool,
) -> Result<(), Fault> {
    reset_cannon_event(world, p);
    world.player_mut(p).mob.attributes.put("bank_pin_entered".to_string(), Rc::new("cancel".to_string()));
    if reset_walk_action && world.player(p).walk_to_action.is_some() {
        world.set_walk_to_action(p, None);
    }
    if world.player(p).menu_handler.is_some() {
        reset_menu_handler(world, p)?;
    }
    if world.player(p).accessing_bank && reset_bank_too {
        reset_bank(world, p)?;
    }
    if world.player(p).shop.is_some() {
        reset_shop(world, p)?;
    }
    if reset_following && world.player(p).mob.is_following() {
        following::reset(world, MobRef::Player(p))?;
    }
    if reset_following && world.player(p).mob.possessing.is_some() {
        following::reset(world, MobRef::Player(p))?;
    }
    if world.player(p).ranging() {
        world.reset_range_player(p);
    }
    Ok(())
}

/// `Player.resetMenuHandler` (Player.java:2659-2669): the menu hidden (a 252).
pub fn reset_menu_handler(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.option = -1;
    player.menu_handler = None;
    send(world, p, outbound::Built { opcode: 252, payload: Vec::new() })
}

/// `Player.resetBank` (Player.java:2654-2657), with `ActionSender.hideBank` (ActionSender.java:133-136).
pub fn reset_bank(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    world.player_mut(p).accessing_bank = false;
    send(world, p, outbound::Built { opcode: 203, payload: Vec::new() })
}

/// `Player.resetShop` (Player.java:2690-2696), with `ActionSender.hideShop` (ActionSender.java:149-152).
pub fn reset_shop(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if let Some(shop) = world.player_mut(p).shop.take() {
        world.shops[shop].remove_player(&mut world.players, p);
        return send(world, p, outbound::Built { opcode: 137, payload: Vec::new() });
    }
    Ok(())
}

/// `Mob.resetPath`.
pub fn reset_path(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    movement::reset_path(world, MobRef::Player(p))
}

/// `NpcInteraction.setInteractions` (NpcInteraction.java).
pub fn set_interactions(world: &mut GameWorld, npc: NpcId, p: PlayerId, interaction: Interaction) {
    world.set_npc_interacting_player(npc, Some(p));
    world.npc_mut(npc).npc_interaction = Some(interaction);
    let player = world.player_mut(p);
    player.interacting_npc = Some(npc);
    player.npc_interaction = Some(interaction);
}

/// `GameStateUpdater.executeWalkToActions` (GameStateUpdater.java:1293-1301): the action runs once, the first tick it
/// is in reach, right after the player's packets.
pub fn execute_walk_to_action(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if walk_to_action::should_execute(world, p)? {
        walk_to_action::execute(world, p)?;
    }
    Ok(())
}

/// `Player.updatePosition`'s tail (Player.java:2425-2451), after the step: facing the NPC a talk, gnome-ball pass or
/// item use is with once the path is done, then a follow's end on arrival.
pub fn after_step(
    world: &mut GameWorld,
    p: PlayerId,
    npc: Option<NpcId>,
    interaction: Option<Interaction>,
) -> Result<(), Fault> {
    if let (Some(npc), Some(interaction)) = (npc, interaction)
        && matches!(interaction, Interaction::NpcTalkTo | Interaction::NpcGnomeballOp | Interaction::NpcUseItem)
    {
        let (nx, ny) = (world.npc(npc).mob.x, world.npc(npc).mob.y);
        let player = world.player_mut(p);
        if !player.mob.in_combat() && player.walk_queue.is_empty() {
            player.mob.face(nx, ny);
        }
    }
    following::end_on_arrival(world, p)
}
