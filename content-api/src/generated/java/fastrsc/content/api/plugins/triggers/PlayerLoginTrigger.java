package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

/**
 * Interface for handling player logins
 */
public interface PlayerLoginTrigger {
	/**
	 * Called when player logins
	 */
	void onPlayerLogin(Script script, Player player);
	boolean blockPlayerLogin(Player player);
}
