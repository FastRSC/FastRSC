package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface TakeObjTrigger {
	/**
	 * Called when a user picks up an item
	 */
	void onTakeObj(Script script, Player player, GroundItem groundItem);
	/**
	 * Return true if you wish to prevent a user from picking up an item
	 */
	boolean blockTakeObj(Player player, GroundItem groundItem);
}
