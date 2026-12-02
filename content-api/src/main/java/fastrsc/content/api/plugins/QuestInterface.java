package fastrsc.content.api.plugins;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

/** Upstream's {@code QuestInterface} (com/openrsc/server/plugins/QuestInterface.java), as ported content reaches it: a stub throws until it is built. */
public interface QuestInterface {

    int getQuestId();

    String getQuestName();

    int getQuestPoints();

    boolean isMembers();

    /**
     * Runs inside {@code Player.sendQuestComplete} (Player.java:2770-2786), on the task of the plugin that completes
     * the quest, so it takes that plugin's script (codemod {@code SCRIPTED_CORE}).
     */
    void handleReward(Script script, Player player);
}
