//! `ServerConfiguration`: upstream's config fields as content reads them, each the world's own
//! (`fastrsc_world::config::ServerConfig`) under upstream's name. A field content's commands set in play is the
//! engine's value of it, which the engine reads.

use crate::api::server_configuration::ServerConfiguration;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Arr;

const MESSAGE_PREFIX: &str = "@gre@System message:@whi@ ";

/// Jagex's tick, 640 ms.
const JAGEX_TICK: i32 = 640;

pub(crate) fn handle() -> ServerConfiguration {
    ServerConfiguration(handles::make(Tag::Config, 0))
}

fn config(this: ServerConfiguration) -> Result<()> {
    if handles::is(this.0, Tag::Config) { Ok(()) } else { Err(Fault::null()) }
}

/// Reference ServerConfiguration.java:58-60: upstream's 640 ms waits on the duration tick's scale.
pub fn server_configuration_scaled_game_ms(cx: &Cx, this: ServerConfiguration, default_tick_ms: i64) -> Result<i64> {
    config(this)?;
    Ok(world(cx, |w| {
        default_tick_ms.wrapping_mul(i64::from(w.config.game.game_tick)).wrapping_div(i64::from(w.duration_tick))
    }))
}

pub fn server_configuration_on_jagex_tick(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.duration_tick == JAGEX_TICK))
}

pub fn server_configuration_respawn_population(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.respawn_population))
}

pub fn server_configuration_rock_respawn_percent(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.rock_respawn_percent))
}

pub fn server_configuration_message_prefix(_cx: &Cx, this: ServerConfiguration) -> Result<Option<String>> {
    config(this)?;
    Ok(Some(MESSAGE_PREFIX.to_string()))
}

pub fn server_configuration_bad_syntax_prefix(_cx: &Cx, this: ServerConfiguration) -> Result<Option<String>> {
    config(this)?;
    Ok(Some(format!("{MESSAGE_PREFIX} Invalid Syntax: ::")))
}

/// ServerConfiguration.java:22: no key sets it.
pub fn server_configuration_debug(_cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(false)
}

/// ServerConfiguration.java:593-595, 862-885: the file's lines while the agreement is on, else null.
pub fn server_configuration_global_rules(cx: &Cx, this: ServerConfiguration) -> Result<Option<Arr<String>>> {
    config(this)?;
    Ok(world(cx, |w| {
        w.config.custom.want_global_rules_agreement.then(|| Arr::from_vec(w.config.custom.global_rules.clone()))
    }))
}

pub fn server_configuration_shuffle_pid_order(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.shuffle_pid_order))
}

pub fn server_configuration_set_shuffle_pid_order(cx: &Cx, this: ServerConfiguration, value: bool) -> Result<()> {
    config(this)?;
    world(cx, |w| w.shuffle_pid_order = value);
    Ok(())
}

pub fn server_configuration_shuffle_pid_order_interval(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.shuffle_pid_order_interval))
}

pub fn server_configuration_set_shuffle_pid_order_interval(
    cx: &Cx,
    this: ServerConfiguration,
    value: i32,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.shuffle_pid_order_interval = value);
    Ok(())
}

pub fn server_configuration_pidless_catching(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.pidless_catching))
}

pub fn server_configuration_set_pidless_catching(cx: &Cx, this: ServerConfiguration, value: bool) -> Result<()> {
    config(this)?;
    world(cx, |w| w.pidless_catching = value);
    Ok(())
}

pub fn server_configuration_max_connections_per_ip(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.max_connections_per_ip))
}

pub fn server_configuration_set_max_connections_per_ip(cx: &Cx, this: ServerConfiguration, value: i32) -> Result<()> {
    config(this)?;
    world(cx, |w| w.max_connections_per_ip = value);
    Ok(())
}

pub fn server_configuration_max_connections_per_second(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.max_connections_per_second))
}

pub fn server_configuration_set_max_connections_per_second(
    cx: &Cx,
    this: ServerConfiguration,
    value: i32,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.max_connections_per_second = value);
    Ok(())
}

pub fn server_configuration_baby_mode_level_threshold(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.social.baby_mode_level_threshold(&w.config)))
}

pub fn server_configuration_set_baby_mode_level_threshold(
    cx: &Cx,
    this: ServerConfiguration,
    value: i32,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.social.baby_mode_level_threshold = Some(value));
    Ok(())
}

pub fn server_configuration_global_message_cooldown(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.social.global_message_cooldown(&w.config)))
}

pub fn server_configuration_set_global_message_cooldown(cx: &Cx, this: ServerConfiguration, value: i32) -> Result<()> {
    config(this)?;
    world(cx, |w| w.social.global_message_cooldown = Some(value));
    Ok(())
}

pub fn server_configuration_global_message_total_level_req(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.social.global_message_total_level_req(&w.config)))
}

pub fn server_configuration_set_global_message_total_level_req(
    cx: &Cx,
    this: ServerConfiguration,
    value: i32,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.social.global_message_total_level_req = Some(value));
    Ok(())
}

pub fn server_configuration_army_of_obscurity(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.army_of_obscurity))
}

pub fn server_configuration_a_bone_to_pick(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.a_bone_to_pick))
}

pub fn server_configuration_a_lumbridge_carol(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.a_lumbridge_carol))
}

pub fn server_configuration_based_config_data(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.based_config_data))
}

pub fn server_configuration_based_map_data(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.based_map_data))
}

pub fn server_configuration_batch_progression(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.batch_progression))
}

pub fn server_configuration_cant_dye_capes(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.cant_dye_capes))
}

pub fn server_configuration_can_feature_membs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.can_feature_membs))
}

pub fn server_configuration_can_prospect_fail(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.can_prospect_fail))
}

pub fn server_configuration_can_retrieve_post_quest_items(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.can_retrieve_post_quest_items))
}

pub fn server_configuration_can_use_cracker_on_self(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.can_use_cracker_on_self))
}

pub fn server_configuration_coin_bank(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.coin_bank))
}

pub fn server_configuration_crystal_key_gives_xp(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.crystal_key_gives_xp))
}

pub fn server_configuration_custom_firemaking(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.custom_firemaking))
}

pub fn server_configuration_custom_improvements(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.custom_improvements))
}

pub fn server_configuration_death_island(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.death_island))
}

pub fn server_configuration_discord_downtime_reports_milliseconds_down_before_report(
    cx: &Cx,
    this: ServerConfiguration,
) -> Result<i64> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.discord_downtime_reports_milliseconds_down_before_report))
}

pub fn server_configuration_divided_good_evil(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.divided_good_evil))
}

pub fn server_configuration_dwarven_ring_bonus(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.dwarven_ring_bonus))
}

pub fn server_configuration_dwarven_ring_uses(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.dwarven_ring_uses))
}

pub fn server_configuration_esters_bunnies_event(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.esters_bunnies_event))
}

pub fn server_configuration_esters_bunnies_stingy_duck(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.esters_bunnies_stingy_duck))
}

pub fn server_configuration_experience_limit(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.experience_limit))
}

pub fn server_configuration_faster_yohnus(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.faster_yohnus))
}

pub fn server_configuration_features_sleep(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.features_sleep))
}

pub fn server_configuration_fermented_wine(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.fermented_wine))
}

pub fn server_configuration_fishing_spots_depletable(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.fishing_spots_depletable))
}

pub fn server_configuration_game_tick(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.game_tick))
}

pub fn server_configuration_gather_tool_on_scenery(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.gather_tool_on_scenery))
}

pub fn server_configuration_global_message_reading_total_level_req(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.global_message_reading_total_level_req))
}

pub fn server_configuration_has_player_owned_houses(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.has_player_owned_houses))
}

pub fn server_configuration_improved_item_object_names(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.improved_item_object_names))
}

pub fn server_configuration_influence_instead_qp(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.influence_instead_qp))
}

pub fn server_configuration_lacks_gold_smithing(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.lacks_gold_smithing))
}

pub fn server_configuration_lacks_prayers(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.lacks_prayers))
}

pub fn server_configuration_locked_post_quest_regions_accessible(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.locked_post_quest_regions_accessible))
}

pub fn server_configuration_loose_shallow_water_check(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.checks.loose_shallow_water_check))
}

pub fn server_configuration_looted_chests_stuck(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.looted_chests_stuck))
}

pub fn server_configuration_max_players_per_ip(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.max_players_per_ip))
}

pub fn server_configuration_set_max_players_per_ip(cx: &Cx, this: ServerConfiguration, value: i32) -> Result<()> {
    config(this)?;
    world(cx, |w| w.max_players_per_ip = value);
    Ok(())
}

pub fn server_configuration_member_world(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.member_world))
}

pub fn server_configuration_mice_to_meet_you_event(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.mice_to_meet_you_event))
}

pub fn server_configuration_mining_rocks_extended(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.mining_rocks_extended))
}

pub fn server_configuration_monitor_automatic_shutdown(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.monitor_automatic_shutdown))
}

pub fn server_configuration_monitor_ip(cx: &Cx, this: ServerConfiguration) -> Result<Option<String>> {
    config(this)?;
    Ok(world(cx, |w| Some(w.config.discord.monitor_ip.clone())))
}

pub fn server_configuration_monitor_ip_timeout(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.monitor_ip_timeout))
}

pub fn server_configuration_more_shafts_per_better_log(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.more_shafts_per_better_log))
}

pub fn server_configuration_npc_kill_list(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.kills.npc_kill_list))
}

pub fn server_configuration_npc_kill_list_lookup_only(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.kills.npc_kill_list_lookup_only))
}

pub fn server_configuration_npc_kill_messages(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.kills.npc_kill_messages))
}

pub fn server_configuration_old_pray_xp(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.old_pray_xp))
}

pub fn server_configuration_old_quest_mechanics(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.old_quest_mechanics))
}

pub fn server_configuration_old_skill_defs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.old_skill_defs))
}

pub fn server_configuration_openpk_points_to_gp_ratio(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.openpk_points_to_gp_ratio))
}

pub fn server_configuration_player_commands(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.player_commands))
}

pub fn server_configuration_player_level_limit(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.player_level_limit))
}

pub fn server_configuration_respawn_location_x(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.respawn_location_x))
}

pub fn server_configuration_respawn_location_y(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.respawn_location_y))
}

pub fn server_configuration_restrict_item_id(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.restrict_item_id))
}

pub fn server_configuration_restrict_scenery_id(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.restrict_scenery_id))
}

pub fn server_configuration_right_click_bank(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.right_click_bank))
}

pub fn server_configuration_right_click_trade(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.right_click_trade))
}

pub fn server_configuration_ring_of_forging_uses(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.ring_of_forging_uses))
}

pub fn server_configuration_ring_of_recoil_limit(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.ring_of_recoil_limit))
}

pub fn server_configuration_santa_gives_presents(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.santa_gives_presents))
}

pub fn server_configuration_scaled_woodcut_xp(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.scaled_woodcut_xp))
}

pub fn server_configuration_server_sided_word_space_filtering(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.social.word_filter.space_filtering.unwrap_or(w.config.game.server_sided_word_space_filtering)))
}

pub fn server_configuration_set_server_sided_word_space_filtering(
    cx: &Cx,
    this: ServerConfiguration,
    value: bool,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.social.word_filter.space_filtering = Some(value));
    Ok(())
}

pub fn server_configuration_shared_gathering_resources(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.shared_gathering_resources))
}

pub fn server_configuration_show_tutorial_skip_option(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.show_tutorial_skip_option))
}

pub fn server_configuration_set_show_tutorial_skip_option(
    cx: &Cx,
    this: ServerConfiguration,
    value: bool,
) -> Result<()> {
    config(this)?;
    world(cx, |w| w.show_tutorial_skip_option = value);
    Ok(())
}

pub fn server_configuration_spawn_auction_npcs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.spawn_auction_npcs))
}

pub fn server_configuration_spawn_iron_man_npcs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.spawn_iron_man_npcs))
}

pub fn server_configuration_spinach_roll_boosts(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.spinach_roll_boosts))
}

pub fn server_configuration_ssl_server_cert_path(cx: &Cx, this: ServerConfiguration) -> Result<Option<String>> {
    config(this)?;
    Ok(world(cx, |w| Some(w.config.database.ssl_server_cert_path.clone())))
}

pub fn server_configuration_ssl_server_key_path(cx: &Cx, this: ServerConfiguration) -> Result<Option<String>> {
    config(this)?;
    Ok(world(cx, |w| Some(w.config.database.ssl_server_key_path.clone())))
}

pub fn server_configuration_stop_skilling_fatigued(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.stop_skilling_fatigued))
}

pub fn server_configuration_summon_all_player_limit(cx: &Cx, this: ServerConfiguration) -> Result<i32> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.summon_all_player_limit))
}

pub fn server_configuration_tolerate_bank_pins(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.tolerate_bank_pins))
}

pub fn server_configuration_uses_pk_mode(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.uses_pk_mode))
}

pub fn server_configuration_wait_to_reboost(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.retro.wait_to_reboost))
}

/// `PRIDE_MONTH` (ServerConfiguration.java:756): the key, and the month of wall time at boot being June, as the boot
/// decided it for the client's config frame.
pub fn server_configuration_pride_month(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.pride_month))
}

pub fn server_configuration_want_apothecary_qol(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_apothecary_qol))
}

pub fn server_configuration_want_bank_notes(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.want_bank_notes))
}

pub fn server_configuration_want_bank_pins(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.want_bank_pins))
}

pub fn server_configuration_want_barter_wormbrains(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.want_barter_wormbrains))
}

pub fn server_configuration_want_better_jewelry_crafting(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_better_jewelry_crafting))
}

pub fn server_configuration_want_blurberry_badge(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.want_blurberry_badge))
}

pub fn server_configuration_want_certer_bank_exchange(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.want_certer_bank_exchange))
}

pub fn server_configuration_want_chain_legs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_chain_legs))
}

pub fn server_configuration_want_clans(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_clans))
}

pub fn server_configuration_want_combat_odyssey(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_combat_odyssey))
}

pub fn server_configuration_want_corrected_skilling_xp(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.want_corrected_skilling_xp))
}

pub fn server_configuration_want_custom_banks(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.bank.want_custom_banks))
}

pub fn server_configuration_want_custom_landscape(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_custom_landscape))
}

pub fn server_configuration_want_custom_leather(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_custom_leather))
}

pub fn server_configuration_want_custom_quests(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_custom_quests))
}

pub fn server_configuration_want_custom_sprites(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_custom_sprites))
}

pub fn server_configuration_want_decanting(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_decanting))
}

pub fn server_configuration_want_discord_bot(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.want_discord_bot))
}

pub fn server_configuration_want_discord_general_logging(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.want_discord_general_logging))
}

pub fn server_configuration_want_discord_monitoring_updates(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.discord.want_discord_monitoring_updates))
}

pub fn server_configuration_want_equipment_tab(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_equipment_tab))
}

pub fn server_configuration_want_experience_cap(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.want_experience_cap))
}

pub fn server_configuration_want_extended_cats_behavior(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.want_extended_cats_behavior))
}

pub fn server_configuration_want_fatigue(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.want_fatigue))
}

pub fn server_configuration_want_feature_websockets(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.want_feature_websockets))
}

pub fn server_configuration_want_fixed_broken_mechanics(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.game.want_fixed_broken_mechanics))
}

pub fn server_configuration_want_gianne_badge(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.events.want_gianne_badge))
}

pub fn server_configuration_want_global_chat(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_global_chat))
}

pub fn server_configuration_want_global_friend(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_global_friend))
}

pub fn server_configuration_want_global_rules_agreement(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_global_rules_agreement))
}

pub fn server_configuration_want_harvesting(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_harvesting))
}

pub fn server_configuration_want_leftclick_webs(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_leftclick_webs))
}

pub fn server_configuration_want_missing_guild_greetings(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_missing_guild_greetings))
}

pub fn server_configuration_want_openpk_points(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_openpk_points))
}

pub fn server_configuration_want_parties(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.party.want_parties))
}

pub fn server_configuration_want_pets(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_pets))
}

pub fn server_configuration_want_runecraft(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_runecraft))
}

pub fn server_configuration_want_skill_menus(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.client.want_skill_menus))
}

pub fn server_configuration_want_woodcutting_guild(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.config.custom.want_woodcutting_guild))
}

/// `LOCKSTEP` (ServerConfiguration.java:69): the server's setting.
pub fn server_configuration_lockstep(cx: &Cx, this: ServerConfiguration) -> Result<bool> {
    config(this)?;
    Ok(world(cx, |w| w.lockstep))
}
