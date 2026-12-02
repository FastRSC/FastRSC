package fastrsc.content.api.plugins.menu;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;
import fastrsc.server.Unreachable;

/**
 * Upstream's {@code Menu} (com/openrsc/server/plugins/menu/Menu.java), kept for {@code TaskPlugin}'s signature. Dead
 * upstream: the plugin makes one only for a player with more than one available task (TaskPlugin.java:22), and
 * {@code AchievementSystem} never loads a task (its load is commented out, Server.java:427-429).
 */
public class Menu {

    public Menu addOption(Option option) {
        throw new Unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin adds no Menu option");
    }

    public void showMenu(Script script, Player player) {
        throw new Unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin shows no Menu");
    }
}
