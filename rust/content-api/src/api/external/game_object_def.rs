#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.GameObjectDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameObjectDef(pub Handle);
handle!(GameObjectDef);
impl GameObjectDef {
    pub fn command1(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::game_object_def::game_object_def_command1(cx, self)
    }
    pub fn command2(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::game_object_def::game_object_def_command2(cx, self)
    }
    pub fn get_height(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::game_object_def::game_object_def_get_height(cx, self)
    }
    pub fn get_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::game_object_def::game_object_def_get_name(cx, self)
    }
    pub fn get_object_model(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::game_object_def::game_object_def_get_object_model(cx, self)
    }
}
