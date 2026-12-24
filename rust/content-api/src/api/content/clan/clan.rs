use crate::api::content::clan::clan_player::ClanPlayer;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.clan.Clan`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Clan(pub Handle);
handle!(Clan);
impl Clan {
    pub fn get_allow_search_join(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::clan::clan::clan_get_allow_search_join(cx, self)
    }
    pub fn get_clan_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::content::clan::clan::clan_get_clan_name(cx, self)
    }
    pub fn get_clan_tag(self, cx: &Cx) -> Result<String> {
        crate::eng::api::content::clan::clan::clan_get_clan_tag(cx, self)
    }
    pub fn get_leader(self, cx: &Cx) -> Result<Option<ClanPlayer>> {
        crate::eng::api::content::clan::clan::clan_get_leader(cx, self)
    }
    pub fn is_allowed(self, cx: &Cx, _setting: i32, _player: Player) -> Result<bool> {
        crate::eng::api::content::clan::clan::clan_is_allowed(cx, self, _setting, _player)
    }
    pub fn message_chat(self, cx: &Cx, _player: Player, _string: &str) -> Result<()> {
        crate::eng::api::content::clan::clan::clan_message_chat(cx, self, _player, _string)
    }
    pub fn remove_player(self, cx: &Cx, _username: &str) -> Result<()> {
        crate::eng::api::content::clan::clan::clan_remove_player(cx, self, _username)
    }
}
