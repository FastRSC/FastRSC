use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.runtime.Detached`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Detached(pub Handle);
handle!(Detached);
pub fn delay(cx: &Cx, _ticks: i32) -> Result<()> {
    crate::eng::rt::detached::delay(cx, _ticks)
}
pub fn ifnearvisnpc(cx: &Cx, _player: Player, _npc_id: i32, _radius: i32) -> Result<Npc> {
    crate::eng::rt::detached::ifnearvisnpc(cx, _player, _npc_id, _radius)
}
pub fn npcsay(cx: &Cx, _player: Option<Player>, _npc: Option<Npc>, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::rt::detached::npcsay(cx, _player, _npc, _messages)
}
pub fn random(cx: &Cx, _low: i32, _high: i32) -> Result<i32> {
    crate::eng::rt::detached::random(cx, _low, _high)
}
pub fn say(cx: &Cx, _player: Player, _message: &str) -> Result<()> {
    crate::eng::rt::detached::say(cx, _player, _message)
}
