use crate::api::event::rsc::impl_::combat::combat_event::CombatEvent;
use crate::api::event::rsc::impl_::projectile::range_event_npc::RangeEventNpc;
use crate::api::external::npc_def::NPCDef;
use crate::api::external::npc_loc::NPCLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc_behavior::NpcBehavior;
use crate::api::model::entity::npc::npc_interaction::NpcInteraction;
use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::update::update_flags::UpdateFlags;
use crate::api::model::point::Point;
use crate::api::model::skills::Skills;
use crate::api::model::view_area::ViewArea;
use crate::api::model::world::world::World;
use crate::api::server_configuration::ServerConfiguration;
use crate::ext::java::util::uuid::UUID;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.npc.Npc`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Npc(pub Handle);
handle!(Npc);
impl Npc {
    pub fn killed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_killed(cx, self)
    }
    pub fn set_killed(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_killed(cx, self, _value)
    }
    pub fn damage(self, cx: &Cx, _damage: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_damage(cx, self, _damage)
    }
    pub fn display_npc_teleport_bubble(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_display_npc_teleport_bubble(cx, self, _x, _y)
    }
    pub fn face(self, cx: &Cx, _entity: Option<Entity>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_face(cx, self, _entity)
    }
    pub fn get_attribute<T: crate::handle::FromObj>(
        self,
        cx: &Cx,
        _string: &str,
        _fail: Option<T>,
    ) -> Result<Option<T>> {
        crate::eng::api::model::entity::npc::npc::npc_get_attribute(cx, self, _string, _fail)
    }
    pub fn get_attribute_str<T: crate::handle::FromObj>(self, cx: &Cx, _string: &str) -> Result<Option<T>> {
        crate::eng::api::model::entity::npc::npc::npc_get_attribute_str(cx, self, _string)
    }
    pub fn get_behavior(self, cx: &Cx) -> Result<Option<NpcBehavior>> {
        crate::eng::api::model::entity::npc::npc::npc_get_behavior(cx, self)
    }
    pub fn get_combat_event(self, cx: &Cx) -> Result<Option<CombatEvent>> {
        crate::eng::api::model::entity::npc::npc::npc_get_combat_event(cx, self)
    }
    pub fn get_combat_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_combat_level(cx, self)
    }
    pub fn get_combat_style(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_combat_style(cx, self)
    }
    pub fn get_config(self, cx: &Cx) -> Result<ServerConfiguration> {
        crate::eng::api::model::entity::npc::npc::npc_get_config(cx, self)
    }
    pub fn get_def(self, cx: &Cx) -> Result<Option<NPCDef>> {
        crate::eng::api::model::entity::npc::npc::npc_get_def(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_id(cx, self)
    }
    pub fn get_index(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_index(cx, self)
    }
    pub fn get_loc(self, cx: &Cx) -> Result<Option<NPCLoc>> {
        crate::eng::api::model::entity::npc::npc::npc_get_loc(cx, self)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::npc::npc::npc_get_location(cx, self)
    }
    pub fn get_skills(self, cx: &Cx) -> Result<Skills> {
        crate::eng::api::model::entity::npc::npc::npc_get_skills(cx, self)
    }
    pub fn get_update_flags(self, cx: &Cx) -> Result<UpdateFlags> {
        crate::eng::api::model::entity::npc::npc::npc_get_update_flags(cx, self)
    }
    pub fn get_uuid(self, cx: &Cx) -> Result<Option<UUID>> {
        crate::eng::api::model::entity::npc::npc::npc_get_uuid(cx, self)
    }
    pub fn get_view_area(self, cx: &Cx) -> Result<Option<ViewArea>> {
        crate::eng::api::model::entity::npc::npc::npc_get_view_area(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::model::entity::npc::npc::npc_get_world(cx, self)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::npc::npc::npc_get_y(cx, self)
    }
    pub fn in_combat(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_in_combat(cx, self)
    }
    pub fn initialize_talk_script(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_initialize_talk_script(cx, self, _player)
    }
    pub fn is_busy(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_is_busy(cx, self)
    }
    pub fn is_chasing(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_is_chasing(cx, self)
    }
    pub fn is_removed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_is_removed(cx, self)
    }
    pub fn killed_by(self, cx: &Cx, _mob: Option<Mob>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_killed_by(cx, self, _mob)
    }
    pub fn new(cx: &Cx, _world: World, _id: i32, _x: i32, _y: i32, _radius: i32) -> Result<Npc> {
        crate::eng::api::model::entity::npc::npc::npc_new(cx, _world, _id, _x, _y, _radius)
    }
    pub fn new_world_i32_i32_i32_i32_i32_i32_i32(
        cx: &Cx,
        _world: World,
        _id: i32,
        _start_x: i32,
        _start_y: i32,
        _min_x: i32,
        _max_x: i32,
        _min_y: i32,
        _max_y: i32,
    ) -> Result<Npc> {
        crate::eng::api::model::entity::npc::npc::npc_new_world_i32_i32_i32_i32_i32_i32_i32(
            cx, _world, _id, _start_x, _start_y, _min_x, _max_x, _min_y, _max_y,
        )
    }
    pub fn remove(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_remove(cx, self)
    }
    pub fn reset_combat_event(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_reset_combat_event(cx, self)
    }
    pub fn reset_path(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_reset_path(cx, self)
    }
    pub fn set_attribute(self, cx: &Cx, _string: &str, _object: Obj) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_attribute(cx, self, _string, _object)
    }
    pub fn set_busy(self, cx: &Cx, _busy: bool) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_busy(cx, self, _busy)
    }
    pub fn set_chasing(self, cx: &Cx, _player: Option<Player>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_chasing(cx, self, _player)
    }
    pub fn set_combat_style(self, cx: &Cx, _style: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_combat_style(cx, self, _style)
    }
    pub fn set_combat_timer(self, cx: &Cx, _delay: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_combat_timer(cx, self, _delay)
    }
    pub fn set_interacting_player(self, cx: &Cx, _player: Option<Player>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_interacting_player(cx, self, _player)
    }
    pub fn set_location_point_bool(self, cx: &Cx, _point: Option<Point>, _teleported: bool) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_location_point_bool(cx, self, _point, _teleported)
    }
    pub fn set_npc_interaction(self, cx: &Cx, _interaction: Option<NpcInteraction>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_npc_interaction(cx, self, _interaction)
    }
    pub fn set_range_event_npc(self, cx: &Cx, _event: RangeEventNpc) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_range_event_npc(cx, self, _event)
    }
    pub fn set_should_respawn(self, cx: &Cx, _respawn: bool) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_should_respawn(cx, self, _respawn)
    }
    pub fn set_unregistering(self, cx: &Cx, _unregistering: bool) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_set_unregistering(cx, self, _unregistering)
    }
    pub fn start_combat(self, cx: &Cx, _victim: Option<Mob>) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_start_combat(cx, self, _victim)
    }
    pub fn teleport(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_teleport(cx, self, _x, _y)
    }
    pub fn walk(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_walk(cx, self, _x, _y)
    }
    pub fn walk_to_respawn(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::npc::npc::npc_walk_to_respawn(cx, self)
    }
    pub fn within_range_entity(self, cx: &Cx, _e: Option<Entity>) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_within_range_entity(cx, self, _e)
    }
    pub fn within_range_entity_i32(self, cx: &Cx, _e: Option<Entity>, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_within_range_entity_i32(cx, self, _e, _radius)
    }
    pub fn within_range_point_i32(self, cx: &Cx, _point: Option<Point>, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::npc::npc::npc_within_range_point_i32(cx, self, _point, _radius)
    }
}
pub fn calculate_custom_king_black_dragon_drop_test(
    cx: &Cx,
    _owner: Option<Player>,
    _ring_of_wealth: bool,
) -> Result<List<Item>> {
    crate::eng::api::model::entity::npc::npc::calculate_custom_king_black_dragon_drop_test(cx, _owner, _ring_of_wealth)
}
impl From<Npc> for Entity {
    fn from(x: Npc) -> Entity {
        Entity(x.0)
    }
}
impl From<Npc> for Mob {
    fn from(x: Npc) -> Mob {
        Mob(x.0)
    }
}
