package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface OpInvTrigger {

	/**
	 * Called when a user performs an inventory action
	 *
	 * @param player
	 * @param invIndex
	 * @param item
	 */
	void onOpInv(Script script, Player player, Integer invIndex, Item item, String command);

	/**
	 * Return true to prevent inventory action
	 */
	boolean blockOpInv(Player player, Integer invIndex, Item item, String command);
}
