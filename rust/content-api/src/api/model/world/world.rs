use crate::api::constants::npc_drops::NpcDrops;
use crate::api::content::clan::clan_manager::ClanManager;
use crate::api::content::market::market::Market;
use crate::api::content::minigame::combatodyssey::combat_odyssey_data::CombatOdysseyData;
use crate::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler;
use crate::api::content::minigame::fishingtrawler::fishing_trawler::TrawlerBoat;
use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::io::world_loader::WorldLoader;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::global_message::GlobalMessage;
use crate::api::model::point::Point;
use crate::api::model::snapshot::snapshot::Snapshot;
use crate::api::model::world::region::region_manager::RegionManager;
use crate::api::model::world::region::tile_value::TileValue;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::api::server::Server;
use crate::ext::fastrsc::server::model::game_world::GameWorld;
use crate::ext::java::time::local_date::LocalDate;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.World`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct World(pub Handle);
handle!(World);
impl World {
    pub fn event(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::world::world::world_event(cx, self)
    }
    pub fn set_event(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event(cx, self, _value)
    }
    pub fn event_combat_max(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_event_combat_max(cx, self)
    }
    pub fn set_event_combat_max(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_combat_max(cx, self, _value)
    }
    pub fn event_combat_min(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_event_combat_min(cx, self)
    }
    pub fn set_event_combat_min(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_combat_min(cx, self, _value)
    }
    pub fn event_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_event_x(cx, self)
    }
    pub fn set_event_x(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_x(cx, self, _value)
    }
    pub fn event_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_event_y(cx, self)
    }
    pub fn set_event_y(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_y(cx, self, _value)
    }
    pub fn event_chest(self, cx: &Cx) -> Result<Option<GameObject>> {
        crate::eng::api::model::world::world::world_event_chest(cx, self)
    }
    pub fn set_event_chest(self, cx: &Cx, _value: Option<GameObject>) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_chest(cx, self, _value)
    }
    pub fn event_chest_radius(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_event_chest_radius(cx, self)
    }
    pub fn set_event_chest_radius(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_event_chest_radius(cx, self, _value)
    }
    pub fn god_spells_max(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_god_spells_max(cx, self)
    }
    pub fn set_god_spells_max(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_god_spells_max(cx, self, _value)
    }
    pub fn god_spells_start(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_god_spells_start(cx, self)
    }
    pub fn set_god_spells_start(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_god_spells_start(cx, self, _value)
    }
    pub fn members_wild_max(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_members_wild_max(cx, self)
    }
    pub fn set_members_wild_max(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_members_wild_max(cx, self, _value)
    }
    pub fn members_wild_start(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_members_wild_start(cx, self)
    }
    pub fn set_members_wild_start(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_set_members_wild_start(cx, self, _value)
    }
    pub fn add_entry_to_snapshots(self, cx: &Cx, _snapshot: Snapshot) -> Result<()> {
        crate::eng::api::model::world::world::world_add_entry_to_snapshots(cx, self, _snapshot)
    }
    pub fn add_global_message(self, cx: &Cx, _private_message: GlobalMessage) -> Result<()> {
        crate::eng::api::model::world::world::world_add_global_message(cx, self, _private_message)
    }
    pub fn can_yield(self, cx: &Cx, _item: Item) -> Result<bool> {
        crate::eng::api::model::world::world::world_can_yield(cx, self, _item)
    }
    pub fn count_players(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::world::world_count_players(cx, self)
    }
    pub fn delayed_remove_object(self, cx: &Cx, _object: GameObject, _delay: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_delayed_remove_object(cx, self, _object, _delay)
    }
    pub fn delayed_spawn_object(self, cx: &Cx, _loc: GameObjectLoc, _respawn_time: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_delayed_spawn_object(cx, self, _loc, _respawn_time)
    }
    pub fn delayed_spawn_object_game_object_loc_i32_bool(
        self,
        cx: &Cx,
        _loc: GameObjectLoc,
        _respawn_time: i32,
        _force_full_block: bool,
    ) -> Result<()> {
        crate::eng::api::model::world::world::world_delayed_spawn_object_game_object_loc_i32_bool(
            cx,
            self,
            _loc,
            _respawn_time,
            _force_full_block,
        )
    }
    pub fn engine(self, cx: &Cx) -> Result<GameWorld> {
        crate::eng::api::model::world::world::world_engine(cx, self)
    }
    pub fn game_time(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::world::world::world_game_time(cx, self)
    }
    pub fn get_clan_manager(self, cx: &Cx) -> Result<Option<ClanManager>> {
        crate::eng::api::model::world::world::world_get_clan_manager(cx, self)
    }
    pub fn get_combat_odyssey(self, cx: &Cx) -> Result<Option<CombatOdysseyData>> {
        crate::eng::api::model::world::world::world_get_combat_odyssey(cx, self)
    }
    pub fn get_fishing_trawler(self, cx: &Cx, _player: Option<Player>) -> Result<Option<FishingTrawler>> {
        crate::eng::api::model::world::world::world_get_fishing_trawler(cx, self, _player)
    }
    pub fn get_fishing_trawler_trawler_boat(self, cx: &Cx, _boat: TrawlerBoat) -> Result<Option<FishingTrawler>> {
        crate::eng::api::model::world::world::world_get_fishing_trawler_trawler_boat(cx, self, _boat)
    }
    pub fn get_market(self, cx: &Cx) -> Result<Option<Market>> {
        crate::eng::api::model::world::world::world_get_market(cx, self)
    }
    pub fn get_next_player(self, cx: &Cx, _pid: i32, _exclude_pid: i32) -> Result<Option<Player>> {
        crate::eng::api::model::world::world::world_get_next_player(cx, self, _pid, _exclude_pid)
    }
    pub fn get_npc(self, cx: &Cx, _id: i32, _min_x: i32, _max_x: i32, _min_y: i32, _max_y: i32) -> Result<Option<Npc>> {
        crate::eng::api::model::world::world::world_get_npc(cx, self, _id, _min_x, _max_x, _min_y, _max_y)
    }
    pub fn get_npc_by_id(self, cx: &Cx, _id: i32) -> Result<Option<Npc>> {
        crate::eng::api::model::world::world::world_get_npc_by_id(cx, self, _id)
    }
    pub fn get_npc_drops(self, cx: &Cx) -> Result<NpcDrops> {
        crate::eng::api::model::world::world::world_get_npc_drops(cx, self)
    }
    pub fn get_npc_i32(self, cx: &Cx, _idx: i32) -> Result<Option<Npc>> {
        crate::eng::api::model::world::world::world_get_npc_i32(cx, self, _idx)
    }
    pub fn get_player(self, cx: &Cx, _username_hash: i64) -> Result<Option<Player>> {
        crate::eng::api::model::world::world::world_get_player(cx, self, _username_hash)
    }
    pub fn get_players(self, cx: &Cx) -> Result<List<Player>> {
        crate::eng::api::model::world::world::world_get_players(cx, self)
    }
    pub fn get_quests(self, cx: &Cx) -> Result<List<Rc<dyn QuestInterface>>> {
        crate::eng::api::model::world::world::world_get_quests(cx, self)
    }
    pub fn get_random_player(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::model::world::world::world_get_random_player(cx, self)
    }
    pub fn get_region_manager(self, cx: &Cx) -> Result<Option<RegionManager>> {
        crate::eng::api::model::world::world::world_get_region_manager(cx, self)
    }
    pub fn get_server(self, cx: &Cx) -> Result<Server> {
        crate::eng::api::model::world::world::world_get_server(cx, self)
    }
    pub fn get_tile(self, cx: &Cx, _x: i32, _y: i32) -> Result<Option<TileValue>> {
        crate::eng::api::model::world::world::world_get_tile(cx, self, _x, _y)
    }
    pub fn get_tile_point(self, cx: &Cx, _point: Option<Point>) -> Result<Option<TileValue>> {
        crate::eng::api::model::world::world::world_get_tile_point(cx, self, _point)
    }
    pub fn get_world_loader(self, cx: &Cx) -> Result<Option<WorldLoader>> {
        crate::eng::api::model::world::world::world_get_world_loader(cx, self)
    }
    pub fn has_npc(self, cx: &Cx, _n: Option<Npc>) -> Result<bool> {
        crate::eng::api::model::world::world::world_has_npc(cx, self, _n)
    }
    pub fn register_game_object(self, cx: &Cx, _o: Option<GameObject>) -> Result<()> {
        crate::eng::api::model::world::world::world_register_game_object(cx, self, _o)
    }
    pub fn register_item(self, cx: &Cx, _i: GroundItem) -> Result<()> {
        crate::eng::api::model::world::world::world_register_item(cx, self, _i)
    }
    pub fn register_item_ground_item_i32(self, cx: &Cx, _i: GroundItem, _delay_time: i32) -> Result<()> {
        crate::eng::api::model::world::world::world_register_item_ground_item_i32(cx, self, _i, _delay_time)
    }
    pub fn register_npc(self, cx: &Cx, _n: Npc) -> Result<Npc> {
        crate::eng::api::model::world::world::world_register_npc(cx, self, _n)
    }
    pub fn replace_game_object(self, cx: &Cx, _old: Option<GameObject>, __new: Option<GameObject>) -> Result<()> {
        crate::eng::api::model::world::world::world_replace_game_object(cx, self, _old, __new)
    }
    pub fn send_world_announcement(self, cx: &Cx, _msg: &str) -> Result<()> {
        crate::eng::api::model::world::world::world_send_world_announcement(cx, self, _msg)
    }
    pub fn today(self, cx: &Cx) -> Result<LocalDate> {
        crate::eng::api::model::world::world::world_today(cx, self)
    }
    pub fn unregister_game_object(self, cx: &Cx, _o: Option<GameObject>) -> Result<()> {
        crate::eng::api::model::world::world::world_unregister_game_object(cx, self, _o)
    }
    pub fn unregister_item(self, cx: &Cx, _i: Option<GroundItem>) -> Result<()> {
        crate::eng::api::model::world::world::world_unregister_item(cx, self, _i)
    }
    pub fn unregister_npc(self, cx: &Cx, _n: Option<Npc>) -> Result<()> {
        crate::eng::api::model::world::world::world_unregister_npc(cx, self, _n)
    }
    pub fn unregister_player(self, cx: &Cx, _player: Option<Player>) -> Result<()> {
        crate::eng::api::model::world::world::world_unregister_player(cx, self, _player)
    }
    pub fn wall_time(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::world::world::world_wall_time(cx, self)
    }
    pub fn within_world(self, cx: &Cx, _x: i32, _y: i32) -> Result<bool> {
        crate::eng::api::model::world::world::world_within_world(cx, self, _x, _y)
    }
}
