package fastrsc.content.api.plugins;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

/** Upstream's {@code MiniGameInterface} (com/openrsc/server/plugins/MiniGameInterface.java), as ported content reaches it: a stub throws until it is built. */
public interface MiniGameInterface {

    int getMiniGameId();

    String getMiniGameName();

    boolean isMembers();

    /**
     * Runs inside {@code Player.sendMiniGameComplete} (Player.java:2770-2786), on the task of the plugin that completes
     * the minigame, so it takes that plugin's script (codemod {@code SCRIPTED_CORE}).
     */
    void handleReward(Script script, Player player);
}
