package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface PlayerKilledPlayerTrigger {
	void onPlayerKilledPlayer(Script script, Player killer, Player killed);
	/**
	 * Return true to prevent the default action on a players death (no loot) //yeah. well. i still think it should control whole death.
	 */
	boolean blockPlayerKilledPlayer(Player killer, Player killed);
}
