//! `Clan` (content/clan/Clan.java): a view over the engine's clan, whose changes go through the engine's `Clans`.

use crate::api::content::clan::clan::Clan;
use crate::api::content::clan::clan_player::ClanPlayer;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::Result;
use fastrsc_server::player::clans;
use fastrsc_server::social::clan_state;
use std::rc::Rc;

/// The engine's clan a view was made over (`Clan.clan`), as it stood then.
pub(crate) struct ClanObj {
    pub clan: Rc<clan_state::Clan>,
}

/// `new Clan(world, clan)`.
pub(crate) fn view(cx: &Cx, clan: Rc<clan_state::Clan>) -> Clan {
    cx.content().heap.alloc(ClanObj { clan })
}

fn of(cx: &Cx, this: Clan) -> Result<Rc<clan_state::Clan>> {
    Ok(cx.content().heap.get::<ClanObj>(this.0)?.clan.clone())
}

/// `Clan.removePlayer` (Clan.java:53-80): a leave, or a kick by the name as given.
pub fn clan_remove_player(cx: &Cx, this: Clan, username: &str) -> Result<()> {
    let c = of(cx, this)?;
    engine(cx, |w| clans::remove_player(w, &c, Some(username)))
}

/// `Clan.messageChat` (Clan.java:151-158), for `player`'s own clan: to its members here and on every other clan
/// world.
pub fn clan_message_chat(cx: &Cx, this: Clan, player: Player, string: &str) -> Result<()> {
    of(cx, this)?;
    let p = handles::player_id(player)?;
    engine(cx, |w| clans::message_chat(w, p, string))
}

pub fn clan_get_clan_name(cx: &Cx, this: Clan) -> Result<String> {
    Ok(of(cx, this)?.name.clone())
}

pub fn clan_get_clan_tag(cx: &Cx, this: Clan) -> Result<String> {
    Ok(of(cx, this)?.tag.clone())
}

pub fn clan_get_leader(cx: &Cx, this: Clan) -> Result<Option<ClanPlayer>> {
    let c = of(cx, this)?;
    Ok(c.leader.map(|i| super::clan_player::view(cx, c.members[i].username.clone())))
}

/// `Clan.isAllowed` (Clan.java:217-228): false for a player in no clan; a setting past 2 throws, as
/// `clanSetting[3]` does.
pub fn clan_is_allowed(cx: &Cx, this: Clan, setting: i32, player: Player) -> Result<bool> {
    of(cx, this)?;
    let p = handles::player_id(player)?;
    engine(cx, |w| clans::allowed(w, setting, p))
}

pub fn clan_get_allow_search_join(cx: &Cx, this: Clan) -> Result<i32> {
    Ok(of(cx, this)?.settings[2])
}
