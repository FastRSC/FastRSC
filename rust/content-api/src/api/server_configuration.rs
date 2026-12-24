#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.ServerConfiguration`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ServerConfiguration(pub Handle);
handle!(ServerConfiguration);
impl ServerConfiguration {
    pub fn army_of_obscurity(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_army_of_obscurity(cx, self)
    }
    pub fn a_bone_to_pick(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_a_bone_to_pick(cx, self)
    }
    pub fn a_lumbridge_carol(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_a_lumbridge_carol(cx, self)
    }
    pub fn baby_mode_level_threshold(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_baby_mode_level_threshold(cx, self)
    }
    pub fn set_baby_mode_level_threshold(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_baby_mode_level_threshold(cx, self, _value)
    }
    pub fn bad_syntax_prefix(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server_configuration::server_configuration_bad_syntax_prefix(cx, self)
    }
    pub fn based_config_data(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_based_config_data(cx, self)
    }
    pub fn based_map_data(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_based_map_data(cx, self)
    }
    pub fn batch_progression(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_batch_progression(cx, self)
    }
    pub fn cant_dye_capes(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_cant_dye_capes(cx, self)
    }
    pub fn can_feature_membs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_can_feature_membs(cx, self)
    }
    pub fn can_prospect_fail(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_can_prospect_fail(cx, self)
    }
    pub fn can_retrieve_post_quest_items(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_can_retrieve_post_quest_items(cx, self)
    }
    pub fn can_use_cracker_on_self(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_can_use_cracker_on_self(cx, self)
    }
    pub fn coin_bank(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_coin_bank(cx, self)
    }
    pub fn crystal_key_gives_xp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_crystal_key_gives_xp(cx, self)
    }
    pub fn custom_firemaking(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_custom_firemaking(cx, self)
    }
    pub fn custom_improvements(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_custom_improvements(cx, self)
    }
    pub fn death_island(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_death_island(cx, self)
    }
    pub fn debug(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_debug(cx, self)
    }
    pub fn discord_downtime_reports_milliseconds_down_before_report(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::server_configuration::server_configuration_discord_downtime_reports_milliseconds_down_before_report(cx, self)
    }
    pub fn set_discord_downtime_reports_milliseconds_down_before_report(self, cx: &Cx, _value: i64) -> Result<()> {
        Err(Fault::not_built("ServerConfiguration.DISCORD_DOWNTIME_REPORTS_MILLISECONDS_DOWN_BEFORE_REPORT"))
    }
    pub fn divided_good_evil(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_divided_good_evil(cx, self)
    }
    pub fn dwarven_ring_bonus(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_dwarven_ring_bonus(cx, self)
    }
    pub fn dwarven_ring_uses(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_dwarven_ring_uses(cx, self)
    }
    pub fn esters_bunnies_event(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_esters_bunnies_event(cx, self)
    }
    pub fn esters_bunnies_stingy_duck(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_esters_bunnies_stingy_duck(cx, self)
    }
    pub fn experience_limit(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_experience_limit(cx, self)
    }
    pub fn faster_yohnus(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_faster_yohnus(cx, self)
    }
    pub fn features_sleep(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_features_sleep(cx, self)
    }
    pub fn fermented_wine(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_fermented_wine(cx, self)
    }
    pub fn fishing_spots_depletable(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_fishing_spots_depletable(cx, self)
    }
    pub fn game_tick(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_game_tick(cx, self)
    }
    pub fn gather_tool_on_scenery(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_gather_tool_on_scenery(cx, self)
    }
    pub fn global_message_cooldown(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_global_message_cooldown(cx, self)
    }
    pub fn set_global_message_cooldown(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_global_message_cooldown(cx, self, _value)
    }
    pub fn global_message_reading_total_level_req(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_global_message_reading_total_level_req(cx, self)
    }
    pub fn global_message_total_level_req(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_global_message_total_level_req(cx, self)
    }
    pub fn set_global_message_total_level_req(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_global_message_total_level_req(cx, self, _value)
    }
    pub fn global_rules(self, cx: &Cx) -> Result<Option<Arr<String>>> {
        crate::eng::api::server_configuration::server_configuration_global_rules(cx, self)
    }
    pub fn has_player_owned_houses(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_has_player_owned_houses(cx, self)
    }
    pub fn improved_item_object_names(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_improved_item_object_names(cx, self)
    }
    pub fn influence_instead_qp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_influence_instead_qp(cx, self)
    }
    pub fn lacks_gold_smithing(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_lacks_gold_smithing(cx, self)
    }
    pub fn lacks_prayers(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_lacks_prayers(cx, self)
    }
    pub fn locked_post_quest_regions_accessible(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_locked_post_quest_regions_accessible(cx, self)
    }
    pub fn lockstep(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_lockstep(cx, self)
    }
    pub fn loose_shallow_water_check(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_loose_shallow_water_check(cx, self)
    }
    pub fn looted_chests_stuck(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_looted_chests_stuck(cx, self)
    }
    pub fn max_connections_per_ip(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_max_connections_per_ip(cx, self)
    }
    pub fn set_max_connections_per_ip(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_max_connections_per_ip(cx, self, _value)
    }
    pub fn max_connections_per_second(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_max_connections_per_second(cx, self)
    }
    pub fn set_max_connections_per_second(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_max_connections_per_second(cx, self, _value)
    }
    pub fn max_players_per_ip(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_max_players_per_ip(cx, self)
    }
    pub fn set_max_players_per_ip(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_max_players_per_ip(cx, self, _value)
    }
    pub fn member_world(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_member_world(cx, self)
    }
    pub fn message_prefix(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server_configuration::server_configuration_message_prefix(cx, self)
    }
    pub fn mice_to_meet_you_event(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_mice_to_meet_you_event(cx, self)
    }
    pub fn mining_rocks_extended(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_mining_rocks_extended(cx, self)
    }
    pub fn monitor_automatic_shutdown(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_monitor_automatic_shutdown(cx, self)
    }
    pub fn set_monitor_automatic_shutdown(self, cx: &Cx, _value: bool) -> Result<()> {
        Err(Fault::not_built("ServerConfiguration.MONITOR_AUTOMATIC_SHUTDOWN"))
    }
    pub fn monitor_ip(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server_configuration::server_configuration_monitor_ip(cx, self)
    }
    pub fn set_monitor_ip(self, cx: &Cx, _value: Option<String>) -> Result<()> {
        Err(Fault::not_built("ServerConfiguration.MONITOR_IP"))
    }
    pub fn monitor_ip_timeout(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_monitor_ip_timeout(cx, self)
    }
    pub fn set_monitor_ip_timeout(self, cx: &Cx, _value: i32) -> Result<()> {
        Err(Fault::not_built("ServerConfiguration.MONITOR_IP_TIMEOUT"))
    }
    pub fn more_shafts_per_better_log(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_more_shafts_per_better_log(cx, self)
    }
    pub fn npc_kill_list(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_npc_kill_list(cx, self)
    }
    pub fn npc_kill_list_lookup_only(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_npc_kill_list_lookup_only(cx, self)
    }
    pub fn npc_kill_messages(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_npc_kill_messages(cx, self)
    }
    pub fn old_pray_xp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_old_pray_xp(cx, self)
    }
    pub fn old_quest_mechanics(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_old_quest_mechanics(cx, self)
    }
    pub fn old_skill_defs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_old_skill_defs(cx, self)
    }
    pub fn openpk_points_to_gp_ratio(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_openpk_points_to_gp_ratio(cx, self)
    }
    pub fn pidless_catching(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_pidless_catching(cx, self)
    }
    pub fn set_pidless_catching(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_pidless_catching(cx, self, _value)
    }
    pub fn player_commands(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_player_commands(cx, self)
    }
    pub fn player_level_limit(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_player_level_limit(cx, self)
    }
    pub fn pride_month(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_pride_month(cx, self)
    }
    pub fn respawn_location_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_respawn_location_x(cx, self)
    }
    pub fn respawn_location_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_respawn_location_y(cx, self)
    }
    pub fn restrict_item_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_restrict_item_id(cx, self)
    }
    pub fn restrict_scenery_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_restrict_scenery_id(cx, self)
    }
    pub fn right_click_bank(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_right_click_bank(cx, self)
    }
    pub fn right_click_trade(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_right_click_trade(cx, self)
    }
    pub fn ring_of_forging_uses(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_ring_of_forging_uses(cx, self)
    }
    pub fn ring_of_recoil_limit(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_ring_of_recoil_limit(cx, self)
    }
    pub fn santa_gives_presents(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_santa_gives_presents(cx, self)
    }
    pub fn scaled_woodcut_xp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_scaled_woodcut_xp(cx, self)
    }
    pub fn server_sided_word_space_filtering(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_server_sided_word_space_filtering(cx, self)
    }
    pub fn set_server_sided_word_space_filtering(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_server_sided_word_space_filtering(
            cx, self, _value,
        )
    }
    pub fn shared_gathering_resources(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_shared_gathering_resources(cx, self)
    }
    pub fn show_tutorial_skip_option(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_show_tutorial_skip_option(cx, self)
    }
    pub fn set_show_tutorial_skip_option(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_show_tutorial_skip_option(cx, self, _value)
    }
    pub fn shuffle_pid_order(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_shuffle_pid_order(cx, self)
    }
    pub fn set_shuffle_pid_order(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_shuffle_pid_order(cx, self, _value)
    }
    pub fn shuffle_pid_order_interval(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_shuffle_pid_order_interval(cx, self)
    }
    pub fn set_shuffle_pid_order_interval(self, cx: &Cx, _value: i32) -> Result<()> {
        crate::eng::api::server_configuration::server_configuration_set_shuffle_pid_order_interval(cx, self, _value)
    }
    pub fn spawn_auction_npcs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_spawn_auction_npcs(cx, self)
    }
    pub fn spawn_iron_man_npcs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_spawn_iron_man_npcs(cx, self)
    }
    pub fn spinach_roll_boosts(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_spinach_roll_boosts(cx, self)
    }
    pub fn ssl_server_cert_path(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server_configuration::server_configuration_ssl_server_cert_path(cx, self)
    }
    pub fn ssl_server_key_path(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server_configuration::server_configuration_ssl_server_key_path(cx, self)
    }
    pub fn stop_skilling_fatigued(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_stop_skilling_fatigued(cx, self)
    }
    pub fn summon_all_player_limit(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_summon_all_player_limit(cx, self)
    }
    pub fn tolerate_bank_pins(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_tolerate_bank_pins(cx, self)
    }
    pub fn uses_pk_mode(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_uses_pk_mode(cx, self)
    }
    pub fn wait_to_reboost(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_wait_to_reboost(cx, self)
    }
    pub fn want_apothecary_qol(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_apothecary_qol(cx, self)
    }
    pub fn want_bank_notes(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_bank_notes(cx, self)
    }
    pub fn want_bank_pins(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_bank_pins(cx, self)
    }
    pub fn want_barter_wormbrains(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_barter_wormbrains(cx, self)
    }
    pub fn want_better_jewelry_crafting(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_better_jewelry_crafting(cx, self)
    }
    pub fn want_blurberry_badge(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_blurberry_badge(cx, self)
    }
    pub fn want_certer_bank_exchange(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_certer_bank_exchange(cx, self)
    }
    pub fn want_chain_legs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_chain_legs(cx, self)
    }
    pub fn want_clans(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_clans(cx, self)
    }
    pub fn want_combat_odyssey(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_combat_odyssey(cx, self)
    }
    pub fn want_corrected_skilling_xp(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_corrected_skilling_xp(cx, self)
    }
    pub fn want_custom_banks(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_custom_banks(cx, self)
    }
    pub fn want_custom_landscape(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_custom_landscape(cx, self)
    }
    pub fn want_custom_leather(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_custom_leather(cx, self)
    }
    pub fn want_custom_quests(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_custom_quests(cx, self)
    }
    pub fn want_custom_sprites(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_custom_sprites(cx, self)
    }
    pub fn want_decanting(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_decanting(cx, self)
    }
    pub fn want_discord_bot(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_discord_bot(cx, self)
    }
    pub fn want_discord_general_logging(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_discord_general_logging(cx, self)
    }
    pub fn want_discord_monitoring_updates(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_discord_monitoring_updates(cx, self)
    }
    pub fn want_equipment_tab(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_equipment_tab(cx, self)
    }
    pub fn want_experience_cap(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_experience_cap(cx, self)
    }
    pub fn want_extended_cats_behavior(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_extended_cats_behavior(cx, self)
    }
    pub fn want_fatigue(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_fatigue(cx, self)
    }
    pub fn want_feature_websockets(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_feature_websockets(cx, self)
    }
    pub fn want_fixed_broken_mechanics(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_fixed_broken_mechanics(cx, self)
    }
    pub fn want_gianne_badge(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_gianne_badge(cx, self)
    }
    pub fn want_global_chat(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_global_chat(cx, self)
    }
    pub fn want_global_friend(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_global_friend(cx, self)
    }
    pub fn want_global_rules_agreement(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_global_rules_agreement(cx, self)
    }
    pub fn want_harvesting(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_harvesting(cx, self)
    }
    pub fn want_leftclick_webs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_leftclick_webs(cx, self)
    }
    pub fn want_missing_guild_greetings(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_missing_guild_greetings(cx, self)
    }
    pub fn want_openpk_points(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_openpk_points(cx, self)
    }
    pub fn want_parties(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_parties(cx, self)
    }
    pub fn want_pets(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_pets(cx, self)
    }
    pub fn want_runecraft(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_runecraft(cx, self)
    }
    pub fn want_skill_menus(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_skill_menus(cx, self)
    }
    pub fn want_woodcutting_guild(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_want_woodcutting_guild(cx, self)
    }
    pub fn on_jagex_tick(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::server_configuration::server_configuration_on_jagex_tick(cx, self)
    }
    pub fn respawn_population(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_respawn_population(cx, self)
    }
    pub fn rock_respawn_percent(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server_configuration::server_configuration_rock_respawn_percent(cx, self)
    }
    pub fn scaled_game_ms(self, cx: &Cx, _default_tick_ms: i64) -> Result<i64> {
        crate::eng::api::server_configuration::server_configuration_scaled_game_ms(cx, self, _default_tick_ms)
    }
}
