use crate::api::model::point::Point;
use crate::api::model::shop::Shop;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.RuneScript`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RuneScript(pub Handle);
handle!(RuneScript);
pub fn addnpc(cx: &Cx, _npc: i32) -> Result<()> {
    crate::eng::api::plugins::rune_script::addnpc(cx, _npc)
}
pub fn addobject(cx: &Cx, _object: i32, _count: i32, _time: i32) -> Result<()> {
    crate::eng::api::plugins::rune_script::addobject(cx, _object, _count, _time)
}
pub fn changeleveldown(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::rune_script::changeleveldown(cx)
}
pub async fn delay(cx: &Cx, _ticks: i32) -> Result<()> {
    crate::pure::delay(cx, _ticks).await
}
pub fn delnpc(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::rune_script::delnpc(cx)
}
pub fn give(cx: &Cx, _object: i32, _count: i32) -> Result<()> {
    crate::eng::api::plugins::rune_script::give(cx, _object, _count)
}
pub fn ifheld(cx: &Cx, _object: i32, _count: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifheld(cx, _object, _count)
}
pub fn ifnearnpc(cx: &Cx, _npc: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifnearnpc(cx, _npc)
}
pub fn ifnearvisnpc(cx: &Cx, _npc: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifnearvisnpc(cx, _npc)
}
pub fn ifrandom(cx: &Cx, _probability: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifrandom(cx, _probability)
}
pub fn ifstatabove(cx: &Cx, _stat_id: i32, _value: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifstatabove(cx, _stat_id, _value)
}
pub fn ifvar(cx: &Cx, _variable: &str, _value: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifvar(cx, _variable, _value)
}
pub fn ifworn(cx: &Cx, _object: i32) -> Result<bool> {
    crate::eng::api::plugins::rune_script::ifworn(cx, _object)
}
pub fn mes(cx: &Cx, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::rune_script::mes(cx, _messages)
}
pub async fn multi(cx: &Cx, _options: &[impl NullableStr]) -> Result<i32> {
    crate::eng::api::plugins::rune_script::multi(cx, _options).await
}
pub async fn multi_bool_strs(cx: &Cx, _send_to_client: bool, _options: &[impl NullableStr]) -> Result<i32> {
    crate::eng::api::plugins::rune_script::multi_bool_strs(cx, _send_to_client, _options).await
}
pub fn nodefault(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::rune_script::nodefault(cx)
}
pub fn npcattack(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::rune_script::npcattack(cx)
}
pub async fn npcsay(cx: &Cx, _messages: &[impl NullableStr]) -> Result<()> {
    crate::eng::api::plugins::rune_script::npcsay(cx, _messages).await
}
pub fn openshop(cx: &Cx, _shop: Option<Shop>) -> Result<()> {
    crate::eng::api::plugins::rune_script::openshop(cx, _shop)
}
pub fn remove(cx: &Cx, _object: i32, _count: i32) -> Result<()> {
    crate::eng::api::plugins::rune_script::remove(cx, _object, _count)
}
pub async fn say(cx: &Cx, _messages: &[impl NullableStr]) -> Result<()> {
    crate::eng::api::plugins::rune_script::say(cx, _messages).await
}
pub fn setcoord(cx: &Cx, _coordinate: Option<Point>) -> Result<()> {
    crate::eng::api::plugins::rune_script::setcoord(cx, _coordinate)
}
pub fn setvar(cx: &Cx, _variable: &str, _value: i32) -> Result<()> {
    crate::eng::api::plugins::rune_script::setvar(cx, _variable, _value)
}
pub fn teleport(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::rune_script::teleport(cx)
}
