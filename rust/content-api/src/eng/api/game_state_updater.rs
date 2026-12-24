//! `GameStateUpdater` (GameStateUpdater.java) as content reaches it: the two update packets sent at once to one viewer,
//! as a command does between setting a chat line and clearing it (Admins.java:2236-2243, :2571-2576), written by the
//! server's own view (`GameServer.view`), which the world holds for this (`GameWorld.view_updater`).

use crate::api::game_state_updater::GameStateUpdater;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::engine;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::view::ViewUpdater;

fn updater(this: GameStateUpdater) -> Result<()> {
    if handles::is(this.0, Tag::GameUpdater) { Ok(()) } else { Err(Fault::null()) }
}

/// The server's view, for `f`; a world on its own has none, and the call throws as the Java facade's read of its
/// null view throws.
fn view(
    cx: &Cx,
    player: Player,
    f: impl FnOnce(&mut ViewUpdater, &mut GameWorld, PlayerId) -> std::result::Result<(), fastrsc_server::Fault>,
) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| {
        let shared = w.view_updater.clone().ok_or_else(fastrsc_server::Fault::null_pointer)?;
        let mut view = shared
            .try_borrow_mut()
            .map_err(|_| fastrsc_server::not_built::unreachable("content runs outside the view's own passes"))?;
        f(&mut view, w, p)
    })
}

/// GameStateUpdater.java:460-573, the engine's.
pub fn game_state_updater_update_npc_appearances(cx: &Cx, this: GameStateUpdater, player: Player) -> Result<()> {
    updater(this)?;
    view(cx, player, |v, w, p| v.npc_appearances_now(w, p))
}

/// GameStateUpdater.java:580-669, the engine's.
pub fn game_state_updater_update_player_appearances(cx: &Cx, this: GameStateUpdater, player: Player) -> Result<()> {
    updater(this)?;
    view(cx, player, |v, w, p| v.player_appearances_now(w, p))
}
