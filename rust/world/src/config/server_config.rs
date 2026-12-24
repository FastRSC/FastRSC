//! A world's settings, as upstream's `ServerConfiguration.initConfig` reads them from its `.conf` files
//! (`ServerConfiguration.java:376-762`). One field per field upstream assigns, named after that field; `ConfigParser`
//! shows which key feeds each one, and where the key differs from the field's name.
//!
//! Fields upstream never assigns from a key are not here: `DEBUG`, `AVATAR_DIR`, `MESSAGE_PREFIX`, `BAD_SYNTAX_PREFIX`,
//! `CONFIG_DIR`, `START_TIME` and the two network exception lists keep their initialisers
//! (`ServerConfiguration.java:22-363`).

use super::DatabaseType;
use crate::shape::record;

record! {
    /// `config_file` is the file the settings came from, as upstream names it: `local.conf`, the world's conf, or
    /// `"Default values"`.
    pub struct ServerConfig {
        pub config_file: String,
        pub database: Database,
        pub game: Game,
        pub client: Client,
        pub retro: Retro,
        pub custom: Custom,
        pub party: Party,
        pub discord: Discord,
        pub bank: Bank,
        pub kills: Kills,
        pub checks: Checks,
        pub events: Events,
    }
}

record! {
    /// Database and TLS settings (ServerConfiguration.java:391-400).
    pub struct Database {
        pub db_type: DatabaseType,
        pub db_name: String,
        pub db_host: String,
        pub db_user: String,
        pub db_pass: String,
        pub db_table_prefix: String,
        pub ssl_server_cert_path: String,
        pub ssl_server_key_path: String,
    }
}

record! {
    /// World settings (ServerConfiguration.java:403-503).
    pub struct Game {
        pub server_name: String,
        pub server_name_welcome: String,
        pub welcome_text: String,
        pub display_logo_sprite: bool,
        pub logo_sprite_id: String,
        pub game_tick: i32,
        pub walking_tick: i32,
        pub milliseconds_between_casts: i32,
        pub want_custom_walk_speed: bool,
        pub idle_timer: i32,
        pub auto_save: i32,
        pub client_version: i32,
        pub enforce_custom_client_version: bool,
        pub server_port: i32,
        pub ws_server_port: i32,
        pub want_feature_websockets: bool,
        pub max_connections_per_ip: i32,
        pub max_connections_per_second: i32,
        pub max_packets_per_second: i32,
        pub max_logins_per_second: i32,
        pub max_logins_per_server_per_tick: i32,
        pub max_password_guesses_per_five_minutes: i32,
        pub network_flood_ip_ban_minutes: i32,
        pub max_players: i32,
        pub max_players_per_ip: i32,
        pub session_id_sender_timer: i32,
        pub avatar_generator: bool,
        pub member_world: bool,
        pub want_pcap_logging: bool,
        pub want_threading_break_pid_priority: bool,
        pub break_npc_location_cache: bool,
        pub world_number: i32,
        pub player_level_limit: i32,
        pub want_experience_cap: bool,
        pub experience_limit: i32,
        pub combat_exp_rate: f64,
        pub skilling_exp_rate: f64,
        pub wilderness_boost: f64,
        pub skull_boost: f64,
        pub is_double_exp: bool,
        pub npc_respawn_multiplier: f64,
        pub want_registration_limit: bool,
        pub registration_limit_count: i32,
        pub packet_limit: i32,
        pub is_localhost_restricted: bool,
        pub global_message_cooldown: i32,
        pub global_message_total_level_req: i32,
        pub global_message_reading_total_level_req: i32,
        pub want_fatigue: bool,
        pub warn_excessive_captcha_failure: bool,
        pub load_prerendered_sleepwords: bool,
        pub load_special_prerendered_sleepwords: bool,
        pub stop_skilling_fatigued: i32,
        pub aggro_range: i32,
        pub character_creation_mode: i32,
        pub ring_of_recoil_limit: i32,
        pub ring_of_forging_uses: i32,
        pub dwarven_ring_uses: i32,
        pub dwarven_ring_bonus: i32,
        pub location_data: i32,
        pub want_fixed_broken_mechanics: bool,
        pub want_decorated_mod_room: bool,
        pub want_auto_server_shutdown: bool,
        pub restart_hour: i32,
        pub want_reset_event: bool,
        pub based_map_data: i32,
        pub based_config_data: i32,
        pub features_sleep: bool,
        pub restrict_item_id: i32,
        pub restrict_scenery_id: i32,
        pub combat_level_non_melee_mask: i32,
        pub osrs_combat_melee: bool,
        pub osrs_combat_ranged: bool,
        pub santa_gives_presents: bool,
        pub uses_retro_stock_sensitivity: bool,
        pub pidless_catching: bool,
        pub pvm_catching_distance: i32,
        pub pvp_catching_distance: i32,
        pub pvp_reattack_timer: i32,
        pub max_pvp_melee_attack_distance: i32,
        pub baby_mode_level_threshold: i32,
        pub shuffle_pid_order: bool,
        pub shuffle_pid_order_interval: i32,
        pub spell_range_distance: i32,
        pub want_corrected_skilling_xp: bool,
        pub summon_all_player_limit: i32,
        pub server_sided_word_filtering: bool,
        pub server_sided_word_space_filtering: bool,
    }
}

record! {
    /// What the client is told to show (ServerConfiguration.java:506-534).
    pub struct Client {
        pub view_distance: i32,
        pub zoom_view_toggle: bool,
        pub fog_toggle: bool,
        pub ground_item_toggle: bool,
        pub ground_item_names: bool,
        pub want_nature_rune_protection: bool,
        pub menu_combat_style_toggle: bool,
        pub fightmode_selector_toggle: bool,
        pub experience_counter_toggle: bool,
        pub experience_drops_toggle: bool,
        pub items_on_death_menu: bool,
        pub show_roof_toggle: bool,
        pub show_underground_flicker_toggle: bool,
        pub want_skill_menus: bool,
        pub want_quest_menus: bool,
        pub want_quest_started_indicator: bool,
        pub want_hide_ip: bool,
        pub want_remember: bool,
        pub fps: i32,
        pub want_email: bool,
        pub allow_resize: bool,
        pub lenient_contact_details: bool,
        pub char_name_can_contain_mod: bool,
        pub char_name_can_equal_global: bool,
        pub disable_minimap_rotation: bool,
        pub allow_bearded_ladies: bool,
        pub want_bugged_claws_xp: bool,
        pub healstat_on_current_stat: bool,
        pub npc_kill_counters: bool,
    }
}

record! {
    /// Retro features (ServerConfiguration.java:537-571).
    pub struct Retro {
        pub gather_tool_on_scenery: bool,
        pub coin_bank: bool,
        pub influence_instead_qp: bool,
        pub uses_classes: bool,
        pub uses_pk_mode: bool,
        pub arrive_lumbridge: bool,
        pub scaled_woodcut_xp: bool,
        pub old_pray_xp: bool,
        pub divided_good_evil: bool,
        pub lacks_prayers: bool,
        pub has_fear_spell: bool,
        pub wait_to_reboost: bool,
        pub no_level_requirement_wield: bool,
        pub fermented_wine: bool,
        pub old_quest_mechanics: bool,
        pub can_influence_npcs: bool,
        pub no_confirm_trades: bool,
        pub short_max_stacks: bool,
        pub block_use_magic_in_combat: bool,
        pub rapid_cast_spells: bool,
        pub meat_heal_level_dependent: bool,
        pub only_regular_bones: bool,
        pub shared_gathering_resources: bool,
        pub has_player_owned_houses: bool,
        pub spinach_roll_boosts: bool,
        pub old_skill_defs: bool,
        pub wants_kill_stealing: bool,
        pub ranged_gives_xp_hit: bool,
        pub only_basic_runes: bool,
        pub can_offer_untradeables: bool,
        pub can_prospect_fail: bool,
        pub lacks_gold_smithing: bool,
        pub npc_aggro_dont_check_level: bool,
        pub cant_dye_capes: bool,
        pub retro_ranged_damage: bool,
    }
}

record! {
    /// Custom features (ServerConfiguration.java:574-649).
    ///
    /// `global_rules` is the lines of `globalrules.txt`, read only while `want_global_rules_agreement`; empty
    /// otherwise.
    pub struct Custom {
        pub want_custom_sprites: bool,
        pub want_custom_ui: bool,
        pub want_custom_quests: bool,
        pub spawn_auction_npcs: bool,
        pub spawn_iron_man_npcs: bool,
        pub show_floating_nametags: bool,
        pub want_clans: bool,
        pub want_kill_feed: bool,
        pub side_menu_toggle: bool,
        pub inventory_count_toggle: bool,
        pub auto_message_switch_toggle: bool,
        pub hide_login_box_toggle: bool,
        pub batch_progression: bool,
        pub custom_improvements: bool,
        pub show_tutorial_skip_option: bool,
        pub skip_tutorial_gives_items: bool,
        pub want_global_chat: bool,
        pub want_global_friend: bool,
        pub want_global_rules_agreement: bool,
        pub global_rules: Vec<String>,
        pub want_experience_elixirs: bool,
        pub want_keyboard_shortcuts: i32,
        pub want_custom_rank_display: bool,
        pub custom_firemaking: bool,
        pub want_drop_x: bool,
        pub want_exp_info: bool,
        pub want_woodcutting_guild: bool,
        pub want_missing_guild_greetings: bool,
        pub want_decanting: bool,
        pub player_commands: bool,
        pub npc_blocking: i32,
        pub player_blocking: i32,
        pub npc_dont_retreat: bool,
        pub message_full_inventory: bool,
        pub want_pets: bool,
        pub max_walking_speed: i32,
        pub max_ticks_until_full_walking_speed: i32,
        pub show_unidentified_herb_names: bool,
        pub fishing_spots_depletable: bool,
        pub improved_item_object_names: bool,
        pub crystal_key_gives_xp: bool,
        pub looted_chests_stuck: bool,
        pub want_runecraft: bool,
        pub want_harvesting: bool,
        pub want_custom_leather: bool,
        pub want_custom_landscape: bool,
        pub want_equipment_tab: bool,
        pub want_bank_presets: bool,
        pub mining_rocks_extended: bool,
        pub want_new_rare_drop_tables: bool,
        pub want_leftclick_webs: bool,
        pub want_improved_pathfinding: bool,
        pub can_use_cracker_on_self: bool,
        pub fix_overhead_chat: bool,
        pub want_better_jewelry_crafting: bool,
        pub more_shafts_per_better_log: bool,
        pub faster_yohnus: bool,
        pub want_chain_legs: bool,
        pub want_apothecary_qol: bool,
        pub want_ranged_face_player: bool,
        pub want_poison_npcs: bool,
        pub want_openpk_points: bool,
        pub openpk_points_to_gp_ratio: i32,
        pub want_pk_bots: bool,
        pub respawn_location_x: i32,
        pub respawn_location_y: i32,
        pub can_feature_membs: bool,
        pub want_openpk_presets: bool,
        pub form_fitting_chainmail: bool,
        pub want_combat_odyssey: bool,
        pub want_invisible_npcs: bool,
        pub equip_quest_items_without_quests: bool,
        pub want_packet_register: bool,
        pub timed_event_interval: i32,
    }
}

record! {
    /// Party settings (ServerConfiguration.java:652-670).
    pub struct Party {
        pub want_parties: bool,
        pub want_party_xp_share: bool,
        pub party_additional_xp_percent_per_player: f64,
        pub party_distance_percent_decrease: f64,
        pub party_save_xp_for_skiller_percent: f64,
        pub party_share_max_x: i32,
        pub party_share_max_y: i32,
        pub party_share_infinite_range: bool,
        pub party_share_with_same_ip: bool,
        pub party_share_size_algorithm: String,
        pub party_share_distance_algorithm: String,
        pub party_max_size_for_additional_xp: i32,
        pub party_iron_man_can_share: bool,
    }
}

record! {
    /// Discord and monitoring (ServerConfiguration.java:673-703).
    pub struct Discord {
        pub discord_auction_webhook_url: String,
        pub discord_staff_commands_webhook_url: String,
        pub discord_monitoring_webhook_url: String,
        pub discord_report_abuse_webhook_url: String,
        pub discord_naughty_words_webhook_url: String,
        pub discord_general_webhook_url: String,
        pub cross_chat_channel: i64,
        pub want_discord_auction_updates: bool,
        pub want_discord_staff_commands: bool,
        pub want_discord_monitoring_updates: bool,
        pub want_discord_report_abuse_updates: bool,
        pub want_discord_naughty_words_updates: bool,
        pub want_discord_general_logging: bool,
        pub want_discord_bot: bool,
        pub monitor_ip: String,
        pub monitor_online: bool,
        pub monitor_automatic_shutdown: bool,
        pub discord_downtime_reports_milliseconds_down_before_report: i64,
        pub monitor_ip_timeout: i32,
        pub discord_downtime_report_webhook_url: String,
        pub want_discord_downtime_reports: bool,
    }
}

record! {
    /// Bank and shop (ServerConfiguration.java:706-720).
    pub struct Bank {
        pub right_click_bank: bool,
        pub want_custom_banks: bool,
        pub want_bank_pins: bool,
        pub tolerate_bank_pins: bool,
        pub want_bank_notes: bool,
        pub want_cert_deposit: bool,
        pub want_certer_bank_exchange: bool,
        pub want_cert_as_notes: bool,
        pub right_click_trade: bool,
    }
}

record! {
    /// NPC kills and valuable drops (ServerConfiguration.java:723-735).
    ///
    /// `valuable_drops` is the `valuable_drop_items` key split on commas.
    pub struct Kills {
        pub npc_kill_list: bool,
        pub npc_kill_list_lookup_only: bool,
        pub npc_kill_messages: bool,
        pub npc_kill_messages_filter: bool,
        pub npc_kill_messages_npcs: String,
        pub npc_kill_logging: bool,
        pub valuable_drop_messages: bool,
        pub valuable_drop_ratio: f64,
        pub valuable_drop_extras: bool,
        pub valuable_drops: Vec<String>,
    }
}

record! {
    /// Glitch checks (ServerConfiguration.java:738-742).
    pub struct Checks {
        pub strict_check_all: bool,
        pub strict_pdart_check: bool,
        pub strict_pknife_check: bool,
        pub strict_pspear_check: bool,
        pub loose_shallow_water_check: bool,
    }
}

record! {
    /// Custom quests, minigames and events (ServerConfiguration.java:745-759).
    ///
    /// `pride_month` is the `pride_month` key as set. Upstream also requires the month to be June when it parses the
    /// config (`ServerConfiguration.java:756`); that check belongs to the boot, which owns the clock.
    pub struct Events {
        pub want_gianne_badge: bool,
        pub want_blurberry_badge: bool,
        pub want_extended_cats_behavior: bool,
        pub want_barter_wormbrains: bool,
        pub locked_post_quest_regions_accessible: bool,
        pub can_retrieve_post_quest_items: bool,
        pub esters_bunnies_event: bool,
        pub esters_bunnies_stingy_duck: bool,
        pub mice_to_meet_you_event: bool,
        pub want_mice_to_meet_you_no_rats: bool,
        pub death_island: bool,
        pub pride_month: bool,
        pub a_bone_to_pick: bool,
        pub a_lumbridge_carol: bool,
        pub army_of_obscurity: bool,
    }
}
