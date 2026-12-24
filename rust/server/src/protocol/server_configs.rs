//! The custom client's server configs, opcode 19 (ActionSender.java:797-904): ninety settings in a fixed order, each
//! a byte or a newline-ended string. The same frame answers a config request before login and opens world entry.

use super::out::Out;
use fastrsc_world::config::ServerConfig;
use num_bigint::BigUint;

pub const OPCODE: i32 = 19;

/// `pride_month`: `PRIDE_MONTH` as the boot decided it: the key, and the month of wall time at boot being June
/// (ServerConfiguration.java:756).
pub fn frame(config: &ServerConfig, pride_month: bool, rsa_exponent: &BigUint, rsa_modulus: &BigUint) -> Vec<u8> {
    let g = &config.game;
    let cl = &config.client;
    let cu = &config.custom;
    let b = &config.bank;
    let pa = &config.party;
    let ev = &config.events;
    let steps_per_frame = steps_per_frame(config);
    let mut o = Out::new(OPCODE);
    o.write_string(&g.server_name);
    o.write_string(&g.server_name_welcome);
    o.write_byte(g.player_level_limit);
    o.write_byte(bit(cu.spawn_auction_npcs));
    o.write_byte(bit(cu.spawn_iron_man_npcs));
    o.write_byte(bit(cu.show_floating_nametags));
    o.write_byte(bit(cu.want_clans));
    o.write_byte(bit(cu.want_kill_feed));
    o.write_byte(bit(cl.fog_toggle));
    o.write_byte(bit(cl.ground_item_toggle));
    o.write_byte(bit(cu.auto_message_switch_toggle));
    o.write_byte(bit(cu.batch_progression));
    o.write_byte(bit(cu.side_menu_toggle));
    o.write_byte(bit(cu.inventory_count_toggle));
    o.write_byte(bit(cl.zoom_view_toggle));
    o.write_byte(bit(cl.menu_combat_style_toggle));
    o.write_byte(bit(cl.fightmode_selector_toggle));
    o.write_byte(bit(cl.experience_counter_toggle));
    o.write_byte(bit(cl.experience_drops_toggle));
    o.write_byte(bit(cl.items_on_death_menu));
    o.write_byte(bit(cl.show_roof_toggle));
    o.write_byte(bit(cl.want_hide_ip));
    o.write_byte(bit(cl.want_remember));
    o.write_byte(bit(cu.want_global_chat));
    o.write_byte(bit(cl.want_skill_menus));
    o.write_byte(bit(cl.want_quest_menus));
    o.write_byte(bit(cu.want_experience_elixirs));
    o.write_byte(cu.want_keyboard_shortcuts);
    o.write_byte(bit(b.want_custom_banks));
    o.write_byte(bit(b.want_bank_pins || b.tolerate_bank_pins));
    o.write_byte(bit(b.want_bank_notes));
    o.write_byte(bit(b.want_cert_deposit));
    o.write_byte(bit(cu.custom_firemaking));
    o.write_byte(bit(cu.want_drop_x));
    o.write_byte(bit(cu.want_exp_info));
    o.write_byte(bit(cu.want_woodcutting_guild));
    o.write_byte(bit(cu.want_decanting));
    o.write_byte(bit(b.want_certer_bank_exchange));
    o.write_byte(bit(cu.want_custom_rank_display));
    o.write_byte(bit(b.right_click_bank));
    o.write_byte(bit(cu.fix_overhead_chat));
    o.write_string(&g.welcome_text);
    o.write_byte(bit(g.member_world));
    o.write_byte(bit(g.display_logo_sprite));
    o.write_string(&g.logo_sprite_id);
    o.write_byte(cl.fps);
    o.write_byte(bit(cl.want_email));
    o.write_byte(bit(g.want_registration_limit));
    o.write_byte(bit(cl.allow_resize));
    o.write_byte(bit(cl.lenient_contact_details));
    o.write_byte(bit(g.want_fatigue));
    o.write_byte(bit(cu.want_custom_sprites));
    o.write_byte(bit(cu.player_commands));
    o.write_byte(bit(cu.want_pets));
    o.write_byte(cu.max_walking_speed);
    o.write_byte(bit(cu.show_unidentified_herb_names));
    o.write_byte(bit(cl.want_quest_started_indicator));
    o.write_byte(bit(cu.fishing_spots_depletable));
    o.write_byte(bit(cu.improved_item_object_names));
    o.write_byte(bit(cu.want_runecraft));
    o.write_byte(bit(cu.want_custom_landscape));
    o.write_byte(bit(cu.want_equipment_tab));
    o.write_byte(bit(cu.want_bank_presets));
    o.write_byte(bit(pa.want_parties));
    o.write_byte(bit(cu.mining_rocks_extended));
    o.write_byte(steps_per_frame);
    o.write_byte(bit(cu.want_leftclick_webs));
    o.write_byte(bit(cl.npc_kill_counters));
    o.write_byte(bit(cu.want_custom_ui));
    o.write_byte(bit(cu.want_global_friend));
    o.write_byte(g.character_creation_mode);
    // `(byte)` of a double: its int, at an int's ends when past them, then that int's low byte.
    o.write_byte(g.skilling_exp_rate as i32);
    o.write_byte(bit(cu.want_harvesting));
    o.write_byte(bit(cu.hide_login_box_toggle));
    o.write_byte(bit(cu.want_global_friend));
    o.write_byte(bit(b.right_click_trade));
    o.write_byte(bit(g.features_sleep));
    o.write_byte(bit(ev.want_extended_cats_behavior));
    o.write_byte(bit(b.want_cert_as_notes));
    o.write_byte(bit(cu.want_openpk_points));
    o.write_byte(cu.openpk_points_to_gp_ratio);
    o.write_byte(bit(cu.want_openpk_presets));
    o.write_byte(bit(cl.show_underground_flicker_toggle));
    o.write_byte(bit(cl.disable_minimap_rotation));
    o.write_byte(bit(cl.allow_bearded_ladies));
    o.write_byte(bit(pride_month));
    o.write_string(&rsa_exponent.to_string());
    o.write_string(&rsa_modulus.to_string());
    o.write_byte(bit(cl.ground_item_names));
    o.write_byte(bit(cl.want_nature_rune_protection));
    o.frame()
}

/// The client's C_MOVE_PER_FRAME, the frame's 66th value.
pub fn steps_per_frame(config: &ServerConfig) -> i32 {
    let g = &config.game;
    let tick = if g.want_custom_walk_speed { g.walking_tick } else { g.game_tick };
    round(f64::from(4.0f32 * 640.0f32) / f64::from(tick)) as i32
}

/// `Math.round(double)`: the nearest long, a tie upwards, a value past a long's range the nearest long.
fn round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

fn bit(b: bool) -> i32 {
    i32::from(b)
}
