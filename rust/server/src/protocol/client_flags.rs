//! The flags of a world's config that the custom client draws and sends by, as its config packet
//! ([`super::server_configs`]) gives them to it, by the names the site's stock game GUI reads them by (web/frontend's
//! `ClientFlags`).

use super::server_configs;
use fastrsc_world::config::ServerConfig;

/// A flag's value: a boolean, a number or the server's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flag {
    Bool(bool),
    Int(i32),
    Text(String),
}

impl From<bool> for Flag {
    fn from(v: bool) -> Flag {
        Flag::Bool(v)
    }
}

impl From<i32> for Flag {
    fn from(v: i32) -> Flag {
        Flag::Int(v)
    }
}

impl From<String> for Flag {
    fn from(v: String) -> Flag {
        Flag::Text(v)
    }
}

/// The flags, in the GUI's order: booleans, numbers and the server's name.
pub fn of(c: &ServerConfig) -> Vec<(&'static str, Flag)> {
    vec![
        ("equipmentTab", c.custom.want_equipment_tab.into()),
        ("certAsNotes", c.bank.want_cert_as_notes.into()),
        ("expInfo", c.custom.want_exp_info.into()),
        ("fatigue", c.game.want_fatigue.into()),
        ("runecraft", c.custom.want_runecraft.into()),
        ("harvesting", c.custom.want_harvesting.into()),
        ("levelLimit", c.game.player_level_limit.into()),
        ("questStartedIndicator", c.client.want_quest_started_indicator.into()),
        ("featuresSleep", c.game.features_sleep.into()),
        ("dropX", c.custom.want_drop_x.into()),
        ("bankNotes", c.bank.want_bank_notes.into()),
        ("customBanks", c.bank.want_custom_banks.into()),
        ("membersWorld", c.game.member_world.into()),
        ("customLandscape", c.custom.want_custom_landscape.into()),
        ("rightClickBank", c.bank.right_click_bank.into()),
        ("rightClickTrade", c.bank.right_click_trade.into()),
        ("spawnAuctionNpcs", c.custom.spawn_auction_npcs.into()),
        ("openpkPoints", c.custom.want_openpk_points.into()),
        ("improvedItemObjectNames", c.custom.improved_item_object_names.into()),
        ("leftclickWebs", c.custom.want_leftclick_webs.into()),
        ("batchProgression", c.custom.batch_progression.into()),
        ("clans", c.custom.want_clans.into()),
        ("keyboardShortcuts", c.custom.want_keyboard_shortcuts.into()),
        ("sideMenuToggle", c.custom.side_menu_toggle.into()),
        ("authenticSettings", authentic_settings(c).into()),
        ("fps", c.client.fps.into()),
        ("movePerFrame", server_configs::steps_per_frame(c).into()),
        ("customRankDisplay", c.custom.want_custom_rank_display.into()),
        ("serverName", c.game.server_name.clone().into()),
        // The custom options panel's rows (PacketHandler.java:1240-1326).
        ("customUi", c.custom.want_custom_ui.into()),
        ("experienceDropsToggle", c.client.experience_drops_toggle.into()),
        ("npcKillCounters", c.client.npc_kill_counters.into()),
        ("showRoofToggle", c.client.show_roof_toggle.into()),
        ("fogToggle", c.client.fog_toggle.into()),
        ("undergroundFlickerToggle", c.client.show_underground_flicker_toggle.into()),
        ("groundItemToggle", c.client.ground_item_toggle.into()),
        ("groundItemNames", c.client.ground_item_names.into()),
        ("autoMessageSwitchToggle", c.custom.auto_message_switch_toggle.into()),
        ("killFeed", c.custom.want_kill_feed.into()),
        ("combatStyleToggle", c.client.menu_combat_style_toggle.into()),
        ("fightmodeSelectorToggle", c.client.fightmode_selector_toggle.into()),
        ("experienceCounterToggle", c.client.experience_counter_toggle.into()),
        ("inventoryCountToggle", c.custom.inventory_count_toggle.into()),
        ("hideLoginBox", c.custom.hide_login_box_toggle.into()),
        ("floatingNametags", c.custom.show_floating_nametags.into()),
        ("natureRuneProtection", c.client.want_nature_rune_protection.into()),
        ("globalFriend", c.custom.want_global_friend.into()),
        ("globalChat", c.custom.want_global_chat.into()),
        ("playerCommands", c.custom.player_commands.into()),
        ("parties", c.party.want_parties.into()),
    ]
}

/// The client's authenticSettings from the flags the config packet sends (PacketHandler.java:1329-1341), but for
/// isAndroid(), which the page's touch is.
pub fn authentic_settings(c: &ServerConfig) -> bool {
    let cl = &c.client;
    let cu = &c.custom;
    !(cu.want_clans
        || cu.want_kill_feed
        || cl.fog_toggle
        || cl.ground_item_toggle
        || cu.auto_message_switch_toggle
        || cu.batch_progression
        || cu.side_menu_toggle
        || cu.inventory_count_toggle
        || cl.menu_combat_style_toggle
        || cl.show_underground_flicker_toggle
        || cl.fightmode_selector_toggle
        || cl.show_roof_toggle
        || cl.experience_counter_toggle
        || cu.want_global_chat
        || cl.experience_drops_toggle
        || cl.items_on_death_menu
        || cu.hide_login_box_toggle
        || cu.want_global_friend
        || cl.ground_item_names
        || cl.want_nature_rune_protection)
}

/// [`of`] as a JSON object.
pub fn json(c: &ServerConfig) -> String {
    let mut out = String::from("{");
    for (key, v) in of(c) {
        if out.len() > 1 {
            out.push(',');
        }
        out.push('"');
        out.push_str(key);
        out.push_str("\":");
        match v {
            Flag::Text(text) => {
                out.push('"');
                for ch in text.chars() {
                    if ch == '"' || ch == '\\' {
                        out.push('\\');
                    }
                    out.push(if (ch as u32) < 0x20 { ' ' } else { ch });
                }
                out.push('"');
            }
            Flag::Bool(b) => out.push_str(if b { "true" } else { "false" }),
            Flag::Int(i) => out.push_str(&i.to_string()),
        }
    }
    out.push('}');
    out
}
