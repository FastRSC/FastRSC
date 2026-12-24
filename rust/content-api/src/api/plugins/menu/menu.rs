use crate::api::model::entity::player::player::Player;
use crate::api::plugins::menu::option::Option;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.menu.Menu`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Menu(pub Handle);
handle!(Menu);
impl Menu {
    pub fn add_option(self, cx: &Cx, _option: Option) -> Result<Menu> {
        crate::eng::api::plugins::menu::menu::menu_add_option(cx, self, _option)
    }
    pub fn new(cx: &Cx) -> Result<Menu> {
        crate::eng::api::plugins::menu::menu::menu_new(cx)
    }
    pub fn show_menu(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::plugins::menu::menu::menu_show_menu(cx, self, _player)
    }
}
