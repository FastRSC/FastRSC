package fastrsc.server;

import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * The settings of upstream's this server does not support, each refused by name where a world would boot with it rather
 * than at the first player to reach it. A live boot refuses every one before any world boots ({@link LiveCheck}). A
 * host that drives its worlds (tests, replays) is refused only {@code max_walking_speed} and the Discord bot, as the
 * world is made: a recorded corpus boots {@code skip_tutorial_gives_items} without ever skipping, and the paths behind
 * the others stop its tick as an {@link Unreachable} guard should a replay take one.
 */
public final class UnsupportedSettings {

    private UnsupportedSettings() {}

    /** Every unsupported setting {@code config} asks for, as the lines a boot refuses with; empty for a conf it supports. */
    public static List<String> refusals(ServerConfig config, Path dataRoot) {
        List<String> out = new ArrayList<>();
        ServerConfig.Custom c = config.custom();
        if (config.game().wantResetEvent()) {
            out.add("want_reset_event: true is unsupported: this server has no hourly scenery reset (HourlyResetEvent.java:33-73)");
        }
        if (c.wantExperienceElixirs()) {
            out.add("want_experience_elixirs: true is unsupported: this server has no experience elixirs (ActionSender.java:2127)");
        }
        if (c.wantImprovedPathfinding()) {
            out.add("want_improved_pathfinding: true is unsupported: this server has no A* chase for aggressive NPCs"
                    + " (NpcBehavior.java:181-237)");
        }
        if (c.skipTutorialGivesItems()) {
            out.add("skip_tutorial_gives_items: true is unsupported: this server gives no tutorial items on a skip"
                    + " (Player.java:4121-4123)");
        }
        if (c.wantCustomSprites() && c.formFittingChainmail() && !c.wantEquipmentTab()) {
            out.add("form_fitting_chainmail: true with custom_sprites and without want_equipment_tab is unsupported: this server"
                    + " fits chainmail only on the equipment tab (Equipment.java:161-322)");
        }
        if (c.wantCustomSprites() && !c.wantOpenpkPoints() && !c.wantCustomQuests()) {
            out.add("custom_sprites: true without want_custom_quests or want_openpk_points is unsupported: the King Black Dragon's"
                    + " custom rare table is filled only with custom quests (NpcDrops.java:62-66), and upstream's kill of it throws"
                    + " without the table (Npc.java:389-393, :512)");
        }
        if (maxWalkingSpeed(config) != null) {
            out.add(maxWalkingSpeed(config));
        }
        String bot = discordBot(config.discord(), config.game().serverName(), dataRoot);
        if (bot != null) {
            out.add(bot);
        }
        return out;
    }

    /** {@code max_walking_speed} above 1 refused, else null. */
    public static String maxWalkingSpeed(ServerConfig config) {
        int speed = config.custom().maxWalkingSpeed();
        return speed > 1 ? "max_walking_speed: " + speed + " is unsupported: this server moves a player one tile a tick" : null;
    }

    /**
     * The Discord bot refused, else null: {@code want_discord_bot} with a cross-chat channel and the token file
     * {@code <server name>.tok} in the data root, where upstream starts the bot (DiscordService.java:69-99). Without the
     * file upstream logs that it cannot start one and goes on, as this server does.
     */
    public static String discordBot(ServerConfig.Discord discord, String serverName, Path dataRoot) {
        String token = serverName + ".tok";
        return discord.wantDiscordBot() && Files.exists(dataRoot.resolve(token))
                ? "want_discord_bot: true with the token file " + token + " is unsupported: this server runs no Discord bot" : null;
    }
}
