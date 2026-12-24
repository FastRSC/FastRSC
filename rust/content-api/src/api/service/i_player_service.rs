use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.service.IPlayerService`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct IPlayerService(pub Handle);
handle!(IPlayerService);
impl IPlayerService {
    pub async fn retrieve_player_bank(self, cx: &Cx, _username: Option<&str>) -> Result<List<Item>> {
        crate::eng::api::service::i_player_service::i_player_service_retrieve_player_bank(cx, self, _username).await
    }
    pub async fn retrieve_player_inventory(self, cx: &Cx, _username: Option<&str>) -> Result<List<Item>> {
        crate::eng::api::service::i_player_service::i_player_service_retrieve_player_inventory(cx, self, _username)
            .await
    }
    pub fn save_player_cache(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::service::i_player_service::i_player_service_save_player_cache(cx, self, _player)
    }
}
