//! `IPlayerService` (service/IPlayerService.java) as the world answers it (`PlayerService`, service/PlayerService.java):
//! its database is the world's store, which the engine writes in its saves.

use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::service::i_player_service::IPlayerService;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::List;

fn service(this: IPlayerService) -> Result<()> {
    if handles::is(this.0, Tag::PlayerService) { Ok(()) } else { Err(Fault::null()) }
}

/// PlayerService.java:430-441: the OpenPK points and the spell timer into the cache, then the cache written, and
/// nothing else: no quest points recounted, as a whole save's are. The desert heat's counter is read from an
/// attribute "Desert Heat" that nothing sets (the event only bears that name, DesertHeatEvent.java:21), so it is
/// never stored.
pub fn i_player_service_save_player_cache(cx: &Cx, this: IPlayerService, player: Player) -> Result<()> {
    service(this)?;
    if player.get_config(cx)?.want_openpk_points(cx)? {
        let points = player.get_open_pk_points(cx)?;
        player.get_cache(cx)?.store_str_i64(cx, Some("openpk_points"), points)?;
    }
    let p = handles::player_id(player)?;
    let cast = world(cx, |w| w.player(p).last_spell_cast);
    player.get_cache(cx)?.store_str_i64(cx, Some("last_spell_cast"), cast)?;
    world(cx, |w| {
        if !w.cache_writes {
            return Err(Fault::from(fastrsc_server::not_built::unreachable(
                "the server sets the cache write at boot; only a world alone in a test has none",
            )));
        }
        w.caches_asked.push(p);
        Ok(())
    })
}

/// PlayerService.java:232-243: the saved inventory in slot order, or "Could not find player." for no character here.
pub async fn i_player_service_retrieve_player_inventory(
    cx: &Cx,
    this: IPlayerService,
    username: Option<&str>,
) -> Result<List<Item>> {
    service(this)?;
    crate::eng::api::database::game_database::retrieve(cx, username, 0).await
}

/// PlayerService.java:299-310: the saved bank in slot order, or "Could not find player." for no character here.
pub async fn i_player_service_retrieve_player_bank(
    cx: &Cx,
    this: IPlayerService,
    username: Option<&str>,
) -> Result<List<Item>> {
    service(this)?;
    crate::eng::api::database::game_database::retrieve(cx, username, 2).await
}
