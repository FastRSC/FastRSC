//! What a player's admission and departure tell the socials (`Friends.entered`, `left`, `loggedIn`, `loggedOut`,
//! `privateBlockChanged`).

use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::player::friends;

/// `Friends.entered`: the player in the friend index, and its kept delayed ignores out of its cache
/// (D-delayed-ignore-expires).
pub fn entered(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    friends::entered(world, p)
}

/// `Friends.left`: the player out of the friend index, as it leaves the world list.
pub fn left(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    friends::left(world, p)
}

/// `Friends.loggedIn` at `World.registerPlayer` (World.java:683): the notice to the player's friends online, and
/// its clan attached.
pub fn logged_in(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    friends::logged_in(world, p)
}

/// `Friends.loggedOut`, once the player is out of the world list (PlayerSaveRequest.java:75-79).
pub fn logged_out(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    friends::logged_out(world, p)
}

/// `Friends.privateBlockChanged` for a block private loaded at a login, the player not yet in the world.
pub fn private_block_loaded(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let index = world.player(p).index;
    friends::private_block_changed(world, p, index)
}
