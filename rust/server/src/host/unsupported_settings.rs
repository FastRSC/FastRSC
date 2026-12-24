//! The settings a live world is refused for.

use fastrsc_world::config::ServerConfig;
use fastrsc_world::config::server_config::Discord;
use std::path::Path;

/// Every unsupported setting `config` asks for, as the lines a boot refuses with; empty for a conf it supports. A
/// live world is refused each; a host that drives its worlds (tests, replays) is refused only `max_walking_speed`
/// and the Discord bot, as the world is made.
pub fn refusals(config: &ServerConfig, data_root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let c = &config.custom;
    if config.game.want_reset_event {
        out.push(
            "want_reset_event: true is unsupported: this server has no hourly scenery reset \
             (HourlyResetEvent.java:33-73)"
                .to_string(),
        );
    }
    if c.want_experience_elixirs {
        out.push(
            "want_experience_elixirs: true is unsupported: this server has no experience elixirs \
             (ActionSender.java:2127)"
                .to_string(),
        );
    }
    if c.want_improved_pathfinding {
        out.push(
            "want_improved_pathfinding: true is unsupported: this server has no A* chase for aggressive NPCs \
             (NpcBehavior.java:181-237)"
                .to_string(),
        );
    }
    if c.skip_tutorial_gives_items {
        out.push(
            "skip_tutorial_gives_items: true is unsupported: this server gives no tutorial items on a skip \
             (Player.java:4121-4123)"
                .to_string(),
        );
    }
    if c.want_custom_sprites && c.form_fitting_chainmail && !c.want_equipment_tab {
        out.push(
            "form_fitting_chainmail: true with custom_sprites and without want_equipment_tab is unsupported: this \
             server fits chainmail only on the equipment tab (Equipment.java:161-322)"
                .to_string(),
        );
    }
    if c.want_custom_sprites && !c.want_openpk_points && !c.want_custom_quests {
        out.push(
            "custom_sprites: true without want_custom_quests or want_openpk_points is unsupported: the King Black \
             Dragon's custom rare table is filled only with custom quests (NpcDrops.java:62-66), and upstream's kill \
             of it throws without the table (Npc.java:389-393, :512)"
                .to_string(),
        );
    }
    out.extend(max_walking_speed(config));
    out.extend(discord_bot(&config.discord, &config.game.server_name, data_root));
    out
}

/// `max_walking_speed` above 1 refused, else none.
pub fn max_walking_speed(config: &ServerConfig) -> Option<String> {
    let speed = config.custom.max_walking_speed;
    (speed > 1)
        .then(|| format!("max_walking_speed: {speed} is unsupported: this server moves a player one tile a tick"))
}

/// The Discord bot refused, else none: `want_discord_bot` with a cross-chat channel and the token file
/// `<server name>.tok` in the data root, where upstream starts the bot (DiscordService.java:69-99). Without the file
/// upstream logs that it cannot start one and goes on, as this server does.
pub fn discord_bot(discord: &Discord, server_name: &str, data_root: &Path) -> Option<String> {
    let token = format!("{server_name}.tok");
    (discord.want_discord_bot && data_root.join(&token).exists()).then(|| {
        format!("want_discord_bot: true with the token file {token} is unsupported: this server runs no Discord bot")
    })
}
