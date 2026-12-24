use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::api::server_configuration::ServerConfiguration;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.Functions`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Functions(pub Handle);
handle!(Functions);
pub fn addloc(cx: &Cx, _world: World, _loc: GameObjectLoc, _time: i32) -> Result<()> {
    crate::eng::api::plugins::functions::addloc(cx, _world, _loc, _time)
}
pub fn addloc_game_object(cx: &Cx, _o: Option<GameObject>) -> Result<()> {
    crate::eng::api::plugins::functions::addloc_game_object(cx, _o)
}
pub fn addnpc(cx: &Cx, _world: World, _id: i32, _x: i32, _y: i32, _time: i32) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::addnpc(cx, _world, _id, _x, _y, _time)
}
pub fn addnpc_i32_i32_i32_i32_player(
    cx: &Cx,
    _id: i32,
    _x: i32,
    _y: i32,
    _time: i32,
    _spawned_for: Player,
) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::addnpc_i32_i32_i32_i32_player(cx, _id, _x, _y, _time, _spawned_for)
}
pub fn addnpc_player_i32_i32_i32_i32_i32(
    cx: &Cx,
    _player: Player,
    _id: i32,
    _x: i32,
    _y: i32,
    _radius: i32,
    _time: i32,
) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::addnpc_player_i32_i32_i32_i32_i32(cx, _player, _id, _x, _y, _radius, _time)
}
pub fn addnpc_world_i32_i32_i32(cx: &Cx, _world: World, _id: i32, _x: i32, _y: i32) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::addnpc_world_i32_i32_i32(cx, _world, _id, _x, _y)
}
pub fn addobject(cx: &Cx, _id: i32, _amount: i32, _x: i32, _y: i32, _player: Player) -> Result<()> {
    crate::eng::api::plugins::functions::addobject(cx, _id, _amount, _x, _y, _player)
}
pub fn addobject_world_i32_i32_i32_i32(cx: &Cx, _world: World, _id: i32, _amount: i32, _x: i32, _y: i32) -> Result<()> {
    crate::eng::api::plugins::functions::addobject_world_i32_i32_i32_i32(cx, _world, _id, _amount, _x, _y)
}
pub fn addstat(cx: &Cx, _player: Player, _stat_id: i32, _constant: i32, _percent: i32) -> Result<()> {
    crate::eng::api::plugins::functions::addstat(cx, _player, _stat_id, _constant, _percent)
}
pub fn at_quest_stage(cx: &Cx, _player: Player, _quest: Rc<dyn QuestInterface>, _stage: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::at_quest_stage(cx, _player, _quest, _stage)
}
pub fn at_quest_stage_player_i32_i32(cx: &Cx, _player: Player, _q_id: i32, _stage: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::at_quest_stage_player_i32_i32(cx, _player, _q_id, _stage)
}
pub fn at_quest_stages(cx: &Cx, _player: Player, _q_id: i32, _stage: &[i32]) -> Result<bool> {
    crate::eng::api::plugins::functions::at_quest_stages(cx, _player, _q_id, _stage)
}
pub fn at_quest_stages_player_quest_interface_i32s(
    cx: &Cx,
    _player: Player,
    _quest: Rc<dyn QuestInterface>,
    _stage: &[i32],
) -> Result<bool> {
    crate::eng::api::plugins::functions::at_quest_stages_player_quest_interface_i32s(cx, _player, _quest, _stage)
}
pub async fn bankpinoptout(cx: &Cx, _player: Player, _n: Npc, _concerned: bool) -> Result<bool> {
    crate::eng::api::plugins::functions::bankpinoptout(cx, _player, _n, _concerned).await
}
pub fn boundary_teleport(cx: &Cx, _player: Option<Player>, _location: Point) -> Result<()> {
    crate::eng::api::plugins::functions::boundary_teleport(cx, _player, _location)
}
pub fn can_receive(cx: &Cx, _player: Player, _item: Item) -> Result<bool> {
    crate::eng::api::plugins::functions::can_receive(cx, _player, _item)
}
pub async fn changebankpin(cx: &Cx, _player: Player, _n: Npc) -> Result<bool> {
    crate::eng::api::plugins::functions::changebankpin(cx, _player, _n).await
}
pub fn changeloc(cx: &Cx, _obj: Option<GameObject>, _delay: i32, _replace_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::changeloc(cx, _obj, _delay, _replace_id)
}
pub fn changeloc_game_object_game_object(
    cx: &Cx,
    _o: Option<GameObject>,
    _new_object: Option<GameObject>,
) -> Result<()> {
    crate::eng::api::plugins::functions::changeloc_game_object_game_object(cx, _o, _new_object)
}
pub fn changenpc(cx: &Cx, _n: Option<Npc>, _new_id: i32, _only_shift: bool) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::changenpc(cx, _n, _new_id, _only_shift)
}
pub fn close_cupboard(cx: &Cx, _obj: GameObject, _player: Player, _cupboard_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::close_cupboard(cx, _obj, _player, _cupboard_id)
}
pub fn close_generic_object(
    cx: &Cx,
    _obj: GameObject,
    _player: Player,
    _object_id: i32,
    _messages: &[impl AsRef<str>],
) -> Result<()> {
    crate::eng::api::plugins::functions::close_generic_object(cx, _obj, _player, _object_id, _messages)
}
pub fn compare_items_ids(cx: &Cx, _item1: Item, _item2: Item, _id_a: i32, _id_b: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::compare_items_ids(cx, _item1, _item2, _id_a, _id_b)
}
pub async fn complete_quest(cx: &Cx, _player: Player, _quest: Rc<dyn QuestInterface>) -> Result<()> {
    crate::eng::api::plugins::functions::complete_quest(cx, _player, _quest).await
}
pub fn concat<T: Clone + 'static>(cx: &Cx, _array1: T, _array2: T) -> Result<T> {
    crate::eng::api::plugins::functions::concat(cx, _array1, _array2)
}
pub fn config(cx: &Cx) -> Result<Option<ServerConfiguration>> {
    crate::eng::api::plugins::functions::config(cx)
}
pub fn create_ground_item_delayed_remove(cx: &Cx, _i: GroundItem, _time: i32) -> Result<()> {
    crate::eng::api::plugins::functions::create_ground_item_delayed_remove(cx, _i, _time)
}
pub async fn delay(cx: &Cx, _ticks: i32) -> Result<()> {
    crate::pure::delay(cx, _ticks).await
}
pub async fn delay_none(cx: &Cx) -> Result<()> {
    crate::pure::delay_one(cx).await
}
pub fn delloc(cx: &Cx, _o: Option<GameObject>) -> Result<()> {
    crate::eng::api::plugins::functions::delloc(cx, _o)
}
pub fn delnpc(cx: &Cx, _n: Option<Npc>, _should_respawn: bool) -> Result<()> {
    crate::eng::api::plugins::functions::delnpc(cx, _n, _should_respawn)
}
pub fn display_teleport_bubble(cx: &Cx, _player: Player, _x: i32, _y: i32, _tele_grab: bool) -> Result<()> {
    crate::eng::api::plugins::functions::display_teleport_bubble(cx, _player, _x, _y, _tele_grab)
}
pub fn do_door(cx: &Cx, _object: GameObject, _player: Player) -> Result<()> {
    crate::eng::api::plugins::functions::do_door(cx, _object, _player)
}
pub fn do_door_game_object_player_i32(cx: &Cx, _object: GameObject, _player: Player, _replace_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::do_door_game_object_player_i32(cx, _object, _player, _replace_id)
}
pub async fn do_gate(cx: &Cx, _player: Player, _object: GameObject, _replace_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::do_gate(cx, _player, _object, _replace_id).await
}
pub async fn do_gate_player_game_object(cx: &Cx, _player: Player, _object: GameObject) -> Result<()> {
    crate::eng::api::plugins::functions::do_gate_player_game_object(cx, _player, _object).await
}
pub async fn do_gate_player_game_object_i32_point(
    cx: &Cx,
    _player: Player,
    _object: GameObject,
    _replace_id: i32,
    _destination: Option<Point>,
) -> Result<()> {
    crate::eng::api::plugins::functions::do_gate_player_game_object_i32_point(
        cx,
        _player,
        _object,
        _replace_id,
        _destination,
    )
    .await
}
pub fn do_tent_door(cx: &Cx, _object: GameObject, _player: Player) -> Result<()> {
    crate::eng::api::plugins::functions::do_tent_door(cx, _object, _player)
}
pub fn do_wall_move_player(
    cx: &Cx,
    _object: GameObject,
    _player: Player,
    _replace_id: i32,
    _delay: i32,
    _remove_object: bool,
) -> Result<()> {
    crate::eng::api::plugins::functions::do_wall_move_player(cx, _object, _player, _replace_id, _delay, _remove_object)
}
pub fn get_current_level(cx: &Cx, _player: Option<Player>, _i: i32) -> Result<i32> {
    crate::eng::api::plugins::functions::get_current_level(cx, _player, _i)
}
pub fn get_max_level(cx: &Cx, _player: Option<Player>, _i: i32) -> Result<i32> {
    crate::eng::api::plugins::functions::get_max_level(cx, _player, _i)
}
pub fn get_quest_stage(cx: &Cx, _player: Player, _quest: Rc<dyn QuestInterface>) -> Result<i32> {
    crate::eng::api::plugins::functions::get_quest_stage(cx, _player, _quest)
}
pub fn get_quest_stage_player_i32(cx: &Cx, _player: Player, _quest_id: i32) -> Result<i32> {
    crate::eng::api::plugins::functions::get_quest_stage_player_i32(cx, _player, _quest_id)
}
pub fn give(cx: &Cx, _player: Option<Player>, _item: i32, _amt: i32) -> Result<()> {
    crate::eng::api::plugins::functions::give(cx, _player, _item, _amt)
}
pub fn healstat(cx: &Cx, _player: Player, _stat_id: i32, _constant: i32, _percent: i32) -> Result<()> {
    crate::eng::api::plugins::functions::healstat(cx, _player, _stat_id, _constant, _percent)
}
pub fn ifbankorheld(cx: &Cx, _player: Player, _id: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::ifbankorheld(cx, _player, _id)
}
pub fn ifheld(cx: &Cx, _player: Player, _id: i32, _amt: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::ifheld(cx, _player, _id, _amt)
}
pub fn ifheld_player_i32(cx: &Cx, _player: Player, _item: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::ifheld_player_i32(cx, _player, _item)
}
pub fn ifinterrupted(cx: &Cx) -> Result<bool> {
    crate::eng::api::plugins::functions::ifinterrupted(cx)
}
pub fn ifnearvisnpc(cx: &Cx, _player: Option<Player>, _npc_id: i32, _radius: i32) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::ifnearvisnpc(cx, _player, _npc_id, _radius)
}
pub fn ifnearvisnpc_player_i32_i32s(cx: &Cx, _player: Player, _radius: i32, _npc_id: &[i32]) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::ifnearvisnpc_player_i32_i32s(cx, _player, _radius, _npc_id)
}
pub fn in_array(cx: &Cx, _o: i32, _o_array: Option<Arr<i32>>) -> Result<bool> {
    crate::eng::api::plugins::functions::in_array(cx, _o, _o_array)
}
pub fn in_array_object_objects(cx: &Cx, _o: Obj, _o_array: &[Obj]) -> Result<bool> {
    crate::eng::api::plugins::functions::in_array_object_objects(cx, _o, _o_array)
}
pub fn in_array_objects_objects(cx: &Cx, _os: Arr<Obj>, _o_array: &[Obj]) -> Result<bool> {
    crate::eng::api::plugins::functions::in_array_objects_objects(cx, _os, _o_array)
}
pub fn inc_qp(cx: &Cx, _player: Player, _quest_points: i32, _show_message: bool) -> Result<()> {
    crate::eng::api::plugins::functions::inc_qp(cx, _player, _quest_points, _show_message)
}
pub fn inc_stat(cx: &Cx, _player: Player, _skill_id: i32, _base_xp: i32, _var_xp: i32) -> Result<()> {
    crate::eng::api::plugins::functions::inc_stat(cx, _player, _skill_id, _base_xp, _var_xp)
}
pub fn inc_stat_player_i32_i32_i32_bool(
    cx: &Cx,
    _player: Player,
    _skill_id: i32,
    _base_xp: i32,
    _var_xp: i32,
    _use_fatigue: bool,
) -> Result<()> {
    crate::eng::api::plugins::functions::inc_stat_player_i32_i32_i32_bool(
        cx,
        _player,
        _skill_id,
        _base_xp,
        _var_xp,
        _use_fatigue,
    )
}
pub fn is_object(cx: &Cx, _obj: GameObject, _i: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::is_object(cx, _obj, _i)
}
pub fn isbatchcomplete(cx: &Cx) -> Result<bool> {
    crate::eng::api::plugins::functions::isbatchcomplete(cx)
}
pub fn isstatup(cx: &Cx, _mob: Mob, _stat_id: i32) -> Result<bool> {
    crate::eng::api::plugins::functions::isstatup(cx, _mob, _stat_id)
}
pub fn lowestnearvisnpc(cx: &Cx, _player: Player, _npc_id: i32, _reach: i32) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::lowestnearvisnpc(cx, _player, _npc_id, _reach)
}
pub fn mes(cx: &Cx, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::functions::mes(cx, _messages)
}
pub fn mes_npc_strs(cx: &Cx, _npc: Option<Npc>, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::functions::mes_npc_strs(cx, _npc, _messages)
}
pub fn mez(cx: &Cx, _message_keys: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::functions::mez(cx, _message_keys)
}
pub async fn multi(cx: &Cx, _player: Player, _npc: Option<Npc>, _options: &[impl NullableStr]) -> Result<i32> {
    crate::eng::api::plugins::functions::multi(cx, _player, _npc, _options).await
}
pub async fn multi_player_npc_bool_strs(
    cx: &Cx,
    _player: Player,
    _npc: Option<Npc>,
    _send_to_client: bool,
    _options: &[impl NullableStr],
) -> Result<i32> {
    crate::eng::api::plugins::functions::multi_player_npc_bool_strs(cx, _player, _npc, _send_to_client, _options).await
}
pub async fn multi_player_strs(cx: &Cx, _player: Player, _options: &[impl NullableStr]) -> Result<i32> {
    crate::eng::api::plugins::functions::multi_player_strs(cx, _player, _options).await
}
pub fn npc_walk_from_player(cx: &Cx, _player: Player, _n: Option<Npc>) -> Result<()> {
    crate::eng::api::plugins::functions::npc_walk_from_player(cx, _player, _n)
}
pub fn npc_yell(cx: &Cx, _player: Player, _npc: Option<Npc>, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::functions::npc_yell(cx, _player, _npc, _messages)
}
pub fn npcattack(cx: &Cx, _npc: Option<Npc>, _npc2: Option<Npc>) -> Result<()> {
    crate::eng::api::plugins::functions::npcattack(cx, _npc, _npc2)
}
pub async fn npcsay(cx: &Cx, _player: Option<Player>, _npc: Option<Npc>, _messages: &[impl NullableStr]) -> Result<()> {
    crate::eng::api::plugins::functions::npcsay(cx, _player, _npc, _messages).await
}
pub fn open_chest(cx: &Cx, _obj: Option<GameObject>, _delay: i32, _chest_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::open_chest(cx, _obj, _delay, _chest_id)
}
pub fn open_chest_game_object(cx: &Cx, _obj: Option<GameObject>) -> Result<()> {
    crate::eng::api::plugins::functions::open_chest_game_object(cx, _obj)
}
pub fn open_cupboard(cx: &Cx, _obj: GameObject, _player: Player, _cupboard_id: i32) -> Result<()> {
    crate::eng::api::plugins::functions::open_cupboard(cx, _obj, _player, _cupboard_id)
}
pub fn open_generic_object(
    cx: &Cx,
    _obj: GameObject,
    _player: Player,
    _object_id: i32,
    _messages: &[impl AsRef<str>],
) -> Result<()> {
    crate::eng::api::plugins::functions::open_generic_object(cx, _obj, _player, _object_id, _messages)
}
pub fn qsay(cx: &Cx, _player: Player, _npc: Option<Npc>, _messages: &[impl AsRef<str>]) -> Result<()> {
    crate::eng::api::plugins::functions::qsay(cx, _player, _npc, _messages)
}
pub fn random(cx: &Cx, _low: i32, _high: i32) -> Result<i32> {
    crate::eng::api::plugins::functions::random(cx, _low, _high)
}
pub async fn removebankpin(cx: &Cx, _player: Player, _n: Npc) -> Result<bool> {
    crate::eng::api::plugins::functions::removebankpin(cx, _player, _n).await
}
pub fn reset_gnome_bartending(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::plugins::functions::reset_gnome_bartending(cx, _player)
}
pub fn reset_gnome_cooking(cx: &Cx, _player: Player) -> Result<()> {
    crate::eng::api::plugins::functions::reset_gnome_cooking(cx, _player)
}
pub async fn say(cx: &Cx, _player: Option<Player>, _npc: Option<Npc>, _messages: &[impl NullableStr]) -> Result<()> {
    crate::eng::api::plugins::functions::say(cx, _player, _npc, _messages).await
}
pub async fn say_player_str(cx: &Cx, _player: Player, _message: &str) -> Result<()> {
    crate::eng::api::plugins::functions::say_player_str(cx, _player, _message).await
}
pub fn set_current_level(cx: &Cx, _player: Player, _skill: i32, _level: i32) -> Result<()> {
    crate::eng::api::plugins::functions::set_current_level(cx, _player, _skill, _level)
}
pub fn set_quest_stage(cx: &Cx, _player: Player, _quest: Rc<dyn QuestInterface>, _stage: i32) -> Result<()> {
    crate::eng::api::plugins::functions::set_quest_stage(cx, _player, _quest, _stage)
}
pub async fn setbankpin(cx: &Cx, _player: Player, _n: Npc) -> Result<bool> {
    crate::eng::api::plugins::functions::setbankpin(cx, _player, _n).await
}
pub fn startbatch(cx: &Cx, _total_batch: i32) -> Result<()> {
    crate::eng::api::plugins::functions::startbatch(cx, _total_batch)
}
pub fn starts_with_vowel(cx: &Cx, _test_string: &str) -> Result<bool> {
    crate::eng::api::plugins::functions::starts_with_vowel(cx, _test_string)
}
pub fn stopbatch(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::functions::stopbatch(cx)
}
pub fn substat(cx: &Cx, _player: Player, _stat_id: i32, _constant: i32, _percent: i32) -> Result<()> {
    crate::eng::api::plugins::functions::substat(cx, _player, _stat_id, _constant, _percent)
}
pub fn teleport(cx: &Cx, _player: Player, _x: i32, _y: i32) -> Result<()> {
    crate::eng::api::plugins::functions::teleport(cx, _player, _x, _y)
}
pub fn thinkbubble(cx: &Cx, _item: Option<Item>) -> Result<()> {
    crate::eng::api::plugins::functions::thinkbubble(cx, _item)
}
pub fn updatebatch(cx: &Cx) -> Result<()> {
    crate::eng::api::plugins::functions::updatebatch(cx)
}
pub fn updatebatchlocation(cx: &Cx, _location: Option<Point>) -> Result<()> {
    crate::eng::api::plugins::functions::updatebatchlocation(cx, _location)
}
pub async fn validatebankpin(cx: &Cx, _player: Player, _n: Option<Npc>) -> Result<bool> {
    crate::eng::api::plugins::functions::validatebankpin(cx, _player, _n).await
}
pub fn zonefirstnearvisnpc(cx: &Cx, _player: Player, _npc_id: i32, _reach: i32) -> Result<Option<Npc>> {
    crate::eng::api::plugins::functions::zonefirstnearvisnpc(cx, _player, _npc_id, _reach)
}
