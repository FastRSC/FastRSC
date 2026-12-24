use crate::api::content::clan::clan::Clan;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.clan.ClanManager`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClanManager(pub Handle);
handle!(ClanManager);
impl ClanManager {
    pub fn get_clan(self, cx: &Cx, _exist: &str) -> Result<Option<Clan>> {
        crate::eng::api::content::clan::clan_manager::clan_manager_get_clan(cx, self, _exist)
    }
}
