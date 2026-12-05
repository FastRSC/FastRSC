package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface PlayerDeathTrigger {
	/**
	 * Called on a players death
	 *
	 * @param player
	 */
	void onPlayerDeath(Script script, Player player);
	/**
	 * Return true to prevent the default action on death (stake item drop, wild item drop etc)
	 *
	 * @param player
	 * @return
	 */
	boolean blockPlayerDeath(Player player);
}
