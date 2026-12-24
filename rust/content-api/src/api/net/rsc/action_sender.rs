use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::shop::Shop;
use crate::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.rsc.ActionSender`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ActionSender(pub Handle);
handle!(ActionSender);
pub fn hide_fishing_trawler_interface(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::hide_fishing_trawler_interface(cx, _player)
}
pub fn send_appearance_screen(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_appearance_screen(cx, _player)
}
pub fn send_box(cx: &Cx, _player: Option<Player>, _message: &str, _big: bool) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_box(cx, _player, _message, _big)
}
pub fn send_enter_sleep(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_enter_sleep(cx, _player)
}
pub fn send_equipment_stats(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_equipment_stats(cx, _player)
}
pub fn send_equipment_stats_player_i32(cx: &Cx, _player: Player, _slot: i32) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_equipment_stats_player_i32(cx, _player, _slot)
}
pub fn send_inventory(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_inventory(cx, _player)
}
pub fn send_inventory_update_item(cx: &Cx, _player: Option<Player>, _slot: i32) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_inventory_update_item(cx, _player, _slot)
}
pub fn send_iron_man_interface(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_iron_man_interface(cx, _player)
}
pub fn send_iron_man_mode(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_iron_man_mode(cx, _player)
}
pub fn send_message(
    cx: &Cx,
    _player: Option<Player>,
    _sender: Option<Player>,
    _type_: Option<MessageType>,
    _message: Option<&str>,
    _icon_sprite: i32,
    _color_string: Option<&str>,
) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_message(
        cx,
        _player,
        _sender,
        _type_,
        _message,
        _icon_sprite,
        _color_string,
    )
}
pub fn send_online_list(
    cx: &Cx,
    _player: Player,
    _players: List<Player>,
    _locations: List<String>,
    _online: i32,
    _retro_client_lists_all: bool,
) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_online_list(
        cx,
        _player,
        _players,
        _locations,
        _online,
        _retro_client_lists_all,
    )
}
pub fn send_open_auction_house(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_open_auction_house(cx, _player)
}
pub fn send_party(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_party(cx, _player)
}
pub fn send_player_on_black_hole(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_player_on_black_hole(cx, _player)
}
pub fn send_player_on_tutorial(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_player_on_tutorial(cx, _player)
}
pub fn send_remove_progress_bar(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_remove_progress_bar(cx, _player)
}
pub fn send_sound(cx: &Cx, _player: Player, _sound_name: Option<&str>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_sound(cx, _player, _sound_name)
}
pub fn send_tele_bubble(cx: &Cx, _player: Option<Player>, _x: i32, _y: i32, _grab: bool) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_tele_bubble(cx, _player, _x, _y, _grab)
}
pub fn send_yoptin_screen(cx: &Cx, _player: Option<Player>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::send_yoptin_screen(cx, _player)
}
pub fn show_bank(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::show_bank(cx, _player)
}
pub fn show_bank_other(cx: &Cx, _player: Player, _bank: Option<List<Item>>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::show_bank_other(cx, _player, _bank)
}
pub fn show_points_to_gp(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::show_points_to_gp(cx, _player)
}
pub fn show_shop(cx: &Cx, _player: Option<Player>, _shop: Option<Shop>) -> Result<()> {
    crate::eng::api::net::rsc::action_sender::show_shop(cx, _player, _shop)
}
