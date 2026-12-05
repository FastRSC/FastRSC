package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface DropObjTrigger {
	/**
	 * Called when a user drops an item
	 */
	void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory);

	/**
	 * Return true if you wish to prevent a user from dropping an item
	 */
	boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory);
}
