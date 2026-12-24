use crate::api::model::entity::player::player::Player;
use crate::api::model::world::area::Area;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FishingTrawler(pub Handle);
handle!(FishingTrawler);
impl FishingTrawler {
    pub fn add_player(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_add_player(
            cx, self, _player,
        )
    }
    pub fn bail_water(self, cx: &Cx) -> Result<()> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_bail_water(cx, self)
    }
    pub fn get_ship_area(self, cx: &Cx) -> Result<Option<Area>> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_get_ship_area(cx, self)
    }
    pub fn get_ship_area_water(self, cx: &Cx) -> Result<Option<Area>> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_get_ship_area_water(
            cx, self,
        )
    }
    pub fn is_available(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_is_available(cx, self)
    }
    pub fn is_net_broken(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_is_net_broken(cx, self)
    }
    pub fn quit_player(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_quit_player(
            cx, self, _player,
        )
    }
    pub fn set_net_broken(self, cx: &Cx, _net_broken: bool) -> Result<()> {
        crate::eng::api::content::minigame::fishingtrawler::fishing_trawler::fishing_trawler_set_net_broken(
            cx,
            self,
            _net_broken,
        )
    }
}

/// `fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler.TrawlerBoat`.
java_enum!(TrawlerBoat { WEST, EAST });
