//! `Menu` (plugins/menu/Menu.java), kept for `TaskPlugin`'s signature: no achievement is ever loaded (Server.java:
//! 427-429), so the plugin makes one but never adds to it or shows it (TaskPlugin.java:22).

use crate::api::model::entity::player::player::Player;
use crate::api::plugins::menu::menu::Menu;
use crate::api::plugins::menu::option::Option as MenuOption;
use crate::cx::Cx;
use crate::fault::{Fault, Result};
use fastrsc_server::not_built::unreachable;

struct Made;

/// `new Menu()`: Java's default constructor.
pub fn menu_new(cx: &Cx) -> Result<Menu> {
    Ok(cx.content().heap.alloc(Made))
}

/// `addOption` (Menu.java:14-16).
pub fn menu_add_option(_cx: &Cx, _this: Menu, _option: MenuOption) -> Result<Menu> {
    Err(Fault::from(unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin adds no Menu option")))
}

/// `showMenu` (Menu.java:18-20).
pub fn menu_show_menu(_cx: &Cx, _this: Menu, _player: Player) -> Result<()> {
    Err(Fault::from(unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin shows no Menu")))
}
