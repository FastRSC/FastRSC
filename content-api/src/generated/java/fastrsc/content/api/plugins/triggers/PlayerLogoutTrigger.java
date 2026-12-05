package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

/**
 * Interface for handling player log outs
 */
public interface PlayerLogoutTrigger {
	/**
	 * Called when player logs out (by themself, or when they're logged out by a timeout, mod etc)
	 */
	void onPlayerLogout(Script script, Player player);
	boolean blockPlayerLogout(Player player);
}
