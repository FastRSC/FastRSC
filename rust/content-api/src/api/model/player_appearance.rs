use crate::api::external::npc_def::NPCDef;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.PlayerAppearance`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlayerAppearance(pub Handle);
handle!(PlayerAppearance);
impl PlayerAppearance {
    pub fn get_skin_colour(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::player_appearance::player_appearance_get_skin_colour(cx, self)
    }
    pub fn get_sprite(self, cx: &Cx, _pos: i32) -> Result<i32> {
        crate::eng::api::model::player_appearance::player_appearance_get_sprite(cx, self, _pos)
    }
    pub fn get_sprites(self, cx: &Cx) -> Result<Arr<i32>> {
        crate::eng::api::model::player_appearance::player_appearance_get_sprites(cx, self)
    }
    pub fn get_top_colour(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::player_appearance::player_appearance_get_top_colour(cx, self)
    }
    pub fn get_trouser_colour(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::player_appearance::player_appearance_get_trouser_colour(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _hair_colour: i32,
        _top_colour: i32,
        _trouser_colour: i32,
        _skin_colour: i32,
        _head: i32,
        _body: i32,
    ) -> Result<PlayerAppearance> {
        crate::eng::api::model::player_appearance::player_appearance_new(
            cx,
            _hair_colour,
            _top_colour,
            _trouser_colour,
            _skin_colour,
            _head,
            _body,
        )
    }
    pub fn set_npc_appearance(self, cx: &Cx, _n: Option<NPCDef>) -> Result<()> {
        crate::eng::api::model::player_appearance::player_appearance_set_npc_appearance(cx, self, _n)
    }
}
