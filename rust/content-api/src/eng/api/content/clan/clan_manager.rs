//! `ClanManager` (content/clan/ClanManager.java): the engine's clans.

use crate::api::content::clan::clan::Clan;
use crate::api::content::clan::clan_manager::ClanManager;
use crate::cx::Cx;
use crate::eng::world;
use crate::fault::Result;
use fastrsc_server::player::clans;

/// `ClanManager.getClan` (ClanManager.java:72-80): the first clan named or tagged so, ignoring case.
pub fn clan_manager_get_clan(cx: &Cx, _this: ClanManager, exist: &str) -> Result<Option<Clan>> {
    let c = world(cx, |w| clans::by_name_or_tag(w, exist));
    Ok(c.map(|c| super::clan::view(cx, c)))
}
