package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface OpLocTrigger {
	/**
	 * When a user activates an in-game Object.
	 */
	void onOpLoc(Script script, Player player, GameObject obj, String command);
	/**
	 * Prevent a user from activating an in-game object.
	 */
	boolean blockOpLoc(Player player, GameObject obj, String command);
}
