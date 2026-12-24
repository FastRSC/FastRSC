//! `ServerConfiguration.initConfig` over [`ConfSettings`]: the same keys in the same order, with the same defaults and
//! the same failures.
//!
//! A key that is present must parse, or upstream terminates the server with the message [`ConfigException`] carries
//! (`ServerConfiguration.java:797-849`); since keys are read in upstream's order, the first malformed one is the one
//! reported.
//!
//! - An int is `Integer.parseInt` of the trimmed value: no decimals, no hex, a leading `+` allowed, an empty value
//!   fatal.
//! - A double is `Double.parseDouble`: `1e3`, `NaN` and `2f` all pass.
//! - A boolean is `true` or `false` in any case; anything else is fatal.
//! - A string is taken as it is, `"null"` included.

use std::path::{Path, PathBuf};

use fastrsc_java::{decimal, number, string};

use super::server_config::{Bank, Checks, Client, Custom, Database, Discord, Events, Game, Kills, Party, Retro};
use super::{ConfSettings, ConfigException, DatabaseType, ServerConfig};

/// `EntityList.DEFAULT_CAPACITY`, upstream's default for `max_players`.
pub(crate) const DEFAULT_MAX_PLAYERS: i32 = 2000;

pub struct ConfigParser<'a> {
    settings: &'a ConfSettings,
    dir: PathBuf,
}

impl ConfigParser<'_> {
    /// The config `settings` make, with `dir` as upstream's working directory (where `globalrules.txt` is read from)
    /// and `config_file` as the name the settings came from.
    pub fn parse(settings: &ConfSettings, dir: &Path, config_file: &str) -> Result<ServerConfig, ConfigException> {
        let p = ConfigParser { settings, dir: dir.to_path_buf() };
        Ok(ServerConfig {
            config_file: config_file.to_string(),
            database: p.database()?,
            game: p.game()?,
            client: p.client()?,
            retro: p.retro()?,
            custom: p.custom()?,
            party: p.party()?,
            discord: p.discord()?,
            bank: p.bank()?,
            kills: p.kills()?,
            checks: p.checks()?,
            events: p.events()?,
        })
    }

    fn database(&self) -> Result<Database, ConfigException> {
        let db_type = DatabaseType::resolve(self.read_string("db_type")?.as_deref());
        let db_name = self.read_string("db_name")?.unwrap_or_else(|| "preservation".to_string());
        let db_host = self.read_string("db_host")?.unwrap_or_else(|| "localhost:3306".to_string());
        let db_user = self.read_string("db_user")?.unwrap_or_else(|| "root".to_string());
        let db_pass = self.read_string("db_pass")?.unwrap_or_else(|| "root".to_string());
        let db_table_prefix = self.read_string("db_table_prefix")?.unwrap_or_else(|| "".to_string());
        let ssl_server_cert_path = self.read_string("ssl_server_cert_path")?.unwrap_or_else(|| "".to_string());
        let ssl_server_key_path = self.read_string("ssl_server_key_path")?.unwrap_or_else(|| "".to_string());
        Ok(Database {
            db_type,
            db_name,
            db_host,
            db_user,
            db_pass,
            db_table_prefix,
            ssl_server_cert_path,
            ssl_server_key_path,
        })
    }

    fn game(&self) -> Result<Game, ConfigException> {
        let server_name = self.read_string("server_name")?.unwrap_or_else(|| "Runescape".to_string());
        let server_name_welcome =
            self.read_string("server_name_welcome")?.unwrap_or_else(|| "Runescape Classic".to_string());
        let welcome_text = self
            .read_string("welcome_text")?
            .unwrap_or_else(|| "You need a members account to use this server".to_string());
        let display_logo_sprite = self.read_bool("display_logo_sprite")?.unwrap_or(true);
        let logo_sprite_id = self.read_string("logo_sprite_id")?.unwrap_or_else(|| "2010".to_string());
        let game_tick = self.read_int("game_tick")?.unwrap_or(640);
        let walking_tick = self.read_int("walking_tick")?.unwrap_or(640);
        // The confs set milliseconds_between_spells, which nothing reads.
        let milliseconds_between_casts =
            self.read_int("milliseconds_between_casts")?.unwrap_or(game_tick.wrapping_mul(3).wrapping_sub(20));
        let want_custom_walk_speed = self.read_bool("want_custom_walking_speed")?.unwrap_or(false);
        let idle_timer = self.read_int("idle_timer")?.unwrap_or(300000);
        let auto_save = self.read_int("auto_save")?.unwrap_or(30000);
        let client_version = self.read_int("client_version")?.unwrap_or(10009);
        let enforce_custom_client_version = self.read_bool("enforce_custom_client_version")?.unwrap_or(true);
        let server_port = self.read_int("server_port")?.unwrap_or(43594);
        let ws_server_port = self.read_int("ws_server_port")?.unwrap_or(43494);
        let mut want_feature_websockets = self.read_bool("want_feature_websockets")?.unwrap_or(true);
        if ws_server_port == server_port {
            // ServerConfiguration.java:419-425: one port never serves both.
            want_feature_websockets = false;
        }
        let max_connections_per_ip = self.read_int("max_connections_per_ip")?.unwrap_or(20);
        let max_connections_per_second = self.read_int("max_connections_per_second")?.unwrap_or(20);
        let max_packets_per_second = self.read_int("max_packets_per_second")?.unwrap_or(100);
        let max_logins_per_second = self.read_int("max_logins_per_second")?.unwrap_or(2);
        let max_logins_per_server_per_tick = self.read_int("max_logins_per_server_per_tick")?.unwrap_or(5);
        let max_password_guesses_per_five_minutes =
            self.read_int("max_password_guesses_per_five_minutes")?.unwrap_or(10);
        let network_flood_ip_ban_minutes = self.read_int("network_flood_ip_ban_minutes")?.unwrap_or(5);
        // Read into locals and dropped (ServerConfiguration.java:433-434), so only a malformed value matters.
        self.read_int("suspicious_player_ip_ban_minutes")?;
        self.read_string("server_location")?;
        let max_players = self.read_int("max_players")?.unwrap_or(DEFAULT_MAX_PLAYERS);
        let max_players_per_ip = self.read_int("max_players_per_ip")?.unwrap_or(10);
        let session_id_sender_timer = self.read_int("session_id_sender_timer")?.unwrap_or(640);
        let avatar_generator = self.read_bool("avatar_generator")?.unwrap_or(false);
        let member_world = self.read_bool("member_world")?.unwrap_or(true);
        let want_pcap_logging = self.read_bool("want_pcap_logging")?.unwrap_or(false);
        let want_threading_break_pid_priority = self.read_bool("want_threading__break_pid_priority")?.unwrap_or(false);
        let break_npc_location_cache = self.read_bool("break_npc_location_cache")?.unwrap_or(false);
        let world_number = self.read_int("world_number")?.unwrap_or(1);
        let player_level_limit = self.read_int("player_level_limit")?.unwrap_or(99);
        let want_experience_cap = self.read_bool("want_experience_cap")?.unwrap_or(false);
        let experience_limit = self.read_int("experience_limit")?.unwrap_or(-1);
        let combat_exp_rate = self.read_double("combat_exp_rate")?.unwrap_or(1.0);
        let skilling_exp_rate = self.read_double("skilling_exp_rate")?.unwrap_or(1.0);
        let wilderness_boost = self.read_double("wilderness_boost")?.unwrap_or(0.0);
        let skull_boost = self.read_double("skull_boost")?.unwrap_or(0.0);
        let is_double_exp = self.read_bool("double_exp")?.unwrap_or(false);
        let npc_respawn_multiplier = self.read_double("npc_respawn_multiplier")?.unwrap_or(1.0);
        let want_registration_limit = self.read_bool("want_registration_limit")?.unwrap_or(false);
        let registration_limit_count = self.read_int("registration_limit_count")?.unwrap_or(2);
        let packet_limit = self.read_int("packet_limit")?.unwrap_or(100);
        let is_localhost_restricted = self.read_bool("is_localhost_restricted")?.unwrap_or(true);
        let global_message_cooldown = self.read_int("global_message_cooldown")?.unwrap_or(0);
        let global_message_total_level_req = self.read_int("global_message_total_level_req")?.unwrap_or(0);
        let global_message_reading_total_level_req =
            self.read_int("global_message_reading_total_level_req")?.unwrap_or(0);
        // Read into locals and dropped (ServerConfiguration.java:460-461).
        self.read_int("connection_limit")?;
        self.read_int("connection_timeout")?;
        let want_fatigue = self.read_bool("want_fatigue")?.unwrap_or(true);
        let warn_excessive_captcha_failure = self.read_bool("warn_excessive_captcha_failure")?.unwrap_or(true);
        let load_prerendered_sleepwords = self.read_bool("load_prerendered_sleepwords")?.unwrap_or(true);
        let load_special_prerendered_sleepwords =
            self.read_bool("load_special_prerendered_sleepwords")?.unwrap_or(true);
        let stop_skilling_fatigued = self.read_int("stop_skilling_fatigued")?.unwrap_or(1);
        let aggro_range = self.read_int("aggro_range")?.unwrap_or(1);
        let character_creation_mode = self.read_int("character_creation_mode")?.unwrap_or(0);
        let ring_of_recoil_limit = self.read_int("ring_of_recoil_limit")?.unwrap_or(40);
        let ring_of_forging_uses = self.read_int("ring_of_forging_uses")?.unwrap_or(75);
        let dwarven_ring_uses = self.read_int("dwarven_ring_uses")?.unwrap_or(29);
        let dwarven_ring_bonus = self.read_int("dwarven_ring_bonus")?.unwrap_or(3);
        let location_data = self.read_int("location_data")?.unwrap_or(0);
        let want_fixed_broken_mechanics = self.read_bool("want_fixed_broken_mechanics")?.unwrap_or(false);
        let want_decorated_mod_room = self.read_bool("want_decorated_mod_room")?.unwrap_or(false);
        let want_auto_server_shutdown = self.read_bool("want_auto_server_shutdown")?.unwrap_or(false);
        let restart_hour = self.read_int("restart_hour")?.unwrap_or(7);
        let want_reset_event = self.read_bool("want_reset_event")?.unwrap_or(false);
        let based_map_data = self.read_int("based_map_data")?.unwrap_or(100);
        let based_config_data = self.read_int("based_config_data")?.unwrap_or(85);
        let features_sleep = self.read_bool("features_sleep")?.unwrap_or(true);
        let restrict_item_id = self.read_int("restrict_item_id")?.unwrap_or(1289);
        let restrict_scenery_id = self.read_int("restrict_scenery_id")?.unwrap_or(1188);
        let combat_level_non_melee_mask = self.read_int("combat_level_non_melee_mask")?.unwrap_or(7);
        let osrs_combat_melee = self.read_bool("osrs_combat_melee")?.unwrap_or(false);
        let osrs_combat_ranged = self.read_bool("osrs_combat_ranged")?.unwrap_or(false);
        let santa_gives_presents = self.read_bool("santa_gives_presents")?.unwrap_or(false);
        let uses_retro_stock_sensitivity = self.read_bool("uses_retro_stock_sensitivity")?.unwrap_or(false);
        let pidless_catching = self.read_bool("pidless_catching")?.unwrap_or(false);
        let pvm_catching_distance = self.read_int("pvm_catching_distance")?.unwrap_or(1);
        let pvp_catching_distance = self.read_int("pvp_catching_distance")?.unwrap_or(1);
        let pvp_reattack_timer = self.read_int("pvp_reattack_timer")?.unwrap_or(5);
        let max_pvp_melee_attack_distance = self.read_int("max_pvp_melee_attack_distance")?.unwrap_or(2);
        let baby_mode_level_threshold = self.read_int("baby_mode_level_threshold")?.unwrap_or(0);
        let shuffle_pid_order = self.read_bool("shuffle_pid_order")?.unwrap_or(true);
        let shuffle_pid_order_interval = self.read_int("shuffle_pid_order_interval")?.unwrap_or(500);
        let spell_range_distance = self.read_int("spell_range_distance")?.unwrap_or(4);
        let want_corrected_skilling_xp = self.read_bool("want_corrected_skilling_xp")?.unwrap_or(false);
        let summon_all_player_limit = self.read_int("summon_all_player_limit")?.unwrap_or(15);
        let server_sided_word_filtering = self.read_bool("server_sided_word_filtering")?.unwrap_or(true);
        let server_sided_word_space_filtering = self.read_bool("server_sided_word_space_filtering")?.unwrap_or(false);
        Ok(Game {
            server_name,
            server_name_welcome,
            welcome_text,
            display_logo_sprite,
            logo_sprite_id,
            game_tick,
            walking_tick,
            milliseconds_between_casts,
            want_custom_walk_speed,
            idle_timer,
            auto_save,
            client_version,
            enforce_custom_client_version,
            server_port,
            ws_server_port,
            want_feature_websockets,
            max_connections_per_ip,
            max_connections_per_second,
            max_packets_per_second,
            max_logins_per_second,
            max_logins_per_server_per_tick,
            max_password_guesses_per_five_minutes,
            network_flood_ip_ban_minutes,
            max_players,
            max_players_per_ip,
            session_id_sender_timer,
            avatar_generator,
            member_world,
            want_pcap_logging,
            want_threading_break_pid_priority,
            break_npc_location_cache,
            world_number,
            player_level_limit,
            want_experience_cap,
            experience_limit,
            combat_exp_rate,
            skilling_exp_rate,
            wilderness_boost,
            skull_boost,
            is_double_exp,
            npc_respawn_multiplier,
            want_registration_limit,
            registration_limit_count,
            packet_limit,
            is_localhost_restricted,
            global_message_cooldown,
            global_message_total_level_req,
            global_message_reading_total_level_req,
            want_fatigue,
            warn_excessive_captcha_failure,
            load_prerendered_sleepwords,
            load_special_prerendered_sleepwords,
            stop_skilling_fatigued,
            aggro_range,
            character_creation_mode,
            ring_of_recoil_limit,
            ring_of_forging_uses,
            dwarven_ring_uses,
            dwarven_ring_bonus,
            location_data,
            want_fixed_broken_mechanics,
            want_decorated_mod_room,
            want_auto_server_shutdown,
            restart_hour,
            want_reset_event,
            based_map_data,
            based_config_data,
            features_sleep,
            restrict_item_id,
            restrict_scenery_id,
            combat_level_non_melee_mask,
            osrs_combat_melee,
            osrs_combat_ranged,
            santa_gives_presents,
            uses_retro_stock_sensitivity,
            pidless_catching,
            pvm_catching_distance,
            pvp_catching_distance,
            pvp_reattack_timer,
            max_pvp_melee_attack_distance,
            baby_mode_level_threshold,
            shuffle_pid_order,
            shuffle_pid_order_interval,
            spell_range_distance,
            want_corrected_skilling_xp,
            summon_all_player_limit,
            server_sided_word_filtering,
            server_sided_word_space_filtering,
        })
    }

    fn client(&self) -> Result<Client, ConfigException> {
        let view_distance = self.read_int("view_distance")?.unwrap_or(2);
        let zoom_view_toggle = self.read_bool("zoom_view_toggle")?.unwrap_or(false);
        let fog_toggle = self.read_bool("fog_toggle")?.unwrap_or(false);
        let ground_item_toggle = self.read_bool("ground_item_toggle")?.unwrap_or(false);
        let ground_item_names = self.read_bool("ground_item_names")?.unwrap_or(false);
        let want_nature_rune_protection = self.read_bool("want_nature_rune_protection")?.unwrap_or(true);
        let menu_combat_style_toggle = self.read_bool("menu_combat_style_toggle")?.unwrap_or(false);
        let fightmode_selector_toggle = self.read_bool("fightmode_selector_toggle")?.unwrap_or(false);
        let experience_counter_toggle = self.read_bool("experience_counter_toggle")?.unwrap_or(false);
        let experience_drops_toggle = self.read_bool("experience_drops_toggle")?.unwrap_or(false);
        let items_on_death_menu = self.read_bool("items_on_death_menu")?.unwrap_or(false);
        let show_roof_toggle = self.read_bool("show_roof_toggle")?.unwrap_or(false);
        let show_underground_flicker_toggle = self.read_bool("show_underground_flicker_toggle")?.unwrap_or(false);
        let want_skill_menus = self.read_bool("want_skill_menus")?.unwrap_or(false);
        let want_quest_menus = self.read_bool("want_quest_menus")?.unwrap_or(false);
        let want_quest_started_indicator = self.read_bool("want_quest_started_indicator")?.unwrap_or(false);
        let want_hide_ip = self.read_bool("want_hide_ip")?.unwrap_or(false);
        let want_remember = self.read_bool("want_remember")?.unwrap_or(false);
        let fps = self.read_int("client_fps")?.unwrap_or(50);
        let want_email = self.read_bool("want_email")?.unwrap_or(false);
        let allow_resize = self.read_bool("allow_resize")?.unwrap_or(false);
        let lenient_contact_details = self.read_bool("lenient_contact_details")?.unwrap_or(false);
        let char_name_can_contain_mod = self.read_bool("char_name_can_contain_mod")?.unwrap_or(false);
        let char_name_can_equal_global = self.read_bool("char_name_can_equal_global")?.unwrap_or(false);
        let disable_minimap_rotation = self.read_bool("disable_minimap_rotation")?.unwrap_or(true);
        let allow_bearded_ladies = self.read_bool("allow_bearded_ladies")?.unwrap_or(false);
        let want_bugged_claws_xp = self.read_bool("want_bugged_claws_xp")?.unwrap_or(true);
        let healstat_on_current_stat = self.read_bool("healstat_on_current_stat")?.unwrap_or(false);
        let npc_kill_counters = self.read_bool("npc_kill_counters")?.unwrap_or(false);
        Ok(Client {
            view_distance,
            zoom_view_toggle,
            fog_toggle,
            ground_item_toggle,
            ground_item_names,
            want_nature_rune_protection,
            menu_combat_style_toggle,
            fightmode_selector_toggle,
            experience_counter_toggle,
            experience_drops_toggle,
            items_on_death_menu,
            show_roof_toggle,
            show_underground_flicker_toggle,
            want_skill_menus,
            want_quest_menus,
            want_quest_started_indicator,
            want_hide_ip,
            want_remember,
            fps,
            want_email,
            allow_resize,
            lenient_contact_details,
            char_name_can_contain_mod,
            char_name_can_equal_global,
            disable_minimap_rotation,
            allow_bearded_ladies,
            want_bugged_claws_xp,
            healstat_on_current_stat,
            npc_kill_counters,
        })
    }

    fn retro(&self) -> Result<Retro, ConfigException> {
        let gather_tool_on_scenery = self.read_bool("gather_tool_on_scenery")?.unwrap_or(false);
        let coin_bank = self.read_bool("coin_bank")?.unwrap_or(false);
        let influence_instead_qp = self.read_bool("influence_instead_qp")?.unwrap_or(false);
        let uses_classes = self.read_bool("uses_classes")?.unwrap_or(false);
        let uses_pk_mode = self.read_bool("uses_pk_mode")?.unwrap_or(false);
        let arrive_lumbridge = self.read_bool("arrive_lumbridge")?.unwrap_or(false);
        let scaled_woodcut_xp = self.read_bool("scaled_woodcut_xp")?.unwrap_or(false);
        let old_pray_xp = self.read_bool("old_pray_xp")?.unwrap_or(false);
        let divided_good_evil = self.read_bool("divided_good_evil")?.unwrap_or(false);
        let lacks_prayers = self.read_bool("lacks_prayers")?.unwrap_or(false);
        let has_fear_spell = self.read_bool("has_fear_spell")?.unwrap_or(false);
        let wait_to_reboost = self.read_bool("wait_to_reboost")?.unwrap_or(false);
        let no_level_requirement_wield = self.read_bool("no_level_requirement_wield")?.unwrap_or(false);
        let fermented_wine = self.read_bool("fermented_wine")?.unwrap_or(false);
        let old_quest_mechanics = self.read_bool("old_quest_mechanics")?.unwrap_or(false);
        let can_influence_npcs = self.read_bool("can_influence_npcs")?.unwrap_or(false);
        let no_confirm_trades = self.read_bool("no_confirm_trades")?.unwrap_or(false);
        let short_max_stacks = self.read_bool("short_max_stacks")?.unwrap_or(false);
        let block_use_magic_in_combat = self.read_bool("block_use_magic_in_combat")?.unwrap_or(false);
        let rapid_cast_spells = self.read_bool("rapid_cast_spells")?.unwrap_or(false);
        let meat_heal_level_dependent = self.read_bool("meat_heal_level_dependent")?.unwrap_or(false);
        let only_regular_bones = self.read_bool("only_regular_bones")?.unwrap_or(false);
        let shared_gathering_resources = self.read_bool("shared_gathering_resources")?.unwrap_or(false);
        let has_player_owned_houses = self.read_bool("has_player_owned_houses")?.unwrap_or(false);
        let spinach_roll_boosts = self.read_bool("spinach_roll_boosts")?.unwrap_or(false);
        let old_skill_defs = self.read_bool("old_skill_defs")?.unwrap_or(false);
        let wants_kill_stealing = self.read_bool("wants_kill_stealing")?.unwrap_or(false);
        let ranged_gives_xp_hit = self.read_bool("ranged_gives_xp_hit")?.unwrap_or(false);
        let only_basic_runes = self.read_bool("only_basic_runes")?.unwrap_or(false);
        let can_offer_untradeables = self.read_bool("can_offer_untradeables")?.unwrap_or(false);
        let can_prospect_fail = self.read_bool("can_prospect_fail")?.unwrap_or(false);
        let lacks_gold_smithing = self.read_bool("lacks_gold_smithing")?.unwrap_or(false);
        let npc_aggro_dont_check_level = self.read_bool("npc_aggro_dont_check_level")?.unwrap_or(false);
        let cant_dye_capes = self.read_bool("cant_dye_capes")?.unwrap_or(false);
        let retro_ranged_damage = self.read_bool("retro_ranged_damage")?.unwrap_or(false);
        Ok(Retro {
            gather_tool_on_scenery,
            coin_bank,
            influence_instead_qp,
            uses_classes,
            uses_pk_mode,
            arrive_lumbridge,
            scaled_woodcut_xp,
            old_pray_xp,
            divided_good_evil,
            lacks_prayers,
            has_fear_spell,
            wait_to_reboost,
            no_level_requirement_wield,
            fermented_wine,
            old_quest_mechanics,
            can_influence_npcs,
            no_confirm_trades,
            short_max_stacks,
            block_use_magic_in_combat,
            rapid_cast_spells,
            meat_heal_level_dependent,
            only_regular_bones,
            shared_gathering_resources,
            has_player_owned_houses,
            spinach_roll_boosts,
            old_skill_defs,
            wants_kill_stealing,
            ranged_gives_xp_hit,
            only_basic_runes,
            can_offer_untradeables,
            can_prospect_fail,
            lacks_gold_smithing,
            npc_aggro_dont_check_level,
            cant_dye_capes,
            retro_ranged_damage,
        })
    }

    fn custom(&self) -> Result<Custom, ConfigException> {
        let want_custom_sprites = self.read_bool("custom_sprites")?.unwrap_or(false);
        let want_custom_ui = self.read_bool("want_custom_ui")?.unwrap_or(false);
        let want_custom_quests = self.read_bool("want_custom_quests")?.unwrap_or(false);
        let spawn_auction_npcs = self.read_bool("spawn_auction_npcs")?.unwrap_or(false);
        let spawn_iron_man_npcs = self.read_bool("spawn_iron_man_npcs")?.unwrap_or(false);
        let show_floating_nametags = self.read_bool("show_floating_nametags")?.unwrap_or(false);
        let want_clans = self.read_bool("want_clans")?.unwrap_or(false);
        let want_kill_feed = self.read_bool("want_kill_feed")?.unwrap_or(false);
        let side_menu_toggle = self.read_bool("side_menu_toggle")?.unwrap_or(false);
        let inventory_count_toggle = self.read_bool("inventory_count_toggle")?.unwrap_or(false);
        let auto_message_switch_toggle = self.read_bool("auto_message_switch_toggle")?.unwrap_or(false);
        let hide_login_box_toggle = self.read_bool("hide_login_box_toggle")?.unwrap_or(false);
        let batch_progression = self.read_bool("batch_progression")?.unwrap_or(false);
        let custom_improvements = self.read_bool("custom_improvements")?.unwrap_or(false);
        let show_tutorial_skip_option = self.read_bool("show_tutorial_skip_option")?.unwrap_or(true);
        let skip_tutorial_gives_items = self.read_bool("skip_tutorial_gives_items")?.unwrap_or(false);
        let want_global_chat = self.read_bool("want_global_chat")?.unwrap_or(false);
        let want_global_friend = self.read_bool("want_global_friend")?.unwrap_or(false);
        let mut want_global_rules_agreement = self.read_bool("want_global_rules_agreement")?.unwrap_or(false);
        let mut global_rules = Vec::new();
        if want_global_rules_agreement {
            // ServerConfiguration.java:862-885: an unreadable file turns the agreement off.
            match read_lines(&self.dir.join("globalrules.txt")) {
                Ok(lines) => global_rules = lines,
                Err(_) => want_global_rules_agreement = false,
            }
        }
        let want_experience_elixirs = self.read_bool("want_experience_elixirs")?.unwrap_or(false);
        let want_keyboard_shortcuts = self.read_int("want_keyboard_shortcuts")?.unwrap_or(0);
        let want_custom_rank_display = self.read_bool("want_custom_rank_display")?.unwrap_or(false);
        let custom_firemaking = self.read_bool("custom_firemaking")?.unwrap_or(false);
        let want_drop_x = self.read_bool("want_drop_x")?.unwrap_or(false);
        let want_exp_info = self.read_bool("want_exp_info")?.unwrap_or(false);
        let want_woodcutting_guild = self.read_bool("want_woodcutting_guild")?.unwrap_or(false);
        let want_missing_guild_greetings = self.read_bool("want_missing_guild_greetings")?.unwrap_or(false);
        let want_decanting = self.read_bool("want_decanting")?.unwrap_or(false);
        let player_commands = self.read_bool("player_commands")?.unwrap_or(false);
        let npc_blocking = self.read_int("npc_blocking")?.unwrap_or(2);
        let player_blocking = self.read_int("player_blocking")?.unwrap_or(1);
        let npc_dont_retreat = self.read_bool("npc_dont_retreat")?.unwrap_or(false);
        let message_full_inventory = self.read_bool("message_full_inventory")?.unwrap_or(false);
        let want_pets = self.read_bool("want_pets")?.unwrap_or(false);
        let max_walking_speed = self.read_int("max_walking_speed")?.unwrap_or(1);
        let max_ticks_until_full_walking_speed = self.read_int("max_ticks_until_full_walking_speed")?.unwrap_or(0);
        let show_unidentified_herb_names = self.read_bool("show_unidentified_herb_names")?.unwrap_or(false);
        let fishing_spots_depletable = self.read_bool("fishing_spots_depletable")?.unwrap_or(false);
        let improved_item_object_names = self.read_bool("improved_item_object_names")?.unwrap_or(false);
        let crystal_key_gives_xp = self.read_bool("crystal_key_gives_xp")?.unwrap_or(false);
        let looted_chests_stuck = self.read_bool("looted_chests_stuck")?.unwrap_or(false);
        let want_runecraft = self.read_bool("want_runecraft")?.unwrap_or(false);
        let want_harvesting = self.read_bool("want_harvesting")?.unwrap_or(false);
        let want_custom_leather = self.read_bool("want_custom_leather")?.unwrap_or(false);
        let want_custom_landscape = self.read_bool("custom_landscape")?.unwrap_or(false);
        let want_equipment_tab = self.read_bool("want_equipment_tab")?.unwrap_or(false);
        let want_bank_presets = self.read_bool("want_bank_presets")?.unwrap_or(false);
        let mining_rocks_extended = self.read_bool("mining_rocks_extended")?.unwrap_or(false);
        let want_new_rare_drop_tables = self.read_bool("want_new_rare_drop_tables")?.unwrap_or(false);
        let want_leftclick_webs = self.read_bool("want_leftclick_webs")?.unwrap_or(false);
        let want_improved_pathfinding = self.read_bool("want_improved_pathfinding")?.unwrap_or(false);
        let can_use_cracker_on_self = self.read_bool("can_use_cracker_on_self")?.unwrap_or(false);
        let fix_overhead_chat = self.read_bool("fix_overhead_chat")?.unwrap_or(false);
        let want_better_jewelry_crafting = self.read_bool("want_better_jewelry_crafting")?.unwrap_or(false);
        let more_shafts_per_better_log = self.read_bool("more_shafts_per_better_log")?.unwrap_or(false);
        let faster_yohnus = self.read_bool("faster_yohnus")?.unwrap_or(false);
        let want_chain_legs = self.read_bool("want_chain_legs")?.unwrap_or(false);
        let want_apothecary_qol = self.read_bool("want_apothecary_qol")?.unwrap_or(false);
        let want_ranged_face_player = self.read_bool("want_ranged_face_player")?.unwrap_or(false);
        let want_poison_npcs = self.read_bool("want_poison_npcs")?.unwrap_or(false);
        let want_openpk_points = self.read_bool("want_openpk_points")?.unwrap_or(false);
        let openpk_points_to_gp_ratio = self.read_int("openpk_points_to_gp_ratio")?.unwrap_or(1);
        let want_pk_bots = self.read_bool("want_pk_bots")?.unwrap_or(false);
        let respawn_location_x = self.read_int("respawn_location_x")?.unwrap_or(120);
        let respawn_location_y = self.read_int("respawn_location_y")?.unwrap_or(648);
        let can_feature_membs = self.read_bool("can_feature_membs")?.unwrap_or(true);
        let want_openpk_presets = self.read_bool("want_openpk_presets")?.unwrap_or(false);
        let form_fitting_chainmail = self.read_bool("form_fitting_chainmail")?.unwrap_or(false);
        let want_combat_odyssey = self.read_bool("want_combat_odyssey")?.unwrap_or(false);
        let want_invisible_npcs = self.read_bool("want_invisible_npcs")?.unwrap_or(false);
        let equip_quest_items_without_quests = self.read_bool("equip_quest_items_without_quests")?.unwrap_or(false);
        let want_packet_register = self.read_bool("want_packet_register")?.unwrap_or(true);
        // The confs set timed_events_interval, which nothing reads.
        let timed_event_interval = self.read_int("timed_event_interval")?.unwrap_or(30000);
        Ok(Custom {
            want_custom_sprites,
            want_custom_ui,
            want_custom_quests,
            spawn_auction_npcs,
            spawn_iron_man_npcs,
            show_floating_nametags,
            want_clans,
            want_kill_feed,
            side_menu_toggle,
            inventory_count_toggle,
            auto_message_switch_toggle,
            hide_login_box_toggle,
            batch_progression,
            custom_improvements,
            show_tutorial_skip_option,
            skip_tutorial_gives_items,
            want_global_chat,
            want_global_friend,
            want_global_rules_agreement,
            global_rules,
            want_experience_elixirs,
            want_keyboard_shortcuts,
            want_custom_rank_display,
            custom_firemaking,
            want_drop_x,
            want_exp_info,
            want_woodcutting_guild,
            want_missing_guild_greetings,
            want_decanting,
            player_commands,
            npc_blocking,
            player_blocking,
            npc_dont_retreat,
            message_full_inventory,
            want_pets,
            max_walking_speed,
            max_ticks_until_full_walking_speed,
            show_unidentified_herb_names,
            fishing_spots_depletable,
            improved_item_object_names,
            crystal_key_gives_xp,
            looted_chests_stuck,
            want_runecraft,
            want_harvesting,
            want_custom_leather,
            want_custom_landscape,
            want_equipment_tab,
            want_bank_presets,
            mining_rocks_extended,
            want_new_rare_drop_tables,
            want_leftclick_webs,
            want_improved_pathfinding,
            can_use_cracker_on_self,
            fix_overhead_chat,
            want_better_jewelry_crafting,
            more_shafts_per_better_log,
            faster_yohnus,
            want_chain_legs,
            want_apothecary_qol,
            want_ranged_face_player,
            want_poison_npcs,
            want_openpk_points,
            openpk_points_to_gp_ratio,
            want_pk_bots,
            respawn_location_x,
            respawn_location_y,
            can_feature_membs,
            want_openpk_presets,
            form_fitting_chainmail,
            want_combat_odyssey,
            want_invisible_npcs,
            equip_quest_items_without_quests,
            want_packet_register,
            timed_event_interval,
        })
    }

    fn party(&self) -> Result<Party, ConfigException> {
        let want_parties = self.read_bool("want_parties")?.unwrap_or(false);
        let want_party_xp_share = self.read_bool("want_party_xp_share")?.unwrap_or(false);
        let party_additional_xp_percent_per_player =
            self.read_double("party_additional_xp_percent_per_player")?.unwrap_or(0.1);
        let party_distance_percent_decrease = self.read_double("party_distance_percent_decrease")?.unwrap_or(0.05);
        let party_save_xp_for_skiller_percent = self.read_double("party_save_xp_for_skiller_percent")?.unwrap_or(0.1);
        let party_share_max_x = self.read_int("party_share_max_x")?.unwrap_or(20);
        let party_share_max_y = self.read_int("party_share_max_y")?.unwrap_or(20);
        let party_share_infinite_range = self.read_bool("party_share_infinite_range")?.unwrap_or(false);
        let party_share_with_same_ip = self.read_bool("party_share_with_same_ip")?.unwrap_or(false);
        let party_share_size_algorithm =
            self.read_string("party_share_size_algorithm")?.unwrap_or_else(|| "exponential".to_string());
        let party_share_distance_algorithm =
            self.read_string("party_share_distance_algorithm")?.unwrap_or_else(|| "exponential".to_string());
        let party_max_size_for_additional_xp = self.read_int("party_max_size_for_additional_xp")?.unwrap_or(1000);
        let party_iron_man_can_share = self.read_bool("party_iron_man_can_share")?.unwrap_or(false);
        Ok(Party {
            want_parties,
            want_party_xp_share,
            party_additional_xp_percent_per_player,
            party_distance_percent_decrease,
            party_save_xp_for_skiller_percent,
            party_share_max_x,
            party_share_max_y,
            party_share_infinite_range,
            party_share_with_same_ip,
            party_share_size_algorithm,
            party_share_distance_algorithm,
            party_max_size_for_additional_xp,
            party_iron_man_can_share,
        })
    }

    fn discord(&self) -> Result<Discord, ConfigException> {
        let discord_auction_webhook_url =
            self.read_string("discord_auction_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let discord_staff_commands_webhook_url =
            self.read_string("discord_staff_commands_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let discord_monitoring_webhook_url =
            self.read_string("discord_monitoring_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let discord_report_abuse_webhook_url =
            self.read_string("discord_report_abuse_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let discord_naughty_words_webhook_url =
            self.read_string("discord_naughty_words_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let discord_general_webhook_url =
            self.read_string("discord_general_webhook_url")?.unwrap_or_else(|| "null".to_string());
        // A long field read as an int: a channel id past 2^31 stops the server (ServerConfiguration.java:679).
        let cross_chat_channel = i64::from(self.read_int("cross_chat_channel")?.unwrap_or(0));
        let want_discord_auction_updates =
            self.read_bool("want_discord_auction_updates")?.unwrap_or(false) && discord_auction_webhook_url != "null";
        let want_discord_staff_commands = self.read_bool("want_discord_staff_commands")?.unwrap_or(false)
            && discord_staff_commands_webhook_url != "null";
        let want_discord_monitoring_updates = self.read_bool("want_discord_monitoring_updates")?.unwrap_or(false)
            && discord_monitoring_webhook_url != "null";
        let want_discord_report_abuse_updates = self.read_bool("want_discord_report_abuse_updates")?.unwrap_or(false)
            && discord_report_abuse_webhook_url != "null";
        let want_discord_naughty_words_updates = self.read_bool("want_discord_naughty_words_updates")?.unwrap_or(false)
            && discord_naughty_words_webhook_url != "null";
        let want_discord_general_logging =
            self.read_bool("want_discord_general_logging")?.unwrap_or(false) && discord_general_webhook_url != "null";
        let want_discord_bot = self.read_bool("want_discord_bot")?.unwrap_or(false) && cross_chat_channel != 0;
        let monitor_ip = self.read_string("monitor_ip")?.unwrap_or_else(|| "localhost".to_string());
        let monitor_online = self.read_bool("monitor_online")?.unwrap_or(false);
        let monitor_automatic_shutdown = self.read_bool("monitor_automatic_shutdown")?.unwrap_or(false);
        let discord_downtime_reports_milliseconds_down_before_report =
            i64::from(self.read_int("discord_downtime_reports_milliseconds_down_before_report")?.unwrap_or(1000));
        let monitor_ip_timeout = self.read_int("monitor_ip_timeout")?.unwrap_or(100);
        let discord_downtime_report_webhook_url =
            self.read_string("discord_downtime_report_webhook_url")?.unwrap_or_else(|| "null".to_string());
        let want_discord_downtime_reports = self.read_bool("want_discord_downtime_reports")?.unwrap_or(false)
            && discord_downtime_report_webhook_url != "null";
        Ok(Discord {
            discord_auction_webhook_url,
            discord_staff_commands_webhook_url,
            discord_monitoring_webhook_url,
            discord_report_abuse_webhook_url,
            discord_naughty_words_webhook_url,
            discord_general_webhook_url,
            cross_chat_channel,
            want_discord_auction_updates,
            want_discord_staff_commands,
            want_discord_monitoring_updates,
            want_discord_report_abuse_updates,
            want_discord_naughty_words_updates,
            want_discord_general_logging,
            want_discord_bot,
            monitor_ip,
            monitor_online,
            monitor_automatic_shutdown,
            discord_downtime_reports_milliseconds_down_before_report,
            monitor_ip_timeout,
            discord_downtime_report_webhook_url,
            want_discord_downtime_reports,
        })
    }

    fn bank(&self) -> Result<Bank, ConfigException> {
        let right_click_bank = self.read_bool("right_click_bank")?.unwrap_or(false);
        let want_custom_banks = self.read_bool("want_custom_banks")?.unwrap_or(false);
        let want_bank_pins = self.read_bool("want_bank_pins")?.unwrap_or(false);
        let mut tolerate_bank_pins = self.read_bool("tolerate_bank_pins")?.unwrap_or(false);
        if want_bank_pins && tolerate_bank_pins {
            // ServerConfiguration.java:710-713
            tolerate_bank_pins = false;
        }
        let want_bank_notes = self.read_bool("want_bank_notes")?.unwrap_or(false);
        let want_cert_deposit = self.read_bool("want_cert_deposit")?.unwrap_or(false);
        let want_certer_bank_exchange = self.read_bool("want_certer_bank_exchange")?.unwrap_or(false);
        let want_cert_as_notes = self.read_bool("want_cert_as_notes")?.unwrap_or(false);
        let right_click_trade = self.read_bool("right_click_trade")?.unwrap_or(false);
        Ok(Bank {
            right_click_bank,
            want_custom_banks,
            want_bank_pins,
            tolerate_bank_pins,
            want_bank_notes,
            want_cert_deposit,
            want_certer_bank_exchange,
            want_cert_as_notes,
            right_click_trade,
        })
    }

    fn kills(&self) -> Result<Kills, ConfigException> {
        let npc_kill_list = self.read_bool("npc_kill_list")?.unwrap_or(false);
        let npc_kill_list_lookup_only = self.read_bool("npc_kill_list_lookup_only")?.unwrap_or(false);
        let npc_kill_messages = self.read_bool("npc_kill_messages")?.unwrap_or(false);
        let npc_kill_messages_filter = self.read_bool("npc_kill_messages_filter")?.unwrap_or(false);
        let npc_kill_messages_npcs =
            self.read_string("npc_kill_messages_npcs")?.unwrap_or_else(|| "King Black Dragon,Black Dragon".to_string());
        let npc_kill_logging = self.read_bool("npc_kill_logging")?.unwrap_or(true);
        let valuable_drop_messages = self.read_bool("valuable_drop_messages")?.unwrap_or(false);
        let valuable_drop_ratio = self.read_double("valuable_drop_ratio")?.unwrap_or(0.0);
        let valuable_drop_extras = self.read_bool("valuable_drop_extras")?.unwrap_or(false);
        let valuable_drop_items = self
            .read_string("valuable_drop_items")?
            .unwrap_or_else(|| "Half of a key,Half Dragon Square Shield".to_string());
        let valuable_drops = string::split(&valuable_drop_items, ',').into_iter().map(str::to_string).collect();
        Ok(Kills {
            npc_kill_list,
            npc_kill_list_lookup_only,
            npc_kill_messages,
            npc_kill_messages_filter,
            npc_kill_messages_npcs,
            npc_kill_logging,
            valuable_drop_messages,
            valuable_drop_ratio,
            valuable_drop_extras,
            valuable_drops,
        })
    }

    fn checks(&self) -> Result<Checks, ConfigException> {
        let strict_check_all = self.read_bool("strict_check_all")?.unwrap_or(true);
        let strict_pdart_check = self.read_bool("strict_pdart_check")?.unwrap_or(true);
        let strict_pknife_check = self.read_bool("strict_pknife_check")?.unwrap_or(true);
        let strict_pspear_check = self.read_bool("strict_pspear_check")?.unwrap_or(true);
        let loose_shallow_water_check = self.read_bool("loose_shallow_water_check")?.unwrap_or(false);
        Ok(Checks {
            strict_check_all,
            strict_pdart_check,
            strict_pknife_check,
            strict_pspear_check,
            loose_shallow_water_check,
        })
    }

    fn events(&self) -> Result<Events, ConfigException> {
        let want_gianne_badge = self.read_bool("want_gianne_badge")?.unwrap_or(false);
        let want_blurberry_badge = self.read_bool("want_blurberry_badge")?.unwrap_or(false);
        let want_extended_cats_behavior = self.read_bool("want_extended_cats_behavior")?.unwrap_or(false);
        let want_barter_wormbrains = self.read_bool("want_barter_wormbrains")?.unwrap_or(false);
        let locked_post_quest_regions_accessible =
            self.read_bool("locked_post_quest_regions_accessible")?.unwrap_or(false);
        let can_retrieve_post_quest_items = self.read_bool("can_retrieve_post_quest_items")?.unwrap_or(false);
        let esters_bunnies_event = self.read_bool("esters_bunnies")?.unwrap_or(false);
        let esters_bunnies_stingy_duck = self.read_bool("esters_bunnies_stingy_duck")?.unwrap_or(false);
        let mice_to_meet_you_event = self.read_bool("mice_to_meet_you")?.unwrap_or(false);
        let want_mice_to_meet_you_no_rats = self.read_bool("mice_to_meet_you_no_rats")?.unwrap_or(false);
        let death_island = self.read_bool("death_island")?.unwrap_or(false);
        let pride_month = self.read_bool("pride_month")?.unwrap_or(false);
        let a_bone_to_pick = self.read_bool("a_bone_to_pick")?.unwrap_or(false);
        let a_lumbridge_carol = self.read_bool("a_lumbridge_carol")?.unwrap_or(false);
        let army_of_obscurity = self.read_bool("army_of_obscurity")?.unwrap_or(false);
        Ok(Events {
            want_gianne_badge,
            want_blurberry_badge,
            want_extended_cats_behavior,
            want_barter_wormbrains,
            locked_post_quest_regions_accessible,
            can_retrieve_post_quest_items,
            esters_bunnies_event,
            esters_bunnies_stingy_duck,
            mice_to_meet_you_event,
            want_mice_to_meet_you_no_rats,
            death_island,
            pride_month,
            a_bone_to_pick,
            a_lumbridge_carol,
            army_of_obscurity,
        })
    }

    fn read_int(&self, key: &str) -> Result<Option<i32>, ConfigException> {
        let Some(value) = self.settings.get(key) else { return Ok(None) };
        match number::parse_int(value, 10) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Err(ConfigException::new(format!(
                "Error reading value for key \"{key}\" {}. Should be an integer. Terminating server.",
                number::parse_message(value, 10)
            ))),
        }
    }

    fn read_double(&self, key: &str) -> Result<Option<f64>, ConfigException> {
        let Some(value) = self.settings.get(key) else { return Ok(None) };
        match decimal::parse_double(value) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Err(ConfigException::new(format!(
                "Error reading value for key \"{key}\" {}. Should be a double. Terminating server.",
                decimal::parse_message(value)
            ))),
        }
    }

    fn read_bool(&self, key: &str) -> Result<Option<bool>, ConfigException> {
        let Some(v) = self.settings.get(key) else { return Ok(None) };
        if string::compare_to_ignore_case(v, "true") == 0 || string::compare_to_ignore_case(v, "false") == 0 {
            return Ok(Some(string::equals_ignore_case(v, "true")));
        }
        Err(ConfigException::new(format!(
            "Error reading value for key \"{key}\" for input string \"{v}.\" Should be true or false. Terminating server."
        )))
    }

    fn read_string(&self, key: &str) -> Result<Option<String>, ConfigException> {
        Ok(self.settings.get(key).map(str::to_string))
    }
}

/// `BufferedReader.readLine` over a `FileReader`: the platform charset, bad bytes replaced.
fn read_lines(file: &Path) -> std::io::Result<Vec<String>> {
    let bytes = std::fs::read(file)?;
    Ok(string::lines(&String::from_utf8_lossy(&bytes)).into_iter().map(str::to_string).collect())
}
