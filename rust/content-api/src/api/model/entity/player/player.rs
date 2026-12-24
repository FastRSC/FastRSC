use crate::api::constants::appearance_id::AppearanceId;
use crate::api::content::clan::clan::Clan;
use crate::api::content::clan::clan_invite::ClanInvite;
use crate::api::content::party::party::Party;
use crate::api::content::party::party_invite::PartyInvite;
use crate::api::event::rsc::impl_::combat::combat_event::CombatEvent;
use crate::api::event::rsc::impl_::projectile::fire_cannon_event::FireCannonEvent;
use crate::api::model::cache::Cache;
use crate::api::model::container::bank::Bank;
use crate::api::model::container::carried_items::CarriedItems;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::npc::npc_interaction::NpcInteraction;
use crate::api::model::entity::player::player_settings::PlayerSettings;
use crate::api::model::entity::player::social::Social;
use crate::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use crate::api::model::entity::update::update_flags::UpdateFlags;
use crate::api::model::menu_option_listener::MenuOptionListener;
use crate::api::model::point::Point;
use crate::api::model::shop::Shop;
use crate::api::model::skills::Skills;
use crate::api::model::view_area::ViewArea;
use crate::api::model::walking_queue::WalkingQueue;
use crate::api::model::world::region::region::Region;
use crate::api::model::world::world::World;
use crate::api::net::rsc::client_limitations::ClientLimitations;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::api::server_configuration::ServerConfiguration;
use crate::api::util::languages::preferred_language::PreferredLanguage;
use crate::api::util::rsc::message_type::MessageType;
use crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword;
use crate::api::util::username_change::UsernameChange;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.player.Player`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Player(pub Handle);
handle!(Player);
impl Player {
    pub fn max_fatigue(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_max_fatigue(cx, self)
    }
    pub fn member_message(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_member_message(cx, self)
    }
    pub fn click(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_click(cx, self)
    }
    pub fn set_click(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_click(cx, self, _value)
    }
    pub fn preferred_icon(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_preferred_icon(cx, self)
    }
    pub fn set_preferred_icon(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_preferred_icon(cx, self, _value)
    }
    pub fn queued_sleepword(self, cx: &Cx) -> Result<Option<PrerenderedSleepword>> {
        crate::eng::api::model::entity::player::player::player_queued_sleepword(cx, self)
    }
    pub fn set_queued_sleepword(self, cx: &Cx, _value: Option<PrerenderedSleepword>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_queued_sleepword(cx, self, _value)
    }
    pub fn queued_sleepword_sender(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::model::entity::player::player::player_queued_sleepword_sender(cx, self)
    }
    pub fn set_queued_sleepword_sender(self, cx: &Cx, _value: Option<Player>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_queued_sleepword_sender(cx, self, _value)
    }
    pub fn speak_tongues(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_speak_tongues(cx, self)
    }
    pub fn set_speak_tongues(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_speak_tongues(cx, self, _value)
    }
    pub fn accessing_shop(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_accessing_shop(cx, self)
    }
    pub fn add_skull(self, cx: &Cx, _time_left: i64) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_add_skull(cx, self, _time_left)
    }
    pub fn become_lain(self, cx: &Cx, _serial: bool, _interval: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_become_lain(cx, self, _serial, _interval)
    }
    pub fn can_use_pool(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_can_use_pool(cx, self)
    }
    pub async fn check_equipment(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_check_equipment(cx, self).await
    }
    pub fn cure(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_cure(cx, self)
    }
    pub fn damage(self, cx: &Cx, _damage: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_damage(cx, self, _damage)
    }
    pub fn equals(self, cx: &Cx, _o: Obj) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_equals(cx, self, _o)
    }
    pub fn exit_morph(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_exit_morph(cx, self)
    }
    pub fn face(self, cx: &Cx, _entity: Option<Entity>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_face(cx, self, _entity)
    }
    pub fn face_i32_i32(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_face_i32_i32(cx, self, _x, _y)
    }
    pub fn get_active_clan_invite(self, cx: &Cx) -> Result<Option<ClanInvite>> {
        crate::eng::api::model::entity::player::player::player_get_active_clan_invite(cx, self)
    }
    pub fn get_active_party_invite(self, cx: &Cx) -> Result<Option<PartyInvite>> {
        crate::eng::api::model::entity::player::player::player_get_active_party_invite(cx, self)
    }
    pub fn get_attribute<T: crate::handle::FromObj>(
        self,
        cx: &Cx,
        _string: &str,
        _fail: Option<T>,
    ) -> Result<Option<T>> {
        crate::eng::api::model::entity::player::player::player_get_attribute(cx, self, _string, _fail)
    }
    pub fn get_attribute_str<T: crate::handle::FromObj>(self, cx: &Cx, _string: &str) -> Result<Option<T>> {
        crate::eng::api::model::entity::player::player::player_get_attribute_str(cx, self, _string)
    }
    pub fn get_bank(self, cx: &Cx) -> Result<Option<Bank>> {
        crate::eng::api::model::entity::player::player::player_get_bank(cx, self)
    }
    pub fn get_bank_pin_opt_in(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_bank_pin_opt_in(cx, self)
    }
    pub fn get_bank_pin_opt_out(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_bank_pin_opt_out(cx, self)
    }
    pub fn get_bank_pin_option(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_bank_pin_option(cx, self)
    }
    pub fn get_cache(self, cx: &Cx) -> Result<Cache> {
        crate::eng::api::model::entity::player::player::player_get_cache(cx, self)
    }
    pub fn get_carried_items(self, cx: &Cx) -> Result<CarriedItems> {
        crate::eng::api::model::entity::player::player::player_get_carried_items(cx, self)
    }
    pub fn get_cert_opt_out(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_cert_opt_out(cx, self)
    }
    pub fn get_cert_opt_out_warned(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_cert_opt_out_warned(cx, self)
    }
    pub fn get_clan(self, cx: &Cx) -> Result<Option<Clan>> {
        crate::eng::api::model::entity::player::player::player_get_clan(cx, self)
    }
    pub fn get_client_limitations(self, cx: &Cx) -> Result<ClientLimitations> {
        crate::eng::api::model::entity::player::player::player_get_client_limitations(cx, self)
    }
    pub fn get_client_version(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_client_version(cx, self)
    }
    pub fn get_combat_event(self, cx: &Cx) -> Result<Option<CombatEvent>> {
        crate::eng::api::model::entity::player::player::player_get_combat_event(cx, self)
    }
    pub fn get_combat_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_combat_level(cx, self)
    }
    pub fn get_combat_style(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_combat_style(cx, self)
    }
    pub fn get_combat_timer(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_combat_timer(cx, self)
    }
    pub fn get_config(self, cx: &Cx) -> Result<ServerConfiguration> {
        crate::eng::api::model::entity::player::player::player_get_config(cx, self)
    }
    pub fn get_current_ip(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::model::entity::player::player::player_get_current_ip(cx, self)
    }
    pub fn get_current_login(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_current_login(cx, self)
    }
    pub fn get_database_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_database_id(cx, self)
    }
    pub fn get_days_since_last_login(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_days_since_last_login(cx, self)
    }
    pub fn get_deaths(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_deaths(cx, self)
    }
    pub fn get_fatigue(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_fatigue(cx, self)
    }
    pub fn get_former_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_get_former_name(cx, self)
    }
    pub fn get_global_block(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_global_block(cx, self)
    }
    pub fn get_global_mute_expires(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_global_mute_expires(cx, self)
    }
    pub fn get_group_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_group_id(cx, self)
    }
    pub fn get_icon(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_icon(cx, self)
    }
    pub fn get_icon_authentic(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::entity::player::player::player_get_icon_authentic(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_id(cx, self)
    }
    pub fn get_index(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_index(cx, self)
    }
    pub fn get_iron_man(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_iron_man(cx, self)
    }
    pub fn get_kill_cache(self, cx: &Cx) -> Result<Map<i32, i32>> {
        crate::eng::api::model::entity::player::player::player_get_kill_cache(cx, self)
    }
    pub fn get_last_ip(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_get_last_ip(cx, self)
    }
    pub fn get_last_moved(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_last_moved(cx, self)
    }
    pub fn get_level(self, cx: &Cx, _skill_id: i32) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_level(cx, self, _skill_id)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_get_location(cx, self)
    }
    pub fn get_menu_handler(self, cx: &Cx) -> Result<Option<MenuOptionListener>> {
        crate::eng::api::model::entity::player::player::player_get_menu_handler(cx, self)
    }
    pub fn get_minutes_mute_left(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_minutes_mute_left(cx, self)
    }
    pub fn get_mute_expires(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_mute_expires(cx, self)
    }
    pub fn get_npc_kills(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_npc_kills(cx, self)
    }
    pub fn get_open_pk_points(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_open_pk_points(cx, self)
    }
    pub fn get_party(self, cx: &Cx) -> Result<Option<Party>> {
        crate::eng::api::model::entity::player::player::player_get_party(cx, self)
    }
    pub fn get_possessing(self, cx: &Cx) -> Result<Option<Mob>> {
        crate::eng::api::model::entity::player::player::player_get_possessing(cx, self)
    }
    pub fn get_preferred_language(self, cx: &Cx) -> Result<PreferredLanguage> {
        crate::eng::api::model::entity::player::player::player_get_preferred_language(cx, self)
    }
    pub fn get_qol_opt_out(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_qol_opt_out(cx, self)
    }
    pub fn get_qol_opt_out_warned(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_qol_opt_out_warned(cx, self)
    }
    pub fn get_quest_points(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_quest_points(cx, self)
    }
    pub fn get_quest_stage(self, cx: &Cx, _id: i32) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_quest_stage(cx, self, _id)
    }
    pub fn get_quest_stage_quest_interface(self, cx: &Cx, _q: Rc<dyn QuestInterface>) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_quest_stage_quest_interface(cx, self, _q)
    }
    pub fn get_region(self, cx: &Cx) -> Result<Region> {
        crate::eng::api::model::entity::player::player::player_get_region(cx, self)
    }
    pub fn get_session_play(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_session_play(cx, self)
    }
    pub fn get_settings(self, cx: &Cx) -> Result<PlayerSettings> {
        crate::eng::api::model::entity::player::player::player_get_settings(cx, self)
    }
    pub fn get_show_receipts(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_get_show_receipts(cx, self)
    }
    pub fn get_skills(self, cx: &Cx) -> Result<Skills> {
        crate::eng::api::model::entity::player::player::player_get_skills(cx, self)
    }
    pub fn get_social(self, cx: &Cx) -> Result<Option<Social>> {
        crate::eng::api::model::entity::player::player::player_get_social(cx, self)
    }
    pub fn get_staff_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_get_staff_name(cx, self)
    }
    pub fn get_text(self, cx: &Cx, _key: &str) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_get_text(cx, self, _key)
    }
    pub fn get_total_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_total_level(cx, self)
    }
    pub fn get_update_flags(self, cx: &Cx) -> Result<UpdateFlags> {
        crate::eng::api::model::entity::player::player::player_get_update_flags(cx, self)
    }
    pub fn get_username(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::entity::player::player::player_get_username(cx, self)
    }
    pub fn get_username_hash(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_get_username_hash(cx, self)
    }
    pub fn get_view_area(self, cx: &Cx) -> Result<Option<ViewArea>> {
        crate::eng::api::model::entity::player::player::player_get_view_area(cx, self)
    }
    pub fn get_walking_queue(self, cx: &Cx) -> Result<WalkingQueue> {
        crate::eng::api::model::entity::player::player::player_get_walking_queue(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::model::entity::player::player::player_get_world(cx, self)
    }
    pub fn get_worn_items(self, cx: &Cx) -> Result<Arr<i32>> {
        crate::eng::api::model::entity::player::player::player_get_worn_items(cx, self)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::player::player::player_get_y(cx, self)
    }
    pub fn ground_item_take(self, cx: &Cx, _item: GroundItem) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_ground_item_take(cx, self, _item)
    }
    pub fn has_elevated_priveledges(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_has_elevated_priveledges(cx, self)
    }
    pub fn in_combat(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_in_combat(cx, self)
    }
    pub fn inc_exp(self, cx: &Cx, _skill: i32, _orig_skill_xp: i32, _use_fatigue: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_inc_exp(cx, self, _skill, _orig_skill_xp, _use_fatigue)
    }
    pub fn is_admin(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_admin(cx, self)
    }
    pub fn is_busy(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_busy(cx, self)
    }
    pub fn is_cannon_event_active(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_cannon_event_active(cx, self)
    }
    pub fn is_default_user(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_default_user(cx, self)
    }
    pub fn is_dev(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_dev(cx, self)
    }
    pub fn is_elligible_to_global_chat(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_elligible_to_global_chat(cx, self)
    }
    pub fn is_event(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_event(cx, self)
    }
    pub fn is_global_muted(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_global_muted(cx, self)
    }
    pub fn is_in_bank(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_in_bank(cx, self)
    }
    pub fn is_invisible_to(self, cx: &Cx, _observer: Option<Entity>) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_invisible_to(cx, self, _observer)
    }
    pub fn is_iron_man(self, cx: &Cx, _mode: i32) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_iron_man(cx, self, _mode)
    }
    pub fn is_iron_man_none(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_iron_man_none(cx, self)
    }
    pub fn is_jailed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_jailed(cx, self)
    }
    pub fn is_lain(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_lain(cx, self)
    }
    pub fn is_logged_in(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_logged_in(cx, self)
    }
    pub fn is_male(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_male(cx, self)
    }
    pub fn is_mod(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_mod(cx, self)
    }
    pub fn is_muted(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_muted(cx, self)
    }
    pub fn is_player(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_player(cx, self)
    }
    pub fn is_player_mod(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_player_mod(cx, self)
    }
    pub fn is_removed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_removed(cx, self)
    }
    pub fn is_shadow_muted(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_shadow_muted(cx, self)
    }
    pub fn is_skulled(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_skulled(cx, self)
    }
    pub fn is_super_mod(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_super_mod(cx, self)
    }
    pub fn is_unregistering(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_unregistering(cx, self)
    }
    pub fn is_using38_compatible_client(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_using38_compatible_client(cx, self)
    }
    pub fn is_using39_compatible_client(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_using39_compatible_client(cx, self)
    }
    pub fn is_using69_compatible_client(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_using69_compatible_client(cx, self)
    }
    pub fn is_using_client_before_qp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_using_client_before_qp(cx, self)
    }
    pub fn is_using_custom_client(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_is_using_custom_client(cx, self)
    }
    pub fn jail(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_jail(cx, self)
    }
    pub fn killed_by(self, cx: &Cx, _mob: Option<Mob>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_killed_by(cx, self, _mob)
    }
    pub fn message(self, cx: &Cx, _string: Option<&str>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_message(cx, self, _string)
    }
    pub fn play_sound(self, cx: &Cx, _sound: &str) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_play_sound(cx, self, _sound)
    }
    pub fn player_server_message(self, cx: &Cx, _type_: MessageType, _string: Option<&str>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_player_server_message(cx, self, _type_, _string)
    }
    pub fn release_from_jail(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_release_from_jail(cx, self)
    }
    pub fn remove_attribute(self, cx: &Cx, _string: &str) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_remove_attribute(cx, self, _string)
    }
    pub fn remove_skull(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_remove_skull(cx, self)
    }
    pub fn reset_combat_event(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_combat_event(cx, self)
    }
    pub fn reset_following(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_following(cx, self)
    }
    pub fn reset_lain(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_lain(cx, self)
    }
    pub fn reset_menu_handler(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_menu_handler(cx, self)
    }
    pub fn reset_path(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_path(cx, self)
    }
    pub fn reset_scenery(self, cx: &Cx, _game_object: Option<GameObject>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_scenery(cx, self, _game_object)
    }
    pub fn reset_scenery_morph(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_scenery_morph(cx, self)
    }
    pub fn reset_shop(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_reset_shop(cx, self)
    }
    pub fn return_from_summon(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_return_from_summon(cx, self)
    }
    pub fn save(self, cx: &Cx, _logout: bool, _force: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_save(cx, self, _logout, _force)
    }
    pub fn seconds_untill_pool(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::entity::player::player::player_seconds_untill_pool(cx, self)
    }
    pub fn send_member_error_message(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_send_member_error_message(cx, self)
    }
    pub fn send_mini_game_complete(self, cx: &Cx, _mini_game_id: i32, _message: Option<String>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_send_mini_game_complete(
            cx,
            self,
            _mini_game_id,
            _message,
        )
    }
    pub async fn send_quest_complete(self, cx: &Cx, _quest_id: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_send_quest_complete(cx, self, _quest_id).await
    }
    pub fn set_accessing_bank(self, cx: &Cx, _b: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_accessing_bank(cx, self, _b)
    }
    pub fn set_accessing_shop(self, cx: &Cx, _shop: Option<Shop>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_accessing_shop(cx, self, _shop)
    }
    pub fn set_antidote_protection(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_antidote_protection(cx, self)
    }
    pub fn set_attribute(self, cx: &Cx, _string: &str, _object: Obj) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_attribute(cx, self, _string, _object)
    }
    pub fn set_busy(self, cx: &Cx, _busy: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_busy(cx, self, _busy)
    }
    pub fn set_cache_invisible(self, cx: &Cx, _invisible: bool) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_set_cache_invisible(cx, self, _invisible)
    }
    pub fn set_cache_invulnerable(self, cx: &Cx, _invulnerable: bool) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_set_cache_invulnerable(cx, self, _invulnerable)
    }
    pub fn set_cannon_event(self, cx: &Cx, _event: FireCannonEvent) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_cannon_event(cx, self, _event)
    }
    pub fn set_cert_opt_out(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_cert_opt_out(cx, self)
    }
    pub fn set_cert_opt_out_warned(self, cx: &Cx, _warned: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_cert_opt_out_warned(cx, self, _warned)
    }
    pub fn set_changing_appearance(self, cx: &Cx, _b: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_changing_appearance(cx, self, _b)
    }
    pub fn set_client_version(self, cx: &Cx, _cv: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_client_version(cx, self, _cv)
    }
    pub fn set_combat_style(self, cx: &Cx, _style: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_combat_style(cx, self, _style)
    }
    pub fn set_cure_poison_protection(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_cure_poison_protection(cx, self)
    }
    pub fn set_fatigue(self, cx: &Cx, _fatigue: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_fatigue(cx, self, _fatigue)
    }
    pub fn set_freeze_xp(self, cx: &Cx, _freeze_xp: bool) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_set_freeze_xp(cx, self, _freeze_xp)
    }
    pub fn set_global_mute_expires(self, cx: &Cx, _l: i64) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_global_mute_expires(cx, self, _l)
    }
    pub fn set_group_id(self, cx: &Cx, _id: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_group_id(cx, self, _id)
    }
    pub fn set_interacting_npc(self, cx: &Cx, _npc: Option<Npc>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_interacting_npc(cx, self, _npc)
    }
    pub fn set_iron_man(self, cx: &Cx, _i: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_iron_man(cx, self, _i)
    }
    pub fn set_iron_man_restriction(self, cx: &Cx, _i: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_iron_man_restriction(cx, self, _i)
    }
    pub fn set_last_tile_clicked(self, cx: &Cx, _last_tile_clicked: Option<Point>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_last_tile_clicked(cx, self, _last_tile_clicked)
    }
    pub fn set_location(self, cx: &Cx, _point: Point) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_location(cx, self, _point)
    }
    pub fn set_location_point_bool(self, cx: &Cx, _point: Option<Point>, _teleported: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_location_point_bool(cx, self, _point, _teleported)
    }
    pub fn set_map_hidden(self, cx: &Cx, _hidden: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_map_hidden(cx, self, _hidden)
    }
    pub fn set_mute_expires(self, cx: &Cx, _l: i64) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_mute_expires(cx, self, _l)
    }
    pub fn set_npc_interaction(self, cx: &Cx, _interaction: Option<NpcInteraction>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_npc_interaction(cx, self, _interaction)
    }
    pub fn set_open_pk_points(self, cx: &Cx, _open_pk_points: i64) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_open_pk_points(cx, self, _open_pk_points)
    }
    pub fn set_option(self, cx: &Cx, _option: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_option(cx, self, _option)
    }
    pub fn set_possessing(self, cx: &Cx, _target: Option<Mob>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_possessing(cx, self, _target)
    }
    pub fn set_preferred_language(self, cx: &Cx, _language: PreferredLanguage) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_preferred_language(cx, self, _language)
    }
    pub fn set_qol_opt_out(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_qol_opt_out(cx, self)
    }
    pub fn set_qol_opt_out_warned(self, cx: &Cx, _warned: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_qol_opt_out_warned(cx, self, _warned)
    }
    pub fn set_quest_stage(self, cx: &Cx, _q: i32, _stage: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_quest_stage(cx, self, _q, _stage)
    }
    pub fn set_scenery_morph(self, cx: &Cx, _id: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_scenery_morph(cx, self, _id)
    }
    pub fn set_shadow_mute(self, cx: &Cx, _n: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_shadow_mute(cx, self, _n)
    }
    pub fn set_show_receipts(self, cx: &Cx, _show: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_show_receipts(cx, self, _show)
    }
    pub fn set_summon_return_point(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_summon_return_point(cx, self)
    }
    pub fn set_suspicious_player(self, cx: &Cx, _suspicious: bool, _reason: &str) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_suspicious_player(cx, self, _suspicious, _reason)
    }
    pub fn set_username_change_pending(self, cx: &Cx, _username_change_pending: Option<UsernameChange>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_set_username_change_pending(
            cx,
            self,
            _username_change_pending,
        )
    }
    pub fn skip_tutorial(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_skip_tutorial(cx, self)
    }
    pub fn start_combat(self, cx: &Cx, _victim: Option<Mob>) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_start_combat(cx, self, _victim)
    }
    pub fn start_poison_event(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_start_poison_event(cx, self)
    }
    pub fn start_sleep_event(self, cx: &Cx, _bed: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_start_sleep_event(cx, self, _bed)
    }
    pub fn state_is_invisible(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_state_is_invisible(cx, self)
    }
    pub fn summon(self, cx: &Cx, _summon_to: Player) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_summon(cx, self, _summon_to)
    }
    pub fn summon_point(self, cx: &Cx, _summon_location: Option<Point>) -> Result<Option<Point>> {
        crate::eng::api::model::entity::player::player::player_summon_point(cx, self, _summon_location)
    }
    pub fn teleport(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_teleport(cx, self, _x, _y)
    }
    pub fn teleport_i32_i32_bool(self, cx: &Cx, _x: i32, _y: i32, _bubble: bool) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_teleport_i32_i32_bool(cx, self, _x, _y, _bubble)
    }
    pub fn tell_coordinates(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_tell_coordinates(cx, self)
    }
    pub fn toggle_cache_invisible(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_toggle_cache_invisible(cx, self)
    }
    pub fn toggle_cache_invulnerable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_toggle_cache_invulnerable(cx, self)
    }
    pub fn toggle_deny_all_logout_requests(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_toggle_deny_all_logout_requests(cx, self)
    }
    pub fn toggle_freeze_xp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_toggle_freeze_xp(cx, self)
    }
    pub fn unregister(self, cx: &Cx, _force: UnregisterForcefulness, _reason: &str) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_unregister(cx, self, _force, _reason)
    }
    pub fn update_quest_stage(self, cx: &Cx, _q: i32, _stage: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_quest_stage(cx, self, _q, _stage)
    }
    pub fn update_quest_stage_quest_interface_i32(
        self,
        cx: &Cx,
        _q: Rc<dyn QuestInterface>,
        _stage: i32,
    ) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_quest_stage_quest_interface_i32(
            cx, self, _q, _stage,
        )
    }
    pub fn update_worn_items(self, cx: &Cx, _appearance_id: AppearanceId) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_worn_items(cx, self, _appearance_id)
    }
    pub fn update_worn_items_i32_appearance_id(
        self,
        cx: &Cx,
        _index_position: i32,
        _appearance_id: AppearanceId,
    ) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_worn_items_i32_appearance_id(
            cx,
            self,
            _index_position,
            _appearance_id,
        )
    }
    pub fn update_worn_items_i32_i32(self, cx: &Cx, _index_position: i32, _appearance_id: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_worn_items_i32_i32(
            cx,
            self,
            _index_position,
            _appearance_id,
        )
    }
    pub fn update_worn_items_i32_i32_i32_bool(
        self,
        cx: &Cx,
        _index_position: i32,
        _appearance_id: i32,
        _wearable_id: i32,
        _is_equipped: bool,
    ) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_update_worn_items_i32_i32_i32_bool(
            cx,
            self,
            _index_position,
            _appearance_id,
            _wearable_id,
            _is_equipped,
        )
    }
    pub fn walk(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::entity::player::player::player_walk(cx, self, _x, _y)
    }
    pub fn was_summoned(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_was_summoned(cx, self)
    }
    pub fn within_range(self, cx: &Cx, _game_object: GameObject, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_within_range(cx, self, _game_object, _radius)
    }
    pub fn within_range90_deg(self, cx: &Cx, _e: Entity, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_within_range90_deg(cx, self, _e, _radius)
    }
    pub fn within_range_entity_i32(self, cx: &Cx, _e: Option<Entity>, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_within_range_entity_i32(cx, self, _e, _radius)
    }
    pub fn within_range_point_i32(self, cx: &Cx, _point: Option<Point>, _radius: i32) -> Result<bool> {
        crate::eng::api::model::entity::player::player::player_within_range_point_i32(cx, self, _point, _radius)
    }
}
impl From<Player> for Entity {
    fn from(x: Player) -> Entity {
        Entity(x.0)
    }
}
impl From<Player> for Mob {
    fn from(x: Player) -> Mob {
        Mob(x.0)
    }
}
