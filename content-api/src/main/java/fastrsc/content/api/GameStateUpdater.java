package fastrsc.content.api;

import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code GameStateUpdater} (GameStateUpdater.java) as content reaches it: the two update packets sent at once
 * to one viewer, as a command does between setting a chat line and clearing it (Admins.java:2236-2243, :2571-2576).
 */
public final class GameStateUpdater {

    private final fastrsc.server.view.ViewUpdater view;

    public GameStateUpdater(fastrsc.server.view.ViewUpdater view) {
        this.view = view;
    }

    /** GameStateUpdater.java:460-573, the engine's. */
    public void updateNpcAppearances(Player player) {
        view.npcAppearancesNow(player.engine());
    }

    /** GameStateUpdater.java:580-669, the engine's. */
    public void updatePlayerAppearances(Player player) {
        view.playerAppearancesNow(player.engine());
    }
}
